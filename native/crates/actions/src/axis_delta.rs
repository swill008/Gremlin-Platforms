// SPDX-License-Identifier: GPL-3.0-only

//! Axis Delta: an axis moved by more than the threshold in total pulses the positive or
//! negative list; small moves accumulate. The pulse is a press, then a release 50 ms
//! later on a Run timer.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputType, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::AtStop;
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, ActionSequence, Activation, BuildContext,
};

use crate::axis_common::float_property;
use crate::split_axis::list_ids;

/// `AbstractFunctor._pulse_event`: how long a pulse's press lasts (base_classes.py:752).
const PULSE: Duration = Duration::from_millis(50);

type List = Arc<Mutex<ActionSequence>>;

/// `AxisDeltaFunctor` (action_plugins/axis_delta/__init__.py:37).
struct AxisDelta {
    threshold: f64,
    positive: List,
    negative: List,
    last_value: Option<f64>,
    accumulated: f64,
}

/// `_pulse_event` (base_classes.py:714): a press now, the release on a Run timer that Stop
/// fires at once. The press value is a plain Native `Value(True)`; the event is the axis
/// event as a press (Rust events carry one value, so it becomes the button value).
fn pulse(list: &List, event: &Event, ctx: &mut ActionContext<'_>) {
    let mut press_event = event.clone();
    press_event.value = InputValue::Button(true);
    let mut press = Value::new(InputValue::Button(true), ModeType::Native);
    lock(list).process(&press_event, &mut press, ctx);

    let mut release_event = press_event;
    release_event.value = InputValue::Button(false);
    let list = Arc::clone(list);
    // The timer is Stop's to fire (AtStop::Fire); nothing keeps the handle.
    let _ = ctx.timer("pulse release", PULSE, AtStop::Fire, move |ctx| {
        let mut release = Value::new(InputValue::Button(false), press.mode_type());
        lock(&list).process(&release_event, &mut release, ctx);
    });
}

impl Action for AxisDelta {
    /// `__call__` (:46).
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        // The value as shaped by earlier actions; 0 is a value like any other (05 Q9).
        let current = match (value.current, event.value) {
            (InputValue::Axis(v), _) | (_, InputValue::Axis(v)) => v,
            _ => 0.0,
        };
        let Some(last) = self.last_value.replace(current) else {
            return true;
        };
        self.accumulated += current - last;
        if self.accumulated >= self.threshold {
            pulse(&self.positive, event, ctx);
            self.accumulated = 0.0;
        } else if self.accumulated <= -self.threshold {
            pulse(&self.negative, event, ctx);
            self.accumulated = 0.0;
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        lock(&self.positive).waits_for_end() || lock(&self.negative).waits_for_end()
    }

    fn reset(&mut self) {
        lock(&self.positive).reset();
        lock(&self.negative).reset();
    }
}

