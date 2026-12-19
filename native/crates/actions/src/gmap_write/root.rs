// SPDX-License-Identifier: GPL-3.0-only

//! `root`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/root/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_ids_node, action_node, read_action_id, read_action_ids, read_string_or, string_prop,
};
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

/// The root's one extra property: which command of which program plugin this binding is
/// (`<plugin id>:<command id>`, 15-plugins S10). Neutral data; Python's root has no such
/// property and drops it, so the export, the Device Library's Copy and its configurations
/// would lose the link unless the writer carries it. A value that is not a string, or an
/// empty one, is not written.
const PLUGIN_COMMAND: &str = "plugin-command";

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action. On purpose different from Python:
/// the `plugin-command` property is kept (written after `actions`, before the label).
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let ids = children(action, ctx)?;
    let mut node = action_node("root", &id);
    node.children
        .push(Node::Element(action_ids_node("actions", &ids)));
    let link = read_string_or(action, PLUGIN_COMMAND, "").unwrap_or_default();
    if !link.is_empty() {
        node.children
            .push(Node::Element(string_prop(PLUGIN_COMMAND, &link)));
    }
    Some(node)
}
