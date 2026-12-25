// SPDX-License-Identifier: GPL-3.0-only

//! Which block each box is laid out in, in what order, and how deep it sits (16 S69, S99): a
//! block is one binding's rows, or one mode's rows of boxes that belong to no binding.
//!
//! The walk goes through the modes in Manage Modes' order and through each mode's bindings in
//! the profile's order, following connections in run order (16 S19): a box is drawn once, in
//! the block of the first binding that reaches it (16 S69, answer 17). After a binding's own
//! boxes come the lane boxes whose `<lane binding>` names it (04 S14), with what they reach: a
//! lane box is one with a `<lane>`, which a box a connection reaches may have too (a parked Wait
//! loop, 16 S24). In the view of everything, the other lane boxes go to the block after the
//! bindings of the mode their `<lane mode>` names (the first mode when it names none), and last
//! any box still not drawn (one on a loop no binding enters, or one nothing holds). The view of
//! one control adds those boxes only with Show Unbound Items on (69 a, `unbound.rs`).
//!
//! The walk follows every connection, a Wait loop's return (16 S31) included, so a loop entered
//! at its Wait box draws the boxes after the Wait box too. A box's depth is its longest way from
//! its control (a start is 0, a box nothing drawn reaches is 1) over the connections that go
//! forward: every one but the connection the walk meets that leads back into the way it came,
//! on any loop, with a Wait box (16 S24) or without (16 S25). So every connection that counts
//! runs left to right, and a loop never makes the walk go round. The connections that lead back
//! are the chart's dashed mark (16 S79) when the stretch of the way they lead back over has a
//! Wait box in it: the one owner of that mark is this walk, so the mark is always on the
//! connection the view draws right to left (a loop without a Wait box has none: Health and the
//! Run name it).

use std::collections::{HashMap, HashSet, VecDeque};

use super::lanes::ShownMode;
use super::{unbound, LayoutInput, Shown};
use crate::action_registry::WAIT;
use crate::flow::{BoxConnection, BoxId, ConnectionId, FlowGraph};

/// One box or start of a block, in the order the walk met it.
pub(super) struct Visit {
    pub(super) id: BoxId,
    /// The box or start the walk came from; None for a block's start and for a box nothing
    /// reaches.
    pub(super) parent: Option<BoxId>,
    pub(super) is_start: bool,
}

/// The boxes of one block: a binding's, or the mode's boxes that belong to no shown binding.
pub(super) struct Block {
    pub(super) start: Option<BoxId>,
    pub(super) visits: Vec<Visit>,
}

/// One mode's blocks: its bindings' in order, then its other boxes'.
pub(super) struct ModePlan {
    pub(super) blocks: Vec<Block>,
    pub(super) rest: Block,
}

/// The blocks of every mode a view walks, every drawn box's depth and the view's loop marks.
pub(super) struct Plan {
    pub(super) modes: Vec<ModePlan>,
    /// A start's is 0.
    pub(super) depth: HashMap<BoxId, i32>,
    /// The connections the walk found leading back round a loop with a Wait box (16 S79).
    pub(super) loop_backs: HashSet<ConnectionId>,
}

/// The blocks and depths of the modes `modes` of `input`.
pub(super) fn plan(input: &LayoutInput, modes: &[ShownMode]) -> Plan {
    let graph = input.graph;
    let mut walk = Walk {
        graph,
        drawn: HashSet::new(),
        forward: Vec::new(),
        loop_backs: HashSet::new(),
    };
    // The lane boxes, in box order: a box with a `<lane>` heads its part of its binding's block
    // or of its mode's rest, whether or not a connection reaches it (04 S14; 16 S24).
    let heads: Vec<&BoxId> = graph
        .boxes()
        .iter()
        .filter(|id| input.lanes.contains_key(*id))
        .collect();
    let mut kept_by: HashMap<&str, Vec<&str>> = HashMap::new();
    for &id in &heads {
        if let Some(binding) = input.lanes.get(id).and_then(|lane| lane.binding.as_deref()) {
            kept_by.entry(binding).or_default().push(id);
        }
    }
    let mut plans = Vec::with_capacity(modes.len());
    for mode in modes {
        let mut blocks = Vec::with_capacity(mode.starts.len());
        for start in &mode.starts {
            let mut visits = Vec::new();
            walk.walk_from(&start.start, true, &mut visits);
            for id in kept_by.get(start.start.as_str()).into_iter().flatten() {
                walk.walk_from(id, false, &mut visits);
            }
            blocks.push(Block {
                start: Some(start.start.clone()),
                visits,
            });
        }
        plans.push(ModePlan {
            blocks,
            rest: Block {
                start: None,
                visits: Vec::new(),
            },
        });
    }
    if input.shown == Shown::Everything && !plans.is_empty() {
        for id in heads.iter().copied().chain(graph.boxes()) {
            if walk.drawn.contains(id) {
                continue;
            }
            let mode = input
                .lanes
                .get(id)
                .and_then(|lane| modes.iter().position(|shown| shown.mode == lane.mode))
                .unwrap_or(0);
            walk.walk_from(id, false, &mut plans[mode].rest.visits);
        }
    }
    // 69 a (the one-control view's unbound items): with Show Unbound Items on, every box no
    // binding reaches is drawn in this view, in its lane's mode's rest (the first mode when its
    // mode isn't shown): the heads (nothing leads into them) first, each with what it reaches, then
    // the rest (a loop with no way in). With it off nothing is added: only the control's paths and
    // the boxes its bindings keep (`<lane binding>`). The one rule of unbound is `unbound.rs`.
    // The Overview with parts unchecked (the View pass, 2026-12-25) draws them the same way while
    // its Unbound check is on, but only the groups (`unbound::groups`) whose mode, the one Setup's
    // Unbound group lists them under (`unbound::mode_of`), is checked both as a mode and as a
    // group of Unbound.
    let unbound: Vec<BoxId> = match &input.shown {
        Shown::Control { .. } if input.unbound => unbound::unbound_boxes(graph),
        Shown::Picked(picked) if input.unbound => {
            let found = unbound::Unbound {
                boxes: unbound::unbound_boxes(graph),
                free: Vec::new(),
            };
            let checked: HashSet<BoxId> = unbound::groups(graph, &found)
                .into_iter()
                .filter(|group| {
                    let mode = unbound::mode_of(input, &group[0]);
                    !picked
                        .modes
                        .iter()
                        .chain(&picked.unbound_modes)
                        .any(|hidden| hidden == mode)
                })
                .flatten()
                .collect();
            found
                .boxes
                .into_iter()
                .filter(|id| checked.contains(id))
                .collect()
        }
        _ => Vec::new(),
    };
    if !unbound.is_empty() && !plans.is_empty() {
        let heads = unbound.iter().filter(|id| graph.ins(id).is_empty());
        let rest = unbound.iter().filter(|id| !graph.ins(id).is_empty());
        for id in heads.chain(rest) {
            if walk.drawn.contains(id) {
                continue;
            }
            let mode = input
                .lanes
                .get(id)
                .and_then(|lane| modes.iter().position(|shown| shown.mode == lane.mode))
                .unwrap_or(0);
            walk.walk_from(id, false, &mut plans[mode].rest.visits);
        }
    }
    let depth = depths(&plans, &walk.forward);
    Plan {
        modes: plans,
        depth,
        loop_backs: walk.loop_backs,
    }
}

