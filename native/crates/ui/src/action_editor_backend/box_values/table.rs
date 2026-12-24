// SPDX-License-Identifier: GPL-3.0-only

//! The table-driven kinds' values (contract 3.2, 3.3): read through [`fields::read`], written through
//! `simple_write` (the form's own write, with the action's write hook), their lists the form's own choices. A Card
//! shows a summary only: the row chips' words where the kind has them (`action_destination`), else its label.

use serde_json::{json, Map, Value};

use gremlin_core::action_registry::{BoxValue, ValueEditor};
use gremlin_core::action_write::read_string;
use gremlin_core::binding_summary::action_destination;
use gremlin_core::profile_xml::Element;

use super::super::fields::{self, Kind};
use super::super::{hat_set_button_count, merge_axis, CallCx, RustEditorBackend};
use super::{number_text, Choice, Seg, ValueFacts, JOINER};
use crate::action_editors::curve;
use crate::editor_error::EditorError;

/// The table field each declared key reads and writes, by kind (the key is the box's word for it, the field the
/// form's). A key not listed here is its field's own name.
const FIELD_OF: &[(&str, &str, &str)] = &[
    ("axis-delta", "threshold", "change_threshold"),
    ("map-to-xbox", "pad", "xbox_device_id"),
    ("map-to-vjoy", "device", "vjoy_device_id"),
    ("map-to-vjoy", "output", "vjoy_input_id"),
    ("play-sound", "volume", "sound_volume"),
];

/// One List value's choices: (kind, key, [(stored, words)]).
type ListChoices = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The form's own choices of each List value: (stored, words), in the form's order (each kind's
/// `action_plugins/<dir>/<Name>Action.qml` `ActionKinds.choice` rows; Merge Axis' are its backend's names).
const LISTS: &[ListChoices] = &[
    (
        "axis-sensitivity",
        "shape",
        &[("center", "Center"), ("one-end", "One end")],
    ),
    (
        "double-tap",
        "activate_on",
        &[("exclusive", "exclusive"), ("combined", "combined")],
    ),
    (
        "tempo",
        "activate_on",
        &[("press", "press"), ("release", "release")],
    ),
    (
        "pause-resume",
        "operation",
        &[
            ("Pause", "Pause"),
            ("Resume", "Resume"),
            ("Toggle", "Toggle"),
        ],
    ),
    (
        "wait",
        "repeat_mode",
        &[("hold", "Hold"), ("count", "Count"), ("toggle", "Toggle")],
    ),
    (
        "hat-buttons",
        "button_count",
        &[("4", "4-way"), ("8", "8-way")],
    ),
    (
        "map-to-mouse",
        "mode",
        &[("Button", "Button"), ("Motion", "Motion")],
    ),
    (
        "change-mode",
        "change_type",
        &[
            ("Switch", "Switch"),
            ("Cycle", "Cycle"),
            ("Previous", "Previous"),
            ("Unwind", "Unwind"),
            ("Temporary", "Temporary"),
        ],
    ),
];

/// The table field of a kind's key.
pub(super) fn field_of(tag: &str, key: &str) -> Option<&'static fields::Field> {
    let name = FIELD_OF
        .iter()
        .find(|(t, k, _)| *t == tag && *k == key)
        .map_or(key, |(_, _, f)| *f);
    fields::fields_of(tag)?.iter().find(|f| f.field == name)
}

/// A Response Curve's curve type is its own backend's, not a table field: read from `curve-type`.
fn is_curve_type(tag: &str, key: &str) -> bool {
    tag == "response-curve" && key == "curve_type"
}

