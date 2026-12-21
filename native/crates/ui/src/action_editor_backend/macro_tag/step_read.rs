// SPDX-License-Identifier: GPL-3.0-only

//! Macro: reading a step's XML as the Python step object's attributes.

use super::*;

// ---- the steps' XML ------------------------------------------------------------------------

/// A step read from its element: Python's step object (its tag and `_fields`), or the
/// step kept as saved (tag "unreadable", the problem).
pub(super) fn is_step(e: &Element) -> bool {
    e.tag == "macro-action"
}

pub(super) fn step_positions(action: &Element) -> Vec<usize> {
    action
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, Node::Element(e) if is_step(e)))
        .map(|(i, _)| i)
        .collect()
}

pub(super) fn step_at(action: &Element, place: usize) -> Option<&Element> {
    let at = *step_positions(action).get(place)?;
    match &action.children[at] {
        Node::Element(e) => Some(e),
        Node::Text(_) => None,
    }
}

/// Python's `str(GremlinError)` of an error of `util.read_property`: the message's `repr`.
pub(super) fn py_text(e: gremlin_core::error::GremlinError) -> String {
    gremlin_core::py_repr::str_repr(&e.to_string())
}

/// `util.read_property` (the shared reader, with its texts).
pub(super) fn text_prop(e: &Element, name: &str, kind: &str) -> Result<String, String> {
    gremlin_actions::props::read_named(e, name, kind).map_err(py_text)
}

pub(super) fn int_prop(e: &Element, name: &str) -> Result<i64, String> {
    gremlin_actions::props::read_int(e, name).map_err(py_text)
}

pub(super) fn float_prop(e: &Element, name: &str) -> Result<f64, String> {
    gremlin_actions::props::read_float(e, name).map_err(py_text)
}

pub(super) fn bool_prop(e: &Element, name: &str) -> Result<bool, String> {
    gremlin_actions::props::read_bool(e, name).map_err(py_text)
}

pub(super) fn enum_prop(
    e: &Element,
    name: &str,
    kind: &str,
    table: &[&str],
) -> Result<String, String> {
    let text = gremlin_core::pytext::lower(&text_prop(e, name, kind)?);
    if table.contains(&text.as_str()) {
        Ok(text)
    } else {
        Err(gremlin_core::py_repr::str_repr("Invalid type in lookup"))
    }
}

/// The `value` (and `axis-mode`) of a step by its input type, as Python's `from_xml` reads
/// them: a type with no value keeps `create()`'s `True`; the axis mode of a button or hat
/// step is the one the editor last set (kept in the element, Python kept it in the object).
pub(super) fn read_value(e: &Element, input_type: &str, f: &mut StepFields) -> Result<(), String> {
    let mode_name = |e: &Element| enum_prop(e, "axis-mode", "axis_mode", &["absolute", "relative"]);
    // A step that isn't an axis step has an axis mode only when the editor set one
    // (`value_props`): it is read only then, since the shared reader logs a missing property
    // (FC-ACTIONS F4: a vJoy button step logged "A property named 'axis-mode' is missing.").
    let kept_mode = |e: &Element| match first_property(e, "axis-mode") {
        Some(_) => mode_name(e).unwrap_or_else(|_| "absolute".to_owned()),
        None => "absolute".to_owned(),
    };
    let (value, mode) = match input_type {
        "axis" => (num(float_prop(e, "value")?), mode_name(e)?),
        "button" => (json!(bool_prop(e, "value")?), kept_mode(e)),
        "hat" => (
            json!({ "hat": enum_prop(e, "value", "hat_direction", &HAT_DIRECTIONS)? }),
            kept_mode(e),
        ),
        _ => (json!(true), kept_mode(e)),
    };
    f.insert("value".into(), value);
    f.insert("axis_mode".into(), json!(mode));
    Ok(())
}

