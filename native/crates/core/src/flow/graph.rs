// SPDX-License-Identifier: GPL-3.0-only

//! The one walker of connections (16 S2, S19, S24-S27; 06 S200). Every walk keeps a seen-set and
//! its own stack, so a file whose connections loop never hangs the program and a long chain never
//! overflows the thread's stack; each box is counted once.
//!
//! A box is a Wait box when its kind is [`WAIT`]. A loop is allowed only when every way round it
//! passes a Wait box (16 S24); the boxes of a loop without one are what the Run leaves out and
//! Health names (16 S25, S26).
//!
//! Ids are compared the way the profile reader compares them (`normalize_uuid`: case, braces,
//! `urn:uuid:`), so a connection written `to="{1A1C...}"` reaches the box `id="1a1c..."`. Every
//! id the graph hands back is the one the box or start was given.
//!
//! Two walks: what a press reaches ([`FlowGraph::reach`], [`FlowGraph::on_paths_to`]) stops at
//! a box that passes nothing on (16 S5, told by [`FlowGraph::passing_nothing_on`]); what the
//! file holds ([`FlowGraph::held`], [`FlowGraph::covered_by`]) goes on past it, so the boxes
//! after an unknown box are kept and saved.

use std::collections::{HashMap, HashSet};

use super::{xml, BoxConnection, BoxId, ConnectionId, Lane, StartRef, OUT};
use crate::action_registry::{self, WAIT};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::Element;

/// One point of a box or start and the connections leaving it, lowest number first.
#[derive(Debug, Clone)]
struct PointOut {
    point: String,
    connections: Vec<BoxConnection>,
}

/// What the graph keeps of one box.
#[derive(Debug, Clone)]
struct BoxInfo {
    /// The id as the box was given it.
    id: BoxId,
    /// Its kind (its `type`).
    kind: String,
    /// Its `<lane>`, if it has one.
    lane: Option<Lane>,
}

/// How the graph compares ids.
fn key(id: &str) -> String {
    normalize_uuid(id)
}

/// The boxes, starts and connections of a profile (or of a part of one).
#[derive(Debug, Clone, Default)]
pub struct FlowGraph {
    /// Every box's id, in the order given.
    boxes: Vec<BoxId>,
    /// Each box's id, kind and lane, by [`key`].
    info: HashMap<String, BoxInfo>,
    starts: Vec<StartRef>,
    /// The points of each box and start (by [`key`]) that has connections, in point order.
    out: HashMap<String, Vec<PointOut>>,
    /// The connections into each id (by [`key`]): the starts' first, in start order, then the
    /// boxes', in box order, each in point order then number.
    ins: HashMap<String, Vec<BoxConnection>>,
    /// The boxes (by [`key`]) that pass nothing on (see [`FlowGraph::passing_nothing_on`]).
    stops: HashSet<String>,
}

/// What keeps a box in the file (04 S14; 05 S65; 3.1): a binding start, or a box with a
/// `<lane>`, with or without a binding.
#[derive(Debug, Clone, Copy)]
pub enum Holder<'g> {
    Start(&'g StartRef),
    /// A box and its `<lane>`.
    Laned(&'g str, &'g Lane),
}

impl FlowGraph {
    /// The graph of these starts (each with its connections; `from` is taken from the start's
    /// id) and boxes (`<action>` elements; their connections are their `<connect>` children). A
    /// box with no `id` can't be connected to and is left out; a second box with the same id is
    /// left out too.
    pub fn from_parts(starts: Vec<(StartRef, Vec<BoxConnection>)>, boxes: &[Element]) -> Self {
        let mut graph = Self::default();
        let mut elements = Vec::new();
        for element in boxes {
            let Some(id) = element.attribute("id") else {
                continue;
            };
            if graph.info.contains_key(&key(id)) {
                continue;
            }
            let kind = element.attribute("type").unwrap_or_default();
            graph.info.insert(
                key(id),
                BoxInfo {
                    id: id.to_owned(),
                    kind: kind.to_owned(),
                    lane: xml::lane_of(element),
                },
            );
            graph.boxes.push(id.to_owned());
            elements.push(element);
        }
        for (start, connections) in starts {
            let connections = connections
                .into_iter()
                .map(|connection| BoxConnection {
                    from: start.start.clone(),
                    ..connection
                })
                .collect();
            graph.add_out(&start.start, connections, &[OUT.to_owned()]);
            graph.starts.push(start);
        }
        for element in elements {
            let id = element.attribute("id").unwrap_or_default();
            let kind = element.attribute("type").unwrap_or_default();
            let order = action_registry::point_names(kind, element);
            graph.add_out(id, xml::connections_of(element), &order);
        }
        graph
    }

