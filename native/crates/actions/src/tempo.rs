// SPDX-License-Identifier: GPL-3.0-only

//! Tempo: a short press sends along `short`, a press held past the threshold along `long`.
//! Also the helpers the timed boxes share (Double Tap, Smart Toggle, Chain): pulses, sending
//! along a point, sequence values.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::action_state::{self, StateSource};
use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, HatDirection, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::python_float;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, ActionProperty, Activation, BoxIndex,
    BuildContext, Explain, InputState,
};

// ---- Shared by the timed boxes ---------------------------------------------------------

/// How long a pulse holds before its release.
pub(crate) const PULSE: Duration = Duration::from_millis(50);

/// Sends `event` and `value` along `point` (16 S19: each connection gets its own copy of the value,
/// 16 S17). A timer sends with `emit_from` and the box it was set by; a box that is processing an
/// event sends with `emit`.
pub(crate) fn send(
    ctx: &mut ActionContext<'_>,
    from: BoxIndex,
    in_timer: bool,
    point: &str,
    event: &Event,
    value: &Value,
) -> bool {
    if in_timer {
        ctx.emit_from(from, point, event, value)
    } else {
        ctx.emit(point, event, value)
    }
}

/// A pulse: `point` gets the press now and its release 50 ms later from a Run timer that Stop fires
/// at once. The release keeps the properties of the press (the release closure).
pub(crate) fn pulse(
    from: BoxIndex,
    in_timer: bool,
    point: &'static str,
    event_press: &Event,
    value_press: &Value,
    ctx: &mut ActionContext<'_>,
) {
    send(ctx, from, in_timer, point, event_press, value_press);
    let value_release = Value::new(InputValue::Button(false), value_press.mode_type());
    let mut event_release = event_press.clone();
    event_release.value = InputValue::Button(false);
    ctx.timer_keeping_properties("pulse release", PULSE, AtStop::Fire, move |ctx| {
        ctx.emit_from(from, point, &event_release, &value_release);
    });
}

/// A send that a timer step decided on while it held its box's lock. The lock is let go
/// before it runs (as Wait does): a Logical Device send may come back into the same box.
pub(crate) struct Later {
    from: BoxIndex,
    point: &'static str,
    event: Event,
    value: Value,
    pulse: bool,
}

impl Later {
    pub(crate) fn new(
        from: BoxIndex,
        point: &'static str,
        event: &Event,
        value: &Value,
        pulse: bool,
    ) -> Self {
        Self {
            from,
            point,
            event: event.clone(),
            value: *value,
            pulse,
        }
    }

    /// Sends it from the timer, as a press or as a pulse.
    pub(crate) fn run(self, ctx: &mut ActionContext<'_>) {
        if self.pulse {
            pulse(self.from, true, self.point, &self.event, &self.value, ctx);
        } else {
            send(ctx, self.from, true, self.point, &self.event, &self.value);
        }
    }
}

/// The value as part of the
/// sequence its press started, with the press's mode type.
pub(crate) fn sequence_value(value: &Value, value_press: &Value) -> Value {
    let mut sequence = Value::new(value.raw(), value_press.mode_type());
    sequence.current = value.current;
    sequence
}

/// The points a timed box's sequence holds pressed, by the source whose press pressed them
/// (06 S191: [`ActionContext::hold_source`] of the box): what that source's release lets go.
pub(crate) struct Held {
    pub(crate) source: u64,
    pub(crate) points: &'static [&'static str],
    /// The press, for the mode type of its release (06 S38).
    pub(crate) value_press: Value,
}

