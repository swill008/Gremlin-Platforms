// SPDX-License-Identifier: GPL-3.0-only

//! Tempo: a short press runs the short actions, a press held past the threshold the long
//! ones (action_plugins/tempo/__init__.py). Also the helpers the timed containers share
//! (Double Tap, Smart Toggle, Chain): pulses, sequence values, slot reading.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::action_state::{self, StateSource};
use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{Event, HatDirection, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::python_float;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    action_ids, property_text, Action, ActionContext, ActionFactory, ActionProperty, Activation,
    BuildContext,
};

// ---- Shared by the timed containers ----------------------------------------------------

/// The children of one slot.
pub(crate) type Children = Vec<Box<dyn Action>>;

/// How long a pulse holds before its release (`base_classes.py` `_pulse_event`, :750).
pub(crate) const PULSE: Duration = Duration::from_millis(50);

/// `AbstractFunctor._process_event` (base_classes.py:694): every child runs.
pub(crate) fn run_all(
    children: &mut [Box<dyn Action>],
    event: &Event,
    value: &mut Value,
    ctx: &mut ActionContext<'_>,
) -> bool {
    let mut acted = false;
    for child in children {
        if child.process(event, value, ctx) {
            acted = true;
        }
    }
    acted
}

/// `AbstractFunctor._pulse_event` (base_classes.py:714): the children get the press now and
/// its release 50 ms later from a Run timer that Stop fires at once. `select` finds the same
/// children in the shared state when the release is due.
pub(crate) fn pulse<S: Send + 'static>(
    shared: &Arc<Mutex<S>>,
    children: &mut [Box<dyn Action>],
    select: fn(&mut S) -> &mut Children,
    event_press: &Event,
    value_press: &mut Value,
    ctx: &mut ActionContext<'_>,
) {
    run_all(children, event_press, value_press, ctx);
    let mut value_release = Value::new(InputValue::Button(false), value_press.mode_type());
    let mut event_release = event_press.clone();
    event_release.value = InputValue::Button(false);
    let shared = Arc::clone(shared);
    // The release keeps the properties of the press (`_pulse_event`'s closure).
    ctx.timer_keeping_properties("pulse release", PULSE, AtStop::Fire, move |ctx| {
        let mut state = lock(&shared);
        run_all(select(&mut state), &event_release, &mut value_release, ctx);
    });
}

/// `AbstractFunctor._sequence_value` (base_classes.py:825): the value as part of the
/// sequence its press started, with the press's mode type.
pub(crate) fn sequence_value(value: &Value, value_press: &Value) -> Value {
    let mut sequence = Value::new(value.raw(), value_press.mode_type());
    sequence.current = value.current;
    sequence
}

/// Python truthiness of `value.current`: an axis unless 0.0, a hat unless centred.
pub(crate) fn truthy(current: InputValue) -> bool {
    match current {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(direction) => direction != HatDirection::Center,
    }
}

/// Seconds from a profile as a timer delay; a negative or unreadable time is no delay
/// (a Python timer with one fires at once).
pub(crate) fn seconds(value: f64) -> Duration {
    Duration::try_from_secs_f64(value.max(0.0)).unwrap_or(Duration::ZERO)
}

/// A required float property (`util.read_property(..., PropertyType.Float)`).
pub(crate) fn required_float(element: &Element, name: &str) -> Result<f64> {
    let text = required_text(element, name)?;
    python_float(&text)
        .ok_or_else(|| GremlinError::profile(format!("Property '{name}' is not a number: {text}")))
}

/// A required string property (`util._process_property` raises when it is missing).
pub(crate) fn required_text(element: &Element, name: &str) -> Result<String> {
    property_text(element, name)
        .ok_or_else(|| GremlinError::profile(format!("A property named '{name}' is missing.")))
}

/// The children of the slot element `tag` (`util.read_action_ids(node.find(tag))`; a
/// missing slot raises in Python).
pub(crate) fn slot(element: &Element, tag: &str, ctx: &BuildContext<'_>) -> Result<Children> {
    let node = element.child(tag).ok_or_else(|| {
        // Python's `find` gives None, then `read_action_ids` raises an AttributeError.
        // UNLOGGED: not a GremlinError in Python.
        GremlinError::Profile(ErrorText::unlogged(format!(
            "Action has no '{tag}' element."
        )))
    })?;
    ctx.build_ids(&action_ids(node))
}

