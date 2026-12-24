// SPDX-License-Identifier: GPL-3.0-only

//! Double Tap: one set of actions for a single tap, another for two taps within the
//! threshold, exclusive or combined.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, ActionProperty, BuildContext};

use crate::tempo::{
    pulse, read_activation, required_float, required_text, run_all, seconds, sequence_value, slot,
    Children,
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

/// What the timer and the action share (the functor's fields and its FSM).
struct Inner {
    activate_on: ActivateOn,
    threshold: Duration,
    single: Children,
    double: Children,
    state: State,
    timer: Option<ActionTimer>,
    value_press: Option<Value>,
    event_press: Option<Event>,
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
        let next = match (self.activate_on, self.state, step) {
            (Exclusive, Neutral, Step::Press) => {
                self.start_timer(me, ctx);
                P1T
            }
            (Exclusive, Neutral, Step::Release) | (_, Neutral, Step::Timeout) => Neutral,
            (Exclusive, P1T, Step::Release) => T,
            (Exclusive, P1T, Step::Timeout) => {
                self.press_slot(false, ctx);
                P1
            }
            (_, P1, Step::Release) => {
                if let Some((event, value)) = input {
                    run_all(&mut self.single, event, value, ctx);
                }
                Neutral
            }
            (Exclusive, T, Step::Press) => {
                self.press_slot(true, ctx);
                P2T
            }
            (Exclusive, T, Step::Timeout) => {
                self.single_pulse(me, ctx);
                Neutral
            }
            (Exclusive, P2T, Step::Release) => {
                if let Some((event, value)) = input {
                    run_all(&mut self.double, event, value, ctx);
                }
                Neutral
            }
            (_, P2T, Step::Timeout) => P2T,
            (Combined, Neutral, Step::Press) => {
                self.press_slot(false, ctx);
                self.start_timer(me, ctx);
                P1T
            }
            (Combined, P1T, Step::Release) => {
                if let Some((event, value)) = input {
                    run_all(&mut self.single, event, value, ctx);
                }
                T
            }
            (Combined, P1T, Step::Timeout) => P1,
            (Combined, T, Step::Press) => {
                self.press_slot(false, ctx);
                self.press_slot(true, ctx);
                P2T
            }
            (Combined, T, Step::Timeout) => Neutral,
            (Combined, P2T, Step::Release) => {
                if let Some((event, value)) = input {
                    run_all(&mut self.single, event, value, ctx);
                    run_all(&mut self.double, event, value, ctx);
                }
                Neutral
            }
            _ => return false,
        };
        self.state = next;
        true
    }

    /// Starts the threshold timer, cancelling a running one.
    fn start_timer(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        let me = Arc::clone(me);
        self.timer = Some(
            ctx.timer("double tap", self.threshold, AtStop::Cancel, move |ctx| {
                // The threshold passed.
                let mut inner = lock(&me);
                if !inner.perform(&me, Step::Timeout, None, ctx) {
                    log::warn!(
                        target: "event",
                        "DoubleTap: Ignoring stale timeout for current FSM state."
                    );
                }
            }),
        );
    }

    /// `single_press` / `double_press`: the slot gets the stored press.
    fn press_slot(&mut self, double: bool, ctx: &mut ActionContext<'_>) {
        let (Some(event), Some(value)) = (self.event_press.clone(), self.value_press.as_mut())
        else {
            return;
        };
        let children = if double {
            &mut self.double
        } else {
            &mut self.single
        };
        run_all(children, &event, value, ctx);
    }

    /// `single_pulse`.
    fn single_pulse(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        let (Some(event), Some(value)) = (self.event_press.clone(), self.value_press.as_mut())
        else {
            return;
        };
        pulse(
            me,
            &mut self.single,
            |inner| &mut inner.single,
            &event,
            value,
            ctx,
        );
    }

    /// Back to the start, single then double actions get the event.
    fn reset_fsm(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        log::warn!(target: "event", "DoubleTap: Resetting due to invalid FSM transition.");
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        self.state = State::Neutral;
        // The release that would end a press here may have been dropped (a Pause), so the
        // press only sets the buttons: no hold that nothing would end.
        let (single, double) = (&mut self.single, &mut self.double);
        ctx.with_property(ActionProperty::OneEnd, |ctx| {
            run_all(single, event, value, ctx);
            run_all(double, event, value, ctx);
        });
    }
}

impl Action for DoubleTap {
    /// Runs the action for one event.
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
        // From another mode (06 S38) a press never starts a sequence (a second tap continues
        // one); a release ends the one under way.
        if value.mode_type() == ModeType::Foreign && inner.state == State::Neutral {
            return false;
        }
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
        }
        let step = if pressed { Step::Press } else { Step::Release };
        if !inner.perform(me, step, Some((event, &mut *value)), ctx) {
            inner.reset_fsm(event, value, ctx);
        }
        true
    }

    /// A tap under way (held, or waiting for the second tap) waits for the events that end
    /// it, even before any action ran (06 S38).
    fn waits_for_end(&self) -> bool {
        let inner = lock(&self.shared);
        inner.state != State::Neutral
            || inner
                .single
                .iter()
                .chain(&inner.double)
                .any(|c| c.waits_for_end())
    }

    fn reset(&mut self) {
        let mut inner = lock(&self.shared);
        let inner = &mut *inner;
        for child in inner.single.iter_mut().chain(&mut inner.double) {
            child.reset();
        }
    }

    /// Found at the unplug; a tap sequence runs from a button's presses, so none of its
    /// children is worked out again.
    fn reads_axes_of(&self, device_guid: &str) -> bool {
        let inner = lock(&self.shared);
        inner
            .single
            .iter()
            .chain(&inner.double)
            .any(|c| c.reads_axes_of(device_guid))
    }
}

/// The data read from XML: the single and double slots, "threshold" and
/// "activate-on" (exclusive or combined, else a ProfileError).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
    let single = slot(element, "single-actions", ctx)?;
    let double = slot(element, "double-actions", ctx)?;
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
            single,
            double,
            state: State::Neutral,
            timer: None,
            value_press: None,
            event_press: None,
        })),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("double-tap", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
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
                ids("single-actions", single),
                ids("double-actions", double)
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
                root("r1", &["dx"]),
                root("r2", &["dc"]),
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
        let tempo = |id: &str, short: &str, long: &str| {
            action(
                id,
                "tempo",
                &[("threshold", "0.1"), ("activate-on", "release")],
                &format!(
                    "{}{}",
                    ids("short-actions", &[short]),
                    ids("long-actions", &[long])
                ),
            )
        };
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
                root("r", &["d"]),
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
            root("r", &["d"]),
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
                root("r", &["d"]),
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
            &[double_tap("d", "both", "0.1", &[], &[]), root("r", &["d"])],
            ONE_MODE,
        );
        assert!(build(&p).is_err());
    }
}
