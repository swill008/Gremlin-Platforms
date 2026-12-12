// SPDX-License-Identifier: GPL-3.0-only

//! `map-to-keyboard`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/map_to_keyboard/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).
//!
//! `keyboard.key_from_code` refuses a scan code only when `MapVirtualKeyEx` gives 0xFF,
//! which that call (it gives 0 for "no key") does not, so every scan code reads, and the key
//! writes back with the scan code it was read with.

use gremlin_core::action_write::{
    action_node, bool_prop, int_prop, push_all, read_action_id, read_bool, read_int,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let mut node = action_node("map-to-keyboard", &id);
    // `node.findall("input")`: direct children only, in order.
    for key in action.elements().filter(|e| e.tag == "input") {
        let scan = read_int(key, "scan-code")?;
        let extended = read_bool(key, "is-extended")?;
        let mut input = Element::new("input");
        push_all(
            &mut input,
            [
                int_prop("scan-code", &scan),
                bool_prop("is-extended", extended),
            ],
        );
        node.children.push(Node::Element(input));
    }
    Some(node)
}
