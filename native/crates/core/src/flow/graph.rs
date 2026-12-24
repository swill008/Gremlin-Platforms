// SPDX-License-Identifier: GPL-3.0-only

//! The one walker of connections (16 S2, S19, S24-S27; 06 S200). Every walk keeps a seen-set and
//! its own stack, so a file whose connections loop never hangs the program and a long chain never
//! overflows the thread's stack; each box is counted once.
//!
//! A box is a Wait box when its kind is [`WAIT`]. A loop is allowed only when every way round it
//! passes a Wait box (16 S24); the boxes of a loop without one are what the Run leaves out and
//! Health names (16 S25, S26).

use std::collections::{HashMap, HashSet};

use super::{xml, BoxConnection, BoxId, ConnectionId, StartRef, OUT};
use crate::action_registry::{self, WAIT};
use crate::profile_xml::Element;

/// One point of a box or start and the connections leaving it, lowest number first.
#[derive(Debug, Clone)]
struct PointOut {
    point: String,
    connections: Vec<BoxConnection>,
}

/// The boxes, starts and connections of a profile (or of a part of one).
#[derive(Debug, Clone, Default)]
pub struct FlowGraph {
    /// Every box's id, in the order given.
    boxes: Vec<BoxId>,
    /// Each box's kind (its `type`).
    kinds: HashMap<BoxId, String>,
    starts: Vec<StartRef>,
    /// The points of each box and start that has connections, in point order.
    out: HashMap<BoxId, Vec<PointOut>>,
    /// The connections into each id: the starts' first, in start order, then the boxes', in box
    /// order, each in point order then number.
    ins: HashMap<BoxId, Vec<BoxConnection>>,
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
            if graph.kinds.contains_key(id) {
                continue;
            }
            let kind = element.attribute("type").unwrap_or_default();
            graph.kinds.insert(id.to_owned(), kind.to_owned());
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

    /// The box's kind; None for a start and for an id that is no box.
    pub fn kind(&self, id: &str) -> Option<&str> {
        self.kinds.get(id).map(String::as_str)
    }

    /// Every box's id, in the order the graph was given them.
    pub fn boxes(&self) -> &[BoxId] {
        &self.boxes
    }

    /// The connections leaving `point` of the box or start `from`, lowest number first (16 S19).
    pub fn out(&self, from: &str, point: &str) -> &[BoxConnection] {
        let found = self
            .out
            .get(from)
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
            .get(from)
            .into_iter()
            .flatten()
            .flat_map(|point| &point.connections)
            .collect()
    }

