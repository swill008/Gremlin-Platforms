// SPDX-License-Identifier: GPL-3.0-only

//! `split-axis`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/split_axis/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{self, action_ids_node, action_node, push_all};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// `read_action_ids(node.find(name))` then `library.get_action` of each: None when the
/// list is missing, an id is bad or the library has no such action.
fn child_ids(action: &Element, name: &str, ctx: &WriteCtx<'_>) -> Option<Vec<String>> {
    let list = action.elements().find(|e| e.tag == name)?;
    let ids = action_write::read_action_ids(list)?;
    ids.iter().all(|id| (ctx.has_action)(id)).then_some(ids)
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = action_write::read_action_id(action)?;
    let lower = child_ids(action, "lower-actions", ctx)?;
    let upper = child_ids(action, "upper-actions", ctx)?;
    let split = action_write::read_float(action, "split-value")?;
    let mut node = action_node("split-axis", &id);
    push_all(&mut node, [action_write::float_prop("split-value", split)]);
    node.children
        .push(Node::Element(action_ids_node("lower-actions", &lower)));
    node.children
        .push(Node::Element(action_ids_node("upper-actions", &upper)));
    Some(node)
}
