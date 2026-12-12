// SPDX-License-Identifier: GPL-3.0-only

//! `double-tap`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/double_tap/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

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
    let single = child_ids(action, "single-actions", ctx)?;
    let double = child_ids(action, "double-actions", ctx)?;
    let threshold = action_write::read_float(action, "threshold")?;
    let activate_on = action_write::read_string(action, "activate-on")?;
    if !["exclusive", "combined"].contains(&activate_on.as_str()) {
        return None;
    }
    let mut node = action_node("double-tap", &id);
    node.children
        .push(Node::Element(action_ids_node("single-actions", &single)));
    node.children
        .push(Node::Element(action_ids_node("double-actions", &double)));
    push_all(
        &mut node,
        [
            action_write::float_prop("threshold", threshold),
            action_write::string_prop("activate-on", &activate_on),
        ],
    );
    Some(node)
}
