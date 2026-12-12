// SPDX-License-Identifier: GPL-3.0-only

//! `change-mode`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/change_mode/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::*;
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let mut node = action_node("change-mode", &id);
    // `ChangeType.lookup`: an unknown type is Switch.
    let change = match read_string(action, "change-type")?.as_str() {
        "Cycle" => "Cycle",
        "Previous" => "Previous",
        "Unwind" => "Unwind",
        "Temporary" => "Temporary",
        _ => "Switch",
    };
    push_all(&mut node, [string_prop("change-type", change)]);
    // `node.iter("target-mode")`: every one below the action, at any depth.
    let mut targets = Vec::new();
    collect_targets(action, &mut targets);
    for entry in targets {
        let name = read_string(entry, "name")?;
        let mut target = Element::new("target-mode");
        push_all(&mut target, [string_prop("name", &name)]);
        node.children
            .push(gremlin_core::profile_xml::Node::Element(target));
    }
    Some(node)
}

fn collect_targets<'a>(node: &'a Element, out: &mut Vec<&'a Element>) {
    for child in node.elements() {
        if child.tag == "target-mode" {
            out.push(child);
        }
        collect_targets(child, out);
    }
}