/// One field's value as the draft or element holds it (its default when the property is missing).
pub(super) fn read(tag: &str, key: &str, action: &Element) -> Option<Value> {
    if is_curve_type(tag, key) {
        return read_string(action, "curve-type").map(|s| json!(s.trim()));
    }
    let field = field_of(tag, key)?;
    fields::read(tag, action, &[], &[field.field.to_owned()])
        .ok()?
        .remove(field.field)
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The form's list of a kind's List value (stored, words).
pub(super) fn list_of(tag: &str, key: &str) -> Vec<(Value, String)> {
    if tag == "merge-axis" && key == "operation" {
        // Merge Axis writes its operation by the shown name (`merge_axis::simple_write`).
        return merge_axis::OPERATIONS
            .iter()
            .map(|(_, name)| (json!(name), (*name).to_owned()))
            .collect();
    }
    if is_curve_type(tag, key) {
        // The file writes the form's name without its spaces ("CubicSpline", `curve::Kind::name`).
        return [
            curve::Kind::PiecewiseLinear,
            curve::Kind::CubicSpline,
            curve::Kind::CubicBezierSpline,
        ]
        .into_iter()
        .map(|kind| (json!(kind.name().replace(' ', "")), kind.name().to_owned()))
        .collect();
    }
    if tag == "map-to-mouse" && key == "button" {
        return fields::MOUSE_BUTTON_VALUES
            .iter()
            .map(|(_, name)| (json!(name), (*name).to_owned()))
            .collect();
    }
    let int = field_of(tag, key).is_some_and(|f| f.kind == Kind::Int);
    LISTS
        .iter()
        .find(|(t, k, _)| *t == tag && *k == key)
        .map(|(_, _, list)| {
            list.iter()
                .map(|(stored, words)| {
                    let value = match (int, stored.parse::<i64>()) {
                        (true, Ok(n)) => json!(n),
                        _ => json!(stored),
                    };
                    (value, (*words).to_owned())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The words of a List value now: its row's words, else the stored text.
pub(super) fn list_text(tag: &str, key: &str, now: &Value) -> String {
    let stored = text_of(now);
    if tag == "merge-axis" && key == "operation" {
        if let Some((_, name)) = merge_axis::OPERATIONS.iter().find(|(s, _)| *s == stored) {
            return (*name).to_owned();
        }
    }
    list_of(tag, key)
        .into_iter()
        .find(|(value, _)| text_of(value).eq_ignore_ascii_case(&stored))
        .map_or(stored, |(_, words)| words)
}

/// A number as the field stores it: a whole number for an `int` field.
pub(super) fn number_json(tag: &str, key: &str, n: f64) -> Value {
    if field_of(tag, key).is_some_and(|f| f.kind == Kind::Int) {
        // The form's spin box holds whole numbers; the range keeps it inside i64.
        json!(n.round() as i64)
    } else {
        json!(n)
    }
}

/// A value not shown in the element's present state (16 S67: only what applies now).
fn applies(tag: &str, key: &str, action: &Element) -> bool {
    let now = |k: &str| {
        read(tag, k, action)
            .map(|v| text_of(&v))
            .unwrap_or_default()
    };
    match (tag, key) {
        ("wait", "repeat_count") => now("repeat_mode") == "count",
        ("map-to-mouse", "button") => now("mode") == "Button",
        ("map-to-mouse", "speeds") => now("mode") != "Button",
        // The direction a button moves the pointer in, Motion only (the form's own rule).
        ("map-to-mouse", "direction") => now("mode") != "Button",
        _ => true,
    }
}

/// A Card's summary: the row chips' words where the kind has them, Macro's step count, else nothing (contract 3.2).
fn card_text(action: &Element, key: &str, facts: &ValueFacts) -> String {
    let tag = action.attribute("type").unwrap_or_default();
    let words = match (tag, key) {
        ("map-to-keyboard", _) | ("load-profile", _) | ("play-sound", "file") => {
            action_destination(facts.usage(), action, JOINER)
        }
        ("macro", "steps") => match action
            .elements()
            .filter(|e| e.tag == "macro-action")
            .count()
        {
            1 => "1 step".to_owned(),
            n => format!("{n} steps"),
        },
        // Response Curve's curve type is a Card (its points change with it) whose words contract 3.2 names on the
        // line ("Cubic Spline"): the stored type's words from its list, as the List showed them.
        ("response-curve", "curve_type") => read(tag, key, action)
            .map(|now| list_text(tag, key, &now))
            .unwrap_or_default(),
        _ => String::new(),
    };
    // No label: a Card with no words of its own is not on the line (contract 3.2 names none; it is reached by Tab, F2
    // or the settings window).
    words
}

/// One table value's segment; None when it isn't shown now.
pub(super) fn segment(value: &BoxValue, action: &Element, facts: &ValueFacts) -> Option<Seg> {
    let tag = action.attribute("type").unwrap_or_default();
    if !applies(tag, value.key, action) {
        return None;
    }
    let text = match value.editor {
        ValueEditor::Card => card_text(action, value.key, facts),
        ValueEditor::Number { .. } => {
            let now = read(tag, value.key, action).or_else(|| unstored_default(tag, value.key))?;
            number_text(&on_the_line(tag, value.key, value.editor), now.as_f64()?)
        }
        ValueEditor::List => list_text(tag, value.key, &read(tag, value.key, action)?),
        ValueEditor::Text => text_of(&read(tag, value.key, action)?),
    };
    (!text.is_empty()).then(|| Seg::of(value, text))
}

/// A Number as the box's line writes it (contract 3.2's rows): fewer decimals than the form's spin box ("Threshold
/// 0.05", "Inner 0.05 · Outer 0.95", "Split at 0.00", "1.0 s") and Chain's steps as "3 steps". The form's own
/// decimals and units stay the editor's (`the_numbers_are_their_forms_own`).
pub(super) fn on_the_line(tag: &str, key: &str, editor: ValueEditor) -> ValueEditor {
    let ValueEditor::Number {
        step,
        min,
        max,
        scale,
        ..
    } = editor
    else {
        return editor;
    };
    let (decimals, unit) = match (tag, key) {
        ("axis-delta", "threshold")
        | ("dual-axis-deadzone", "inner_deadzone" | "outer_deadzone")
        | ("split-axis", "split_value") => (2, ""),
        ("chain", "timeout") => (1, " s"),
        ("chain", "steps") => (0, " steps"),
        _ => return editor,
    };
    ValueEditor::Number {
        step,
        min,
        max,
        decimals,
        scale,
        unit,
    }
}

/// A number the form shows while the file stores none (the box shows it too, contract 3.2): Smart Toggle's delay,
/// the form's own 0.5 s. Only for drawing; nothing is written.
fn unstored_default(tag: &str, key: &str) -> Option<Value> {
    match (tag, key) {
        ("smart-toggle", "delay") => Some(json!(0.5)),
        _ => None,
    }
}

pub(super) fn segments(values: &[BoxValue], action: &Element, facts: &ValueFacts) -> Vec<Seg> {
    let tag = action.attribute("type").unwrap_or_default();
    values
        .iter()
        .filter_map(|v| segment(v, action, facts))
        .map(
            |mut seg| match (tag, seg.parts.first().and_then(|p| p.key)) {
                // The lead's words in front of a number (contract 3.2's rows): "one memory · 0.50 s", "Threshold 0.05",
                // "Split at 0.00", "Inner 0.05 · Outer 0.95".
                ("smart-toggle", Some("delay")) => seg.after(format!("one memory{JOINER}")),
                ("axis-delta", Some("threshold")) => seg.after("Threshold "),
                ("split-axis", Some("split_value")) => seg.after("Split at "),
                ("dual-axis-deadzone", Some("inner_deadzone")) => seg.after("Inner "),
                ("dual-axis-deadzone", Some("outer_deadzone")) => {
                    seg.after(format!("{JOINER}Outer "))
                }
                // "3 steps · 1.0 s" (the unit is " steps"): one is "1 step".
                ("chain", Some("steps")) => {
                    if seg.parts[0].text == "1 steps" {
                        seg.parts[0].text = "1 step".to_owned();
                    }
                    seg
                }
                _ => seg,
            },
        )
        .collect()
}

/// The form's list of a table List value, the draft's value ticked.
pub(super) fn choices(cx: &CallCx<'_>, value: &BoxValue) -> Result<Vec<Choice>, EditorError> {
    let tag = cx.record.tag.clone();
    let now = cx.with_settings(|_, a| Ok(read(&tag, value.key, a)))?;
    let now = list_text(&tag, value.key, &now.unwrap_or(Value::Null));
    Ok(list_of(&tag, value.key)
        .into_iter()
        .map(|(v, words)| {
            let ticked = words == now;
            Choice::normal(v, words, ticked)
        })
        .collect())
}

/// One table value into the draft through the form's own write (`simple_write`); Hat as Buttons' count through its
/// own call (fewer directions are asked first by the flow editor, 16 S23).
pub(super) fn write(
    backend: &RustEditorBackend,
    cx: &CallCx<'_>,
    value: &BoxValue,
    to: &Value,
) -> Result<(), EditorError> {
    let tag = cx.record.tag.as_str();
    if tag == "hat-buttons" && value.key == "button_count" {
        let count = to
            .as_i64()
            .or_else(|| to.as_str().and_then(|s| s.parse().ok()))
            .ok_or_else(|| EditorError::BadValue(format!("{to} is not a button count")))?;
        return hat_set_button_count(cx, count).map(|_| ());
    }
    if is_curve_type(tag, value.key) {
        // A known gap (map fragment s2-edit-values, 10): the points change with the type, which only the curve
        // editor's own write does; the box's list shows the three and the settings window changes it.
        return Err(EditorError::Refused(
            "Change the curve type in the box's settings: its points change with it.".to_owned(),
        ));
    }
    let field = field_of(tag, value.key).ok_or_else(|| {
        EditorError::NoSuchPart(format!("'{tag}' has no field for '{}'", value.key))
    })?;
    let to = match (value.editor, to) {
        (ValueEditor::Number { .. }, Value::Number(n)) => {
            number_json(tag, value.key, n.as_f64().unwrap_or_default())
        }
        // A list of the form's own fixed rows; a list made at run time (a vJoy device's outputs, OSC's
        // targets) was checked against its own choices by its family's write before this one.
        (ValueEditor::List, _)
            if !list_of(tag, value.key).is_empty()
                && !list_of(tag, value.key).iter().any(|(v, _)| v == to) =>
        {
            return Err(EditorError::BadValue(format!(
                "{to} is not one of '{}'",
                value.label
            )));
        }
        _ => to.clone(),
    };
    let mut values = Map::new();
    values.insert(field.field.to_owned(), to);
    backend.simple_write(cx.record.handle, &values).map(|_| ())
}
