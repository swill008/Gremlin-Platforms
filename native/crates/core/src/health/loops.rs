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
/// What can be done (13 S74: the `fix` of `health.list`).
pub const FIX: &str =
    "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.";
/// The ⚠'s reason on hover (01 S271).
pub const WHY: &str = "These boxes loop without a Wait box, so the profile leaves them out.";

/// One binding that reaches a loop without a Wait box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopLine {
    pub start: StartRef,
    /// The boxes of its loops that it reaches, each once, in the order a press first reaches them.
    pub boxes: Vec<BoxId>,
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
            (!boxes.is_empty()).then(|| LoopLine {
                start: start.clone(),
                boxes,
            })
        })
        .collect()
}

/// The loop lines of a profile.
pub fn loop_lines_of(profile: &Profile) -> Vec<LoopLine> {
    loop_lines(&FlowGraph::of(profile))
}

/// The shown names of a line's boxes (`profile` holds the boxes in its library).
pub fn box_names(profile: &Profile, line: &LoopLine) -> Vec<String> {
    line.boxes
        .iter()
        .map(|id| {
            let tag = profile
                .library
                .iter()
                .find(|b| b.attribute("id") == Some(id.as_str()))
                .and_then(|b| b.attribute("type"))
                .unwrap_or("");
            action_registry::shown_name(tag)
        })
        .collect()
}

#[cfg(test)]
mod tests;
