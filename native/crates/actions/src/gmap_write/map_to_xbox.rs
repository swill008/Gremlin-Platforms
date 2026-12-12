// SPDX-License-Identifier: GPL-3.0-only

//! `map-to-xbox`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/map_to_xbox/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_node, bool_prop, int_prop, push_all, read_action_id, read_bool, read_int, read_string,
    string_prop, PyInt,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// `XboxTarget` values (`vigem/xbox.py`).
const TARGETS: [&str; 22] = [
    "left_stick_x",
    "left_stick_y",
    "right_stick_x",
    "right_stick_y",
    "left_trigger",
    "right_trigger",
    "a",
    "b",
    "x",
    "y",
    "left_shoulder",
    "right_shoulder",
    "left_thumb",
    "right_thumb",
    "start",
    "back",
    "guide",
    "dpad_up",
    "dpad_down",
    "dpad_left",
    "dpad_right",
    "dpad",
];

/// `XboxTarget.from_string(text).value`.
fn target_value(text: &str) -> Option<&'static str> {
    let key = gremlin_core::pytext::lower(gremlin_core::pytext::strip(text)).replace('-', "_");
    TARGETS.iter().copied().find(|v| *v == key)
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    // `_read_xml_property`: a missing or unreadable property takes the default. The
    // library loads every action as a button one, so the default target is A.
    let pad = read_int(action, "xbox-device-id")
        .map(|v| v.clamp(1, 4))
        .unwrap_or(1);
    let target = read_string(action, "xbox-target")
        .and_then(|t| target_value(&t))
        .unwrap_or("a");
    let inverted = read_bool(action, "button-inverted").unwrap_or(false);
    let range = match read_string(action, "trigger-range").as_deref() {
        Some("upper") => "upper",
        _ => "full",
    };
    let mut node = action_node("map-to-xbox", &id);
    push_all(
        &mut node,
        [
            int_prop("xbox-device-id", &PyInt::from_i64(pad)),
            string_prop("xbox-target", target),
            bool_prop("button-inverted", inverted),
            string_prop("trigger-range", range),
        ],
    );
    Some(node)
}
