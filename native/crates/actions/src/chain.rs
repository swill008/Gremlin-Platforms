// SPDX-License-Identifier: GPL-3.0-only

//! Chain: each press takes the next of its numbered points ("1" to its `steps` setting); after a
//! pause longer than the timeout it starts again from the first.

use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, BuildContext, Explain, InputState,
};

use crate::tempo::{read_activation, required_float, seconds, truthy};

/// The action's functor.
struct Chain {
    /// The number of steps, at least 1 (`steps`; 16 S23): each is a point named "1" to "n".
    steps: usize,
    /// Zero: no timeout.
    timeout: Duration,
    current_index: usize,
    /// The step each press under way went to, by the source that pressed it
    /// ([`ActionContext::hold_source`]): its release goes there too, also when two controls
    /// share the box (16 S10) and the other's press or release came between (05 S89).
    pressed: Vec<(u64, usize)>,
    /// `ctx.monotonic()` of the last press or release (0 at first).
    last_execution: Duration,
}

/// The point of the step with this index (from 0): "1", "2", ...
fn point_of(index: usize) -> String {
    (index + 1).to_string()
}

impl Action for Chain {
    /// Runs the action for one event.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let count = self.steps;
        let pressed = truthy(value.current);
        // Who presses or lets go, as the holds count it (06 S191); the box's own number is not
        // needed, the key stays inside this box.
        let source = ctx.hold_source(0);
        let at = self.pressed.iter().position(|(s, _)| *s == source);
        // From another mode (06 S38) a press starts nothing; a release ends the step its
        // press went to and advances the chain.
        if value.mode_type() == ModeType::Foreign && (pressed || at.is_none()) {
            return false;
        }
        let timed = self.timeout > Duration::ZERO;
        let index = if pressed {
            // The timeout is checked on a press only.
            if timed {
                let now = ctx.monotonic();
                if self.last_execution + self.timeout < now {
                    self.current_index = 0;
                }
                self.last_execution = now;
            }
            self.current_index %= count;
            match at {
                Some(at) => self.pressed[at].1 = self.current_index,
                None => self.pressed.push((source, self.current_index)),
            }
            self.current_index
        } else {
            if timed {
                self.last_execution = ctx.monotonic();
            }
            at.map_or(self.current_index % count, |at| self.pressed.remove(at).1)
        };
        // A step with nothing connected to its point still counts (S56).
        let acted = ctx.emit(&point_of(index), event, value);
        // The chain moves on from the step it is at. Two presses can share a step (the second
        // came before the first let go): the first release moves the chain on, the other
        // only ends the step.
        if !pressed && index == self.current_index % count {
            self.current_index = (index + 1) % count;
        }
        acted
    }

    /// A pressed step waits for its release, which advances the chain, even when nothing
    /// after it acts on the release (06 S38).
    fn waits_for_end(&self) -> bool {
        !self.pressed.is_empty()
    }

    /// The step a press (or the release of the latest press under way) would take, as the Path
    /// row says it.
    fn explain(&self, value: &Value, _: &dyn InputState, _: &str) -> Explain {
        let index = match self.pressed.last() {
            Some(&(_, index)) if !truthy(value.current) => index,
            _ => self.current_index % self.steps,
        };
        Explain::Points(vec![point_of(index)])
    }
}

/// The number of steps of a Chain box: its `steps` setting, at least 1; none is one step
/// (a new box has 1, 16 S23).
fn steps_of(element: &Element) -> usize {
    let steps = crate::props::read_int(element, "steps").unwrap_or(1).max(1);
    usize::try_from(steps).unwrap_or(1)
}

