// SPDX-License-Identifier: GPL-3.0-only

//! Reference: a placeholder the editor turns into the picked library action. A profile
//! never saves one (`_to_xml` writes nothing, 05 S60, S99); one left in a binding is
//! unfinished, so the Run leaves it out (05 Q3).

use gremlin_core::error::Result;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionFactory, BuildContext};

/// `ReferenceData.user_feedback` is always an error (action_plugins/reference/__init__.py:80),
/// so `is_unfinished` holds (gremlin/base_classes.py:612) and nothing is built.
fn build(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(None)
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("reference", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::description;
    use crate::testkit::*;
    use gremlin_core::output::VJoyWrite;
    use gremlin_core::wiring::LogicalDevice;

    fn description_action(id: &str) -> String {
        action(
            id,
            "description",
            &format!(
                "{}{}",
                prop(
                    "string",
                    "description",
                    "Fire button: sends vJoy button 1 only."
                ),
                prop("activation-mode", "activation-mode", "both")
            ),
        )
    }

    /// test/behaviour/profiles/amore_description_reference.xml: button 1 a Description
    /// and a map to vJoy 1, buttons 2 and 3 one shared map to vJoy 5, axis 1 a
    /// Description and a map, button 4 only the Description.
    fn shared_profile() -> gremlin_core::profile_xml::Profile {
        profile(
            &[
                (STICK, "button", "1", "r1"),
                (STICK, "button", "2", "r2"),
                (STICK, "button", "3", "r3"),
                (STICK, "axis", "1", "r4"),
                (STICK, "button", "4", "r5"),
            ],
            &[
                description_action("d1"),
                probe("m1", 1, "both"),
                probe("m5", 5, "both"),
                probe("ma", 1, "both"),
                root("r1", &["d1", "m1"]),
                root("r2", &["m5"]),
                root("r3", &["m5"]),
                root("r4", &["d1", "ma"]),
                root("r5", &["d1"]),
            ],
        )
    }

    fn setup() -> (gremlin_core::wiring::Wiring, gremlin_core::output::Recorder) {
        let f = factory(&[register, description::register]);
        wiring(&shared_profile(), &f, LogicalDevice::default())
    }

    #[test]
    fn one_action_on_two_inputs_works_from_both() {
        // test_one_action_on_two_inputs_works_from_both: what Reference > Share makes.
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 2, true));
        w.process_event(button(STICK, 2, false));
        w.process_event(button(STICK, 3, true));
        w.process_event(button(STICK, 3, false));
        assert_eq!(
            writes(&rec),
            [
                VJoyWrite::Button(5, true),
                VJoyWrite::Button(5, false),
                VJoyWrite::Button(5, true),
                VJoyWrite::Button(5, false)
            ]
        );
    }

    #[test]
    fn description_next_to_a_map_changes_no_output() {
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 1, true));
        w.process_event(button(STICK, 1, false));
        w.process_event(axis(STICK, 1, 0.5));
        assert_eq!(
            writes(&rec),
            [
                VJoyWrite::Button(1, true),
                VJoyWrite::Button(1, false),
                VJoyWrite::Axis(1, 0.5)
            ]
        );
    }

    #[test]
    fn description_alone_sends_nothing() {
        let (mut w, rec) = setup();
        w.process_event(button(STICK, 4, true));
        w.process_event(button(STICK, 4, false));
        assert!(writes(&rec).is_empty());
    }

    #[test]
    fn a_reference_left_in_a_binding_is_left_out_of_the_run() {
        let p = profile(
            &[(STICK, "button", "1", "r1")],
            &[
                action(
                    "ref",
                    "reference",
                    &prop("activation-mode", "activation-mode", "disallowed"),
                ),
                probe("m1", 1, "both"),
                root("r1", &["ref", "m1"]),
            ],
        );
        let (mut w, rec) = wiring(&p, &factory(&[register]), LogicalDevice::default());
        w.process_event(button(STICK, 1, true));
        assert_eq!(writes(&rec), [VJoyWrite::Button(1, true)]);
    }
}
