// SPDX-License-Identifier: GPL-3.0-only

//! `pause-resume`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).

use gremlin_core::action_write::*;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let mut node = action_node("pause-resume", &id);
    // `PauseResumeType.lookup`: an unknown operation is Pause.
    let operation = match read_string(action, "operation")?.as_str() {
        "Resume" => "Resume",
        "Toggle" => "Toggle",
        _ => "Pause",
    };
    push_all(&mut node, [string_prop("operation", operation)]);
    Some(node)
}
