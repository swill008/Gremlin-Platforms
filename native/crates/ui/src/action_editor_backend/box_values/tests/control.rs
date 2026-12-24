// SPDX-License-Identifier: GPL-3.0-only

//! The control box's values (contract 3.11, 5.3; question 5 a).

use serde_json::json;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::InputKey;
use gremlin_core::profile_xml::{Binding, Input};

use super::super::control::{control_choices, control_lines, control_write};
use super::super::joined;
use super::{profile_text, world, PAD};
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::buttons::VirtualButton;

const AXIS_START: &str = "a0000000-0000-4000-8000-000000000001";
const BUTTON_START: &str = "a0000000-0000-4000-8000-000000000002";

fn text(note: &str) -> String {
    let axis = format!(
        "<input><device-id>{PAD}</device-id><input-type>axis</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"{AXIS_START}\"><behavior>button</behavior>\
         <virtual-button><lower-limit>-1.0</lower-limit><upper-limit>-0.5</upper-limit>\
         <axis-button-direction>anywhere</axis-button-direction></virtual-button></binding></input>"
    );
    let note = if note.is_empty() {
        String::new()
    } else {
        format!("<note>{note}</note>")
    };
    let button = format!(
        "<input><device-id>{PAD}</device-id><input-type>button</input-type><mode>Default</mode><input-id>2</input-id>\
         <binding id=\"{BUTTON_START}\"><behavior>button</behavior>{note}</binding></input>"
    );
    profile_text("", &format!("{axis}{button}"), &["Default"])
}

/// The input and binding of a start.
fn start(inputs: &[Input], id: &str) -> (Input, Binding) {
    inputs
        .iter()
        .find_map(|i| {
            i.bindings
                .iter()
                .find(|b| b.id == id)
                .map(|b| (i.clone(), b.clone()))
        })
        .unwrap()
}

fn lines(input: &Input, binding: &Binding) -> Vec<String> {
    control_lines(input, binding)
        .iter()
        .map(|l| joined(l))
        .collect()
}

/// A button control with no Note has no value lines (C-4 unchanged); with a Note "gear", one line "gear". Fails on
/// the old code: no `control_lines`.
#[test]
fn a_button_shows_no_value_but_its_note() {
    let inputs = world(&text("")).profile().inputs;
    let (input, binding) = start(&inputs, BUTTON_START);
    assert!(lines(&input, &binding).is_empty());
    let inputs = world(&text("gear")).profile().inputs;
    let (input, binding) = start(&inputs, BUTTON_START);
    assert_eq!(lines(&input, &binding), ["gear"]);
}

/// An axis treated as a button: "Treat as Button" and "-1.000 to -0.500 · from Anywhere"; Activate between's low
/// set to -0.8 writes the element as `VirtualButton::set_lower_limit` does; a low above the high is clamped to it.
/// Fails on the old code: no `control_write`.
#[test]
fn an_axis_as_button_shows_its_range_and_direction() {
    let w = world(&text(""));
    let (input, binding) = start(&w.profile().inputs, AXIS_START);
    assert_eq!(
        lines(&input, &binding),
        ["Treat as Button", "-1.000 to -0.500 \u{b7} from Anywhere"]
    );
    let edits = control_write(&input, &binding, "between_low", &json!(-0.8)).unwrap();
    let mine = edits.virtual_button.clone().unwrap().unwrap();
    // The window's own write of the same value, into the profile.
    let at = BindingAt {
        item: ItemRef::Input(InputKey::new(PAD, InputType::JoystickAxis, 1, "Default")),
        root: AXIS_START.to_owned(),
    };
    VirtualButton::new(at)
        .set_lower_limit(&*w.port, -0.8)
        .unwrap();
    let (_, written) = start(&w.profile().inputs, AXIS_START);
    assert_eq!(
        Some(mine),
        written.virtual_button,
        "the same element as the window's write"
    );
    assert_eq!(edits.behavior, None);
    assert_eq!(edits.note, None);

    let clamped = control_write(&input, &binding, "between_low", &json!(0.2)).unwrap();
    let button = clamped.virtual_button.unwrap().unwrap();
    let low = button.child("lower-limit").and_then(|e| e.text()).unwrap();
    assert_eq!(low, "-0.5", "a low above the high is clamped to it");
}

/// An axis lists Axis and Button, the current one ticked; a button control has no `treat_as` value. Fails on the
/// old code: no `control_choices`.
#[test]
fn treat_as_lists_the_own_kind_and_button() {
    let inputs = world(&text("")).profile().inputs;
    let (axis, axis_binding) = start(&inputs, AXIS_START);
    let list = control_choices(&axis, &axis_binding, "treat_as").unwrap();
    let rows: Vec<(&str, bool)> = list.iter().map(|c| (c.text.as_str(), c.ticked)).collect();
    assert_eq!(rows, [("Axis", false), ("Button", true)]);
    let edits = control_write(&axis, &axis_binding, "treat_as", &json!("axis")).unwrap();
    assert_eq!(edits.behavior, Some(InputType::JoystickAxis));
    let (button, button_binding) = start(&inputs, BUTTON_START);
    assert!(control_choices(&button, &button_binding, "treat_as").is_err());
    assert!(control_write(&button, &button_binding, "treat_as", &json!("axis")).is_err());
}
