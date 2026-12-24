// SPDX-License-Identifier: GPL-3.0-only

//! The Wait action. Its registry declaration comes first; WAIT adds the run object, the rule and the tests.

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "wait",
        name: "Wait",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::Out,
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: true,
        what_it_does: "Waits, then continues, once or several times.",
        form: "action_plugins/wait/WaitAction.qml",
        icon: "\u{f41f}",
    }
}