/// The base `from_xml` reads the activation mode of every action (base_classes.py:265).
pub(crate) fn read_activation(element: &Element) -> Result<()> {
    Activation::from_element(element).map(|_| ())
}

// ---- Tempo -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Wait,
    Short,
    Long,
}

/// The FSM's actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Press,
    Release,
    Timeout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActivateOn {
    OnPress,
    OnRelease,
}

/// `TempoFunctor.last_press`: "short" or "long", "" before any press, for Feedback
/// (09 S157). Read from other threads, so outside the lock.
#[derive(Default)]
struct LastPress(AtomicU8);

impl LastPress {
    fn set(&self, long: bool) {
        self.0.store(if long { 2 } else { 1 }, Ordering::SeqCst);
    }

    fn text(&self) -> &'static str {
        match self.0.load(Ordering::SeqCst) {
            1 => "short",
            2 => "long",
            _ => "",
        }
    }
}

impl StateSource for LastPress {
    /// `feedback_state`: on when the last press was long.
    fn feedback_state(&self) -> bool {
        self.text() == "long"
    }

    /// `feedback_text`.
    fn feedback_text(&self) -> Option<String> {
        Some(self.text().to_owned())
    }
}

/// What the timer and the action share (`TempoFunctor`'s fields and its FSM).
struct Inner {
    last_press: Arc<LastPress>,
    activate_on: ActivateOn,
    threshold: Duration,
    short: Children,
    long: Children,
    state: State,
    timer: Option<ActionTimer>,
    value_press: Value,
    event_press: Option<Event>,
}

/// `TempoFunctor`.
struct Tempo {
    shared: Arc<Mutex<Inner>>,
}

impl Inner {
    /// `fsm.try_perform` over the table of `_create_fsm` (:115); false when there is no
    /// transition. `input` is the event and value for a press or release.
    fn perform(
        &mut self,
        me: &Arc<Mutex<Inner>>,
        step: Step,
        input: Option<(&Event, &mut Value)>,
        ctx: &mut ActionContext<'_>,
    ) -> bool {
        use ActivateOn::{OnPress, OnRelease};
        let next = match (self.activate_on, self.state, step) {
            (_, State::Wait, Step::Press) => {
                self.start_timer(me, ctx);
                if self.activate_on == OnPress {
                    self.press_slot(false, ctx);
                }
                State::Short
            }
            (OnRelease, State::Wait, Step::Timeout) => {
                self.short_pulse(me, ctx);
                State::Wait
            }
            (OnPress, State::Wait, Step::Timeout) | (_, State::Wait, Step::Release) => State::Wait,
            (OnRelease, State::Short, Step::Release) => {
                self.short_pulse(me, ctx);
                State::Wait
            }
            (OnPress, State::Short, Step::Release) => {
                // `short_release` (:126): the state is still "short" here.
                self.last_press.set(false);
                if let Some((event, value)) = input {
                    run_all(&mut self.short, event, value, ctx);
                }
                State::Wait
            }
            (_, State::Short, Step::Timeout) => {
                // `long_press` (:131) notes it before the long actions run.
                self.last_press.set(true);
                self.press_slot(true, ctx);
                State::Long
            }
            (_, State::Long, Step::Release) => {
                // `short_release` after `long_release` (:124) finds the state "long": no
                // note, the last press stays long.
                if let Some((event, value)) = input {
                    run_all(&mut self.long, event, value, ctx);
                    if self.activate_on == OnPress {
                        run_all(&mut self.short, event, value, ctx);
                    }
                }
                State::Wait
            }
            _ => return false,
        };
        self.state = next;
        true
    }

    /// `_start_timer` (:167).
    fn start_timer(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        let me = Arc::clone(me);
        self.timer = Some(ctx.timer("tempo", self.threshold, AtStop::Cancel, move |ctx| {
            // `_timeout` (:180).
            let mut inner = lock(&me);
            if !inner.perform(&me, Step::Timeout, None, ctx) {
                log::warn!(target: "event", "Tempo: Ignoring stale timeout for current FSM state.");
            }
        }));
    }

