// SPDX-License-Identifier: GPL-3.0-only

//! Axis Delta: an axis moved by more than the threshold in total pulses the `positive` or
//! `negative` point; small moves accumulate. The pulse is a press, then a release 50 ms
//! later on a Run timer.

use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::AtStop;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::axis_common::float_property;

/// How long a pulse's press lasts.
const PULSE: Duration = Duration::from_millis(50);

/// The points the pulses leave by (16 S48).
const POSITIVE: &str = "positive";
const NEGATIVE: &str = "negative";

/// The action's functor.
struct AxisDelta {
    threshold: f64,
    last_value: Option<f64>,
    accumulated: f64,
}

/// A pulse along the connections of `point`: a press now, the release on a Run timer that
/// Stop fires at once. The press value is a plain Native `Value(True)`; the event is a clone of
/// the axis event and keeps its axis value (only its pressed state is set;
/// children that read the pressed state take it from the `Value`).
fn pulse(point: &'static str, event: &Event, ctx: &mut ActionContext<'_>) {
    let press_event = event.clone();
    let press = Value::new(InputValue::Button(true), ModeType::Native);
    ctx.emit(point, &press_event, &press);

    let release_event = press_event;
    let from = ctx.current_box();
    // The timer is Stop's to fire (AtStop::Fire); nothing keeps the handle. The release goes
    // on from this box, with the properties the box ran with (the keeping timer, contract 3.6).
    let _ = ctx.timer_keeping_properties("pulse release", PULSE, AtStop::Fire, move |ctx| {
        let release = Value::new(InputValue::Button(false), press.mode_type());
        ctx.emit_from(from, point, &release_event, &release);
    });
}

impl Action for AxisDelta {
    /// Runs the action for one event.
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
            pulse(POSITIVE, event, ctx);
            self.accumulated = 0.0;
        } else if self.accumulated <= -self.threshold {
            pulse(NEGATIVE, event, ctx);
            self.accumulated = 0.0;
        }
        true
    }
}

