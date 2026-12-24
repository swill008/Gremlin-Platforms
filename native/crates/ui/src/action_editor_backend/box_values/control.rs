// SPDX-License-Identifier: GPL-3.0-only

//! The control box's values (contract 3.11; round 3 ruling 5; 16 S85, 05 S46): the control box settings window's
//! own fields (`qml/FlowControlSettings.qml`), each shown only when the window shows it. The control box is not an
//! action kind, so its values are declared here, in the registry's [`BoxValue`] shape, not in the registry.
//!
//! Question 5 a: today's first line stays (`ownLine`, or S85's "axis as button") and one line per value follows it:
//! "Treat as Button", then "-1.000 to -0.500 · from Anywhere" (or "On North, East"), then the Note. A button with no
//! Note has no value lines, so every control box of C-4 is drawn as today.
//!
//! The writes give a [`ControlEdits`], the control box window's own OK shape, which the flow editor writes in one
//! step through `box_ok_control`'s calls (EDIT-RULES' `control_values::write_control`). The virtual button's own
//! rules are `VirtualButton`'s (`ui/profile_qml/buttons.rs`): a limit is clamped to -1..1 and written as
//! `float_repr` writes it, a direction is `AxisButtonDirection`'s; the tests hold the two to the same element.

use serde_json::{json, Value};

use gremlin_core::action_registry::{BoxValue, ValueEditor};
use gremlin_core::event::{AxisButtonDirection, HatDirection, InputType};
use gremlin_core::profile_xml::{Binding, Element, Input, Node};
use gremlin_core::py_repr::float_repr;

use super::{join_lines, number_of, number_text, Choice, Seg, ValuePart};
use crate::editor_error::EditorError;
use crate::flow_editor_window::ControlEdits;
use crate::profile_qml::buttons::hat_directions;

/// A limit of "Activate between" (`FlowControlSettings.qml:54-61`: -1 to 1, step 0.1, 3 decimals).
const LIMIT: ValueEditor = ValueEditor::Number {
    step: 0.1,
    min: -1.0,
    max: 1.0,
    decimals: 3,
    scale: 1.0,
    unit: "",
};

const CONTROL_VALUES: [BoxValue; 6] = [
    BoxValue {
        key: "treat_as",
        label: "Treat as",
        line: 1,
        editor: ValueEditor::List,
        shared: None,
    },
    BoxValue {
        key: "between_low",
        label: "Activate between",
        line: 2,
        editor: LIMIT,
        shared: None,
    },
    BoxValue {
        key: "between_high",
        label: "Activate between",
        line: 2,
        editor: LIMIT,
        shared: None,
    },
    BoxValue {
        key: "entered_from",
        label: "when entered from",
        line: 2,
        editor: ValueEditor::List,
        shared: None,
    },
    BoxValue {
        key: "hat_directions",
        label: "Activate on",
        line: 2,
        editor: ValueEditor::Card,
        shared: None,
    },
    BoxValue {
        key: "note",
        label: "Note",
        line: 3,
        editor: ValueEditor::Text,
        shared: None,
    },
];

/// The control box's declared values, beside the kinds' `box_values`.
pub fn control_values() -> &'static [BoxValue] {
    &CONTROL_VALUES
}

fn declared(key: &str) -> Result<&'static BoxValue, EditorError> {
    CONTROL_VALUES
        .iter()
        .find(|v| v.key == key)
        .ok_or_else(|| EditorError::NoSuchPart(format!("the control box has no value '{key}'")))
}

/// "Button", "Axis", "Hat": a type's word on the box.
fn type_word(kind: InputType) -> String {
    let name = kind.name();
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn input_type(input: &Input) -> InputType {
    InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid)
}

fn behavior(input: &Input, binding: &Binding) -> InputType {
    InputType::from_name(&binding.behavior).unwrap_or_else(|_| input_type(input))
}

/// The keys the window shows for this control now, in the declared order.
pub fn shown_keys(input: &Input, binding: &Binding) -> Vec<&'static str> {
    let own = input_type(input);
    // `InputBehavior.qml:21-23` `hasChoice`: an axis or a hat may be treated as a button.
    let has_choice = matches!(own, InputType::JoystickAxis | InputType::JoystickHat);
    let as_button = behavior(input, binding) == InputType::JoystickButton;
    CONTROL_VALUES
        .iter()
        .map(|v| v.key)
        .filter(|key| match *key {
            "treat_as" => has_choice,
            "between_low" | "between_high" | "entered_from" => {
                as_button && own == InputType::JoystickAxis
            }
            "hat_directions" => as_button && own == InputType::JoystickHat,
            "note" => !binding.note.is_empty(),
            _ => false,
        })
        .collect()
}

fn child_float(button: &Element, tag: &str) -> f64 {
    button
        .child(tag)
        .and_then(Element::text)
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0.0)
}

fn set_child_text(button: &mut Element, tag: &str, text: &str) {
    for node in &mut button.children {
        if let Node::Element(e) = node {
            if e.tag == tag {
                e.set_text(text);
                return;
            }
        }
    }
    button
        .children
        .push(Node::Element(Element::with_text(tag, text)));
}

fn direction_of(button: &Element) -> AxisButtonDirection {
    button
        .child("axis-button-direction")
        .and_then(Element::text)
        .and_then(|t| AxisButtonDirection::from_name(&t).ok())
        .unwrap_or(AxisButtonDirection::Anywhere)
}

/// "Anywhere", "Above", "Below" (`FlowControlSettings.qml:75`).
fn direction_words(direction: AxisButtonDirection) -> &'static str {
    match direction {
        AxisButtonDirection::Anywhere => "Anywhere",
        AxisButtonDirection::Above => "Above",
        AxisButtonDirection::Below => "Below",
    }
}

