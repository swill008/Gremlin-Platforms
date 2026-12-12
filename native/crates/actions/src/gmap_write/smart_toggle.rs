// SPDX-License-Identifier: GPL-3.0-only

//! `smart-toggle`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/smart_toggle/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_ids_node, action_node, float_prop, read_action_id, read_float,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let ids = super::root::children(action, ctx)?;
    let delay = read_float(action, "delay")?;
    let mut node = action_node("smart-toggle", &id);
    node.children
        .push(Node::Element(action_ids_node("actions", &ids)));
    node.children
        .push(Node::Element(float_prop("delay", delay)));
    Some(node)
}