/// The data read from XML, with the base activation mode (unused).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let threshold = float_property(element, "threshold")?;
    Ok(Some(Box::new(AxisDelta {
        threshold,
        last_value: None,
        accumulated: 0.0,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("axis-delta", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "axis-delta",
        name: "Axis Delta",
        short_name: "Delta",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickAxis],
        points: Points::Named(&["positive", "negative"]),
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Turns an axis moving up or down into button presses.",
        form: "action_plugins/axis_delta/AxisDeltaAction.qml",
        icon: "\u{f303}",
        modes: None,
        box_values: &[BoxValue {
            key: "threshold",
            label: "Change threshold",
            line: 1,
            editor: ValueEditor::Number {
                step: 0.05,
                min: 0.0001,
                max: 2.0,
                decimals: 4,
                scale: 1.0,
                unit: "",
            },
            shared: None,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{action, axis, connects, out, prop, root, STICK};
    use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
    use gremlin_core::input_thread::InputThread;
    use gremlin_core::output::{Outputs, Recorder, VJoyWrite, Write};
    use gremlin_core::sync::lock;
    use gremlin_core::wiring::Wiring;
    use std::sync::{Arc, Mutex};
    use std::time::SystemTime;

    const LONG: Duration = Duration::from_secs(5);
    const PULSE_MS: u64 = 100;

    /// The profile: threshold 0.3, positive pulses vJoy button 1,
    /// negative button 2, on a started input thread under a virtual clock.
    fn rig() -> (Arc<Mutex<Wiring>>, VirtualClock, Recorder) {
        rig_with(
            vec![
                root("r", &["d"]),
                action(
                    "d",
                    "axis-delta",
                    &(prop("float", "threshold", "0.3")
                        + &connects("d", "positive", &["p"])
                        + &connects("d", "negative", &["n"])),
                ),
                out("p", "button", 1),
                out("n", "button", 2),
            ],
            |_| {},
        )
    }

    fn rig_with(
        library: Vec<String>,
        extra: fn(&mut ActionFactory),
    ) -> (Arc<Mutex<Wiring>>, VirtualClock, Recorder) {
        let profile = crate::testkit::profile(&[(STICK, "axis", "1", "r")], &library);
        let mut factory = ActionFactory::new();
        register(&mut factory);
        crate::axis_common::harness::register_out(&mut factory);
        extra(&mut factory);
        let mut w = Wiring::build(&profile, &factory).unwrap();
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

    fn move_to(w: &Arc<Mutex<Wiring>>, v: f64) {
        lock(w).process_event(axis(1, v));
    }

    /// The pulse is on `button` and only that one, then over.
    fn expect_pulse(w: &Arc<Mutex<Wiring>>, clock: &VirtualClock, rec: &Recorder, button: u32) {
        assert_eq!(held(rec), [button]);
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

    /// A child of Axis Delta sees the axis value in `event.value`, on the press and the
    /// release (the event is a clone with only its pressed state set).
    #[test]
    fn children_see_the_axis_value_in_the_event() {
        static SEEN: Mutex<Vec<(InputValue, InputValue)>> = Mutex::new(Vec::new());
        struct Probe;
        impl Action for Probe {
            fn process(&mut self, e: &Event, v: &mut Value, _: &mut ActionContext<'_>) -> bool {
                lock(&SEEN).push((e.value, v.current));
                true
            }
        }
        fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(Probe)))
        }
        let library = vec![
            root("r", &["d"]),
            action(
                "d",
                "axis-delta",
                &(prop("float", "threshold", "0.3")
                    + &connects("d", "positive", &["p"])
                    + &connects("d", "negative", &["n"])),
            ),
            action("p", "probe", ""),
            action("n", "probe", ""),
        ];
        let (w, clock, _rec) = rig_with(library, |f| f.register("probe", build_probe));
        move_to(&w, 0.35);
        clock.step(Duration::from_millis(PULSE_MS));
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while lock(&SEEN).len() < 2 {
            assert!(real.monotonic() < end, "the release never came");
            real.sleep(Duration::from_millis(1));
        }
        assert_eq!(
            *lock(&SEEN),
            [
                (InputValue::Axis(0.35), InputValue::Button(true)),
                (InputValue::Axis(0.35), InputValue::Button(false)),
            ]
        );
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

    /// Axis Delta behind a holder that sets DisableAutoRelease (a Smart Toggle's job): the press
    /// and the release both reach the children with it (contract 3.6, C-14). Fails on the code
    /// where the pulse's release used a plain `ctx.timer`: the timer kept no properties, so the
    /// release reached the child without DisableAutoRelease.
    #[test]
    fn the_release_keeps_the_disable_auto_release_its_press_had() {
        use gremlin_core::wiring::ActionProperty;

        /// Sends what it gets on along `out` with DisableAutoRelease added.
        struct Holder;
        impl Action for Holder {
            fn process(&mut self, e: &Event, v: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
                ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
                    ctx.emit("out", e, v)
                })
            }
        }
        /// vJoy 1 button 1 on a press, 2 on a release: on when DisableAutoRelease reached it.
        struct Probe;
        impl Action for Probe {
            fn process(&mut self, _: &Event, v: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
                let button = if v.current == InputValue::Button(true) {
                    1
                } else {
                    2
                };
                let kept = ctx.has_property(ActionProperty::DisableAutoRelease);
                ctx.outputs.write_vjoy(1, VJoyWrite::Button(button, kept))
            }
        }
        fn build_holder(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(Holder)))
        }
        fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(Probe)))
        }
        let library = vec![
            root("r", &["h"]),
            action("h", "holder", &connects("h", "out", &["d"])),
            action(
                "d",
                "axis-delta",
                &(prop("float", "threshold", "0.3")
                    + &connects("d", "positive", &["p"])
                    + &connects("d", "negative", &["n"])),
            ),
            action("p", "probe", ""),
            action("n", "probe", ""),
        ];
        let (w, clock, rec) = rig_with(library, |f| {
            f.register("holder", build_holder);
            f.register("probe", build_probe);
        });
        move_to(&w, 0.35);
        let mut writes = rec.take();
        clock.step(Duration::from_millis(PULSE_MS));
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while writes.len() < 2 {
            assert!(real.monotonic() < end, "the release never came");
            real.sleep(Duration::from_millis(1));
            writes.extend(rec.take());
        }
        assert_eq!(
            writes,
            [
                Write::VJoy(1, VJoyWrite::Button(1, true)),
                Write::VJoy(1, VJoyWrite::Button(2, true)),
            ]
        );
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