    /// `short_press` / `long_press` (:121, :131): the slot gets the stored press.
    fn press_slot(&mut self, long: bool, ctx: &mut ActionContext<'_>) {
        let Some(event) = self.event_press.clone() else {
            return;
        };
        let children = if long {
            &mut self.long
        } else {
            &mut self.short
        };
        run_all(children, &event, &mut self.value_press, ctx);
    }

    /// `_short_pulse` (:172).
    fn short_pulse(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        self.last_press.set(false);
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        let Some(event) = self.event_press.clone() else {
            return;
        };
        pulse(
            me,
            &mut self.short,
            |inner| &mut inner.short,
            &event,
            &mut self.value_press,
            ctx,
        );
    }

    /// `_reset_fsm` (:96): back to the start, short then long actions get the event.
    fn reset_fsm(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        log::warn!(target: "event", "Tempo: Resetting due to invalid FSM transition.");
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        self.state = State::Wait;
        // The release that would end a press here may have been dropped (a Pause), so the
        // press only sets the buttons: no hold that nothing would end.
        let (short, long) = (&mut self.short, &mut self.long);
        ctx.with_property(ActionProperty::OneEnd, |ctx| {
            run_all(short, event, value, ctx);
            run_all(long, event, value, ctx);
        });
    }
}

impl Action for Tempo {
    /// `TempoFunctor.__call__` (:67).
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Button(pressed) = value.current else {
            log::warn!(
                target: "system",
                "Invalid data type received in Tempo container: {:?}",
                event.value
            );
            return false;
        };
        let me = &self.shared;
        let mut inner = lock(me);
        // From another mode (06 S38) a press never starts a sequence; a release ends the
        // one under way.
        if value.mode_type() == ModeType::Foreign && (pressed || inner.state == State::Wait) {
            return false;
        }
        if pressed {
            inner.value_press = *value;
            inner.event_press = Some(event.clone());
            if !inner.perform(me, Step::Press, Some((event, value)), ctx) {
                inner.reset_fsm(event, value, ctx);
            }
        } else {
            // The release belongs to the sequence its press started.
            let mut sequence = sequence_value(value, &inner.value_press);
            if !inner.perform(me, Step::Release, Some((event, &mut sequence)), ctx) {
                inner.reset_fsm(event, &mut sequence, ctx);
            }
        }
        true
    }

    /// Held (short or long) waits for the release, even before any action ran (06 S38).
    fn waits_for_end(&self) -> bool {
        let inner = lock(&self.shared);
        inner.state != State::Wait
            || inner
                .short
                .iter()
                .chain(&inner.long)
                .any(|c| c.waits_for_end())
    }

    /// `reset_functor_tree`: the children are reset.
    fn reset(&mut self) {
        let mut inner = lock(&self.shared);
        let inner = &mut *inner;
        for child in inner.short.iter_mut().chain(&mut inner.long) {
            child.reset();
        }
    }

    /// Found at the unplug; it takes a button value only (it refuses an axis), so none of
    /// its children is worked out again.
    fn reads_axes_of(&self, device_guid: &str) -> bool {
        let inner = lock(&self.shared);
        inner
            .short
            .iter()
            .chain(&inner.long)
            .any(|c| c.reads_axes_of(device_guid))
    }
}

