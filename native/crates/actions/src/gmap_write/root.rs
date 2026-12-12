// SPDX-License-Identifier: GPL-3.0-only

//! `root`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/root/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{action_ids_node, action_node, read_action_id, read_action_ids};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The ids of the first `<actions>` child, each of which the library must hold
/// (`library.get_action`); None: Python raises.
pub(super) fn children(action: &Element, ctx: &WriteCtx<'_>) -> Option<Vec<String>> {
    let ids = read_action_ids(action.child("actions")?)?;
    ids.iter().all(|id| (ctx.has_action)(id)).then_some(ids)
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let ids = children(action, ctx)?;
    let mut node = action_node("root", &id);
    node.children
        .push(Node::Element(action_ids_node("actions", &ids)));
    Some(node)
}