/// What a reset left held. One box fed by two controls has one memory (16 S10, S11): a press
/// that finds the sequence under way has no transition and resets the box, but what that
/// sequence pressed is still held by the source whose press pressed it, and a box's send can
/// only count for the source of the event it runs for. So it is kept here, and that source's
/// next release lets it go (06 S191: a release counts for the start of its press). The same
/// for one press that reaches the box twice (16 S12).
#[derive(Default)]
pub(crate) struct LeftHeld(Vec<(u64, Vec<&'static str>, Value)>);

impl LeftHeld {
    /// Keeps what a reset found held; a source that left something already keeps both.
    pub(crate) fn keep(&mut self, held: Held) {
        if held.points.is_empty() {
            return;
        }
        match self
            .0
            .iter_mut()
            .find(|(source, ..)| *source == held.source)
        {
            Some((_, points, _)) => {
                for &point in held.points {
                    if !points.contains(&point) {
                        points.push(point);
                    }
                }
            }
            None => self
                .0
                .push((held.source, held.points.to_vec(), held.value_press)),
        }
    }

    /// A reset (16 S10, S14): what the sequence under way held (`held`) stays held by its
    /// source, and the event goes along `points` in order. A press by another source than the
    /// one whose sequence it resets (a second control on the box) holds what it presses for
    /// its own source, kept here so that its release lets it go (06 S191: the button lets go
    /// with the last source). A release, or a press of the sequence's own source (its release
    /// was lost, a Pause), only sets the buttons: no hold that nothing would end (06 S191).
    pub(crate) fn reset(
        &mut self,
        held: Option<Held>,
        source: u64,
        points: &'static [&'static str],
        event: &Event,
        value: &Value,
        ctx: &mut ActionContext<'_>,
    ) {
        let another = matches!(value.current, InputValue::Button(true))
            && held.as_ref().is_some_and(|held| held.source != source);
        if let Some(held) = held {
            self.keep(held);
        }
        if another {
            self.keep(Held {
                source,
                points,
                value_press: *value,
            });
            for &point in points {
                ctx.emit(point, event, value);
            }
        } else {
            ctx.with_property(ActionProperty::OneEnd, |ctx| {
                for &point in points {
                    ctx.emit(point, event, value);
                }
            });
        }
    }

    /// Whether anything is left held, by any source.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The release of `source` lets go of what it left held, along each point in order, as the
    /// sequence's own release does; false when it left nothing.
    pub(crate) fn release(
        &mut self,
        source: u64,
        event: &Event,
        value: &Value,
        ctx: &mut ActionContext<'_>,
    ) -> bool {
        let Some(at) = self.0.iter().position(|(s, ..)| *s == source) else {
            return false;
        };
        let (_, points, value_press) = self.0.remove(at);
        let release = sequence_value(value, &value_press);
        for point in points {
            ctx.emit(point, event, &release);
        }
        true
    }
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

/// What the timer and the action share (the functor's fields and its FSM). One box has one of
/// these, however many connections lead into it (16 S10, S14).
struct Inner {
    last_press: Arc<LastPress>,
    activate_on: ActivateOn,
    threshold: Duration,
    /// The box this is, read from the context at each event; a timer sends with it.
    from: BoxIndex,
    state: State,
    timer: Option<ActionTimer>,
    value_press: Value,
    event_press: Option<Event>,
    /// Who pressed `event_press` ([`ActionContext::hold_source`]): what the sequence presses,
    /// that source holds, the timer's presses too (they go on with the start of their press).
    press_source: u64,
    /// What resets left held, for their sources' releases.
    left: LeftHeld,
    /// What the timer step sends once the lock is let go.
    later: Vec<Later>,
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
        let in_timer = step == Step::Timeout;
        let next = match (self.activate_on, self.state, step) {
            (_, State::Wait, Step::Press) => {
                self.start_timer(me, ctx);
                if self.activate_on == OnPress {
                    self.press_slot("short", in_timer, ctx);
                }
                State::Short
            }
            (OnRelease, State::Wait, Step::Timeout) => {
                self.short_pulse(in_timer, ctx);
                State::Wait
            }
            (OnPress, State::Wait, Step::Timeout) | (_, State::Wait, Step::Release) => State::Wait,
            (OnRelease, State::Short, Step::Release) => {
                self.short_pulse(in_timer, ctx);
                State::Wait
            }
            (OnPress, State::Short, Step::Release) => {
                // `short_release`: the state is still "short" here.
                self.last_press.set(false);
                self.release_held(input, ctx);
                State::Wait
            }
            (_, State::Short, Step::Timeout) => {
                // `long_press` notes it before the long actions run.
                self.last_press.set(true);
                self.press_slot("long", in_timer, ctx);
                State::Long
            }
            (_, State::Long, Step::Release) => {
                // `short_release` after `long_release` finds the state "long": no
                // note, the last press stays long.
                self.release_held(input, ctx);
                State::Wait
            }
            _ => return false,
        };
        self.state = next;
        true
    }

    /// The points the sequence holds pressed in this state, in the order its release lets them
    /// go: the long then (on press) the short.
    fn held_points(&self) -> &'static [&'static str] {
        match (self.activate_on, self.state) {
            (ActivateOn::OnPress, State::Short) => &["short"],
            (ActivateOn::OnPress, State::Long) => &["long", "short"],
            (ActivateOn::OnRelease, State::Long) => &["long"],
            _ => &[],
        }
    }

    /// What the sequence under way holds, and who holds it.
    fn holding(&self) -> Held {
        Held {
            source: self.press_source,
            points: self.held_points(),
            value_press: self.value_press,
        }
    }

    /// The sequence's release: what it holds is let go.
    fn release_held(&self, input: Option<(&Event, &mut Value)>, ctx: &mut ActionContext<'_>) {
        if let Some((event, value)) = input {
            for &point in self.held_points() {
                send(ctx, self.from, false, point, event, value);
            }
        }
    }

    /// Starts the timer, cancelling a running one.
    fn start_timer(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        let me = Arc::clone(me);
        self.timer = Some(ctx.timer("tempo", self.threshold, AtStop::Cancel, move |ctx| {
            // The timer passed. The lock is let go before the sends: one may come round to
            // this box (a Logical Device send).
            let later = {
                let mut inner = lock(&me);
                if !inner.perform(&me, Step::Timeout, None, ctx) {
                    log::warn!(target: "event", "Tempo: Ignoring stale timeout for current FSM state.");
                }
                std::mem::take(&mut inner.later)
            };
            for send in later {
                send.run(ctx);
            }
        }));
    }

    /// `short_press` / `long_press`: the point gets the stored press.
    fn press_slot(&mut self, point: &'static str, in_timer: bool, ctx: &mut ActionContext<'_>) {
        let Some(event) = self.event_press.clone() else {
            return;
        };
        if in_timer {
            let later = Later::new(self.from, point, &event, &self.value_press, false);
            self.later.push(later);
            return;
        }
        send(ctx, self.from, in_timer, point, &event, &self.value_press);
    }

    /// The short pulse.
    fn short_pulse(&mut self, in_timer: bool, ctx: &mut ActionContext<'_>) {
        self.last_press.set(false);
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        let Some(event) = self.event_press.clone() else {
            return;
        };
        if in_timer {
            let later = Later::new(self.from, "short", &event, &self.value_press, true);
            self.later.push(later);
            return;
        }
        pulse(self.from, in_timer, "short", &event, &self.value_press, ctx);
    }

    /// Back to the start, the short then the long connections get the event of `source`. What
    /// the sequence held (`held`, read before the event) stays held by its source until that
    /// source's release lets it go, and so does what another control's press sends here
    /// ([`LeftHeld::reset`]).
    fn reset_fsm(
        &mut self,
        held: Held,
        source: u64,
        event: &Event,
        value: &Value,
        ctx: &mut ActionContext<'_>,
    ) {
        log::warn!(target: "event", "Tempo: Resetting due to invalid FSM transition.");
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        self.state = State::Wait;
        self.left
            .reset(Some(held), source, &["short", "long"], event, value, ctx);
    }
}