/// `AxisDeltaData._from_xml` (:98), with the base `from_xml` activation mode (unused).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let threshold = float_property(element, "threshold")?;
    let positive = ctx.build_ids_as(
        &list_ids(element, "positive-actions")?,
        InputType::JoystickButton,
    )?;
    let negative = ctx.build_ids_as(
        &list_ids(element, "negative-actions")?,
        InputType::JoystickButton,
    )?;
    Ok(Some(Box::new(AxisDelta {
        threshold,
        positive: Arc::new(Mutex::new(ActionSequence::new(positive))),
        negative: Arc::new(Mutex::new(ActionSequence::new(negative))),
        last_value: None,
        accumulated: 0.0,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("axis-delta", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{action, axis, out, prop, root, STICK};
    use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
    use gremlin_core::input_thread::InputThread;
    use gremlin_core::output::{Outputs, Recorder, VJoyWrite, Write};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;
    use std::time::SystemTime;

    const LONG: Duration = Duration::from_secs(5);
    const PULSE_MS: u64 = 100;

    /// test_axis_delta.py's profile: threshold 0.3, positive pulses vJoy button 1,
    /// negative button 2, on a started input thread under a virtual clock.
    fn rig() -> (Arc<Mutex<Wiring>>, VirtualClock, Recorder) {
        let library = [
            root("r", &["d"]),
            action(
                "d",
                "axis-delta",
                &(prop("float", "threshold", "0.3")
                    + "<positive-actions><action-id>p</action-id></positive-actions>"
                    + "<negative-actions><action-id>n</action-id></negative-actions>"),
            ),
            out("p", "button", 1),
            out("n", "button", 2),
        ]
        .concat();
        let xml = format!(
            "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>axis</input-type><mode>Default</mode><input-id>1</input-id>\
             <action-configuration><root-action>r</root-action><behavior>axis</behavior>\
             </action-configuration></input></inputs><library>{library}</library>\
             <modes><mode>Default</mode></modes></profile>"
        );
        let mut factory = ActionFactory::new();
        register(&mut factory);
        crate::axis_common::harness::register_out(&mut factory);
        let mut w = Wiring::build(&read(&xml).unwrap(), &factory).unwrap();
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");

        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let thread: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        thread.start().unwrap();
        let scope = w.run_scope().clone();
        let w = Arc::new(Mutex::new(w));
        scope.set_host(Arc::new(thread));
        let weak = Arc::downgrade(&w);
        scope.set_runner(Arc::new(move || {
            if let Some(w) = weak.upgrade() {
                lock(&w).run_due_timers();
            }
        }));
        // The first value only sets where the axis is; nothing accumulates.
        lock(&w).process_event(axis(1, 0.0));
        assert!(held(&rec).is_empty());
        (w, clock, rec)
    }

    /// The vJoy 1 buttons held now, from the log (cleared as it is read).
    fn held(rec: &Recorder) -> Vec<u32> {
        let mut down = Vec::new();
        for write in rec.writes() {
            if let Write::VJoy(1, VJoyWrite::Button(n, pressed)) = write {
                if pressed {
                    down.push(n);
                } else {
                    down.retain(|b| *b != n);
                }
            }
        }
        down
    }

    fn until_sleeping(clock: &VirtualClock) {
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while clock.sleeping() < 1 {
            assert!(real.monotonic() < end, "the input thread never slept");
            real.sleep(Duration::from_millis(1));
        }
    }

    fn move_to(w: &Arc<Mutex<Wiring>>, v: f64) {
        lock(w).process_event(axis(1, v));
    }

    /// `_pulse`: the pulse is on `button` and only that one, then over.
    fn expect_pulse(w: &Arc<Mutex<Wiring>>, clock: &VirtualClock, rec: &Recorder, button: u32) {
        assert_eq!(held(rec), [button]);
        until_sleeping(clock);
        clock.step(Duration::from_millis(PULSE_MS));
        // The release runs on the input thread: wait for it.
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while !held(rec).is_empty() {
            assert!(real.monotonic() < end, "the release never came");
            real.sleep(Duration::from_millis(1));
        }
        assert_eq!(lock(w).run_scope().pending(), 0);
    }

    #[test]
    fn positive_trigger() {
        let (w, clock, rec) = rig();
        move_to(&w, 0.35);
        expect_pulse(&w, &clock, &rec, 1);
    }

    #[test]
    fn negative_trigger() {
        let (w, clock, rec) = rig();
        move_to(&w, -0.35);
        expect_pulse(&w, &clock, &rec, 2);
    }

    #[test]
    fn no_trigger_below_threshold() {
        let (w, _clock, rec) = rig();
        for v in [0.1, -0.1, 0.1] {
            move_to(&w, v);
            assert!(held(&rec).is_empty());
        }
        assert_eq!(lock(&w).run_scope().pending(), 0);
    }

    #[test]
    fn accumulation_positive_and_negative() {
        let (w, clock, rec) = rig();
        move_to(&w, 0.11);
        move_to(&w, 0.22);
        assert!(held(&rec).is_empty());
        move_to(&w, 0.33);
        expect_pulse(&w, &clock, &rec, 1);

        let (w, clock, rec) = rig();
        move_to(&w, -0.11);
        move_to(&w, -0.22);
        assert!(held(&rec).is_empty());
        move_to(&w, -0.33);
        expect_pulse(&w, &clock, &rec, 2);
    }

    #[test]
    fn accumulator_resets_after_trigger() {
        let (w, clock, rec) = rig();
        move_to(&w, 0.35);
        expect_pulse(&w, &clock, &rec, 1);
        // The total started again from 0: +0.1 is not enough.
        move_to(&w, 0.45);
        assert!(held(&rec).is_empty());
        assert_eq!(lock(&w).run_scope().pending(), 0);
    }

    /// Stop fires a pending pulse's release at once (AtStop::Fire), so no button stays down.
    #[test]
    fn stop_releases_a_pulse_still_waiting() {
        let (w, _clock, rec) = rig();
        move_to(&w, 0.35);
        assert_eq!(held(&rec), [1]);
        lock(&w).stop();
        assert!(held(&rec).is_empty());
    }
}
