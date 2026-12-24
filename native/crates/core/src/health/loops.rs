// SPDX-License-Identifier: GPL-3.0-only

//! The loop check (16 S25, S148; 01 S197, S269-S272; 13 S74): a binding whose boxes loop with no
//! Wait box in the loop. The Binding Flow Editor never draws such a loop, so one can only come
//! from a file made or changed outside the program; the profile loads, Health names the loop and
//! the run leaves out only the boxes of the loop (16 S26).

use std::collections::HashSet;

use crate::action_registry;
use crate::flow::{BoxId, FlowGraph, StartRef};
use crate::profile_xml::Profile;

/// The check's key in [`super::CHECKS`].
pub const CHECK: &str = "loop";
/// Its label (01 S197).
pub const LABEL: &str = "Loop without a Wait box";
/// What can be done (13 S74: the `fix` of `health.list`; the second sentence of the Why panel's
/// words, 01 S271). The one owner of this sentence.
pub const FIX: &str = "Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it.";
/// The ⚠'s reason on hover (01 S271).
pub const WHY: &str = "These boxes loop without a Wait box, so the profile leaves them out.";
/// The first sentence of the Why panel's words (01 S271).
const PANEL_REASON: &str =
    "These boxes make a loop with no Wait box in it, so the profile doesn't run them.";

/// The Why panel's words (01 S271): the reason, then [`FIX`].
pub fn panel() -> String {
    format!("{PANEL_REASON} {FIX}")
}

/// One binding that reaches a loop without a Wait box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopLine {
    pub start: StartRef,
    /// The boxes of its loops that it reaches, each once, in the order a press first reaches them.
    pub boxes: Vec<BoxId>,
    /// The same boxes by their shown names (`action_registry::shown_name`).
    pub names: Vec<String>,
}

/// Every binding whose boxes loop with no Wait box, one line each, in the graph's start order.
/// A loop no binding reaches has no binding to name and is not listed.
pub fn loop_lines(graph: &FlowGraph) -> Vec<LoopLine> {
    let looped: HashSet<BoxId> = graph.loops_without_wait().into_iter().flatten().collect();
    if looped.is_empty() {
        return Vec::new();
    }
    graph
        .starts()
        .iter()
        .filter_map(|start| {
            let boxes: Vec<BoxId> = graph
                .reach(&[start.start.as_str()])
                .into_iter()
                .filter(|id| looped.contains(id))
                .collect();
            let names = boxes
                .iter()
                .map(|id| action_registry::shown_name(graph.kind(id).unwrap_or("")))
                .collect();
            (!boxes.is_empty()).then(|| LoopLine {
                start: start.clone(),
                boxes,
                names,
            })
        })
        .collect()
}

/// The start's control id as the search rows keep it (a key's id is (scan code, extended)), so a
/// row is matched by its stable keys, never by the id's text (01 S269).
pub fn id_key_of(start: &StartRef) -> crate::references::IdKey {
    crate::usages::id_key(&start.input_type, &start.input_id)
}

/// The loop lines of a profile.
pub fn loop_lines_of(profile: &Profile) -> Vec<LoopLine> {
    loop_lines(&FlowGraph::of(profile))
}

#[cfg(test)]
mod tests;
