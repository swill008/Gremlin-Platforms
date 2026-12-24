// SPDX-License-Identifier: GPL-3.0-only

//! Double Tap: one point for a single tap, another for two taps within the threshold,
//! exclusive or combined.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, ActionProperty, BoxIndex, BuildContext,
};

use crate::tempo::{
    pulse, read_activation, required_float, required_text, seconds, send, sequence_value, Held,
    Later, LeftHeld,
};

/// The FSM's states: "neutral", "p1", "p1+t", "p2+t", "t".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Neutral,
    P1,
    P1T,
    P2T,
    T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Press,
    Release,
    Timeout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActivateOn {
    Exclusive,
    Combined,
}

/// What the timer and the action share (the functor's fields and its FSM). One box has one of
/// these, however many connections lead into it (16 S10, S14).
struct Inner {
    activate_on: ActivateOn,
    threshold: Duration,
    /// The box this is, read from the context at each event; a timer sends with it.
    from: BoxIndex,
    state: State,
    timer: Option<ActionTimer>,
    value_press: Option<Value>,
    event_press: Option<Event>,
    /// Who pressed `event_press` ([`ActionContext::hold_source`]): what the tap under way
    /// presses, that source holds, the timer's press too (it goes on with the start of the
    /// press that set it, the same press).
    press_source: u64,
    /// What resets left held, for their sources' releases.
    left: LeftHeld,
    /// What the timer step sends once the lock is let go.
    later: Vec<Later>,
}

/// The action's functor.
struct DoubleTap {
    shared: Arc<Mutex<Inner>>,
}

impl Inner {
    /// Takes the transition for `step` from the exclusive or combined table;
    /// false when there is no transition.
    fn perform(
        &mut self,
        me: &Arc<Mutex<Inner>>,
        step: Step,
        input: Option<(&Event, &mut Value)>,
        ctx: &mut ActionContext<'_>,
    ) -> bool {
        use ActivateOn::{Combined, Exclusive};
        use State::{Neutral, P1, P1T, P2T, T};
        let in_timer = step == Step::Timeout;
        let next = match (self.activate_on, self.state, step) {
            (Exclusive, Neutral, Step::Press) => {
                self.start_timer(me, ctx);
                P1T
            }
            (Exclusive, Neutral, Step::Release) | (_, Neutral, Step::Timeout) => Neutral,
            (Exclusive, P1T, Step::Release) => T,
            (Exclusive, P1T, Step::Timeout) => {
                self.press_slot("single", in_timer, ctx);
                P1
            }
            (_, P1, Step::Release) => {
                self.release_held(input, ctx);
                Neutral
            }
            (Exclusive, T, Step::Press) => {
                self.press_slot("double", in_timer, ctx);
                P2T
            }
            (Exclusive, T, Step::Timeout) => {
                self.single_pulse(in_timer, ctx);
                Neutral
            }
            (Exclusive, P2T, Step::Release) => {
                self.release_held(input, ctx);
                Neutral
            }
            (_, P2T, Step::Timeout) => P2T,
            (Combined, Neutral, Step::Press) => {
                self.press_slot("single", in_timer, ctx);
                self.start_timer(me, ctx);
                P1T
            }
            (Combined, P1T, Step::Release) => {
                self.release_held(input, ctx);
                T
            }
            (Combined, P1T, Step::Timeout) => P1,
            (Combined, T, Step::Press) => {
                self.press_slot("single", in_timer, ctx);
                self.press_slot("double", in_timer, ctx);
                P2T
            }
            (Combined, T, Step::Timeout) => Neutral,
            (Combined, P2T, Step::Release) => {
                self.release_held(input, ctx);
                Neutral
            }
            _ => return false,
        };
        self.state = next;
        true
    }

