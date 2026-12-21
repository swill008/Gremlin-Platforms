// SPDX-License-Identifier: GPL-3.0-only

//! Send OSC's own backend calls (`action_plugins/send_osc/model.py`): the action's fields
//! as `_from_xml` reads them (`osc_state`), the targets of the OSC device file
//! (`osc_targets`), why the action can't send (`osc_cant_send`) and writing what the
//! editor's rule changed (`osc_write`). Nothing is sent: the targets and the can't-send
//! text come from [`OscWorld`].
//!
//! The two notices the editor follows while open (OSC Setup renaming a target, OSC output on
//! or off; Python's `init`) are the Qt model's own connections, not backend calls.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use gremlin_core::action_write::{read_float_or, read_string_or};
use gremlin_core::osc_files::VALUE_TYPES;
use gremlin_core::profile_xml::{py_float, Element};
use gremlin_core::py_repr::value_str;
use gremlin_core::pyjson::{self, Style};

use crate::action_editor_host::PyError;

use super::fields::set_property;
use super::rest_world::{action_of, py_float_of};
use super::{gremlin_py_error, CallCx, RustEditorBackend, TagCalls};

/// One target of the OSC device file as the editor shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscTarget {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: String,
}

/// What Send OSC reads from outside the profile.
pub trait OscWorld: Send + Sync {
    /// `_targets()`: the OSC device file's targets (none when it can't be read).
    fn targets(&self) -> Vec<OscTarget>;
    /// `output.osc_cant_send_text(target, name=name) or ""`.
    fn cant_send_text(&self, target: &str, name: &str) -> String;
}

/// The id of "reply to the last sender" (`osc_output.REPLY`).
const REPLY: &str = "reply";

/// Send OSC's calls.
pub struct SendOscCalls {
    world: Arc<dyn OscWorld>,
}

/// Registers Send OSC's calls (`register_tag`).
pub fn register(backend: &RustEditorBackend, world: Arc<dyn OscWorld>) {
    backend.register_tag("send-osc", Arc::new(SendOscCalls { world }));
}

/// The action's data as Python holds it.
struct Data {
    target: String,
    target_name: String,
    address: String,
    values: Vec<Value>,
    input_min: f64,
    input_max: f64,
}

fn unreadable(name: &str) -> PyError {
    gremlin_py_error("ProfileError", &format!("Property '{name}' can't be read"))
}

/// `clean_values`: each entry a dict, its source, value text and type made valid.
fn clean_values(raw: &Value) -> Vec<Value> {
    let truthy = |v: &Value| match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        Value::Bool(true) => true,
    };
    let mut out = Vec::new();
    for entry in raw.as_array().map(Vec::as_slice).unwrap_or_default() {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let source = if entry.get("source").and_then(Value::as_str) == Some("input") {
            "input"
        } else {
            "fixed"
        };
        let kind = match entry.get("type") {
            Some(v) if truthy(v) => value_str(v),
            _ => "auto".to_owned(),
        };
        let kind = if VALUE_TYPES.contains(&kind.as_str()) {
            kind
        } else {
            "auto".to_owned()
        };
        let value = match entry.get("value") {
            None | Some(Value::Null) => String::new(),
            Some(v) => value_str(v),
        };
        let mut item = Map::new();
        item.insert("source".into(), json!(source));
        item.insert("value".into(), json!(value));
        item.insert("type".into(), json!(kind));
        out.push(Value::Object(item));
    }
    out
}

