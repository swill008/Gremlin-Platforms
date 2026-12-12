// SPDX-License-Identifier: GPL-3.0-only

//! `map-to-logical-device`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/map_to_logical_device/__init__.py), for the `.gmap` wires
//! (RUST-GMAP-DIFFS).
//!
//! `resolve_logical_reference` asks the Logical Device through `WriteEnv`: a uid wins (the
//! control's current type and number; a uid it lacks keeps the saved ones), no uid looks
//! the saved type and number up, and a control not found has no uid.

use gremlin_core::action_write::{
    action_node, bool_prop, float_prop, int_prop, property_node, push_all, read_action_id,
    read_bool, read_float, read_int, read_string_or, read_text_of, string_prop, PyInt,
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
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let saved_number = read_int(action, "logical-input-id")?;
    let saved_kind = input_type(&read_text_of(
        action,
        "logical-input-type",
        &["input_type"],
    )?)?;
    let saved_uid = read_string_or(action, "logical-input-uid", "")?;
    let looked_up = saved_number.as_i64();
    let (kind, number, uid) = if !saved_uid.is_empty() {
        match ctx.env.logical_identifier_of_uid(&saved_uid) {
            Some((kind, number)) => (kind, PyInt::from_i64(number), saved_uid),
            None => (saved_kind.to_owned(), saved_number, saved_uid),
        }
    } else {
        match looked_up.and_then(|n| ctx.env.logical_uid_of(saved_kind, n)) {
            Some(uid) => (saved_kind.to_owned(), saved_number, uid),
            None => (saved_kind.to_owned(), saved_number, String::new()),
        }
    };
    let kind = kind.as_str();
    let mut node = action_node("map-to-logical-device", &id);
    push_all(
        &mut node,
        [
            int_prop("logical-input-id", &number),
            property_node("input_type", "logical-input-type", kind),
        ],
    );
    if !uid.is_empty() {
        node.children
            .push(Node::Element(string_prop("logical-input-uid", &uid)));
    }
    if kind == "axis" {
        let mode = axis_mode(&read_text_of(action, "axis-mode", &["axis_mode"])?)?;
        let scaling = read_float(action, "axis-scaling")?;
        push_all(
            &mut node,
            [
                property_node("axis_mode", "axis-mode", mode),
                float_prop("axis-scaling", scaling),
            ],
        );
    }
    if kind == "button" {
        push_all(
            &mut node,
            [bool_prop(
                "button-inverted",
                read_bool(action, "button-inverted")?,
            )],
        );
    }
    Some(node)
}
