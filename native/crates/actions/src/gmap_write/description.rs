// SPDX-License-Identifier: GPL-3.0-only

//! `description`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/description/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::*;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let mut node = action_node("description", &id);
    let text = read_string(action, "description")?;
    push_all(&mut node, [string_prop("description", &text)]);
    Some(node)
}
