// SPDX-License-Identifier: GPL-3.0-only

//! `text-to-speech`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/text_to_speech/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::*;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let mut node = action_node("text-to-speech", &id);
    let text = read_string(action, "text")?;
    let queue = read_string(action, "queue-mode")?;
    let rate = read_float(action, "playback-rate")?;
    let volume = read_float(action, "playback-volume")?;
    let pitch = read_float(action, "playback-pitch")?;
    push_all(
        &mut node,
        [
            string_prop("text", &text),
            string_prop("queue-mode", &queue),
            float_prop("playback-rate", rate),
            float_prop("playback-volume", volume),
            float_prop("playback-pitch", pitch),
        ],
    );
    Some(node)
}