/// "North", "North-East": a hat direction on the box.
fn hat_words(direction: HatDirection) -> String {
    direction
        .name()
        .split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// The control box's value lines, after today's first line (question 5 a).
pub fn control_lines(input: &Input, binding: &Binding) -> Vec<Vec<ValuePart>> {
    let shown = shown_keys(input, binding);
    let button = binding
        .virtual_button
        .clone()
        .unwrap_or_else(|| Element::new("virtual-button"));
    let mut segs = Vec::new();
    for v in CONTROL_VALUES.iter().filter(|v| shown.contains(&v.key)) {
        let seg = match v.key {
            "treat_as" => Some(Seg::of(v, type_word(behavior(input, binding))).after("Treat as ")),
            "between_low" => Some(Seg::of(
                v,
                number_text(&v.editor, child_float(&button, "lower-limit")),
            )),
            "between_high" => Some(
                Seg::of(
                    v,
                    number_text(&v.editor, child_float(&button, "upper-limit")),
                )
                .after(" to "),
            ),
            "entered_from" => {
                Some(Seg::of(v, direction_words(direction_of(&button))).after(" \u{b7} from "))
            }
            "hat_directions" => {
                let words: Vec<String> =
                    hat_directions(&button).into_iter().map(hat_words).collect();
                let text = if words.is_empty() {
                    v.label.to_owned()
                } else {
                    words.join(", ")
                };
                Some(Seg::of(v, text).after("On "))
            }
            "note" => Some(Seg::of(v, binding.note.clone())),
            _ => None,
        };
        segs.extend(seg);
    }
    join_lines(&segs)
}

/// The list of a List value: Treat as's two (the control's own kind and Button, the window's two), or the three
/// directions.
pub fn control_choices(
    input: &Input,
    binding: &Binding,
    key: &str,
) -> Result<Vec<Choice>, EditorError> {
    let value = declared(key)?;
    if !shown_keys(input, binding).contains(&value.key) || value.editor != ValueEditor::List {
        return Err(EditorError::NoSuchPart(format!(
            "this control box has no list '{key}'"
        )));
    }
    if key == "treat_as" {
        let now = behavior(input, binding);
        return Ok([input_type(input), InputType::JoystickButton]
            .into_iter()
            .map(|kind| Choice::normal(json!(kind.name()), type_word(kind), kind == now))
            .collect());
    }
    let now = binding
        .virtual_button
        .as_ref()
        .map_or(AxisButtonDirection::Anywhere, direction_of);
    Ok([
        AxisButtonDirection::Anywhere,
        AxisButtonDirection::Above,
        AxisButtonDirection::Below,
    ]
    .into_iter()
    .map(|d| Choice::normal(json!(d.name()), direction_words(d), d == now))
    .collect())
}

/// A typed limit's check as it is typed (C-3): the number, or why not.
pub fn control_check(key: &str, text: &str) -> Result<Value, String> {
    let value = declared(key).map_err(|e| e.to_string())?;
    match value.editor {
        ValueEditor::Number { .. } => number_of(&value.editor, text).map(|n| json!(n)),
        ValueEditor::Text => Ok(json!(text)),
        _ => Err(format!("'{key}' is not typed: pick it from its list.")),
    }
}

/// One value as the control box window's OK would hold it ([`ControlEdits`], one field set). A low above the high
/// is clamped to it, and a high below the low to it, as the window's slider keeps them; Treat as asks first in the
/// flow editor (05 S46), not here.
pub fn control_write(
    input: &Input,
    binding: &Binding,
    key: &str,
    to: &Value,
) -> Result<ControlEdits, EditorError> {
    let value = declared(key)?;
    if !shown_keys(input, binding).contains(&value.key) && key != "note" {
        return Err(EditorError::NoSuchPart(format!(
            "this control box has no value '{key}'"
        )));
    }
    let number = || {
        to.as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| EditorError::BadValue(format!("{to} is not a number")))
    };
    let mut button = binding
        .virtual_button
        .clone()
        .unwrap_or_else(|| Element::new("virtual-button"));
    let mut edits = ControlEdits::default();
    match key {
        "treat_as" => {
            let kind = to
                .as_str()
                .and_then(|name| InputType::from_name(name).ok())
                .filter(|kind| [input_type(input), InputType::JoystickButton].contains(kind))
                .ok_or_else(|| {
                    EditorError::BadValue(format!("{to} is not how this control can be treated"))
                })?;
            edits.behavior = Some(kind);
        }
        "between_low" => {
            let high = child_float(&button, "upper-limit");
            let low = number()?.clamp(-1.0, 1.0).min(high);
            set_child_text(&mut button, "lower-limit", &float_repr(low));
            edits.virtual_button = Some(Some(button));
        }
        "between_high" => {
            let low = child_float(&button, "lower-limit");
            let high = number()?.clamp(-1.0, 1.0).max(low);
            set_child_text(&mut button, "upper-limit", &float_repr(high));
            edits.virtual_button = Some(Some(button));
        }
        "entered_from" => {
            let text = to.as_str().unwrap_or_default().to_lowercase();
            let direction = AxisButtonDirection::from_name(&text)
                .map_err(|e| EditorError::BadValue(e.to_string()))?;
            set_child_text(&mut button, "axis-button-direction", direction.name());
            edits.virtual_button = Some(Some(button));
        }
        "note" => {
            let text = to
                .as_str()
                .ok_or_else(|| EditorError::BadValue(format!("{to} is not text")))?;
            edits.note = Some(text.to_owned());
        }
        _ => {
            return Err(EditorError::Refused(format!(
                "'{key}' is edited in the control's settings."
            )))
        }
    }
    Ok(edits)
}
