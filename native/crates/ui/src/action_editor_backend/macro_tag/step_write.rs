// SPDX-License-Identifier: GPL-3.0-only

//! Macro: writing a step's fields back as its XML element, and a new step as its kind's
//! `create()` makes it.

use super::*;

pub(super) fn property(kind: &str, name: &str, text: &str) -> Element {
    gremlin_core::action_write::property_node(kind, name, text)
}

pub(super) fn float_text(v: &Value) -> String {
    match v {
        Value::Number(n) => float_repr(n.as_f64().unwrap_or(0.0)),
        Value::Bool(b) => float_repr(f64::from(u8::from(*b))),
        _ => float_repr(0.0),
    }
}

pub(super) fn int_text(v: &Value) -> String {
    match v {
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| float_repr(n.as_f64().unwrap_or(0.0)), |i| i.to_string()),
        Value::Bool(b) => i64::from(*b).to_string(),
        _ => "0".to_owned(),
    }
}

pub(super) fn bool_text(v: &Value) -> &'static str {
    py_bool(truthy(v))
}

pub(super) fn hat_text(v: &Value) -> String {
    v.get("hat")
        .and_then(Value::as_str)
        .unwrap_or("center")
        .to_owned()
}

/// The value properties of a step by its input type (Python `to_xml`), plus the axis mode
/// of a step that isn't an axis step when it isn't the default.
pub(super) fn value_props(f: &StepFields, input_type: &str, out: &mut Vec<Element>) {
    let null = Value::Null;
    let value = f.get("value").unwrap_or(&null);
    let mode = f
        .get("axis_mode")
        .and_then(Value::as_str)
        .unwrap_or("absolute");
    match input_type {
        "axis" => {
            out.push(property("float", "value", &float_text(value)));
            out.push(property("axis_mode", "axis-mode", mode));
        }
        "button" => out.push(property("bool", "value", bool_text(value))),
        "hat" => out.push(property("hat_direction", "value", &hat_text(value))),
        _ => {}
    }
    if input_type != "axis" && mode != "absolute" {
        out.push(property("axis_mode", "axis-mode", mode));
    }
}