/// A step's Python attributes (`_fields`) from its element; Err: Python could not read it
/// (the error text).
pub(super) fn read_known(
    e: &Element,
    tag: &str,
    world: &dyn MacroWorld,
) -> Result<StepFields, String> {
    let unfinished = e.attribute("unfinished") == Some("true");
    let mut f = StepFields::new();
    match tag {
        "joystick" => {
            let guid = text_prop(e, "device-guid", "uuid")?;
            let guid = py_uuid(&guid).ok_or("badly formed hexadecimal UUID string")?;
            let t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            f.insert("device_guid".into(), json!(guid));
            f.insert("input_type".into(), json!(t));
            f.insert("input_id".into(), json!(int_prop(e, "input-id")?));
            read_value(e, &t, &mut f)?;
        }
        "key" => {
            let key = if unfinished && first_property(e, "scan-code").is_none() {
                Value::Null
            } else {
                let scan = int_prop(e, "scan-code")?;
                let ext = bool_prop(e, "is-extended")?;
                let scan = u32::try_from(scan).map_err(|_| "Invalid scan code".to_owned())?;
                let name = world.key(scan, ext)?;
                json!([name, scan, ext])
            };
            f.insert("key".into(), key);
            f.insert("is_pressed".into(), json!(bool_prop(e, "is-pressed")?));
        }
        "logical-device" => {
            let mut t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            let mut id = if unfinished && first_property(e, "input-id").is_none() {
                None
            } else {
                Some(int_prop(e, "input-id")?)
            };
            let saved = e.attribute("uid").filter(|u| !u.is_empty());
            let uid = match saved {
                Some(uid) => {
                    if let Some((nt, ni)) = world.logical_ident(uid) {
                        t = nt;
                        id = Some(ni);
                    }
                    Some(uid.to_owned())
                }
                None => id.and_then(|n| world.logical_uid(&t, n)),
            };
            f.insert("_input_type".into(), json!(t));
            f.insert("_input_id".into(), id.map_or(Value::Null, |i| json!(i)));
            f.insert("_uid".into(), uid.map_or(Value::Null, |u| json!(u)));
            read_value(e, &t, &mut f)?;
        }
        "osc" => {
            let uid = e.attribute("uid").filter(|u| !u.is_empty());
            let t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            let value = if t == "axis" {
                num(float_prop(e, "value")?)
            } else {
                json!(bool_prop(e, "value")?)
            };
            f.insert("uid".into(), uid.map_or(Value::Null, |u| json!(u)));
            f.insert("input_type".into(), json!(t));
            f.insert("value".into(), value);
        }
        "mouse-button" => {
            let button = text_prop(e, "button", "string")?;
            if !MOUSE_BUTTONS.contains(&button.as_str()) {
                return Err(gremlin_core::py_repr::str_repr("Invalid type in lookup"));
            }
            f.insert("button".into(), json!(button));
            f.insert("is_pressed".into(), json!(bool_prop(e, "is-pressed")?));
        }
        "mouse-motion" => {
            f.insert("dx".into(), json!(int_prop(e, "dx")?));
            f.insert("dy".into(), json!(int_prop(e, "dy")?));
        }
        "pause" => {
            f.insert("duration".into(), num(float_prop(e, "duration")?));
        }
        "vjoy" => {
            let vjoy = int_prop(e, "vjoy-id")?;
            let t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            f.insert("vjoy_id".into(), json!(vjoy));
            f.insert("input_type".into(), json!(t));
            f.insert("input_id".into(), json!(int_prop(e, "input-id")?));
            read_value(e, &t, &mut f)?;
        }
        _ => return Err(format!("no step type {tag}")),
    }
    Ok(f)
}

/// The step as the editor reads it: (tag, fields).
pub(super) fn step_fields(e: &Element, world: &dyn MacroWorld) -> (String, StepFields) {
    let tag = e.attribute("type").unwrap_or_default();
    let problem = if KNOWN_STEPS.contains(&tag) {
        match read_known(e, tag, world) {
            Ok(f) => return (tag.to_owned(), f),
            Err(err) => {
                format!("This {tag} step can't be read ({err}). The program kept it as it was, and it does nothing.")
            }
        }
    } else {
        format!("Unknown step type '{tag}'. The program kept it as it was, and it does nothing.")
    };
    let mut f = StepFields::new();
    f.insert("problem".into(), json!(problem));
    ("unreadable".to_owned(), f)
}
