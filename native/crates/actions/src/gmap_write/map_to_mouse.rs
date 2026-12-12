// SPDX-License-Identifier: GPL-3.0-only

//! `map-to-mouse`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/map_to_mouse/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_node, float_prop, int_prop, push_all, read_action_id, read_float, read_int, read_string,
    string_prop,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// `MouseButton.to_enum` then `to_string`: the names are their own text.
fn button(text: &str) -> Option<&'static str> {
    [
        "Left",
        "Right",
        "Middle",
        "Forward",
        "Back",
        "Wheel Up",
        "Wheel Down",
    ]
    .into_iter()
    .find(|b| *b == text)
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let mode = read_string(action, "mode")?;
    let mut node = action_node("map-to-mouse", &id);
    match mode.as_str() {
        "Button" => {
            let b = button(&read_string(action, "button")?)?;
            push_all(
                &mut node,
                [string_prop("mode", "Button"), string_prop("button", b)],
            );
        }
        "Motion" => {
            let direction = read_int(action, "direction")?;
            let min = read_int(action, "min-speed")?;
            let max = read_int(action, "max-speed")?;
            let time = read_float(action, "time-to-max-speed")?;
            push_all(
                &mut node,
                [
                    string_prop("mode", "Motion"),
                    int_prop("direction", &direction),
                    int_prop("min-speed", &min),
                    int_prop("max-speed", &max),
                    float_prop("time-to-max-speed", time),
                ],
            );
        }
        _ => return None,
    }
    Some(node)
}
