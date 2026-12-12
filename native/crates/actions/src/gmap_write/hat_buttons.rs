// SPDX-License-Identifier: GPL-3.0-only

//! `hat-buttons`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/hat_buttons/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_ids_node, action_node, int_prop, read_action_id, read_action_ids, read_int, PyInt,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

const FOUR: [&str; 5] = ["North", "East", "South", "West", "Center"];
const EIGHT: [&str; 9] = [
    "North",
    "North-East",
    "East",
    "South-East",
    "South",
    "South-West",
    "West",
    "North-West",
    "Center",
];

/// The parents of every `<action-id>` below the node, in document order
/// (`node.findall(".//action-id/..")`).
fn parents<'a>(node: &'a Element, out: &mut Vec<&'a Element>) {
    for child in node.elements() {
        if child.tag == "action-id" {
            out.push(node);
        }
        parents(child, out);
    }
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let count = read_int(action, "button-count")?;
    let names: &[&str] = match count.as_i64()? {
        4 => &FOUR,
        8 => &EIGHT,
        _ => return None,
    };
    // The dict: the known names first, then each other parent tag as it is met; a later
    // element of the same tag replaces the ids.
    let mut direction: Vec<(String, Vec<String>)> = names
        .iter()
        .map(|n| ((*n).to_owned(), Vec::new()))
        .collect();
    let mut found = Vec::new();
    parents(action, &mut found);
    for elem in found {
        let ids = read_action_ids(elem)?;
        if !ids.iter().all(|i| (ctx.has_action)(i)) {
            return None;
        }
        match direction.iter_mut().find(|(k, _)| *k == elem.tag) {
            Some(slot) => slot.1 = ids,
            None => direction.push((elem.tag.clone(), ids)),
        }
    }
    let mut node = action_node("hat-buttons", &id);
    node.children.push(Node::Element(int_prop(
        "button-count",
        &PyInt::from_i64(count.as_i64()?),
    )));
    for (name, ids) in direction {
        node.children
            .push(Node::Element(action_ids_node(&name, &ids)));
    }
    Some(node)
}