    /// The same graph where the boxes `ids` pass nothing on (16 S5: the Run's boxes of a kind
    /// this program doesn't know): what a press reaches ([`reach`](Self::reach),
    /// [`on_paths_to`](Self::on_paths_to)) takes in such a box but nothing past it, so a box
    /// only past one is in no start's reach and a Pause box only past one opens no way while
    /// paused. What the file holds ([`held`](Self::held), [`covered_by`](Self::covered_by)) still
    /// goes past it.
    pub fn passing_nothing_on<'a>(mut self, ids: impl IntoIterator<Item = &'a str>) -> Self {
        self.stops.extend(ids.into_iter().map(key));
        self
    }

    /// The box's kind; None for a start and for an id that is no box.
    pub fn kind(&self, id: &str) -> Option<&str> {
        self.info.get(&key(id)).map(|b| b.kind.as_str())
    }

    /// The box's `<lane>` (its mode and binding, 04 S14; 3.1); None when it has none and for an id
    /// that is no box. A box nothing connects to has one, and so may a box a connection reaches:
    /// a parked box that a connection from what only it reaches comes back into (a loop through
    /// its Wait box, 16 S24) keeps its lane. A lane box heads its part of a binding or mode lane.
    pub fn lane(&self, id: &str) -> Option<&Lane> {
        self.info.get(&key(id))?.lane.as_ref()
    }

    /// Every box's id, in the order the graph was given them.
    pub fn boxes(&self) -> &[BoxId] {
        &self.boxes
    }

    /// The connections leaving `point` of the box or start `from`, lowest number first (16 S19).
    pub fn out(&self, from: &str, point: &str) -> &[BoxConnection] {
        let found = self
            .out
            .get(&key(from))
            .and_then(|points| points.iter().find(|p| p.point == point));
        match found {
            Some(point) => &point.connections,
            None => &[],
        }
    }

    /// Every connection leaving `from`: its points in the kind's point order (a point the kind
    /// doesn't declare after them), each lowest number first.
    pub fn outs(&self, from: &str) -> Vec<&BoxConnection> {
        self.out
            .get(&key(from))
            .into_iter()
            .flatten()
            .flat_map(|point| &point.connections)
            .collect()
    }

    /// Every connection into `to` (16 S2: several may arrive at one box).
    pub fn ins(&self, to: &str) -> &[BoxConnection] {
        match self.ins.get(&key(to)) {
            Some(connections) => connections,
            None => &[],
        }
    }

    /// The binding starts, in the order given.
    pub fn starts(&self) -> &[StartRef] {
        &self.starts
    }

    /// The boxes reached from `from` (starts or boxes; a box in `from` counts as reached), each
    /// once, in the order a press first reaches them: each connection to its end before the next
    /// (16 S19). A connection to an id that is no box leads nowhere, and a box that passes
    /// nothing on (16 S5) is reached but leads nowhere.
    pub fn reach(&self, from: &[&str]) -> Vec<BoxId> {
        self.walk(from, true)
    }

    /// [`reach`](Self::reach); past the boxes that pass nothing on too unless `stop`.
    fn walk(&self, from: &[&str], stop: bool) -> Vec<BoxId> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut found = Vec::new();
        let mut stack: Vec<String> = from.iter().rev().map(|id| key(id)).collect();
        while let Some(id) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(info) = self.info.get(&id) {
                found.push(info.id.clone());
            }
            if stop && self.stops.contains(&id) {
                continue;
            }
            for connection in self.outs(&id).into_iter().rev() {
                let to = key(&connection.to);
                if self.info.contains_key(&to) && !seen.contains(&to) {
                    stack.push(to);
                }
            }
        }
        found
    }

    /// The boxes the starts `starts` cover (08 S2, S142; 3.5): those they reach, then the boxes
    /// whose `<lane binding>` names one of them (a box nothing connects to stays with its binding,
    /// 04 S14) with what those reach, each once, in reach order (16 S19); lane boxes in box order.
    /// The one rule of what an input holds: its History entry and diff, its Library tree. It goes
    /// past a box that passes nothing on; [`reach`](Self::reach) is what a press reaches.
    pub fn covered_by(&self, starts: &[&str]) -> Vec<BoxId> {
        let named: HashSet<String> = starts.iter().map(|start| key(start)).collect();
        let mut from: Vec<&str> = starts.to_vec();
        from.extend(self.boxes.iter().map(String::as_str).filter(|id| {
            self.lane(id)
                .and_then(|lane| lane.binding.as_deref())
                .is_some_and(|binding| named.contains(&key(binding)))
        }));
        self.walk(&from, false)
    }

    /// The boxes the holders `keeps` accepts hold (04 S14; 05 S65): what they reach, each once,
    /// in reach order, the starts first (in start order), then the boxes with a `<lane>` (in box
    /// order), past a box that passes nothing on too (16 S5: it is kept and saved).
    pub fn held_by(&self, keeps: &dyn Fn(Holder<'_>) -> bool) -> Vec<BoxId> {
        let mut from: Vec<&str> = self
            .starts
            .iter()
            .filter(|start| keeps(Holder::Start(start)))
            .map(|start| start.start.as_str())
            .collect();
        from.extend(self.boxes.iter().filter_map(|id| {
            let lane = self.lane(id)?;
            keeps(Holder::Laned(id, lane)).then_some(id.as_str())
        }));
        self.walk(&from, false)
    }

    /// The boxes the file holds: what every start and every box with a `<lane>` (with or without
    /// a binding, 3.1; 04 S14) reach, the lane boxes included. The one "still covered" rule: what
    /// a save writes, and what the one delete rule keeps.
    pub fn held(&self) -> Vec<BoxId> {
        self.held_by(&|_| true)
    }

    /// True when the file still holds the box `id` ([`held`](Self::held)): a start reaches it, or
    /// a box with a lane leads to it. The one delete rule (16 S9; 04 S14): a box goes only when
    /// nothing holds it afterwards.
    pub fn is_covered(&self, id: &str) -> bool {
        let id = key(id);
        self.held().iter().any(|found| key(found) == id)
    }

    /// The starts that reach the box `id`, in start order: the users of a box (04 S71, 05 S62).
    pub fn starts_reaching(&self, id: &str) -> Vec<StartRef> {
        let back = self.back_from(&[id], false);
        self.starts
            .iter()
            .filter(|start| back.contains(&key(&start.start)))
            .cloned()
            .collect()
    }

    /// True when a new connection from `from` to `to` would close a loop with no Wait box in it
    /// (16 S24): `to` already leads back to `from` through boxes none of which is a Wait box. A
    /// connection from or to a Wait box never does, nor one from a start (nothing leads into a
    /// start). A connection from a box to itself does, unless it is a Wait box.
    pub fn would_loop_without_wait(&self, from: &str, to: &str) -> bool {
        if !self.is_box(from) || !self.is_box(to) || self.is_wait(from) || self.is_wait(to) {
            return false;
        }
        let from = key(from);
        let mut seen: HashSet<String> = HashSet::new();
        let mut stack = vec![key(to)];
        while let Some(id) = stack.pop() {
            if id == from {
                return true;
            }
            if !seen.insert(id.clone()) {
                continue;
            }
            for connection in self.outs(&id) {
                let next = key(&connection.to);
                if self.is_box(&next) && !self.is_wait(&next) && !seen.contains(&next) {
                    stack.push(next);
                }
            }
        }
        false
    }

    /// The boxes of each loop that has no Wait box in it (16 S25, S26): the strongly connected
    /// parts of the graph without its Wait boxes, a single box only when it connects to itself.
    /// Each loop's boxes are in the order a walk round it from its first box (in box order)
    /// meets them; the loops are in the order of their first boxes.
    pub fn loops_without_wait(&self) -> Vec<Vec<BoxId>> {
        let succ = self.wait_free_successors();
        let mut loops: Vec<Vec<usize>> = strongly_connected(&succ)
            .into_iter()
            .filter(|part| part.len() > 1 || part.iter().any(|&v| succ[v].contains(&v)))
            .map(|part| walk_order(&succ, &part))
            .collect();
        loops.sort_by_key(|boxes| boxes.first().copied());
        loops
            .into_iter()
            .map(|boxes| boxes.into_iter().map(|i| self.boxes[i].clone()).collect())
            .collect()
    }

    /// The connections that leave a Wait box and come back round to it: a connection out of a
    /// Wait box whose target can reach that Wait box again (for `A -> Wait -> A` it is
    /// `Wait -> A`; for `A -> B -> Wait -> C -> A` it is `Wait -> C`; for `W1 -> W2 -> W1` both).
    /// The Run's and the Wait box's rule: a Wait box with one is on a loop, without one it is a
    /// plain delay (16 S31), and the Run numbers the rounds that leave by one (16 S108). The
    /// answer does not depend on where a walk enters the loop. A loop without a Wait box has none
    /// (Health and the Run name it). Not the chart's mark of what goes back: that is
    /// [`loop_backs`](Self::loop_backs). One pass: the Wait box reaches the target, so the target
    /// reaches the Wait box again exactly when both are in one strongly connected part of the
    /// boxes' connections (Wait boxes included; a connection into a start leads nowhere).
    pub fn loop_returns(&self) -> HashSet<ConnectionId> {
        let index = self.box_index();
        let succ: Vec<Vec<usize>> = self
            .boxes
            .iter()
            .map(|id| {
                self.outs(id)
                    .into_iter()
                    .filter_map(|connection| index.get(&key(&connection.to)).copied())
                    .collect()
            })
            .collect();
        let mut part_of = vec![0usize; succ.len()];
        for (part, boxes) in strongly_connected(&succ).into_iter().enumerate() {
            for v in boxes {
                part_of[v] = part;
            }
        }
        let mut returns = HashSet::new();
        for (w, wait) in self.boxes.iter().enumerate() {
            if !self.is_wait(wait) {
                continue;
            }
            for connection in self.outs(wait) {
                if let Some(&t) = index.get(&key(&connection.to)) {
                    if part_of[t] == part_of[w] {
                        returns.insert(connection.id.clone());
                    }
                }
            }
        }
        returns
    }

    /// The connections drawn going back round a loop (16 S79: dashed with a loop mark): each
    /// connection into a box earlier on the way the walk came, when that stretch of the way has
    /// a Wait box in it (a loop without one has none: Health and the Run name it). The walk is the
    /// chart layout's (`flow_layout`'s order): from each start in start order and then the boxes
    /// whose `<lane binding>` names it, then the other lane boxes and last every box not met yet
    /// (both in box order); each connection to its end before the next (16 S19), each box once.
    /// So `S -> W1 -> W2 -> W1` marks `W2 -> W1` only, in whatever order the file lists the
    /// boxes, and a loop entered at its Wait box (`S -> W -> X -> W`) marks `X -> W`, the
    /// connection the chart draws right to left. Same graph, same answer.
    pub fn loop_backs(&self) -> HashSet<ConnectionId> {
        let mut kept_by: HashMap<String, Vec<&str>> = HashMap::new();
        for id in &self.boxes {
            if let Some(binding) = self.lane(id).and_then(|lane| lane.binding.as_deref()) {
                kept_by.entry(key(binding)).or_default().push(id);
            }
        }
        let mut roots: Vec<&str> = Vec::new();
        for start in &self.starts {
            roots.push(&start.start);
            roots.extend(kept_by.get(&key(&start.start)).into_iter().flatten());
        }
        let laned = self.boxes.iter().filter(|id| self.lane(id).is_some());
        roots.extend(laned.chain(&self.boxes).map(String::as_str));
        let mut met: HashSet<String> = HashSet::new();
        let mut backs = HashSet::new();
        for root in roots {
            self.walk_backs(root, &mut met, &mut backs);
        }
        backs
    }

    /// [`loop_backs`](Self::loop_backs)' walk from `root` unless it is met already: every box it
    /// reaches that is not met yet, depth first in run order, on its own stack. A connection into
    /// a box on the way here goes back; it is kept when the way from that box on has a Wait box.
    fn walk_backs(&self, root: &str, met: &mut HashSet<String>, backs: &mut HashSet<ConnectionId>) {
        let root = key(root);
        if !met.insert(root.clone()) {
            return;
        }
        // The way here: each box's place on it, and how many Wait boxes the way has up to each.
        let mut place: HashMap<String, usize> = HashMap::from([(root.clone(), 0)]);
        let mut waits: Vec<usize> = vec![usize::from(self.is_wait(&root))];
        let mut way: Vec<String> = vec![root.clone()];
        let mut calls: Vec<(Vec<&BoxConnection>, usize)> = vec![(self.outs(&root), 0)];
        while let Some((connections, next)) = calls.last_mut() {
            let Some(connection) = connections.get(*next).copied() else {
                calls.pop();
                if let Some(id) = way.pop() {
                    place.remove(&id);
                }
                waits.pop();
                continue;
            };
            *next += 1;
            let to = key(&connection.to);
            if !self.is_box(&to) {
                continue;
            }
            let here = waits.last().copied().unwrap_or(0);
            if let Some(&at) = place.get(&to) {
                let before = if at == 0 { 0 } else { waits[at - 1] };
                if here > before {
                    backs.insert(connection.id.clone());
                }
                continue;
            }
            if !met.insert(to.clone()) {
                continue;
            }
            waits.push(here + usize::from(self.is_wait(&to)));
            place.insert(to.clone(), way.len());
            way.push(to.clone());
            calls.push((self.outs(&to), 0));
        }
    }

    /// The boxes on a path from `start` to a box `target` accepts, the targets included (06 S36:
    /// while paused a start runs only the way to a box that keeps running). A way through a box
    /// that passes nothing on (16 S5) is no way.
    pub fn on_paths_to(&self, start: &str, target: &dyn Fn(&str) -> bool) -> HashSet<BoxId> {
        let reached = self.reach(&[start]);
        let targets: Vec<&str> = reached
            .iter()
            .map(String::as_str)
            .filter(|&id| target(id))
            .collect();
        let back = self.back_from(&targets, true);
        reached
            .iter()
            .filter(|id| back.contains(&key(id)))
            .cloned()
            .collect()
    }

    fn is_box(&self, id: &str) -> bool {
        self.info.contains_key(&key(id))
    }

    fn is_wait(&self, id: &str) -> bool {
        self.kind(id) == Some(WAIT)
    }

    fn add_out(&mut self, from: &str, connections: Vec<BoxConnection>, order: &[String]) {
        let mut points: Vec<PointOut> = order
            .iter()
            .map(|point| PointOut {
                point: point.clone(),
                connections: Vec::new(),
            })
            .collect();
        for connection in connections {
            match points.iter_mut().find(|p| p.point == connection.point) {
                Some(point) => point.connections.push(connection),
                None => points.push(PointOut {
                    point: connection.point.clone(),
                    connections: vec![connection],
                }),
            }
        }
        points.retain(|point| !point.connections.is_empty());
        if points.is_empty() {
            return;
        }
        for point in &mut points {
            point.connections.sort_by_key(|connection| connection.order);
            for connection in &point.connections {
                self.ins
                    .entry(key(&connection.to))
                    .or_default()
                    .push(connection.clone());
            }
        }
        self.out.insert(key(from), points);
    }

    /// The [`key`] of every id that leads to one of `ids` (they included), walking connections
    /// backwards; not through a connection that leaves a box that passes nothing on if `stop`.
    fn back_from(&self, ids: &[&str], stop: bool) -> HashSet<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut stack: Vec<String> = ids.iter().map(|id| key(id)).collect();
        while let Some(id) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            for connection in self.ins(&id) {
                let from = key(&connection.from);
                if !seen.contains(&from) && !(stop && self.stops.contains(&from)) {
                    stack.push(from);
                }
            }
        }
        seen
    }

    /// Each box's place in `boxes`, by [`key`].
    fn box_index(&self) -> HashMap<String, usize> {
        self.boxes
            .iter()
            .enumerate()
            .map(|(i, id)| (key(id), i))
            .collect()
    }

    /// For each box (by its place in `boxes`), the boxes its connections lead to, in run order,
    /// with every Wait box and its connections taken out.
    fn wait_free_successors(&self) -> Vec<Vec<usize>> {
        let index = self.box_index();
        self.boxes
            .iter()
            .map(|id| {
                if self.is_wait(id) {
                    return Vec::new();
                }
                self.outs(id)
                    .into_iter()
                    .filter(|connection| !self.is_wait(&connection.to))
                    .filter_map(|connection| index.get(&key(&connection.to)).copied())
                    .collect()
            })
            .collect()
    }
}