pub(super) fn text_field(f: &StepFields, name: &str) -> String {
    f.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The element of a step from its Python attributes (`to_xml`); `unfinished` steps are
/// marked.
pub(super) fn step_element(tag: &str, f: &StepFields) -> Element {
    let null = Value::Null;
    let get = |n: &str| f.get(n).unwrap_or(&null);
    let mut e = Element::new("macro-action");
    e.set_attribute("type", tag);
    let mut props = Vec::new();
    let mut unfinished = false;
    match tag {
        "joystick" => {
            let guid = text_field(f, "device_guid");
            unfinished = guid == ZERO_UUID;
            let t = text_field(f, "input_type");
            props.push(property("uuid", "device-guid", &guid));
            props.push(property("input_type", "input-type", &t));
            props.push(property("int", "input-id", &int_text(get("input_id"))));
            value_props(f, &t, &mut props);
        }
        "key" => {
            if let Some(key) = get("key").as_array() {
                props.push(property("int", "scan-code", &int_text(&key[1])));
                props.push(property("bool", "is-extended", bool_text(&key[2])));
            } else {
                unfinished = true;
            }
            props.push(property("bool", "is-pressed", bool_text(get("is_pressed"))));
        }
        "logical-device" => {
            let t = text_field(f, "_input_type");
            props.push(property("input_type", "input-type", &t));
            if get("_input_id").is_null() {
                unfinished = true;
            } else {
                props.push(property("int", "input-id", &int_text(get("_input_id"))));
            }
            if let Some(uid) = get("_uid").as_str().filter(|u| !u.is_empty()) {
                e.set_attribute("uid", uid);
            }
            value_props(f, &t, &mut props);
        }
        "osc" => {
            let t = text_field(f, "input_type");
            match get("uid").as_str().filter(|u| !u.is_empty()) {
                Some(uid) => e.set_attribute("uid", uid),
                None => unfinished = true,
            }
            props.push(property("input_type", "input-type", &t));
            props.push(if t == "axis" {
                property("float", "value", &float_text(get("value")))
            } else {
                property("bool", "value", bool_text(get("value")))
            });
        }
        "mouse-button" => {
            props.push(property("string", "button", &text_field(f, "button")));
            props.push(property("bool", "is-pressed", bool_text(get("is_pressed"))));
        }
        "mouse-motion" => {
            props.push(property("int", "dx", &int_text(get("dx"))));
            props.push(property("int", "dy", &int_text(get("dy"))));
        }
        "pause" => props.push(property("float", "duration", &float_text(get("duration")))),
        "vjoy" => {
            let t = text_field(f, "input_type");
            props.push(property("int", "vjoy-id", &int_text(get("vjoy_id"))));
            props.push(property("input_type", "input-type", &t));
            props.push(property("int", "input-id", &int_text(get("input_id"))));
            value_props(f, &t, &mut props);
        }
        _ => {}
    }
    if unfinished {
        e.set_attribute("unfinished", "true");
    }
    e.children = props.into_iter().map(Node::Element).collect();
    e
}

/// A new step as its kind's `create()` makes it (the world only for the two kinds that
/// start on an existing control).
pub(super) fn created(tag: &str, world: &dyn MacroWorld) -> Result<(StepFields, usize), PyError> {
    // The edits the constructor itself noted (a Logical Device step on a control sets its
    // number and uid after the first values: Python's `EditNoted` counted both).
    let mut noted = 0;
    let mut f = StepFields::new();
    let mut put = |k: &str, v: Value| {
        f.insert(k.to_owned(), v);
    };
    match tag {
        "joystick" => {
            put("device_guid", json!(ZERO_UUID));
            put("input_type", json!("button"));
            put("input_id", json!(0));
            put("value", json!(true));
            put("axis_mode", json!("absolute"));
        }
        "key" => {
            put("key", Value::Null);
            put("is_pressed", json!(true));
        }
        "logical-device" => match world.logical_first() {
            None => {
                put("_input_type", json!("button"));
                put("_input_id", Value::Null);
                put("_uid", Value::Null);
                put("value", json!(true));
                put("axis_mode", json!("absolute"));
            }
            Some((t, id, value)) => {
                let uid = world.logical_uid(&t, id);
                noted = 1 + usize::from(uid.is_some());
                put("_uid", uid.map_or(Value::Null, |u| json!(u)));
                put("_input_type", json!(t));
                put("_input_id", json!(id));
                put("value", value);
                put("axis_mode", json!("absolute"));
            }
        },
        "osc" => match world.osc_rows().into_iter().next() {
            None => {
                put("uid", Value::Null);
                put("input_type", json!("button"));
                put("value", json!(true));
            }
            Some((uid, _, t)) => {
                put("uid", json!(uid));
                if t == "axis" {
                    put("input_type", json!("axis"));
                    put("value", num(0.0));
                } else {
                    put("input_type", json!("button"));
                    put("value", json!(true));
                }
            }
        },
        "mouse-button" => {
            put("button", json!("Left"));
            put("is_pressed", json!(true));
        }
        "mouse-motion" => {
            put("dx", json!(0));
            put("dy", json!(0));
        }
        "pause" => put("duration", num(0.0)),
        "vjoy" => {
            put("vjoy_id", json!(1));
            put("input_type", json!("button"));
            put("input_id", json!(1));
            put("value", json!(true));
            put("axis_mode", json!("absolute"));
        }
        other => return Err(key_error(other)),
    }
    Ok((f, noted))
}

/// A field the editor sends back, as the step holds it (Python `_py_value`).
pub(super) fn py_value(
    name: &str,
    value: &Value,
    world: &dyn MacroWorld,
) -> Result<Value, PyError> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let lower = |what: &str| -> Result<String, PyError> {
        value
            .as_str()
            .map(gremlin_core::pytext::lower)
            .ok_or_else(|| {
                py_error(
                    "AttributeError",
                    format!("'{}' object has no attribute '{what}'", type_name(value)),
                )
            })
    };
    Ok(match name {
        "device_guid" => {
            let text = value.as_str().ok_or_else(|| {
                py_error(
                    "AttributeError",
                    format!("'{}' object has no attribute 'replace'", type_name(value)),
                )
            })?;
            json!(py_uuid(text)
                .ok_or_else(|| py_error("ValueError", "badly formed hexadecimal UUID string"))?)
        }
        "input_type" | "_input_type" => {
            let text = lower("lower")?;
            if !INPUT_TYPES.contains(&text.as_str()) {
                return Err(gremlin_error("Invalid type in lookup"));
            }
            json!(text)
        }
        "value" => match value.as_object() {
            Some(o) => {
                let hat = o.get("hat").ok_or_else(|| key_error("hat"))?;
                let text = hat
                    .as_str()
                    .map(gremlin_core::pytext::lower)
                    .filter(|t| HAT_DIRECTIONS.contains(&t.as_str()))
                    .ok_or_else(|| gremlin_error("Invalid HatDirection in lookup"))?;
                json!({ "hat": text })
            }
            None => value.clone(),
        },
        "axis_mode" => {
            let text = lower("lower")?;
            if text != "absolute" && text != "relative" {
                return Err(gremlin_error("Invalid AxisMode in lookup"));
            }
            json!(text)
        }
        "button" => {
            let ok = value.as_str().filter(|t| MOUSE_BUTTONS.contains(t));
            json!(ok.ok_or_else(|| gremlin_error("Invalid type in lookup"))?)
        }
        "key" => {
            let a = value.as_array();
            let scan = a
                .and_then(|a| a.get(1))
                .and_then(Value::as_i64)
                .ok_or_else(|| py_error("TypeError", "int() argument must be a number"))?;
            let ext = a.and_then(|a| a.get(2)).is_some_and(truthy);
            let scan = u32::try_from(scan)
                .map_err(|_| gremlin_py_error("KeyboardError", "Invalid scan code"))?;
            let name = world
                .key(scan, ext)
                .map_err(|text| gremlin_py_error("KeyboardError", &text))?;
            json!([name, scan, ext])
        }
        _ => value.clone(),
    })
}

/// Sets the fields in order, as `_set_fields` does; how many changed a value (the edits
/// Python's `EditNoted` assignments noted), and the error that stopped it.
pub(super) fn set_fields(
    f: &mut StepFields,
    new: &StepFields,
    world: &dyn MacroWorld,
) -> (usize, Option<PyError>) {
    let mut noted = 0;
    for (name, value) in new {
        let value = match py_value(name, value, world) {
            Ok(v) => v,
            Err(e) => return (noted, Some(e)),
        };
        // The first set of an attribute the step doesn't have notes no edit.
        if f.get(name).is_some_and(|old| !py_eq(old, &value)) {
            noted += 1;
        }
        f.insert(name.clone(), value);
    }
    (noted, None)
}
