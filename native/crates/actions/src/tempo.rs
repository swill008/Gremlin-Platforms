// SPDX-License-Identifier: GPL-3.0-only

//! Tempo: a short press runs the short actions, a press held past the threshold the long
//! ones. Also the helpers the timed containers share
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
    BuildContext, InputState, Reason,
};

// ---- Shared by the timed containers ----------------------------------------------------

/// The children of one slot.
pub(crate) type Children = Vec<Box<dyn Action>>;

/// How long a pulse holds before its release.
pub(crate) const PULSE: Duration = Duration::from_millis(50);

/// Every child runs.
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

/// A pulse: the children get the press now and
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
    // The release keeps the properties of the press (the release closure).
    ctx.timer_keeping_properties("pulse release", PULSE, AtStop::Fire, move |ctx| {
        let mut state = lock(&shared);
        run_all(select(&mut state), &event_release, &mut value_release, ctx);
    });
}

/// The value as part of the
/// sequence its press started, with the press's mode type.
pub(crate) fn sequence_value(value: &Value, value_press: &Value) -> Value {
    let mut sequence = Value::new(value.raw(), value_press.mode_type());
    sequence.current = value.current;
    sequence
}

/// Truthiness of `value.current`: an axis unless 0.0, a hat unless centred. Differs on purpose
/// from `props::truthy` (a centred hat is true there).
pub(crate) fn truthy(current: InputValue) -> bool {
    match current {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(direction) => direction != HatDirection::Center,
    }
}

/// Seconds from a profile as a timer delay; a negative or unreadable time is no delay
/// (a timer with one fires at once).
pub(crate) fn seconds(value: f64) -> Duration {
    Duration::try_from_secs_f64(value.max(0.0)).unwrap_or(Duration::ZERO)
}

/// A required float property (a Float).
pub(crate) fn required_float(element: &Element, name: &str) -> Result<f64> {
    let text = required_text(element, name)?;
    python_float(&text)
        .ok_or_else(|| GremlinError::profile(format!("Property '{name}' is not a number: {text}")))
}

/// A required string property (a missing one is an error).
pub(crate) fn required_text(element: &Element, name: &str) -> Result<String> {
    property_text(element, name)
        .ok_or_else(|| GremlinError::profile(format!("A property named '{name}' is missing.")))
}

/// The children of the slot element `tag` (a
/// missing slot is an error).
pub(crate) fn slot(element: &Element, tag: &str, ctx: &BuildContext<'_>) -> Result<Children> {
    let node = element.child(tag).ok_or_else(|| {
        // A missing slot node is a plain error.
        // UNLOGGED: not a GremlinError.
        GremlinError::Profile(ErrorText::unlogged(format!(
            "Action has no '{tag}' element."
        )))
    })?;
    ctx.build_ids(&action_ids(node))
}

/// The base `from_xml` reads the activation mode of every action.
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

/// What the timer and the action share (the functor's fields and its FSM).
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

/// The action's functor.
struct Tempo {
    shared: Arc<Mutex<Inner>>,
}

impl Inner {
    /// Takes the transition for `step`; false when there is no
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
                // `short_release`: the state is still "short" here.
                self.last_press.set(false);
                if let Some((event, value)) = input {
                    run_all(&mut self.short, event, value, ctx);
                }
                State::Wait
            }
            (_, State::Short, Step::Timeout) => {
                // `long_press` notes it before the long actions run.
                self.last_press.set(true);
                self.press_slot(true, ctx);
                State::Long
            }
            (_, State::Long, Step::Release) => {
                // `short_release` after `long_release` finds the state "long": no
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

    /// Starts the timer, cancelling a running one.
    fn start_timer(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        let me = Arc::clone(me);
        self.timer = Some(ctx.timer("tempo", self.threshold, AtStop::Cancel, move |ctx| {
            // The timer passed.
            let mut inner = lock(&me);
            if !inner.perform(&me, Step::Timeout, None, ctx) {
                log::warn!(target: "event", "Tempo: Ignoring stale timeout for current FSM state.");
            }
        }));
    }

    /// `short_press` / `long_press`: the slot gets the stored press.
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

    /// The short pulse.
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

    /// Back to the start, short then long actions get the event.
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
    /// Runs the action for one event.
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

    /// The short actions', then the long actions' answer: a button value reaches both slots,
    /// short or long press (it refuses any other value).
    fn explain(&self, value: &Value, inputs: &dyn InputState) -> Option<Reason> {
        if !matches!(value.current, InputValue::Button(_)) {
            return None;
        }
        let inner = lock(&self.shared);
        inner
            .short
            .iter()
            .chain(&inner.long)
            .find_map(|c| c.explain(value, inputs))
    }
}

/// The data read from XML: the short and long slots, "threshold" and "activate-on"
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
    // Registered for Feedback under the action's id.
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

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "tempo",
        name: "Tempo",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::Named(&["short", "long"]),
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: true,
        is_timing_box: true,
        what_it_does: "Tells a short press from a long press.",
        form: "action_plugins/tempo/TempoAction.qml",
        icon: "\u{f580}",
    }
}

// ---- Test support shared by the timed containers' tests --------------------------------

#[cfg(test)]
pub(crate) mod test_util;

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

    /// Tempo reports its last press long on, short off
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

    /// On press short.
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

    /// On press long.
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

    /// On release short tap.
    #[test]
    fn on_release_short_tap() {
        let mut g = Run::new(&tempo_profile());
        assert_eq!(g.buttons(), [] as [u32; 0]);
        g.tap(1);
        assert_eq!(g.watch(THRESHOLD_MS * 2), [vec![1], vec![]]);
        // The pulse: pressed, then released 50 ms later.
        assert_eq!(g.writes(), [(1, true), (1, false)]);
    }

    /// On release short hold.
    #[test]
    fn on_release_short_hold() {
        let mut g = Run::new(&tempo_profile());
        g.press(1);
        g.step(150);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        g.release(1);
        assert_eq!(g.watch(THRESHOLD_MS * 2), [vec![1], vec![]]);
    }

    /// On release long.
    #[test]
    fn on_release_long() {
        let mut g = Run::new(&tempo_profile());
        g.press(1);
        assert_eq!(g.watch(300), [vec![], vec![2]]);
        g.release(1);
        assert_eq!(g.buttons(), [] as [u32; 0]);
        assert_eq!(g.watch(300), [vec![] as Vec<u32>]);
    }

    /// The long hold changes the mode, its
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

    /// A Tempo in a Condition: on release, 0.5 s.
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

    /// A foreign release ends the sequence in its mode: the release after a mode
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

    /// A second press while held (no transition) resets and runs both slots.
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