    /// Every connection into `to` (16 S2: several may arrive at one box).
    pub fn ins(&self, to: &str) -> &[BoxConnection] {
        match self.ins.get(to) {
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
    /// (16 S19). A connection to an id that is no box leads nowhere.
    pub fn reach(&self, from: &[&str]) -> Vec<BoxId> {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut found = Vec::new();
        let mut stack: Vec<&str> = from.iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            if self.is_box(id) {
                found.push(id.to_owned());
            }
            for connection in self.outs(id).into_iter().rev() {
                let to = connection.to.as_str();
                if self.is_box(to) && !seen.contains(to) {
                    stack.push(to);
                }
            }
        }
        found
    }

    /// The starts that reach the box `id`, in start order: the users of a box (04 S71, 05 S62).
    pub fn starts_reaching(&self, id: &str) -> Vec<StartRef> {
        let back = self.back_from(&[id]);
        self.starts
            .iter()
            .filter(|start| back.contains(start.start.as_str()))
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
        let mut seen: HashSet<&str> = HashSet::new();
        let mut stack = vec![to];
        while let Some(id) = stack.pop() {
            if id == from {
                return true;
            }
            if !seen.insert(id) {
                continue;
            }
            for connection in self.outs(id) {
                let next = connection.to.as_str();
                if self.is_box(next) && !self.is_wait(next) && !seen.contains(next) {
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

    /// The connections that close a loop through a Wait box (16 S79: drawn dashed with a loop
    /// mark): walking from the starts, then from the boxes no connection reaches, then from any
    /// box left, in run order (16 S19), a connection back to a box the walk is still inside,
    /// when that way round holds a Wait box. For a loop entered at its Wait box it is the
    /// connection back into the Wait box; for one entered before it, the one the Wait box sends
    /// back to the earlier box. A loop without a Wait box has none (Health and the Run name it).
    pub fn loop_returns(&self) -> HashSet<ConnectionId> {
        let mut returns = HashSet::new();
        let mut done: HashSet<&str> = HashSet::new();
        let unreached = self.unreached();
        let roots = self
            .starts
            .iter()
            .map(|start| start.start.as_str())
            .chain(unreached.iter().map(String::as_str))
            .chain(self.boxes.iter().map(String::as_str));
        for root in roots {
            if !done.contains(root) {
                self.mark_returns(root, &mut done, &mut returns);
            }
        }
        returns
    }

    /// The boxes on a path from `start` to a box `target` accepts, the targets included (06 S36:
    /// while paused a start runs only the way to a box that keeps running).
    pub fn on_paths_to(&self, start: &str, target: &dyn Fn(&str) -> bool) -> HashSet<BoxId> {
        let reached = self.reach(&[start]);
        let targets: Vec<&str> = reached
            .iter()
            .map(String::as_str)
            .filter(|&id| target(id))
            .collect();
        let back = self.back_from(&targets);
        reached
            .iter()
            .filter(|id| back.contains(id.as_str()))
            .cloned()
            .collect()
    }

    /// The boxes no connection reaches, in box order (they keep a `<lane>`, 04 S14).
    pub fn unreached(&self) -> Vec<BoxId> {
        self.boxes
            .iter()
            .filter(|id| self.ins(id.as_str()).is_empty())
            .cloned()
            .collect()
    }

    fn is_box(&self, id: &str) -> bool {
        self.kinds.contains_key(id)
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
                    .entry(connection.to.clone())
                    .or_default()
                    .push(connection.clone());
            }
        }
        self.out.insert(from.to_owned(), points);
    }

    /// Every id that leads to one of `ids` (they included), walking connections backwards.
    fn back_from<'a>(&'a self, ids: &[&'a str]) -> HashSet<&'a str> {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut stack: Vec<&str> = ids.to_vec();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            for connection in self.ins(id) {
                if !seen.contains(connection.from.as_str()) {
                    stack.push(&connection.from);
                }
            }
        }
        seen
    }

    /// For each box (by its place in `boxes`), the boxes its connections lead to, in run order,
    /// with every Wait box and its connections taken out.
    fn wait_free_successors(&self) -> Vec<Vec<usize>> {
        let index: HashMap<&str, usize> = self
            .boxes
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i))
            .collect();
        self.boxes
            .iter()
            .map(|id| {
                if self.is_wait(id) {
                    return Vec::new();
                }
                self.outs(id)
                    .into_iter()
                    .filter(|connection| !self.is_wait(&connection.to))
                    .filter_map(|connection| index.get(connection.to.as_str()).copied())
                    .collect()
            })
            .collect()
    }

    /// One walk of [`Self::loop_returns`] from `root`: depth first, in run order, keeping the
    /// path it is inside.
    fn mark_returns<'a>(
        &'a self,
        root: &'a str,
        done: &mut HashSet<&'a str>,
        returns: &mut HashSet<ConnectionId>,
    ) {
        let mut path: Vec<&'a str> = vec![root];
        let mut on_path: HashMap<&'a str, usize> = HashMap::from([(root, 0)]);
        let mut calls: Vec<(Vec<&'a BoxConnection>, usize)> = vec![(self.outs(root), 0)];
        loop {
            let Some((connections, next)) = calls.last_mut() else {
                break;
            };
            let Some(connection) = connections.get(*next).copied() else {
                calls.pop();
                if let Some(id) = path.pop() {
                    on_path.remove(id);
                    done.insert(id);
                }
                continue;
            };
            *next += 1;
            let to = connection.to.as_str();
            if !self.is_box(to) || done.contains(to) {
                continue;
            }
            if let Some(&at) = on_path.get(to) {
                if path[at..].iter().any(|id| self.is_wait(id)) {
                    returns.insert(connection.id.clone());
                }
                continue;
            }
            on_path.insert(to, path.len());
            path.push(to);
            calls.push((self.outs(to), 0));
        }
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
