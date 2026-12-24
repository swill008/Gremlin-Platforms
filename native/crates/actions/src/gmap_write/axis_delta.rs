// SPDX-License-Identifier: GPL-3.0-only

//! `axis-delta`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).
//! Its two points hold connections, not lists: only the settings are written here.

use gremlin_core::action_write::{self, action_node, push_all};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written.
pub(super) fn write(action: &Element, _: &WriteCtx<'_>) -> Option<Element> {
    let id = action_write::read_action_id(action)?;
    let threshold = action_write::read_float(action, "threshold")?;
    let mut node = action_node("axis-delta", &id);
    push_all(
        &mut node,
        [action_write::float_prop("threshold", threshold)],
    );
    Some(node)
}