fn read_data(action: &Element) -> Result<Data, PyError> {
    let target = read_string_or(action, "target", REPLY).ok_or_else(|| unreadable("target"))?;
    let target_name =
        read_string_or(action, "target-name", "").ok_or_else(|| unreadable("target-name"))?;
    let address = read_string_or(action, "address", "").ok_or_else(|| unreadable("address"))?;
    let raw = read_string_or(action, "values", "[]").ok_or_else(|| unreadable("values"))?;
    let raw = if raw.is_empty() { "[]" } else { raw.as_str() };
    let parsed = pyjson::parse(raw).unwrap_or(Value::Null);
    let input_min =
        read_float_or(action, "input-min", 0.0).ok_or_else(|| unreadable("input-min"))?;
    let input_max =
        read_float_or(action, "input-max", 1.0).ok_or_else(|| unreadable("input-max"))?;
    Ok(Data {
        target,
        target_name,
        address,
        values: clean_values(&parsed),
        input_min,
        input_max,
    })
}

fn write_data(action: &mut Element, d: &Data) {
    set_property(action, "target", "string", &d.target);
    set_property(action, "target-name", "string", &d.target_name);
    set_property(action, "address", "string", &d.address);
    let values = pyjson::dumps(&Value::Array(d.values.clone()), &Style::DEFAULT);
    set_property(action, "values", "string", &values);
    set_property(action, "input-min", "float", &py_float(d.input_min));
    set_property(action, "input-max", "float", &py_float(d.input_max));
}

impl SendOscCalls {
    /// `refresh_target_name`: the target's current name when its id is still a target.
    fn refresh_target_name(d: &mut Data, targets: &[OscTarget]) {
        if d.target == REPLY {
            return;
        }
        if let Some(t) = targets.iter().find(|t| t.id == d.target) {
            if t.name != d.target_name {
                d.target_name = t.name.clone();
            }
        }
    }

    /// The assignments of `_write`, in Python's order; the error stops the rest.
    fn apply(
        d: &mut Data,
        changed: &Map<String, Value>,
        targets: &[OscTarget],
    ) -> Result<(), PyError> {
        if let Some(value) = changed.get("target") {
            let value = value_str(value);
            if value != d.target {
                d.target = value;
                d.target_name = String::new();
                Self::refresh_target_name(d, targets);
            }
        } else if let Some(value) = changed.get("target_name") {
            d.target_name = value_str(value);
        }
        if let Some(value) = changed.get("address") {
            d.address = value_str(value);
        }
        if let Some(value) = changed.get("values") {
            d.values = clean_values(value);
        }
        if let Some(value) = changed.get("input_min") {
            d.input_min = py_float_of(value)?;
        }
        if let Some(value) = changed.get("input_max") {
            d.input_max = py_float_of(value)?;
        }
        Ok(())
    }
}

impl TagCalls for SendOscCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        Some(match name {
            "osc_state" => cx.with_action(|m, id| {
                let d = read_data(action_of(m, id)?)?;
                Ok(json!({
                    "target": d.target,
                    "target_name": d.target_name,
                    "address": d.address,
                    "values": d.values,
                    "input_min": d.input_min,
                    "input_max": d.input_max,
                }))
            }),
            "osc_targets" => Ok(Value::Array(
                self.world
                    .targets()
                    .iter()
                    .map(|t| json!({"id": t.id, "name": t.name, "host": t.host, "port": t.port}))
                    .collect(),
            )),
            "osc_cant_send" => cx
                .with_action(|m, id| {
                    let d = read_data(action_of(m, id)?)?;
                    Ok((d.target, d.target_name))
                })
                .map(|(target, name)| json!(self.world.cant_send_text(&target, &name))),
            "osc_write" => {
                let changed = args
                    .first()
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                // The device file is read before the profile is (the world never calls the port).
                let targets = if changed.contains_key("target") {
                    self.world.targets()
                } else {
                    Vec::new()
                };
                cx.with_action(|m, id| {
                    let mut d = read_data(action_of(m, id)?)?;
                    let result = Self::apply(&mut d, &changed, &targets);
                    if !changed.is_empty() {
                        m.edit_action(id, |a| write_data(a, &d));
                    }
                    result.map(|()| Value::Null)
                })
            }
            _ => return None,
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    _backend: &super::RustEditorBackend,
    _handle: crate::action_editor_host::Handle,
    _name: &str,
    _args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::action_editor_host::PyError>> {
    None
}
