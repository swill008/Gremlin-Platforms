// SPDX-License-Identifier: GPL-3.0-only

//! Description: a note on a binding. It does nothing at run time.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{property_text, Action, ActionContext, ActionFactory, BuildContext};

/// Does nothing when run.
struct Description;

impl Action for Description {
    fn process(
        &mut self,
        _event: &Event,
        _value: &mut Value,
        _ctx: &mut ActionContext<'_>,
    ) -> bool {
        false
    }
}

/// Reads the "description" property; a missing one is a ProfileError, so the build fails.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    if property_text(element, "description").is_none() {
        return Err(GremlinError::profile(
            "A property named 'description' is missing.".to_owned(),
        ));
    }
    Ok(Some(Box::new(Description)))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("description", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "description",
        name: "Description",
        short_name: "Note",
        heading: Heading::Other,
        inputs: &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Holds a note about the binding and does nothing.",
        form: "action_plugins/description/DescriptionAction.qml",
        icon: "\u{f3b9}",
        modes: None,
        box_values: &[BoxValue {
            key: "description",
            label: "Description",
            line: 1,
            editor: ValueEditor::Text,
            shared: None,
        }],
    }
}
