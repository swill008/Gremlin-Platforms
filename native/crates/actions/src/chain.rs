// SPDX-License-Identifier: GPL-3.0-only

//! Chain: each press runs the next sequence of actions; after a pause longer than the
//! timeout it starts again from the first.

use std::collections::BTreeMap;
use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{action_ids, Action, ActionContext, ActionFactory, BuildContext};

use crate::tempo::{read_activation, required_float, run_all, seconds, truthy, Children};

/// The action's functor.
struct Chain {
    sequences: Vec<Children>,
    /// Zero: no timeout.
    timeout: Duration,
    current_index: usize,
    /// The step the current press went to: its release goes there too.
    pressed_index: Option<usize>,
    /// `ctx.monotonic()` of the last press or release (0 at first).
    last_execution: Duration,
}

impl Action for Chain {
    /// Runs the action for one event.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        // Every sequence removed: nothing to run.
        let count = self.sequences.len();
        if count == 0 {
            return false;
        }
        let pressed = truthy(value.current);
        // From another mode (06 S38) a press starts nothing; a release ends the step its
        // press went to and advances the chain.
        if value.mode_type() == ModeType::Foreign && (pressed || self.pressed_index.is_none()) {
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
            self.pressed_index = Some(self.current_index);
            self.current_index
        } else {
            if timed {
                self.last_execution = ctx.monotonic();
            }
            self.pressed_index.unwrap_or(self.current_index % count)
        };
        let acted = run_all(&mut self.sequences[index], event, value, ctx);
        if !pressed {
            self.current_index = (index + 1) % count;
            self.pressed_index = None;
        }
        acted
    }

    /// A pressed step waits for its release, which advances the chain, even when no action
    /// in it acts on the release (06 S38).
    fn waits_for_end(&self) -> bool {
        self.pressed_index.is_some() || self.sequences.iter().flatten().any(|c| c.waits_for_end())
    }

    fn reset(&mut self) {
        for child in self.sequences.iter_mut().flatten() {
            child.reset();
        }
    }

    fn reads_axes_of(&self, device_guid: &str) -> bool {
        self.sequences
            .iter()
            .flatten()
            .any(|c| c.reads_axes_of(device_guid))
    }

    /// Only the readers of the step that is current; the chain doesn't advance.
    fn work_out_centred(
        &mut self,
        device_guid: &str,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        let count = self.sequences.len();
        if count == 0 {
            return;
        }
        let index = self.pressed_index.unwrap_or(self.current_index % count);
        gremlin_core::wiring::work_out_readers(
            &mut self.sequences[index],
            device_guid,
            event,
            value,
            ctx,
        );
    }
}

/// The data read from XML: "timeout", and every `chain-N` child (empty ones too) in
/// the order of N; none at all is one empty sequence.
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
    let timeout = required_float(element, "timeout")?;
    let mut by_number: BTreeMap<u64, &Element> = BTreeMap::new();
    for child in element.elements() {
        let parts: Vec<&str> = child.tag.split('-').collect();
        if let [kind, number] = parts.as_slice() {
            if *kind == "chain" && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
            {
                if let Ok(n) = number.parse() {
                    by_number.insert(n, child);
                }
            }
        }
    }
    let mut sequences = Vec::with_capacity(by_number.len().max(1));
    for node in by_number.values() {
        sequences.push(ctx.build_ids(&action_ids(node))?);
    }
    if sequences.is_empty() {
        sequences.push(Vec::new());
    }
    Ok(Some(Box::new(Chain {
        sequences,
        timeout: if timeout > 0.0 {
            seconds(timeout)
        } else {
            Duration::ZERO
        },
        current_index: 0,
        pressed_index: None,
        last_execution: Duration::ZERO,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("chain", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "chain",
        name: "Chain",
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
    }
}

/// The Chain's points: "1" to its `steps` setting (a missing or smaller setting is one step; 16 S23).
fn point_names(element: &Element) -> Vec<String> {
    let steps = crate::props::read_int(element, "steps").unwrap_or(1).max(1);
    (1..=steps).map(|n| n.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use crate::tempo::test_util::*;
    use gremlin_core::profile_xml::Profile;

    const NONE: [u32; 0] = [];

    fn chain(timeout: &str, steps: &str) -> Vec<String> {
        vec![
            vjoy("v1", 1),
            vjoy("v2", 2),
            vjoy("v3", 3),
            action("c", "chain", &[("timeout", timeout)], steps),
            root("r", &["c"]),
        ]
    }

    /// test/behaviour/profiles/chain.xml: three steps, vJoy 1, 2, 3; timeout 0.2 s.
    fn chain_profile() -> Profile {
        let steps = format!(
            "{}{}{}",
            ids("chain-0", &["v1"]),
            ids("chain-1", &["v2"]),
            ids("chain-2", &["v3"])
        );
        profile(&[(1, "Default", "r")], &chain("0.2", &steps), ONE_MODE)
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

    /// Empty sequence in the middle keeps its place.
    #[test]
    fn an_empty_sequence_keeps_its_place() {
        let steps = format!(
            "{}{}{}",
            ids("chain-0", &["v1"]),
            ids("chain-1", &[]),
            ids("chain-2", &["v3"])
        );
        let mut g = Plain::new(&profile(
            &[(1, "Default", "r")],
            &chain("0", &steps),
            ONE_MODE,
        ));
        for _ in 0..3 {
            g.send(1, true);
            g.send(1, false);
        }
        assert_eq!(g.writes(), [(1, true), (1, false), (3, true), (3, false)]);
    }

    /// `test_new_chain_keeps_its_empty_sequence`: no chain-N at all runs nothing.
    #[test]
    fn no_sequences_is_one_empty_sequence() {
        let mut g = Plain::new(&profile(&[(1, "Default", "r")], &chain("0", ""), ONE_MODE));
        g.send(1, true);
        g.send(1, false);
        assert!(g.writes().is_empty());
    }

    /// A foreign release ends the step and advances the chain.
    #[test]
    fn foreign_release_ends_the_step_and_advances() {
        let steps = format!("{}{}", ids("chain-0", &["v1"]), ids("chain-1", &["v2"]));
        let mut library = chain("0", &steps);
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
            &[action("c", "chain", &[], ""), root("r", &["c"])],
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