/// The data read from XML: "timeout" and the `steps` setting (a step with nothing connected
/// stays; none at all is one step).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
    let timeout = required_float(element, "timeout")?;
    Ok(Some(Box::new(Chain {
        steps: steps_of(element),
        timeout: if timeout > 0.0 {
            seconds(timeout)
        } else {
            Duration::ZERO
        },
        current_index: 0,
        pressed: Vec::new(),
        last_execution: Duration::ZERO,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("chain", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "chain",
        name: "Chain",
        short_name: "Chain",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::FromSettings {
            set: "steps",
            names: point_names,
        },
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Runs the next step on each press, then starts over.",
        form: "action_plugins/chain/ChainAction.qml",
        icon: "\u{f813}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "steps",
                label: "Steps",
                line: 1,
                editor: ValueEditor::Number {
                    step: 1.0,
                    min: 1.0,
                    max: 99.0,
                    decimals: 0,
                    scale: 1.0,
                    unit: "",
                },
                shared: None,
            },
            BoxValue {
                key: "timeout",
                label: "Timeout",
                line: 1,
                editor: ValueEditor::Number {
                    step: 0.1,
                    min: 0.0,
                    max: 3600.0,
                    decimals: 2,
                    scale: 1.0,
                    unit: " s",
                },
                shared: None,
            },
        ],
    }
}

/// The Chain's points: "1" to its `steps` setting (a missing or smaller setting is one step; 16 S23).
fn point_names(element: &Element) -> Vec<String> {
    (0..steps_of(element)).map(point_of).collect()
}

#[cfg(test)]
mod tests {
    use super::{point_names, point_of};
    use crate::tempo::test_util::*;
    use crate::testkit::connects;
    use gremlin_core::profile_xml::{parse_element, Profile};

    const NONE: [u32; 0] = [];

    /// A Chain box "c" of `steps` points ("1" to "n", from `steps.len()`); each entry of `steps` is
    /// the boxes connected to that point, in order. The connections come after the settings (3.1).
    fn chain_box(timeout: &str, steps: &[&[&str]]) -> String {
        let settings = action(
            "c",
            "chain",
            &[("timeout", timeout), ("steps", &steps.len().to_string())],
            "",
        )
        .replace(
            "<property type=\"string\"><name>steps</name>",
            "<property type=\"int\"><name>steps</name>",
        );
        let connections: String = steps
            .iter()
            .enumerate()
            .map(|(i, to)| connects("c", &point_of(i), to))
            .collect();
        settings.replacen("</action>", &format!("{connections}</action>"), 1)
    }

    fn chain(timeout: &str, steps: &[&[&str]]) -> Vec<String> {
        vec![
            vjoy("v1", 1),
            vjoy("v2", 2),
            vjoy("v3", 3),
            chain_box(timeout, steps),
            start("r", &["c"]),
        ]
    }

    /// test/behaviour/profiles/chain.xml: three steps, vJoy 1, 2, 3; timeout 0.2 s.
    fn chain_profile() -> Profile {
        let library = chain("0.2", &[&["v1"], &["v2"], &["v3"]]);
        profile(&[(1, "Default", "r")], &library, ONE_MODE)
    }

    /// Button 1 pressed and released, vJoy `button` follows it.
    fn step_presses(g: &mut Run, button: u32) {
        g.press(1);
        assert_eq!(g.buttons(), [button]);
        g.release(1);
        assert_eq!(g.buttons(), NONE);
    }

    /// Cycling wrap around.
    #[test]
    fn cycling_wrap_around() {
        let mut g = Run::new(&chain_profile());
        for button in [1, 2, 3, 1] {
            step_presses(&mut g, button);
        }
        assert_eq!(g.buttons(), NONE);
    }

    /// No early timeout.
    #[test]
    fn no_early_timeout() {
        let mut g = Run::new(&chain_profile());
        step_presses(&mut g, 1);
        g.step(150);
        step_presses(&mut g, 2);
    }

    /// Timeout reset.
    #[test]
    fn timeout_reset() {
        let mut g = Run::new(&chain_profile());
        step_presses(&mut g, 1);
        g.step(300);
        step_presses(&mut g, 1);
    }

    /// Exactly the timeout is not past it (a strict `<`).
    #[test]
    fn exactly_the_timeout_does_not_reset() {
        let mut g = Run::new(&chain_profile());
        step_presses(&mut g, 1);
        g.step(200);
        step_presses(&mut g, 2);
    }

    /// The timeout counts from the release: a step held past it still advances.
    #[test]
    fn a_step_held_past_the_timeout_still_advances() {
        let mut g = Run::new(&chain_profile());
        g.press(1);
        g.step(300);
        g.release(1);
        assert_eq!(g.writes(), [(1, true), (1, false)]);
        step_presses(&mut g, 2);
    }

    /// 16 S23, S56: a Chain of `steps` 3 has points "1" to "3", and a step with nothing
    /// connected keeps its place.
    #[test]
    fn three_steps_have_three_points_and_an_empty_step_keeps_its_place() {
        let element = parse_element(&chain_box("0", &[&["v1"], &[], &["v3"]])).unwrap();
        assert_eq!(point_names(&element), ["1", "2", "3"]);
        let library = chain("0", &[&["v1"], &[], &["v3"]]);
        let mut g = Plain::new(&profile(&[(1, "Default", "r")], &library, ONE_MODE));
        for _ in 0..3 {
            g.send(1, true);
            g.send(1, false);
        }
        assert_eq!(g.writes(), [(1, true), (1, false), (3, true), (3, false)]);
    }

    /// The number of steps is the `steps` setting alone: more steps than connected points, and
    /// none given at all (a new box has one).
    #[test]
    fn the_step_count_is_the_setting() {
        let element = parse_element(&chain_box("0", &[&[], &[], &[], &[]])).unwrap();
        assert_eq!(point_names(&element), ["1", "2", "3", "4"]);
        let no_setting = parse_element(&action("c", "chain", &[("timeout", "0")], "")).unwrap();
        assert_eq!(point_names(&no_setting), ["1"]);
    }

    /// `test_new_chain_keeps_its_empty_sequence`: one step with nothing connected runs nothing.
    #[test]
    fn one_step_with_nothing_on_it_runs_nothing() {
        let mut g = Plain::new(&profile(
            &[(1, "Default", "r")],
            &chain("0", &[&[]]),
            ONE_MODE,
        ));
        g.send(1, true);
        g.send(1, false);
        assert!(g.writes().is_empty());
    }

    /// A step can hold two connections: both run, in connection order, on the same press.
    #[test]
    fn a_step_with_two_connections_runs_both_in_order() {
        let mut g = Plain::new(&profile(
            &[(1, "Default", "r")],
            &chain("0", &[&["v2", "v1"], &["v3"]]),
            ONE_MODE,
        ));
        g.send(1, true);
        assert_eq!(g.writes(), [(2, true), (1, true)]);
    }

    /// A foreign release ends the step and advances the chain.
    #[test]
    fn foreign_release_ends_the_step_and_advances() {
        let mut library = chain("0", &[&["v1"], &["v2"]]);
        library.extend(switchers());
        let mut inputs = vec![(1, "Default", "r")];
        inputs.extend(SWITCH_INPUTS);
        let mut g = Plain::new(&profile(&inputs, &library, TWO_MODES));

        g.send(1, true);
        g.send(9, true);
        g.send(1, false);
        // The step's release comes as Foreign (vJoy 1 + FOREIGN), then the chain advances.
        assert_eq!(g.writes(), [(1, true), (1 + FOREIGN, false)]);
        // Nothing pressed: not pending, no advance.
        g.send(1, false);
        g.send(8, true);
        g.send(1, true);
        assert_eq!(g.writes(), [(2, true)]);
    }

    #[test]
    fn a_missing_timeout_fails_the_build() {
        let p = profile(
            &[(1, "Default", "r")],
            &[action("c", "chain", &[], ""), start("r", &["c"])],
            ONE_MODE,
        );
        assert!(build(&p).is_err());
    }

    /// The timeout is read from the Run's clock: no timer is
    /// left behind, and a pause on the clock alone resets the chain.
    #[test]
    fn the_timeout_reads_the_clock() {
        let mut g = Run::new(&chain_profile());
        step_presses(&mut g, 1);
        assert_eq!(g.pending_timers(), 0);
        g.step(201);
        step_presses(&mut g, 1);
    }
}
