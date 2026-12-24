// SPDX-License-Identifier: GPL-3.0-only

//! `hat-buttons`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{action_node, int_prop, read_action_id, read_int, PyInt};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written. Each direction is a point that holds
/// connections: only `button-count` is written here.
pub(super) fn write(action: &Element, _: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let count = read_int(action, "button-count")?;
    if !matches!(count.as_i64()?, 4 | 8) {
        return None;
    }
    let mut node = action_node("hat-buttons", &id);
    node.children.push(Node::Element(int_prop(
        "button-count",
        &PyInt::from_i64(count.as_i64()?),
    )));
    Some(node)
}
