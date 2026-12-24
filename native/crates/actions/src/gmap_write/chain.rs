// SPDX-License-Identifier: GPL-3.0-only

//! `chain`: what writing this action to a `.gmap` file makes of it (RUST-GMAP-DIFFS).
//! Its steps are points that hold connections, not lists: the settings (`timeout` and the
//! number of `steps`) are written here.

use gremlin_core::action_write::{self, action_node, push_all, PyInt};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written.
pub(super) fn write(action: &Element, _: &WriteCtx<'_>) -> Option<Element> {
    let id = action_write::read_action_id(action)?;
    let timeout = action_write::read_float(action, "timeout")?;
    // The number of steps: at least 1; a box with none given has 1 (16 S23).
    let steps = action_write::read_int_or(action, "steps", PyInt::from_i64(1))?;
    if steps.as_i64()? < 1 {
        return None;
    }
    let mut node = action_node("chain", &id);
    push_all(
        &mut node,
        [
            action_write::float_prop("timeout", timeout),
            action_write::int_prop("steps", &steps),
        ],
    );
    Some(node)
}
