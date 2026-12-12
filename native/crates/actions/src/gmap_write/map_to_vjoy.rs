// SPDX-License-Identifier: GPL-3.0-only

//! `map-to-vjoy`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/map_to_vjoy/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_node, bool_prop, float_prop, int_prop, property_node, push_all, read_action_id,
    read_bool, read_float, read_int, read_text_of,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// `InputType.to_enum(text.lower())` then `to_string`.
fn input_type(text: &str) -> Option<&'static str> {
    let key = gremlin_core::pytext::lower(text);
    [
        "axis",
        "button",
        "hat",
        "key",
        "mouse",
        "virtual-button",
        "invalid",
    ]
    .into_iter()
    .find(|t| *t == key)
}

/// `AxisMode.to_enum(text.lower())` then `to_string`.
fn axis_mode(text: &str) -> Option<&'static str> {
    let key = gremlin_core::pytext::lower(text);
    ["absolute", "relative"].into_iter().find(|t| *t == key)
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let device = read_int(action, "vjoy-device-id")?;
    let number = read_int(action, "vjoy-input-id")?;
    let kind = input_type(&read_text_of(action, "vjoy-input-type", &["input_type"])?)?;
    let mut tail: Vec<Element> = Vec::new();
    if kind == "axis" {
        let mode = axis_mode(&read_text_of(action, "axis-mode", &["axis_mode"])?)?;
        let scaling = read_float(action, "axis-scaling")?;
        tail.push(property_node("axis_mode", "axis-mode", mode));
        tail.push(float_prop("axis-scaling", scaling));
    }
    if kind == "button" {
        tail.push(bool_prop(
            "button-inverted",
            read_bool(action, "button-inverted")?,
        ));
    }
    let mut node = action_node("map-to-vjoy", &id);
    push_all(
        &mut node,
        [
            int_prop("vjoy-device-id", &device),
            int_prop("vjoy-input-id", &number),
            property_node("input_type", "vjoy-input-type", kind),
        ],
    );
    for p in tail {
        node.children.push(Node::Element(p));
    }
    Some(node)
}