/// `TempoData._from_xml` (:222): the short and long slots, "threshold" and "activate-on"
/// (press or release, else a ProfileError).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
    let short = slot(element, "short-actions", ctx)?;
    let long = slot(element, "long-actions", ctx)?;
    let threshold = seconds(required_float(element, "threshold")?);
    let activate_on = match required_text(element, "activate-on")?.as_str() {
        "press" => ActivateOn::OnPress,
        "release" => ActivateOn::OnRelease,
        other => {
            return Err(GremlinError::profile(format!(
                "Invalid activate-on value present: {other}"
            )));
        }
    };
    // Registered for Feedback under the action's id, as `AbstractFunctor.__init__` does.
    let last_press = Arc::new(LastPress::default());
    if let Some(id) = element.attribute("id") {
        let source: Weak<dyn StateSource> = Arc::downgrade(&last_press) as Weak<LastPress>;
        action_state::register(id, source);
    }
    Ok(Some(Box::new(Tempo {
        shared: Arc::new(Mutex::new(Inner {
            last_press,
            activate_on,
            threshold,
            short,
            long,
            state: State::Wait,
            timer: None,
            // `Value(None)` before any press: only its Native mode type is read.
            value_press: Value::new(InputValue::Button(false), ModeType::Native),
            event_press: None,
        })),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("tempo", build);
}

// ---- Test support shared by the timed containers' tests --------------------------------

#[cfg(test)]
pub(crate) mod test_util {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime};

    use gremlin_core::clock::VirtualClock;
    use gremlin_core::error::Result;
    use gremlin_core::event::{Event, InputId, InputType, InputValue, ModeType, Value};
    use gremlin_core::input_thread::InputThread;
    use gremlin_core::output::{Outputs, Recorder, VJoyWrite, Write};
    use gremlin_core::profile_xml::{read, Element, Profile};
    use gremlin_core::sync::lock;
    use gremlin_core::wiring::{
        property_text, Action, ActionContext, ActionFactory, BuildContext, Wiring,
    };

    pub const STICK: &str = "11111111-1111-4111-8111-111111111111";
    const LONG: Duration = Duration::from_secs(5);
    /// `test/behaviour/timed.py` `EVERY_MS`.
    const EVERY_MS: u64 = 10;
    /// A Foreign value reaches the stand-in vJoy action as button + this.
    pub const FOREIGN: u32 = 100;

    pub fn prop(name: &str, value: &str) -> String {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A library action; activation "disallowed" (as containers are saved) unless given.
    pub fn action(id: &str, kind: &str, props: &[(&str, &str)], body: &str) -> String {
        let mut p: String = props.iter().map(|(n, v)| prop(n, v)).collect();
        if !props.iter().any(|(n, _)| *n == "activation-mode") {
            p.push_str(&prop("activation-mode", "disallowed"));
        }
        format!("<action id=\"{id}\" type=\"{kind}\">{body}{p}</action>")
    }

    /// `<tag><action-id>..</action-id>..</tag>`.
    pub fn ids(tag: &str, ids: &[&str]) -> String {
        let inner: String = ids
            .iter()
            .map(|i| format!("<action-id>{i}</action-id>"))
            .collect();
        format!("<{tag}>{inner}</{tag}>")
    }

    pub fn root(id: &str, children: &[&str]) -> String {
        action(id, "root", &[], &ids("actions", children))
    }

    /// The stand-in for Map to vJoy (activation Both): vJoy 1 `button` follows the value.
    pub fn vjoy(id: &str, button: u32) -> String {
        action(
            id,
            "vjoy",
            &[("button", &button.to_string()), ("activation-mode", "both")],
            "",
        )
    }

    pub const ONE_MODE: &str = "<mode>Default</mode>";

    /// A profile: each (button, mode, root id) is a binding of a stick button.
    pub fn profile(inputs: &[(u32, &str, &str)], library: &[String], modes: &str) -> Profile {
        let mut xml = String::from("<profile version=\"16\"><inputs>");
        for (button, mode, r) in inputs {
            xml.push_str(&format!(
                "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
                 <mode>{mode}</mode><input-id>{button}</input-id><action-configuration>\
                 <root-action>{r}</root-action><behavior>button</behavior>\
                 </action-configuration></input>"
            ));
        }
        xml.push_str("</inputs><library>");
        for a in library {
            xml.push_str(a);
        }
        xml.push_str(&format!("</library><modes>{modes}</modes></profile>"));
        read(&xml).unwrap()
    }

    struct VJoyButton(u32);

    impl Action for VJoyButton {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            let InputValue::Button(pressed) = value.current else {
                return false;
            };
            let offset = if value.mode_type() == ModeType::Foreign {
                FOREIGN
            } else {
                0
            };
            ctx.outputs
                .write_vjoy(1, VJoyWrite::Button(self.0 + offset, pressed))
        }
    }

    fn build_vjoy(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        let n = property_text(e, "button")
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        Ok(Some(Box::new(VJoyButton(n))))
    }

    pub fn factory() -> ActionFactory {
        let mut f = ActionFactory::new();
        super::register(&mut f);
        crate::double_tap::register(&mut f);
        crate::smart_toggle::register(&mut f);
        crate::chain::register(&mut f);
        crate::change_mode::register(&mut f);
        f.register("vjoy", build_vjoy);
        f
    }

    pub fn build(p: &Profile) -> Result<Wiring> {
        Wiring::build(p, &factory())
    }

    /// A Run of `profile` on a started input thread under a virtual clock (the contract's
    /// section 4), with vJoy writes recorded.
    pub struct Run {
        pub w: Arc<Mutex<Wiring>>,
        pub clock: VirtualClock,
        thread: InputThread<u32>,
        rec: Recorder,
        down: BTreeSet<u32>,
        log: Vec<(u32, bool)>,
    }

    impl Run {
        pub fn new(p: &Profile) -> Self {
            let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
            let thread: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
            thread.start().unwrap();
            let mut w = build(p).unwrap();
            let (outputs, rec) = Outputs::recording();
            w.set_outputs(outputs);
            w.start("Default");
            let scope = w.run_scope().clone();
            let w = Arc::new(Mutex::new(w));
            scope.set_host(Arc::new(thread.clone()));
            let weak = Arc::downgrade(&w);
            scope.set_runner(Arc::new(move || {
                if let Some(w) = weak.upgrade() {
                    lock(&w).run_due_timers();
                }
            }));
            let run = Self {
                w,
                clock,
                thread,
                rec,
                down: BTreeSet::new(),
                log: Vec::new(),
            };
            run.until_sleeping();
            run
        }

        fn until_sleeping(&self) {
            assert!(
                self.thread.wait_idle(LONG),
                "the input thread never went idle"
            );
        }

        fn event(button: u32, pressed: bool) -> Event {
            Event::new(
                InputType::JoystickButton,
                InputId::Index(button),
                STICK,
                InputValue::Button(pressed),
            )
        }

        pub fn press(&mut self, button: u32) {
            lock(&self.w).process_event(Self::event(button, true));
        }

        pub fn release(&mut self, button: u32) {
            lock(&self.w).process_event(Self::event(button, false));
        }

        pub fn tap(&mut self, button: u32) {
            self.press(button);
            self.release(button);
        }

        /// Program time moves on `ms`; due timers run on the input thread meanwhile.
        pub fn step(&mut self, ms: u64) {
            self.until_sleeping();
            self.clock.step(Duration::from_millis(ms));
        }

        fn pull(&mut self) {
            for write in self.rec.take() {
                let Write::VJoy(1, VJoyWrite::Button(b, p)) = write else {
                    panic!("unexpected write {write:?}");
                };
                if p {
                    self.down.insert(b);
                } else {
                    self.down.remove(&b);
                }
                self.log.push((b, p));
            }
        }

        /// vJoy 1's pressed buttons (`gremlin.buttons()`).
        pub fn buttons(&mut self) -> Vec<u32> {
            self.pull();
            self.down.iter().copied().collect()
        }

        /// Every write since the last call, in order.
        pub fn writes(&mut self) -> Vec<(u32, bool)> {
            self.pull();
            std::mem::take(&mut self.log)
        }

        /// `timed.watch`: the buttons now and after each 10 ms step for `ms`, repeats left out.
        pub fn watch(&mut self, ms: u64) -> Vec<Vec<u32>> {
            let mut seen = vec![self.buttons()];
            for _ in 0..ms / EVERY_MS {
                self.step(EVERY_MS);
                let now = self.buttons();
                if seen.last() != Some(&now) {
                    seen.push(now);
                }
            }
            seen
        }

        pub fn mode(&self) -> String {
            lock(&self.w).current_mode().to_owned()
        }

        pub fn pending_timers(&self) -> usize {
            lock(&self.w).run_scope().pending()
        }

        pub fn stop(&mut self) {
            lock(&self.w).stop();
        }
    }

    impl Drop for Run {
        fn drop(&mut self) {
            lock(&self.w).stop();
            let _ = self.thread.stop(LONG);
        }
    }

    /// The wiring alone (no input thread: timers are not started), for the Foreign checks
    /// the Python unit tests make with `_start_timer` patched out.
    pub struct Plain {
        pub w: Wiring,
        rec: Recorder,
    }

    impl Plain {
        pub fn new(p: &Profile) -> Self {
            let mut w = build(p).unwrap();
            let (outputs, rec) = Outputs::recording();
            w.set_outputs(outputs);
            w.start("Default");
            Self { w, rec }
        }

        pub fn send(&mut self, button: u32, pressed: bool) {
            self.w.process_event(Run::event(button, pressed));
        }

        pub fn writes(&mut self) -> Vec<(u32, bool)> {
            self.rec
                .take()
                .into_iter()
                .map(|w| match w {
                    Write::VJoy(1, VJoyWrite::Button(b, p)) => (b, p),
                    other => panic!("unexpected write {other:?}"),
                })
                .collect()
        }
    }

    /// Modes for the Foreign checks: Default and the unrelated Other.
    pub const TWO_MODES: &str = "<mode>Default</mode><mode>Other</mode>";

    /// Button 9 switches to Other, button 8 back to Default (Change Mode, on press).
    pub fn switchers() -> Vec<String> {
        let switch = |id: &str, target: &str| {
            action(
                id,
                "change-mode",
                &[("change-type", "Switch"), ("activation-mode", "press")],
                &format!("<target-mode>{}</target-mode>", prop("name", target)),
            )
        };
        vec![
            switch("to-other", "Other"),
            switch("to-default", "Default"),
            root("r-to-other", &["to-other"]),
            root("r-to-default", &["to-default"]),
        ]
    }

    /// The switcher bindings: 9 in Default, 8 in Other.
    pub const SWITCH_INPUTS: [(u32, &str, &str); 2] =
        [(9, "Default", "r-to-other"), (8, "Other", "r-to-default")];
}

#[cfg(test)]
mod tests {
    use super::test_util::*;

    /// test/behaviour/profiles/tempo.xml: button 1 on release, button 2 on press (short
    /// vJoy 1, long vJoy 2, 0.2 s), button 3 a long hold that switches Default <-> Second.
    fn tempo_profile() -> gremlin_core::profile_xml::Profile {
        let tempo = |id: &str, on: &str, short: &[&str], long: &[&str]| {
            action(
                id,
                "tempo",
                &[("threshold", "0.2"), ("activate-on", on)],
                &format!(
                    "{}{}",
                    ids("short-actions", short),
                    ids("long-actions", long)
                ),
            )
        };
        let switch = |id: &str, target: &str| {
            action(
                id,
                "change-mode",
                &[("change-type", "Switch"), ("activation-mode", "press")],
                &format!("<target-mode>{}</target-mode>", prop("name", target)),
            )
        };
        profile(
            &[
                (1, "Default", "r1"),
                (2, "Default", "r2"),
                (3, "Default", "r3"),
                (3, "Second", "r3b"),
            ],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                tempo("t1", "release", &["v1"], &["v2"]),
                tempo("t2", "press", &["v1"], &["v2"]),
                switch("s-second", "Second"),
                switch("s-default", "Default"),
                tempo("t3", "release", &[], &["s-second"]),
                tempo("t3b", "release", &[], &["s-default"]),
                root("r1", &["t1"]),
                root("r2", &["t2"]),
                root("r3", &["t3"]),
                root("r3b", &["t3b"]),
            ],
            "<mode>Default</mode><mode>Second</mode>",
        )
    }

    /// test_action_state.py `test_tempo_reports_its_last_press_long_on_short_off`
    /// (09 S157), on press and on release: "" and off before any press, "long" and on
    /// after a long one (also after its release), "short" and off after a short one.
    #[test]
    fn it_reports_its_last_press() {
        use crate::action_state::{read, read_text};
        for (on, id) in [("press", "fb-tempo-press"), ("release", "fb-tempo-release")] {
            let p = profile(
                &[(1, "Default", "r-fb")],
                &[
                    vjoy("v1", 1),
                    vjoy("v2", 2),
                    action(
                        id,
                        "tempo",
                        &[("threshold", "0.2"), ("activate-on", on)],
                        &format!(
                            "{}{}",
                            ids("short-actions", &["v1"]),
                            ids("long-actions", &["v2"])
                        ),
                    ),
                    root("r-fb", &[id]),
                ],
                ONE_MODE,
            );
            let mut g = Run::new(&p);
            assert_eq!(read(id), Some(false), "{on}");
            assert_eq!(read_text(id).as_deref(), Some(""), "{on}");
            g.press(1);
            g.step(250);
            g.step(10);
            assert_eq!(read(id), Some(true), "{on}");
            g.release(1);
            assert_eq!(read(id), Some(true), "{on}: the last press was long");
            assert_eq!(read_text(id).as_deref(), Some("long"), "{on}");
            g.press(1);
            g.release(1);
            assert_eq!(read(id), Some(false), "{on}");
            assert_eq!(read_text(id).as_deref(), Some("short"), "{on}");
        }
    }

    const THRESHOLD_MS: u64 = 200;

    /// test_tempo.py `test_on_press_short`.
    #[test]
    fn on_press_short() {
        let mut g = Run::new(&tempo_profile());
        g.press(2);
        assert_eq!(g.buttons(), [1]);
        g.step(100);
        g.release(2);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        assert_eq!(g.watch(THRESHOLD_MS * 2), [vec![] as Vec<u32>]);
    }

    /// test_tempo.py `test_on_press_long`.
    #[test]
    fn on_press_long() {
        let mut g = Run::new(&tempo_profile());
        g.press(2);
        assert_eq!(g.buttons(), [1]);
        g.step(150);
        assert_eq!(g.buttons(), [1]);
        // The long action comes at the threshold, the short one still held.
        assert_eq!(g.watch(100), [vec![1], vec![1, 2]]);
        g.release(2);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        assert_eq!(g.watch(500), [vec![] as Vec<u32>]);
    }

    /// test_tempo.py `test_on_release_short_tap`.
    #[test]
    fn on_release_short_tap() {
        let mut g = Run::new(&tempo_profile());
        assert_eq!(g.buttons(), [] as [u32; 0]);
        g.tap(1);
        assert_eq!(g.watch(THRESHOLD_MS * 2), [vec![1], vec![]]);
        // The pulse: pressed, then released 50 ms later.
        assert_eq!(g.writes(), [(1, true), (1, false)]);
    }

    /// test_tempo.py `test_on_release_short_hold`.
    #[test]
    fn on_release_short_hold() {
        let mut g = Run::new(&tempo_profile());
        g.press(1);
        g.step(150);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        g.release(1);
        assert_eq!(g.watch(THRESHOLD_MS * 2), [vec![1], vec![]]);
    }

    /// test_tempo.py `test_on_release_long`.
    #[test]
    fn on_release_long() {
        let mut g = Run::new(&tempo_profile());
        g.press(1);
        assert_eq!(g.watch(300), [vec![], vec![2]]);
        g.release(1);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        assert_eq!(g.watch(300), [vec![] as Vec<u32>]);
    }

    /// test_tempo.py `test_release_out_of_order`: the long hold changes the mode, its
    /// release comes in the other mode.
    #[test]
    fn release_out_of_order() {
        let mut g = Run::new(&tempo_profile());
        assert_eq!(g.mode(), "Default");
        g.press(3);
        g.step(THRESHOLD_MS + 50);
        assert_eq!(g.mode(), "Second");
        g.release(3);
        assert_eq!(g.mode(), "Second");

        g.press(3);
        g.step(THRESHOLD_MS + 50);
        assert_eq!(g.mode(), "Default");
        g.release(3);
        assert_eq!(g.mode(), "Default");
    }

    /// test_condition_tempo.py's Tempo part: on release, 0.5 s.
    #[test]
    fn half_second_threshold_on_release() {
        let p = profile(
            &[(2, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                action(
                    "t",
                    "tempo",
                    &[("threshold", "0.5"), ("activate-on", "release")],
                    &format!(
                        "{}{}",
                        ids("short-actions", &["v1"]),
                        ids("long-actions", &["v2"])
                    ),
                ),
                root("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.tap(2);
        assert_eq!(g.watch(200), [vec![1], vec![]]);
        g.press(2);
        g.step(450);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        g.step(100);
        assert_eq!(g.buttons(), [2]);
        g.release(2);
        assert_eq!(g.watch(200).last(), Some(&vec![]));
    }

    /// A pulse release still waiting at Stop is sent at once (run_scope `at_stop="fire"`).
    #[test]
    fn stop_sends_a_waiting_pulse_release() {
        let mut g = Run::new(&tempo_profile());
        g.tap(1);
        assert_eq!(g.buttons(), [1]);
        g.stop();
        assert_eq!(g.buttons(), [] as [u32; 0]);
        assert_eq!(g.pending_timers(), 0);
    }

    fn foreign_profile(on: &str) -> gremlin_core::profile_xml::Profile {
        let mut library = switchers();
        library.extend([
            vjoy("v1", 1),
            action(
                "t",
                "tempo",
                &[("threshold", "0.2"), ("activate-on", on)],
                &format!(
                    "{}{}",
                    ids("short-actions", &["v1"]),
                    ids("long-actions", &[])
                ),
            ),
            root("r", &["t"]),
        ]);
        let mut inputs = vec![(1, "Default", "r")];
        inputs.extend(SWITCH_INPUTS);
        profile(&inputs, &library, TWO_MODES)
    }

    /// test_mode_change_release_containers.py
    /// `test_tempo_foreign_release_ends_the_sequence_in_its_mode`: the release after a mode
    /// change ends the sequence with the press's (Native) mode type.
    #[test]
    fn foreign_release_ends_the_sequence_in_its_mode() {
        let mut g = Plain::new(&foreign_profile("press"));
        g.send(1, true);
        g.send(9, true);
        assert_eq!(g.w.current_mode(), "Other");
        g.send(1, false);
        assert_eq!(g.writes(), [(1, true), (1, false)]);
        // Nothing under way: a later release in Other is ignored.
        g.send(1, false);
        assert!(g.writes().is_empty());
    }

    /// `test_tempo_release_mode_waits_before_any_action_ran`: the held press stays pending
    /// across the mode change although no action ran yet.
    #[test]
    fn release_mode_waits_before_any_action_ran() {
        let mut g = Plain::new(&foreign_profile("release"));
        g.send(1, true);
        assert!(g.writes().is_empty());
        g.send(9, true);
        g.send(1, false);
        // The release (Native mode type of the press) pulses the short action.
        assert_eq!(g.writes(), [(1, true)]);
    }

    /// A press from another mode is ignored (no reset of the held sequence); unbound in
    /// Other, the button reaches nothing once its sequence is over.
    #[test]
    fn a_foreign_press_starts_nothing() {
        let mut g = Plain::new(&foreign_profile("press"));
        g.send(1, true);
        g.send(9, true);
        g.send(1, true);
        g.send(1, false);
        assert_eq!(g.writes(), [(1, true), (1, false)]);
        g.send(1, true);
        g.send(1, false);
        assert!(g.writes().is_empty());
    }

    /// `_reset_fsm`: a second press while held (no transition) resets and runs both slots.
    #[test]
    fn an_invalid_transition_resets_and_runs_both_slots() {
        let p = profile(
            &[(1, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                action(
                    "t",
                    "tempo",
                    &[("threshold", "0.2"), ("activate-on", "press")],
                    &format!(
                        "{}{}",
                        ids("short-actions", &["v1"]),
                        ids("long-actions", &["v2"])
                    ),
                ),
                root("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut g = Plain::new(&p);
        g.send(1, true);
        g.send(1, true);
        assert_eq!(g.writes(), [(1, true), (1, true), (2, true)]);
    }

    #[test]
    fn a_bad_activate_on_or_missing_threshold_fails_the_build() {
        for props in [
            vec![("threshold", "0.2"), ("activate-on", "hold")],
            vec![("activate-on", "press")],
        ] {
            let p = profile(
                &[(1, "Default", "r")],
                &[
                    action(
                        "t",
                        "tempo",
                        &props,
                        &format!("{}{}", ids("short-actions", &[]), ids("long-actions", &[])),
                    ),
                    root("r", &["t"]),
                ],
                ONE_MODE,
            );
            assert!(build(&p).is_err());
        }
    }
}