impl Action for Tempo {
    /// Runs the box for one arrival (16 S12).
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
        inner.from = ctx.current_box();
        let source = ctx.hold_source(0);
        // A release lets go of what a reset left held by its press, from another mode too
        // (06 S38). It goes on to the sequence under way only when that is its own: a release
        // ends what its own press started (06 S191). With none under way, one that ended
        // nothing goes on, as a stray release does.
        if !pressed {
            let ended = inner.left.release(source, event, value, ctx);
            let goes_on = if inner.state == State::Wait {
                !ended
            } else {
                inner.press_source == source
            };
            if !goes_on {
                return ended;
            }
        }
        // From another mode (06 S38) a press never starts a sequence; a release ends the
        // one under way.
        if value.mode_type() == ModeType::Foreign && (pressed || inner.state == State::Wait) {
            return false;
        }
        let held = inner.holding();
        if pressed {
            inner.value_press = *value;
            inner.event_press = Some(event.clone());
            inner.press_source = source;
            if !inner.perform(me, Step::Press, Some((event, value)), ctx) {
                inner.reset_fsm(held, source, event, value, ctx);
            }
        } else {
            // The release belongs to the sequence its press started.
            let mut sequence = sequence_value(value, &inner.value_press);
            if !inner.perform(me, Step::Release, Some((event, &mut sequence)), ctx) {
                inner.reset_fsm(held, source, event, &sequence, ctx);
            }
        }
        true
    }

    /// Held (short or long) waits for the release, even before any action ran (06 S38), and so
    /// does what a reset left held.
    fn waits_for_end(&self) -> bool {
        let inner = lock(&self.shared);
        inner.state != State::Wait || !inner.left.is_empty()
    }

    /// A button value takes `short` on a short press and `long` on a long one (it refuses any
    /// other value).
    fn explain(&self, value: &Value, _inputs: &dyn InputState, _mode: &str) -> Explain {
        if matches!(value.current, InputValue::Button(_)) {
            Explain::Points(vec!["short".to_owned(), "long".to_owned()])
        } else {
            Explain::Pass
        }
    }
}