/// The strongly connected parts of the graph `succ` (Tarjan's walk on its own stack), each as
/// the indexes of its boxes.
fn strongly_connected(succ: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let count = succ.len();
    let mut number: Vec<Option<usize>> = vec![None; count];
    let mut low = vec![0usize; count];
    let mut on_stack = vec![false; count];
    let mut stack: Vec<usize> = Vec::new();
    let mut parts = Vec::new();
    let mut next = 0usize;
    for root in 0..count {
        if number[root].is_some() {
            continue;
        }
        number[root] = Some(next);
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        let mut calls: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(&(v, edge)) = calls.last() {
            if let Some(&w) = succ[v].get(edge) {
                if let Some(top) = calls.last_mut() {
                    top.1 += 1;
                }
                match number[w] {
                    None => {
                        number[w] = Some(next);
                        low[w] = next;
                        next += 1;
                        stack.push(w);
                        on_stack[w] = true;
                        calls.push((w, 0));
                    }
                    Some(seen) if on_stack[w] => low[v] = low[v].min(seen),
                    Some(_) => {}
                }
                continue;
            }
            calls.pop();
            if let Some(&(parent, _)) = calls.last() {
                low[parent] = low[parent].min(low[v]);
            }
            if number[v] == Some(low[v]) {
                let mut part = Vec::new();
                while let Some(w) = stack.pop() {
                    on_stack[w] = false;
                    part.push(w);
                    if w == v {
                        break;
                    }
                }
                parts.push(part);
            }
        }
    }
    parts
}

/// The boxes of one strongly connected part in the order a walk from its first box (the lowest
/// index) meets them, following connections in run order and staying inside the part.
fn walk_order(succ: &[Vec<usize>], part: &[usize]) -> Vec<usize> {
    let members: HashSet<usize> = part.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    let mut stack: Vec<usize> = part.iter().copied().min().into_iter().collect();
    while let Some(v) = stack.pop() {
        if !seen.insert(v) {
            continue;
        }
        order.push(v);
        for &w in succ[v].iter().rev() {
            if members.contains(&w) && !seen.contains(&w) {
                stack.push(w);
            }
        }
    }
    order
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_loop_backs;
