// SPDX-License-Identifier: GPL-3.0-only

//! `send-osc`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/send_osc/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).
//!
//! `refresh_target_name` (on load and again in `_to_xml`) takes the target's current name
//! from the OSC file through `WriteEnv::osc_target_name` when the target is still listed.

use gremlin_core::action_write::{
    action_node, float_prop, push_all, read_action_id, read_float_or, read_string_or, string_prop,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;
use gremlin_core::pyjson;
use serde_json::Value;

use gremlin_core::json_value::truthy;
use gremlin_core::py_repr::value_str as py_str;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

const VALUE_TYPES: [&str; 5] = ["auto", "int", "float", "bool", "text"];

/// `clean_values` then `json.dumps(values)`.
fn values_text(raw: &str) -> String {
    let parsed = pyjson::parse(raw).unwrap_or(Value::Null);
    let mut parts: Vec<String> = Vec::new();
    for entry in parsed.as_array().map(Vec::as_slice).unwrap_or_default() {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let source = match entry.get("source") {
            Some(Value::String(s)) if s == "input" => "input",
            _ => "fixed",
        };
        let kind = match entry.get("type") {
            Some(v) if truthy(v) => py_str(v),
            _ => "auto".to_owned(),
        };
        let kind = if VALUE_TYPES.contains(&kind.as_str()) {
            kind
        } else {
            "auto".to_owned()
        };
        let value = match entry.get("value") {
            None | Some(Value::Null) => String::new(),
            Some(v) => py_str(v),
        };
        let mut text = String::from("{\"source\": ");
        pyjson::write_string(source, &mut text);
        text.push_str(", \"value\": ");
        pyjson::write_string(&value, &mut text);
        text.push_str(", \"type\": ");
        pyjson::write_string(&kind, &mut text);
        text.push('}');
        parts.push(text);
    }
    format!("[{}]", parts.join(", "))
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let target = read_string_or(action, "target", "reply")?;
    let mut target_name = read_string_or(action, "target-name", "")?;
    if target != "reply" {
        if let Some(name) = ctx.env.osc_target_name(&target) {
            target_name = name;
        }
    }
    let address = read_string_or(action, "address", "")?;
    let raw = read_string_or(action, "values", "[]")?;
    let raw = if raw.is_empty() { "[]" } else { raw.as_str() };
    let input_min = read_float_or(action, "input-min", 0.0)?;
    let input_max = read_float_or(action, "input-max", 1.0)?;
    let mut node = action_node("send-osc", &id);
    push_all(
        &mut node,
        [
            string_prop("target", &target),
            string_prop("target-name", &target_name),
            string_prop("address", &address),
            string_prop("values", &values_text(raw)),
            float_prop("input-min", input_min),
            float_prop("input-max", input_max),
        ],
    );
    Some(node)
}