    /// The points the tap under way holds pressed in this state, in the order its release lets
    /// them go: the single then the double.
    fn held_points(&self) -> &'static [&'static str] {
        use ActivateOn::{Combined, Exclusive};
        use State::{P1, P1T, P2T};
        match (self.activate_on, self.state) {
            (_, P1) | (Combined, P1T) => &["single"],
            (Exclusive, P2T) => &["double"],
            (Combined, P2T) => &["single", "double"],
            _ => &[],
        }
    }

    /// What the tap under way holds, and who holds it; None before any press.
    fn holding(&self) -> Option<Held> {
        Some(Held {
            source: self.press_source,
            points: self.held_points(),
            value_press: self.value_press?,
        })
    }

    /// The tap's release: what it holds is let go.
    fn release_held(&self, input: Option<(&Event, &mut Value)>, ctx: &mut ActionContext<'_>) {
        if let Some((event, value)) = input {
            for &point in self.held_points() {
                send(ctx, self.from, false, point, event, value);
            }
        }
    }

    /// Starts the threshold timer, cancelling a running one.
    fn start_timer(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        let me = Arc::clone(me);
        self.timer = Some(
            ctx.timer("double tap", self.threshold, AtStop::Cancel, move |ctx| {
                // The threshold passed. The lock is let go before the sends: one may come
                // round to this box (a Logical Device send).
                let later = {
                    let mut inner = lock(&me);
                    if !inner.perform(&me, Step::Timeout, None, ctx) {
                        log::warn!(
                            target: "event",
                            "DoubleTap: Ignoring stale timeout for current FSM state."
                        );
                    }
                    std::mem::take(&mut inner.later)
                };
                for send in later {
                    send.run(ctx);
                }
            }),
        );
    }

    /// `single_press` / `double_press`: the point gets the stored press.
    fn press_slot(&mut self, point: &'static str, in_timer: bool, ctx: &mut ActionContext<'_>) {
        let (Some(event), Some(value)) = (self.event_press.clone(), self.value_press) else {
            return;
        };
        if in_timer {
            self.later
                .push(Later::new(self.from, point, &event, &value, false));
            return;
        }
        send(ctx, self.from, in_timer, point, &event, &value);
    }

    /// `single_pulse`.
    fn single_pulse(&mut self, in_timer: bool, ctx: &mut ActionContext<'_>) {
        let (Some(event), Some(value)) = (self.event_press.clone(), self.value_press) else {
            return;
        };
        if in_timer {
            self.later
                .push(Later::new(self.from, "single", &event, &value, true));
            return;
        }
        pulse(self.from, in_timer, "single", &event, &value, ctx);
    }

    /// Back to the start, the single then the double connections get the event. What the tap
    /// held (`held`, read before the event) stays held by its source until that source's
    /// release lets it go ([`LeftHeld`]).
    fn reset_fsm(
        &mut self,
        held: Option<Held>,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        log::warn!(target: "event", "DoubleTap: Resetting due to invalid FSM transition.");
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        self.state = State::Neutral;
        if let Some(held) = held {
            self.left.keep(held);
        }
        // The release that would end a press here may have been dropped (a Pause), so the
        // press only sets the buttons: no hold that nothing would end.
        let from = self.from;
        ctx.with_property(ActionProperty::OneEnd, |ctx| {
            send(ctx, from, false, "single", event, value);
            send(ctx, from, false, "double", event, value);
        });
    }
}

impl Action for DoubleTap {
    /// Runs the box for one arrival (16 S12).
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Button(pressed) = value.current else {
            log::warn!(
                target: "system",
                "Invalid data type received in DoubleTap action: {:?}",
                event.value
            );
            return false;
        };
        let me = &self.shared;
        let mut inner = lock(me);
        inner.from = ctx.current_box();
        let source = ctx.hold_source(0);
        // A release lets go of what a reset left held by its press, from another mode too
        // (06 S38). It goes on to the tap under way only when that is its own (its press is the
        // one stored): a release ends what its own press started (06 S191). With none under
        // way, one that ended nothing goes on, as a stray release does.
        if !pressed {
            let ended = inner.left.release(source, event, value, ctx);
            let goes_on = if inner.state == State::Neutral {
                !ended
            } else {
                inner.press_source == source
            };
            if !goes_on {
                return ended;
            }
        }
        // From another mode (06 S38) a press never starts a sequence (a second tap continues
        // one); a release ends the one under way.
        if value.mode_type() == ModeType::Foreign && inner.state == State::Neutral {
            return false;
        }
        let held = inner.holding();
        // A sequence belongs to the mode of the press that started it.
        let mut sequence = match (&inner.value_press, inner.state) {
            (Some(press), state) if state != State::Neutral => Some(sequence_value(value, press)),
            _ => None,
        };
        let value = match sequence.as_mut() {
            Some(sequence) => sequence,
            None => value,
        };
        if pressed {
            inner.value_press = Some(*value);
            inner.event_press = Some(event.clone());
            inner.press_source = source;
        }
        let step = if pressed { Step::Press } else { Step::Release };
        if !inner.perform(me, step, Some((event, &mut *value)), ctx) {
            inner.reset_fsm(held, event, value, ctx);
        }
        true
    }

    /// A tap under way (held, or waiting for the second tap) waits for the events that end
    /// it, even before any action ran (06 S38), and so does what a reset left held.
    fn waits_for_end(&self) -> bool {
        let inner = lock(&self.shared);
        inner.state != State::Neutral || !inner.left.is_empty()
    }
}

