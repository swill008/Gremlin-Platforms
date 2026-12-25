// SPDX-License-Identifier: GPL-3.0-only

//! What is unbound (16 S63, S62; the user, 2026-12-25, 64 a and 69 a): the one definition of an
//! item on the Binding Flow Editor's map that no binding reaches. A box is unbound when no start
//! reaches it (a box or a flow joined to no control, a box detached from its control, a loop with
//! no way in); a free control box (D-16-FREE-CONTROL) is unbound while the control has no binding
//! yet, which is what makes it a free control box. The view of one control draws these only when
//! `LayoutInput::unbound` is on (Options › Show Unbound Items), and the Setup tree lists them in
//! its Unbound group; both read this file, so the two can never disagree.

use std::collections::HashSet;

use super::{arrange, LayoutInput, Shown};
use crate::flow::{self, BoxId, FlowGraph};
use crate::profile_xml::Profile;

/// Every unbound item, each in the order the profile keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unbound {
    /// The boxes no start reaches, in graph order.
    pub boxes: Vec<BoxId>,
    /// The free control boxes' item ids ([`flow::free_id`]), in the profile's order.
    pub free: Vec<BoxId>,
}

/// The unbound boxes and free control boxes of `doc`, whose flow graph is `graph`.
pub fn unbound(graph: &FlowGraph, doc: &Profile) -> Unbound {
    Unbound {
        boxes: unbound_boxes(graph),
        free: doc.free_controls.iter().map(flow::free_id).collect(),
    }
}

/// The unbound boxes that are joined to each other by connections, one list for each such group:
/// its head first (the first box of the group nothing leads into, else its first box: a loop),
/// then the rest in graph order. The groups are in the order of their first box.
pub fn groups(graph: &FlowGraph, unbound: &Unbound) -> Vec<Vec<BoxId>> {
    let all: HashSet<&str> = unbound.boxes.iter().map(String::as_str).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for first in &unbound.boxes {
        if seen.contains(first.as_str()) {
            continue;
        }
        let mut group: HashSet<&str> = HashSet::new();
        let mut stack = vec![first.as_str()];
        while let Some(id) = stack.pop() {
            if !all.contains(id) || !group.insert(id) {
                continue;
            }
            for connection in graph.outs(id) {
                stack.push(connection.to.as_str());
            }
            for connection in graph.ins(id) {
                stack.push(connection.from.as_str());
            }
        }
        let members: Vec<&BoxId> = unbound
            .boxes
            .iter()
            .filter(|id| group.contains(id.as_str()))
            .collect();
        seen.extend(group.iter().copied());
        let head = members
            .iter()
            .position(|id| graph.ins(id).is_empty())
            .unwrap_or(0);
        let mut ordered = vec![members[head].clone()];
        ordered.extend(
            members
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != head)
                .map(|(_, id)| (*id).clone()),
        );
        out.push(ordered);
    }
    out
}

/// Whether the view keeps the free control box of this control in `mode`: the view of one
/// control with Show Unbound Items on keeps every one, else the view's own rule (the control it
/// shows). The Overview with parts unchecked keeps it only while its device, control and mode are
/// checked and so are Unbound and Unbound's group of its mode (the View pass, 2026-12-25): a free
/// control box is an unbound item, so both checks govern it.
pub(super) fn keeps_free(
    input: &LayoutInput,
    device: &str,
    input_type: &str,
    input_id: &str,
    mode: &str,
) -> bool {
    let shows = arrange::shows_free(&input.shown, device, input_type, input_id, mode);
    match &input.shown {
        Shown::Control { .. } => input.unbound || shows,
        Shown::Picked(picked) => {
            shows && input.unbound && !picked.unbound_modes.iter().any(|hidden| hidden == mode)
        }
        Shown::Everything | Shown::Binding { .. } => shows,
    }
}

/// The mode Setup's Unbound group lists a group of unbound boxes under, from its head `id`
/// ([`groups`]): the head's `<lane mode>` when the mode list names it, else the first mode in
/// Manage Modes' order ("Default" when there is none), as `flow_editor_window/unbound.rs` does.
pub(super) fn mode_of<'a>(input: &'a LayoutInput, id: &str) -> &'a str {
    input
        .lanes
        .get(id)
        .map(|lane| lane.mode.as_str())
        .filter(|mode| input.modes.iter().any(|known| known.name == *mode))
        .or_else(|| input.modes.first().map(|mode| mode.name.as_str()))
        .unwrap_or("Default")
}

/// The boxes no start reaches, in graph order (the one rule; [`unbound`] and the walk of the view
/// of one control both use it).
pub(super) fn unbound_boxes(graph: &FlowGraph) -> Vec<BoxId> {
    graph
        .boxes()
        .iter()
        .filter(|id| graph.starts_reaching(id).is_empty())
        .cloned()
        .collect()
}