/// The data read from XML: "threshold" and "activate-on" (press or release, else a
/// ProfileError). What leaves the points is the engine's (the box's `<connect>`s).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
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
            // Set from the context at the first event, before any timer can start.
            from: BoxIndex(0),
            state: State::Wait,
            timer: None,
            // `Value(None)` before any press: only its Native mode type is read.
            value_press: Value::new(InputValue::Button(false), ModeType::Native),
            later: Vec::new(),
            event_press: None,
            press_source: 0,
            left: LeftHeld::default(),
        })),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("tempo", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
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
        modes: None,
        box_values: &[
            BoxValue {
                key: "threshold",
                label: "Long-press threshold",
                line: 1,
                editor: ValueEditor::Number {
                    step: 0.05,
                    min: 0.0,
                    max: 100.0,
                    decimals: 0,
                    scale: 1000.0,
                    unit: " ms",
                },
                shared: None,
            },
            BoxValue {
                key: "activate_on",
                label: "Activate on",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
        ],
    }
}

// ---- Test support shared by the timed boxes' tests ----------------------------------

#[cfg(test)]
pub(crate) mod test_util;

#[cfg(test)]
mod tests {
    use super::test_util::*;
    use gremlin_core::event::UUID_LOGICAL_DEVICE;

    /// test/behaviour/profiles/tempo.xml: button 1 on release, button 2 on press (short
    /// vJoy 1, long vJoy 2, 0.2 s), button 3 a long hold that switches Default <-> Second.
    fn tempo_profile() -> gremlin_core::profile_xml::Profile {
        let tempo = |id: &str, on: &str, short: &[&str], long: &[&str]| {
            tempo_box(id, on, "0.2", short, long)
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
                start("r1", &["t1"]),
                start("r2", &["t2"]),
                start("r3", &["t3"]),
                start("r3b", &["t3b"]),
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
                    tempo_box(id, on, "0.2", &["v1"], &["v2"]),
                    start("r-fb", &[id]),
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
                tempo_box("t", "release", "0.5", &["v1"], &["v2"]),
                start("r", &["t"]),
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
            tempo_box("t", on, "0.2", &["v1"], &[]),
            start("r", &["t"]),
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
                tempo_box("t", "press", "0.2", &["v1"], &["v2"]),
                start("r", &["t"]),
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
                &[action("t", "tempo", &props, ""), start("r", &["t"])],
                ONE_MODE,
            );
            assert!(build(&p).is_err());
        }
    }

    /// 16 S10, S14: two controls feed one Tempo, which has one memory and one timer. The second
    /// control's press reaches the box while the first is held: no transition, so the box resets
    /// and sends both points at once, and the one timer is gone. Two copies (one a place, as
    /// before) would each hold their own press, the writes would lack vJoy 2 and two timers
    /// would be pending.
    #[test]
    fn two_controls_feed_one_tempo_with_one_memory() {
        let p = profile(
            &[(1, "Default", "r1"), (2, "Default", "r2")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                tempo_box("t", "press", "0.2", &["v1"], &["v2"]),
                start("r1", &["t"]),
                start("r2", &["t"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.press(1);
        assert_eq!(g.writes(), [(1, true)]);
        assert_eq!(g.pending_timers(), 1);
        g.press(2);
        assert_eq!(g.writes(), [(1, true), (2, true)]);
        assert_eq!(
            g.pending_timers(),
            0,
            "one timer, and the reset cancelled it"
        );
    }

    /// 16 S19: the timers send along the points: both connections of `short` get the pulse in
    /// order, then `long` is reached at the threshold of a held press.
    #[test]
    fn the_timers_send_along_short_and_long() {
        let p = profile(
            &[(1, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                vjoy("v3", 3),
                tempo_box("t", "release", "0.2", &["v1", "v3"], &["v2"]),
                start("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.tap(1);
        assert_eq!(g.watch(200), [vec![1, 3], vec![]]);
        assert_eq!(g.writes(), [(1, true), (3, true), (1, false), (3, false)]);
        g.press(1);
        assert_eq!(g.watch(300), [vec![], vec![2]]);
        g.release(1);
        assert_eq!(g.buttons(), [] as [u32; 0]);
    }

    /// 06 S30, 05 S91 (kept): no Tempo timer fires after Stop; the long press never comes.
    #[test]
    fn no_timer_fires_after_stop() {
        let p = profile(
            &[(1, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                tempo_box("t", "press", "0.2", &["v1"], &["v2"]),
                start("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.press(1);
        g.stop();
        assert_eq!(g.pending_timers(), 0);
        g.step(500);
        assert!(!g.buttons().contains(&2), "the long press must not come");
    }

    /// 16 S14: the box's timer lets go of its lock before it sends, so a Logical Device send
    /// that comes back into the same box does not relock it (the run stays bounded: the loop
    /// guard ends the hops). Fails on the code that sent under the lock: the input thread never
    /// goes idle again.
    #[test]
    fn a_logical_device_send_from_the_timer_may_come_back_into_the_box() {
        let p = profile_on(
            &[
                (STICK, 1, "Default", "r1"),
                (UUID_LOGICAL_DEVICE, 1, "Default", "rl"),
            ],
            &[
                send_logical("s"),
                tempo_box("t", "release", "0.2", &[], &["s"]),
                start("r1", &["t"]),
                start("rl", &["t"]),
            ],
            ONE_MODE,
        );
        bounded(move || {
            let mut g = Run::new(&p);
            g.press(1);
            // The threshold passes; `step` waits for the input thread, which must rest again.
            g.step(250);
            g.step(10);
            g.release(1);
            g.step(10);
            assert_eq!(g.buttons(), [] as [u32; 0]);
        });
    }

    /// The stick of the long-press record test (its own, so no other test's records mix in).
    const LONG_PRESSED: &str = "7e570016-0107-4e57-8e57-000000000109";

    /// 06 S196, D-06-TIMER-RECORD: a Tempo on press, long press to Map to vJoy button 5. The
    /// long send comes from the threshold timer, a record of its own that starts with the Tempo
    /// box, has no connection into it and names the output. Fails on the old code: only a Wait
    /// box's timer send made a record, so the output was written with no record.
    #[test]
    fn a_tempos_long_press_records_its_send_from_the_threshold_timer() {
        use gremlin_core::wiring::{observers, RunObserver};
        let p = profile_on(
            &[(LONG_PRESSED, 3, "Default", "r")],
            &[
                map_vjoy("v5", 5),
                tempo_box("t", "press", "0.3", &[], &["v5"]),
                start("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut run = Run::new(&p).on(LONG_PRESSED);
        let watch = std::sync::Arc::new(DeviceRecords(std::sync::Mutex::default(), LONG_PRESSED));
        let id = observers().add(std::sync::Arc::clone(&watch) as std::sync::Arc<dyn RunObserver>);
        run.press(3);
        run.step(400);
        observers().remove(id);
        let records = gremlin_core::sync::lock(&watch.0).clone();
        let later = later_records(&records);
        assert_eq!(later.len(), 1, "{records:?}");
        assert_eq!(later[0].steps[0].box_id, "t");
        assert_eq!(later[0].steps[0].took[0].point, "long");
        assert_eq!(later[0].outputs, ["vJoy 1 button 5"], "{:?}", later[0]);
    }
}