/// The data read from XML: "threshold" and "activate-on" (exclusive or combined, else a
/// ProfileError). What leaves the points is the engine's (the box's `<connect>`s).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
    let threshold = seconds(required_float(element, "threshold")?);
    let activate_on = match required_text(element, "activate-on")?.as_str() {
        "exclusive" => ActivateOn::Exclusive,
        "combined" => ActivateOn::Combined,
        other => {
            return Err(GremlinError::profile(format!(
                "Invalid activat-on value present: {other}"
            )));
        }
    };
    Ok(Some(Box::new(DoubleTap {
        shared: Arc::new(Mutex::new(Inner {
            activate_on,
            threshold,
            // Set from the context at the first event, before any timer can start.
            from: BoxIndex(0),
            state: State::Neutral,
            timer: None,
            value_press: None,
            event_press: None,
            press_source: 0,
            left: LeftHeld::default(),
            later: Vec::new(),
        })),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("double-tap", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "double-tap",
        name: "Double Tap",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::Named(&["single", "double"]),
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: true,
        what_it_does: "Tells a single press from two quick presses.",
        form: "action_plugins/double_tap/DoubleTapAction.qml",
        icon: "\u{f26f}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "threshold",
                label: "Double-tap threshold",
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
                label: "Single/Double tap",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use crate::tempo::test_util::*;
    use gremlin_core::profile_xml::Profile;

    const THRESHOLD_MS: u64 = 100;
    const EXCLUSIVE: u32 = 1;
    const COMBINED: u32 = 2;

    fn double_tap(id: &str, on: &str, threshold: &str, single: &[&str], double: &[&str]) -> String {
        action(
            id,
            "double-tap",
            &[("threshold", threshold), ("activate-on", on)],
            &format!(
                "{}{}",
                connects("single", single),
                connects("double", double)
            ),
        )
    }

    /// test/behaviour/profiles/double_tap.xml: button 1 exclusive, button 2 combined, single
    /// vJoy 1, double vJoy 2, 0.1 s.
    fn double_tap_profile() -> Profile {
        profile(
            &[(EXCLUSIVE, "Default", "r1"), (COMBINED, "Default", "r2")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                double_tap("dx", "exclusive", "0.1", &["v1"], &["v2"]),
                double_tap("dc", "combined", "0.1", &["v1"], &["v2"]),
                start("r1", &["dx"]),
                start("r2", &["dc"]),
            ],
            ONE_MODE,
        )
    }

    const NONE: [u32; 0] = [];

    /// Exclusive single.
    #[test]
    fn exclusive_single() {
        let mut g = Run::new(&double_tap_profile());
        g.tap(EXCLUSIVE);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(THRESHOLD_MS * 3), [vec![], vec![1], vec![]]);

        // Held past the double-tap time: pressed then, released with the button.
        g.press(EXCLUSIVE);
        assert_eq!(g.watch(THRESHOLD_MS + 50), [vec![], vec![1]]);
        g.release(EXCLUSIVE);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(500), [vec![] as Vec<u32>]);
    }

    /// Exclusive double.
    #[test]
    fn exclusive_double() {
        let mut g = Run::new(&double_tap_profile());
        g.tap(EXCLUSIVE);
        g.step(20);
        g.press(EXCLUSIVE);
        assert_eq!(g.buttons(), [2]);
        g.release(EXCLUSIVE);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(THRESHOLD_MS * 3), [vec![] as Vec<u32>]);
        assert_eq!(g.writes(), [(2, true), (2, false)]);
    }

    /// Combined single.
    #[test]
    fn combined_single() {
        let mut g = Run::new(&double_tap_profile());
        g.press(COMBINED);
        assert_eq!(g.buttons(), [1]);
        g.release(COMBINED);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(THRESHOLD_MS + 50), [vec![] as Vec<u32>]);

        g.press(COMBINED);
        assert_eq!(g.watch(THRESHOLD_MS + 50), [vec![1]]);
        g.release(COMBINED);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(500), [vec![] as Vec<u32>]);
    }

    /// Combined double.
    #[test]
    fn combined_double() {
        let mut g = Run::new(&double_tap_profile());
        g.press(COMBINED);
        assert_eq!(g.buttons(), [1]);
        g.release(COMBINED);
        assert_eq!(g.buttons(), NONE);
        g.step(20);
        g.press(COMBINED);
        assert_eq!(g.buttons(), [1, 2]);
        g.release(COMBINED);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(THRESHOLD_MS * 3), [vec![] as Vec<u32>]);
        // OUT 1 then OUT 2 released, as the old suite saw.
        assert_eq!(
            g.writes(),
            [
                (1, true),
                (1, false),
                (1, true),
                (2, true),
                (1, false),
                (2, false)
            ]
        );
    }

    /// test/behaviour/profiles/double_tap_tempo.xml: exclusive, 0.1 s; single a Tempo
    /// (short vJoy 1, long vJoy 2), double a Tempo (short 3, long 4), both on release, 0.1 s.
    fn double_tap_tempo_profile() -> Profile {
        let tempo =
            |id: &str, short: &str, long: &str| tempo_box(id, "release", "0.1", &[short], &[long]);
        profile(
            &[(1, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                vjoy("v3", 3),
                vjoy("v4", 4),
                tempo("ts", "v1", "v2"),
                tempo("td", "v3", "v4"),
                double_tap("d", "exclusive", "0.1", &["ts"], &["td"]),
                start("r", &["d"]),
            ],
            ONE_MODE,
        )
    }

    const TAP_MS: u64 = 50;
    const GAP_MS: u64 = 20;
    const HOLD_MS: u64 = 300;
    const AFTER_MS: u64 = 1000;

    fn hold(g: &mut Run, ms: u64, seen: &mut Vec<Vec<u32>>) {
        g.press(1);
        seen.extend(g.watch(ms));
        g.release(1);
        seen.push(g.buttons());
    }

    /// `button` pressed then released and nothing else, once
    /// every timer ran.
    fn pressed_then_released(g: &mut Run, mut seen: Vec<Vec<u32>>, button: u32) {
        seen.extend(g.watch(AFTER_MS));
        seen.dedup();
        assert_eq!(seen, [vec![], vec![button], vec![]]);
        assert_eq!(g.pending_timers(), 0);
    }

    /// Single tap short.
    #[test]
    fn single_tap_short() {
        let mut g = Run::new(&double_tap_tempo_profile());
        let mut seen = Vec::new();
        hold(&mut g, TAP_MS, &mut seen);
        pressed_then_released(&mut g, seen, 1);
    }

    /// Single tap long.
    #[test]
    fn single_tap_long() {
        let mut g = Run::new(&double_tap_tempo_profile());
        let mut seen = Vec::new();
        hold(&mut g, HOLD_MS, &mut seen);
        pressed_then_released(&mut g, seen, 2);
    }

    /// Double tap short.
    #[test]
    fn double_tap_short() {
        let mut g = Run::new(&double_tap_tempo_profile());
        let mut seen = Vec::new();
        hold(&mut g, TAP_MS, &mut seen);
        seen.extend(g.watch(GAP_MS));
        hold(&mut g, TAP_MS, &mut seen);
        pressed_then_released(&mut g, seen, 3);
    }

    /// Double tap long.
    #[test]
    fn double_tap_long() {
        let mut g = Run::new(&double_tap_tempo_profile());
        let mut seen = Vec::new();
        hold(&mut g, TAP_MS, &mut seen);
        seen.extend(g.watch(GAP_MS));
        hold(&mut g, HOLD_MS, &mut seen);
        pressed_then_released(&mut g, seen, 4);
    }

    /// The second tap after a mode change continues.
    #[test]
    fn second_tap_after_a_mode_change_continues() {
        let mut library = switchers();
        library.extend([
            vjoy("v1", 1),
            vjoy("v2", 2),
            double_tap("d", "exclusive", "0.1", &["v1"], &["v2"]),
            start("r", &["d"]),
        ]);
        let mut inputs = vec![(1, "Default", "r")];
        inputs.extend(SWITCH_INPUTS);
        let mut g = Plain::new(&profile(&inputs, &library, TWO_MODES));
        // A press from another mode never starts a sequence: unbound in Other, it is not
        // even pending.
        g.send(9, true);
        g.send(1, true);
        g.send(1, false);
        g.send(8, true);
        assert_eq!(g.w.current_mode(), "Default");
        assert!(g.writes().is_empty());

        g.send(1, true);
        g.send(9, true);
        g.send(1, false);
        // The second tap, from Other, continues the sequence with the Native mode type.
        g.send(1, true);
        g.send(1, false);
        assert_eq!(g.writes(), [(2, true), (2, false)]);
        // Neutral again: no longer pending.
        g.send(1, true);
        assert!(g.writes().is_empty());
    }

    /// Combined has no (neutral, release) transition: a stray release resets and reaches
    /// both slots.
    #[test]
    fn a_combined_stray_release_resets_through_both_slots() {
        let p = profile(
            &[(1, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                double_tap("d", "combined", "0.1", &["v1"], &["v2"]),
                start("r", &["d"]),
            ],
            ONE_MODE,
        );
        let mut g = Plain::new(&p);
        g.send(1, false);
        assert_eq!(g.writes(), [(1, false), (2, false)]);
    }

    #[test]
    fn a_bad_activate_on_fails_the_build() {
        let p = profile(
            &[(1, "Default", "r")],
            &[double_tap("d", "both", "0.1", &[], &[]), start("r", &["d"])],
            ONE_MODE,
        );
        assert!(build(&p).is_err());
    }

    /// 16 S10, S14: two controls feed one Double Tap and its one memory: a tap of control 1 and
    /// a tap of control 2 within the threshold are a double tap. Two copies (one a place, as
    /// before) would each see a single tap.
    #[test]
    fn two_controls_make_one_double_tap() {
        let p = profile(
            &[(1, "Default", "r1"), (2, "Default", "r2")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                double_tap("d", "exclusive", "0.1", &["v1"], &["v2"]),
                start("r1", &["d"]),
                start("r2", &["d"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.tap(1);
        g.step(20);
        g.press(2);
        assert_eq!(g.buttons(), [2]);
        g.release(2);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(THRESHOLD_MS * 3), [vec![] as Vec<u32>]);
        assert_eq!(g.writes(), [(2, true), (2, false)]);
    }

    /// 16 S19: a connection on the `single` point of a Double Tap that has two connections
    /// there gets the press and the release in order.
    #[test]
    fn single_sends_along_every_connection_in_order() {
        let p = profile(
            &[(1, "Default", "r")],
            &[
                vjoy("v1", 1),
                vjoy("v2", 2),
                vjoy("v3", 3),
                double_tap("d", "combined", "0.1", &["v1", "v3"], &["v2"]),
                start("r", &["d"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.tap(1);
        assert_eq!(g.writes(), [(1, true), (3, true), (1, false), (3, false)]);
    }

    /// 16 S14: the box's timer lets go of its lock before it sends, so a Logical Device send
    /// that comes back into the same box does not relock it. Fails on the code that sent under
    /// the lock: the input thread never goes idle again.
    #[test]
    fn a_logical_device_send_from_the_timer_may_come_back_into_the_box() {
        use gremlin_core::event::UUID_LOGICAL_DEVICE;
        let p = profile_on(
            &[
                (STICK, 1, "Default", "r1"),
                (UUID_LOGICAL_DEVICE, 1, "Default", "rl"),
            ],
            &[
                send_logical("s"),
                double_tap("d", "exclusive", "0.1", &["s"], &[]),
                start("r1", &["d"]),
                start("rl", &["d"]),
            ],
            ONE_MODE,
        );
        bounded(move || {
            let mut g = Run::new(&p);
            g.press(1);
            // The threshold passes (the single press is sent); `step` waits for the input thread.
            g.step(150);
            g.step(10);
            g.release(1);
            g.step(10);
            assert_eq!(g.buttons(), NONE);
        });
    }

    /// The stick of the single-tap record test (its own, so no other test's records mix in).
    const SINGLE_TAPPED: &str = "7e570016-0107-4e57-8e57-00000000010a";

    /// 06 S196, D-06-TIMER-RECORD: an exclusive Double Tap's single tap is sent when the
    /// threshold runs out, from a Run timer: a record of its own that starts with the Double
    /// Tap box, has no connection into it and names the output. Fails on the old code: only a
    /// Wait box's timer send made a record.
    #[test]
    fn an_exclusive_double_taps_single_tap_records_its_send_from_the_timer() {
        use gremlin_core::wiring::{observers, RunObserver};
        let p = profile_on(
            &[(SINGLE_TAPPED, 3, "Default", "r")],
            &[
                map_vjoy("v5", 5),
                double_tap("d", "exclusive", "0.1", &["v5"], &[]),
                start("r", &["d"]),
            ],
            ONE_MODE,
        );
        let mut run = Run::new(&p).on(SINGLE_TAPPED);
        let watch = std::sync::Arc::new(DeviceRecords(std::sync::Mutex::default(), SINGLE_TAPPED));
        let id = observers().add(std::sync::Arc::clone(&watch) as std::sync::Arc<dyn RunObserver>);
        run.press(3);
        run.step(30);
        run.release(3);
        run.step(500);
        observers().remove(id);
        let records = gremlin_core::sync::lock(&watch.0).clone();
        let later = later_records(&records);
        assert!(!later.is_empty(), "{records:?}");
        assert!(later.iter().all(|r| r.steps[0].box_id == "d"), "{later:?}");
        assert!(
            later.iter().any(|r| r.outputs == ["vJoy 1 button 5"]),
            "{later:?}"
        );
    }
}
