// SPDX-License-Identifier: GPL-3.0-only

//! `double-tap`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{self, action_node, push_all};
use gremlin_core::flow::xml::with_settings;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written. The box's place and connections (16 S97) are
/// kept as they are: they are not settings.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = action_write::read_action_id(action)?;
    let threshold = action_write::read_float(action, "threshold")?;
    let activate_on = action_write::read_string(action, "activate-on")?;
    if !["exclusive", "combined"].contains(&activate_on.as_str()) {
        return None;
    }
    let mut node = action_node("double-tap", &id);
    push_all(
        &mut node,
        [
            action_write::float_prop("threshold", threshold),
            action_write::string_prop("activate-on", &activate_on),
        ],
    );
    Some(with_flow_children(action, node))
}

/// `settings` with the place, connections and lane of `action` after them.
fn with_flow_children(action: &Element, settings: Element) -> Element {
    let mut written = with_settings(action, &settings);
    written.attributes = settings.attributes;
    written
}
