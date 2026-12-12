// SPDX-License-Identifier: GPL-3.0-only

//! `chain`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/chain/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use std::collections::BTreeMap;

use gremlin_core::action_write::{self, action_ids_node, action_node, push_all};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = action_write::read_action_id(action)?;
    let timeout = action_write::read_float(action, "timeout")?;
    // Every `chain-N` entry; a repeated number (`chain-7`, `chain-07`) keeps the last, and
    // each entry's ids must resolve even when a later one replaces it.
    let mut by_number: BTreeMap<(usize, String), Vec<String>> = BTreeMap::new();
    for entry in action.elements() {
        let Some(rest) = entry.tag.strip_prefix("chain-") else {
            continue;
        };
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let digits = rest.trim_start_matches('0');
        let number = (digits.len(), digits.to_owned());
        let ids = action_write::read_action_ids(entry)?;
        if !ids.iter().all(|id| (ctx.has_action)(id)) {
            return None;
        }
        by_number.insert(number, ids);
    }
    let mut sequences: Vec<Vec<String>> = by_number.into_values().collect();
    if sequences.is_empty() {
        sequences.push(Vec::new());
    }
    let mut node = action_node("chain", &id);
    for (i, ids) in sequences.iter().enumerate() {
        node.children
            .push(Node::Element(action_ids_node(&format!("chain-{i}"), ids)));
    }
    push_all(&mut node, [action_write::float_prop("timeout", timeout)]);
    Some(node)
}
