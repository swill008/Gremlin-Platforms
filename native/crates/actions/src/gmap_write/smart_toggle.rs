// SPDX-License-Identifier: GPL-3.0-only

//! `smart-toggle`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{action_node, float_prop, read_action_id, read_float};
use gremlin_core::flow::xml::with_settings;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written. The box's place and connections (16 S97) are
/// kept as they are: they are not settings.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let delay = read_float(action, "delay")?;
    let mut node = action_node("smart-toggle", &id);
    node.children
        .push(Node::Element(float_prop("delay", delay)));
    let mut written = with_settings(action, &node);
    written.attributes = node.attributes;
    Some(written)
}
