// SPDX-License-Identifier: GPL-3.0-only

//! `text-to-speech`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).

use gremlin_core::action_write::*;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written.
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
