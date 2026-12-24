// SPDX-License-Identifier: GPL-3.0-only

//! What one input's History entry covers (08 S2, S142, S143): its starts, every box they reach
//! and every box whose `<lane binding>` names one of its starts, each once, in reach order.
//!
//! [`shape`] is what two copies are compared by: boxes are numbered by that order, so ids never
//! differ (08 S3), places are left out (08 S141, 16 S97), and a connection back into a box
//! already listed is just its number, so a loop through a Wait box is read once and no depth
//! limit cuts a long binding short (08 S143).

use std::collections::{HashMap, HashSet};

use crate::flow::{self, graph::FlowGraph, StartRef};
use crate::profile_xml::{Element, Node};

const BINDING: &str = "binding";

/// The input's starts (`<binding>` children).
fn starts(input: &Element) -> Vec<&Element> {
    input.elements().filter(|e| e.tag == BINDING).collect()
}

pub(crate) fn graph_of(input: &Element, library: &[Element]) -> FlowGraph {
    let parts = starts(input)
        .into_iter()
        .zip(1u32..)
        .map(|(start, n)| {
            let id = start.attribute("id").unwrap_or_default().to_owned();
            let at = StartRef {
                device: String::new(),
                input_type: String::new(),
                input_id: String::new(),
                mode: String::new(),
                start: id,
                n,
            };
            (at, flow::connections_of(start))
        })
        .collect();
    FlowGraph::from_parts(parts, library)
}

/// The ids of the boxes the starts `start_ids` cover, each once, in reach order (`FlowGraph::reach`,
/// 16 S19): those the starts reach, then those whose lane names one of the starts, and what those
/// reach (3.5: "every box its starts reach and every box whose `<lane binding>` names one of its
/// starts"). The one rule of what an input covers in History and in the diff.
pub(crate) fn covered_ids(
    graph: &FlowGraph,
    start_ids: &[&str],
    library: &[Element],
) -> Vec<String> {
    let mut found = graph.reach(start_ids);
    let mut seen: HashSet<String> = found.iter().cloned().collect();
    for id in library
        .iter()
        .filter(|b| {
            flow::lane_of(b)
                .and_then(|lane| lane.binding)
                .is_some_and(|binding| start_ids.contains(&binding.as_str()))
        })
        .filter_map(|b| b.attribute("id"))
    {
        for more in graph.reach(&[id]) {
            if seen.insert(more.clone()) {
                found.push(more);
            }
        }
    }
    found
}

/// The indexes (into `library`) of the boxes this input covers ([`covered_ids`]).
pub(crate) fn reached(input: &Element, library: &[Element]) -> Vec<usize> {
    let graph = graph_of(input, library);
    let ids: Vec<&str> = starts(input)
        .iter()
        .map(|s| s.attribute("id").unwrap_or_default())
        .collect();
    let position: HashMap<&str, usize> = library
        .iter()
        .enumerate()
        .filter_map(|(i, b)| Some((b.attribute("id")?, i)))
        .rev()
        .collect();
    covered_ids(&graph, &ids, library)
        .iter()
        .filter_map(|id| position.get(id.as_str()).copied())
        .collect()
}

/// A copy for comparing: no `id` attribute, no place, connection or lane, white space trimmed.
fn plain(element: &Element) -> Element {
    Element {
        tag: element.tag.clone(),
        attributes: element
            .attributes
            .iter()
            .filter(|(k, _)| k != "id")
            .cloned()
            .collect(),
        children: element
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Element(c) if matches!(c.tag.as_str(), "place" | "connect" | "lane") => None,
                Node::Element(c) => Some(Node::Element(plain(c))),
                Node::Text(t) => {
                    let t = t.trim();
                    (!t.is_empty()).then(|| Node::Text(t.to_owned()))
                }
            })
            .collect(),
    }
}

fn connect(point: &str, order: u32, to: &str) -> Node {
    let mut c = Element::new("connect");
    c.set_attribute("point", point);
    c.set_attribute("order", &order.to_string());
    c.set_attribute("to", to);
    Node::Element(c)
}

/// What two copies of this input are compared by: the input's own settings, each start with its
/// connections, and each box (settings, connections, lane) numbered by reach order. No id, no
/// place.
pub(crate) fn shape(input: &Element, library: &[Element], boxes: &[usize]) -> Element {
    let number: HashMap<&str, usize> = boxes
        .iter()
        .enumerate()
        .filter_map(|(k, &i)| Some((library[i].attribute("id")?, k)))
        .collect();
    let start_ids: Vec<&str> = starts(input)
        .iter()
        .map(|s| s.attribute("id").unwrap_or_default())
        .collect();
    let target = |to: &str| match number.get(to) {
        Some(k) => format!("box {}", k + 1),
        None => "nothing".to_owned(),
    };
    let mut out = Element::new(&input.tag);
    out.attributes = input.attributes.clone();
    for node in &input.children {
        match node {
            Node::Element(child) if child.tag == BINDING => {
                let mut start = plain(child);
                for c in flow::connections_of(child) {
                    start
                        .children
                        .push(connect(&c.point, c.order, &target(&c.to)));
                }
                out.children.push(Node::Element(start));
            }
            Node::Element(child) => out.children.push(Node::Element(plain(child))),
            Node::Text(_) => {}
        }
    }
    for &i in boxes {
        let source = &library[i];
        let mut copy = plain(source);
        for c in flow::connections_of(source) {
            copy.children
                .push(connect(&c.point, c.order, &target(&c.to)));
        }
        if let Some(lane) = flow::lane_of(source) {
            let mut l = Element::new("lane");
            l.set_attribute("mode", &lane.mode);
            if let Some(binding) = lane.binding {
                let n = start_ids.iter().position(|s| *s == binding);
                l.set_attribute("binding", &n.map_or(0, |n| n + 1).to_string());
            }
            copy.children.push(Node::Element(l));
        }
        out.children.push(Node::Element(copy));
    }
    out
}