/// The walk of one view.
struct Walk<'g> {
    graph: &'g FlowGraph,
    drawn: HashSet<BoxId>,
    /// The connections that go forward, as (from, to).
    forward: Vec<(BoxId, BoxId)>,
    /// The connections that lead back into the way the walk came over a Wait box (16 S79).
    loop_backs: HashSet<ConnectionId>,
}

impl<'g> Walk<'g> {
    /// Walks from `root` (a start, or a box nothing drawn reaches) into `visits`: every box not
    /// drawn yet that it reaches, depth first in run order, on its own stack (a long chain never
    /// overflows the thread's stack). A connection into a box on the way here leads back; it is
    /// a loop mark when the way from that box on has a Wait box in it.
    fn walk_from(&mut self, root: &str, is_start: bool, visits: &mut Vec<Visit>) {
        if !self.drawn.insert(root.to_owned()) {
            return;
        }
        visits.push(Visit {
            id: root.to_owned(),
            parent: None,
            is_start,
        });
        let graph = self.graph;
        let is_wait = |id: &str| usize::from(graph.kind(id) == Some(WAIT));
        let mut path: Vec<&str> = vec![root];
        // Each box's place on the way here, and how many Wait boxes the way has up to each.
        let mut on_path: HashMap<&str, usize> = HashMap::from([(root, 0)]);
        let mut waits: Vec<usize> = vec![is_wait(root)];
        let mut calls: Vec<(Vec<&'g BoxConnection>, usize)> = vec![(graph.outs(root), 0)];
        while let Some((connections, next)) = calls.last_mut() {
            let Some(connection) = connections.get(*next).copied() else {
                calls.pop();
                if let Some(id) = path.pop() {
                    on_path.remove(id);
                }
                waits.pop();
                continue;
            };
            *next += 1;
            let to = connection.to.as_str();
            if graph.kind(to).is_none() {
                continue;
            }
            if let Some(&at) = on_path.get(to) {
                let here = waits.last().copied().unwrap_or(0);
                let before = at.checked_sub(1).map_or(0, |i| waits[i]);
                if here > before {
                    self.loop_backs.insert(connection.id.clone());
                }
                continue;
            }
            let Some(&from) = path.last() else {
                continue;
            };
            self.forward.push((from.to_owned(), to.to_owned()));
            if !self.drawn.insert(to.to_owned()) {
                continue;
            }
            visits.push(Visit {
                id: to.to_owned(),
                parent: Some(from.to_owned()),
                is_start: false,
            });
            on_path.insert(to, path.len());
            path.push(to);
            waits.push(waits.last().copied().unwrap_or(0) + is_wait(to));
            calls.push((graph.outs(to), 0));
        }
    }
}

/// Each drawn box's longest way from its control over the connections that go forward.
fn depths(plans: &[ModePlan], forward: &[(BoxId, BoxId)]) -> HashMap<BoxId, i32> {
    let mut depth: HashMap<BoxId, i32> = HashMap::new();
    let mut order: Vec<&str> = Vec::new();
    for mode in plans {
        for block in mode.blocks.iter().chain(std::iter::once(&mode.rest)) {
            for visit in &block.visits {
                depth.insert(visit.id.clone(), if visit.is_start { 0 } else { 1 });
                order.push(&visit.id);
            }
        }
    }
    let mut after: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut waiting: HashMap<&str, usize> = HashMap::new();
    for (from, to) in forward {
        after.entry(from.as_str()).or_default().push(to.as_str());
        *waiting.entry(to.as_str()).or_default() += 1;
    }
    let mut ready: VecDeque<&str> = order
        .iter()
        .copied()
        .filter(|id| !waiting.contains_key(id))
        .collect();
    while let Some(id) = ready.pop_front() {
        let here = depth.get(id).copied().unwrap_or(0);
        for &to in after.get(id).map(Vec::as_slice).unwrap_or(&[]) {
            if let Some(there) = depth.get_mut(to) {
                *there = (*there).max(here + 1);
            }
            if let Some(count) = waiting.get_mut(to) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    ready.push_back(to);
                }
            }
        }
    }
    depth
}
