// SPDX-License-Identifier: GPL-3.0-only

//! What differs between two profiles, field by field (13 S150: `profile.diff`, `history.diff`).
//!
//! One owner for the compare: both calls read two profile texts and give them to
//! [`diff_texts`]. It only reads; nothing is opened, loaded or written.
//!
//! A difference has a path, `a` and `b` (null where the field is missing on that side):
//!
//! - `version`; `modes.<mode>.parent` (empty for a top-level mode, null for a missing mode);
//!   `devices.<device id>.name`; `settings...`; `scripts...`.
//! - `modes.<mode>.bindings[<device>/<type>/<input>]` is one bound input (a second input with
//!   the same identity gets `#2`, `#3`...): its `action_name`, `osc_uid`, and each binding start
//!   as `configs[<n>]` with its `behavior`, `virtual_button...` and `note`.
//! - Under a start, `configs[<n>].boxes[<k>]` is the k-th box its connections reach, in the order
//!   a press reaches them (boxes it keeps by their lane follow): `.@type` and its settings,
//!   field by field. A box is named by that place, never by its id.
//! - `configs[<n>].connections[<from>.<point>#<order>]` is one connection, `<from>` being `start`
//!   or `boxes[<k>]`, its value `boxes[<j>]` (`nothing` for a box that isn't there): where it goes
//!   and its order number on that point.
//! - `library[<k>]...` is a box no start reaches, by its place among those.
//! - A box's place and every id are never a difference (08 S146); a profile in the old layout is
//!   converted in memory first, and the file is not changed.
//! - Inside an element: `@name` is an attribute, a child element is `.tag` (`.tag[<n>]` when
//!   either side has more than one), the text of an element is the element's own path.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::error::{GremlinError, Quiet, Result};
use crate::flow::{self, FlowGraph};
use crate::history_profile::old_entry;
use crate::profile_xml::{self, Binding, Element, Input, Profile};

/// One field that differs; `a` or `b` is `None` where the field is missing on that side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub path: String,
    pub a: Option<String>,
    pub b: Option<String>,
}

impl Difference {
    pub fn to_json(&self) -> Value {
        json!({ "path": self.path, "a": self.a, "b": self.b })
    }
}

/// The compare's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub differences: Vec<Difference>,
    /// How many fields are the same on both sides.
    pub same: usize,
}

impl Diff {
    pub fn differences_json(&self) -> Vec<Value> {
        self.differences.iter().map(Difference::to_json).collect()
    }
}

/// Compares two profile files given as text. An unreadable profile is an error naming why;
/// nothing is logged for it (the caller says it).
pub fn diff_texts(a: &str, b: &str) -> Result<Diff> {
    let _quiet = Quiet::enter();
    for text in [a, b] {
        // Any other XML would read as an empty profile.
        if profile_xml::parse_element(text)?.tag != "profile" {
            return Err(GremlinError::profile("That file isn't a profile."));
        }
    }
    // ONE-TIME (OT-8): a file in the old layout is converted in memory first (08 S146).
    let a = old_entry::profile_in_new_layout(a).map_err(GremlinError::profile)?;
    let b = old_entry::profile_in_new_layout(b).map_err(GremlinError::profile)?;
    let a = profile_xml::read(&a)?;
    let b = profile_xml::read(&b)?;
    Ok(diff_profiles(&a, &b))
}

/// Compares two read profiles.
pub fn diff_profiles(a: &Profile, b: &Profile) -> Diff {
    let mut out = Out::default();
    out.leaf(
        "version".to_owned(),
        Some(a.version.to_string()),
        Some(b.version.to_string()),
    );
    diff_modes(a, b, &mut out);
    diff_devices(a, b, &mut out);
    diff_element("settings", Some(&a.settings), Some(&b.settings), &mut out);
    diff_element("scripts", Some(&a.scripts), Some(&b.scripts), &mut out);
    diff_inputs(a, b, &mut out);
    Diff {
        differences: out.differences,
        same: out.same,
    }
}

#[derive(Default)]
struct Out {
    differences: Vec<Difference>,
    same: usize,
}

impl Out {
    fn leaf(&mut self, path: String, a: Option<String>, b: Option<String>) {
        if a == b {
            if a.is_some() {
                self.same += 1;
            }
        } else {
            self.differences.push(Difference { path, a, b });
        }
    }
}

/// The first time each name is met, a's names then b's.
fn union<'a>(a: impl Iterator<Item = &'a str>, b: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut names: Vec<&'a str> = Vec::new();
    let mut seen: HashSet<&'a str> = HashSet::new();
    for name in a.chain(b) {
        if seen.insert(name) {
            names.push(name);
        }
    }
    names
}

fn diff_modes(a: &Profile, b: &Profile, out: &mut Out) {
    let parent_of = |p: &Profile, name: &str| {
        p.modes
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.parent.clone().unwrap_or_default())
    };
    let names = union(
        a.modes.iter().map(|m| m.name.as_str()),
        b.modes.iter().map(|m| m.name.as_str()),
    );
    for name in names {
        out.leaf(
            format!("modes.{name}.parent"),
            parent_of(a, name),
            parent_of(b, name),
        );
    }
}

fn diff_devices(a: &Profile, b: &Profile, out: &mut Out) {
    let name_of = |p: &Profile, id: &str| {
        p.devices
            .iter()
            .find(|d| d.device_id == id)
            .map(|d| d.device_name.clone())
    };
    let ids = union(
        a.devices.iter().map(|d| d.device_id.as_str()),
        b.devices.iter().map(|d| d.device_id.as_str()),
    );
    for id in ids {
        out.leaf(format!("devices.{id}.name"), name_of(a, id), name_of(b, id));
    }
}

/// A start's box in the compare: the boxes it covers, by reach order, and where each connection
/// goes. No id appears in it (08 S146).
struct StartView<'a> {
    start: &'a Binding,
    boxes: Vec<&'a Element>,
    /// (`start.out#1`, `boxes[1]`): where each connection leaves from and goes to.
    edges: Vec<(String, String)>,
}

fn start_views<'a>(
    profile: &'a Profile,
    graph: &FlowGraph,
    input: &'a Input,
) -> Vec<StartView<'a>> {
    let by_id: HashMap<&str, &Element> = profile
        .library
        .iter()
        .rev()
        .filter_map(|b| Some((b.attribute("id")?, b)))
        .collect();
    input
        .bindings
        .iter()
        .map(|start| {
            let mut ids = graph.reach(&[start.id.as_str()]);
            let laned: Vec<&str> = profile
                .library
                .iter()
                .filter(|b| flow::lane_of(b).and_then(|l| l.binding).as_deref() == Some(&start.id))
                .filter_map(|b| b.attribute("id"))
                .collect();
            for id in laned {
                for more in graph.reach(&[id]) {
                    if !ids.contains(&more) {
                        ids.push(more);
                    }
                }
            }
            let boxes: Vec<&Element> = ids
                .iter()
                .filter_map(|id| by_id.get(id.as_str()).copied())
                .collect();
            let place = |id: &str| {
                ids.iter()
                    .position(|x| x == id)
                    .map_or_else(|| "nothing".to_owned(), |k| format!("boxes[{k}]"))
            };
            let mut edges = Vec::new();
            let mut from = |label: String, id: &str| {
                for c in graph.outs(id) {
                    edges.push((format!("{label}.{}#{}", c.point, c.order), place(&c.to)));
                }
            };
            from("start".to_owned(), &start.id);
            for (k, id) in ids.iter().enumerate() {
                from(format!("boxes[{k}]"), id);
            }
            StartView {
                start,
                boxes,
                edges,
            }
        })
        .collect()
}

/// One bound input's identity: mode, then `device/type/input` (with `#n` for a repeat).
fn keyed(profile: &Profile) -> Vec<((String, String), &Input)> {
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    let mut keyed = Vec::new();
    for input in &profile.inputs {
        let label = format!(
            "{}/{}/{}",
            input.device_id, input.input_type, input.input_id
        );
        let count = seen.entry((input.mode.clone(), label.clone())).or_insert(0);
        *count += 1;
        let label = if *count > 1 {
            format!("{label}#{count}")
        } else {
            label
        };
        keyed.push(((input.mode.clone(), label), input));
    }
    keyed
}

fn diff_inputs(a: &Profile, b: &Profile, out: &mut Out) {
    let (graph_a, graph_b) = (FlowGraph::of(a), FlowGraph::of(b));
    let (keys_a, keys_b) = (keyed(a), keyed(b));
    let find_a: HashMap<&(String, String), &Input> = keys_a.iter().map(|(k, i)| (k, *i)).collect();
    let find_b: HashMap<&(String, String), &Input> = keys_b.iter().map(|(k, i)| (k, *i)).collect();
    let mut order: Vec<&(String, String)> = Vec::new();
    let mut seen: HashSet<&(String, String)> = HashSet::new();
    for (key, _) in keys_a.iter().chain(keys_b.iter()) {
        if seen.insert(key) {
            order.push(key);
        }
    }
    let (mut covered_a, mut covered_b) = (HashSet::new(), HashSet::new());
    for key in order {
        let (ia, ib) = (find_a.get(key).copied(), find_b.get(key).copied());
        let prefix = format!("modes.{}.bindings[{}]", key.0, key.1);
        out.leaf(
            format!("{prefix}.action_name"),
            ia.map(|i| i.action_name.clone()),
            ib.map(|i| i.action_name.clone()),
        );
        out.leaf(
            format!("{prefix}.osc_uid"),
            ia.and_then(|i| i.osc_uid.clone()),
            ib.and_then(|i| i.osc_uid.clone()),
        );
        let views = |p: &'_ Profile, g: &FlowGraph, i: Option<&'_ Input>| {
            i.map_or_else(Vec::new, |i| start_views(p, g, i))
        };
        let (va, vb) = (views(a, &graph_a, ia), views(b, &graph_b, ib));
        for view in &va {
            covered_a.extend(view.boxes.iter().map(|e| std::ptr::from_ref(*e)));
        }
        for view in &vb {
            covered_b.extend(view.boxes.iter().map(|e| std::ptr::from_ref(*e)));
        }
        for n in 0..va.len().max(vb.len()) {
            let (sa, sb) = (va.get(n), vb.get(n));
            let config = format!("{prefix}.configs[{n}]");
            diff_start(&config, sa, sb, out);
        }
    }
    // Boxes no start reaches, by their place among those, and their connections.
    let loose = |p: &Profile, g: &FlowGraph, covered: &HashSet<*const Element>| {
        let boxes: Vec<&Element> = p
            .library
            .iter()
            .filter(|e| !covered.contains(&std::ptr::from_ref(*e)))
            .collect();
        let place = |id: &str| {
            boxes
                .iter()
                .position(|e| e.attribute("id") == Some(id))
                .map_or_else(|| "nothing".to_owned(), |k| format!("library[{k}]"))
        };
        let mut edges: Vec<(String, String)> = Vec::new();
        for (k, e) in boxes.iter().enumerate() {
            for c in g.outs(e.attribute("id").unwrap_or_default()) {
                edges.push((
                    format!("library[{k}].{}#{}", c.point, c.order),
                    place(&c.to),
                ));
            }
        }
        let settings: Vec<Element> = boxes.iter().map(|e| flow::settings_of(e)).collect();
        (settings, edges)
    };
    let (left_a, edges_a) = loose(a, &graph_a, &covered_a);
    let (left_b, edges_b) = loose(b, &graph_b, &covered_b);
    for k in 0..left_a.len().max(left_b.len()) {
        diff_element(&format!("library[{k}]"), left_a.get(k), left_b.get(k), out);
    }
    diff_edges("", &edges_a, &edges_b, out);
}

/// The connections of two sides, each `(where from, where to)`, by what leaves from where.
fn diff_edges(prefix: &str, a: &[(String, String)], b: &[(String, String)], out: &mut Out) {
    let keys = union(
        a.iter().map(|(k, _)| k.as_str()),
        b.iter().map(|(k, _)| k.as_str()),
    );
    let to = |list: &[(String, String)], key: &str| {
        list.iter()
            .find(|(k, _)| k == key)
            .map(|(_, to)| to.clone())
    };
    for key in keys {
        let path = if prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{prefix}.connections[{key}]")
        };
        out.leaf(path, to(a, key), to(b, key));
    }
}

/// One start of an input on both sides: Treat as, its settings, its boxes and connections.
fn diff_start(config: &str, a: Option<&StartView<'_>>, b: Option<&StartView<'_>>, out: &mut Out) {
    let start = |v: Option<&StartView<'_>>| v.map(|v| v.start);
    out.leaf(
        format!("{config}.behavior"),
        start(a).map(|s| s.behavior.clone()),
        start(b).map(|s| s.behavior.clone()),
    );
    out.leaf(
        format!("{config}.note"),
        start(a).map(|s| s.note.clone()),
        start(b).map(|s| s.note.clone()),
    );
    diff_element(
        &format!("{config}.virtual_button"),
        start(a).and_then(|s| s.virtual_button.as_ref()),
        start(b).and_then(|s| s.virtual_button.as_ref()),
        out,
    );
    let count = |v: Option<&StartView<'_>>| v.map_or(0, |v| v.boxes.len());
    for k in 0..count(a).max(count(b)) {
        let settings = |v: Option<&StartView<'_>>| {
            v.and_then(|v| v.boxes.get(k)).map(|e| flow::settings_of(e))
        };
        diff_element(
            &format!("{config}.boxes[{k}]"),
            settings(a).as_ref(),
            settings(b).as_ref(),
            out,
        );
    }
    let edges = |v: Option<&StartView<'_>>| -> Vec<(String, String)> {
        v.map_or_else(Vec::new, |v| v.edges.clone())
    };
    diff_edges(config, &edges(a), &edges(b), out);
}

/// The fields of two elements (either may be missing), as the module comment says.
fn diff_element(path: &str, a: Option<&Element>, b: Option<&Element>, out: &mut Out) {
    let Some(tag) = a.or(b).map(|e| e.tag.as_str()) else {
        return;
    };
    let names = union(
        a.into_iter()
            .flat_map(|e| e.attributes.iter().map(|(k, _)| k.as_str())),
        b.into_iter()
            .flat_map(|e| e.attributes.iter().map(|(k, _)| k.as_str())),
    );
    for name in names {
        // A profile names its own boxes with ids; they say nothing about the box (08 S146).
        if name == "id" && tag == "action" {
            continue;
        }
        let value = |e: Option<&Element>| e.and_then(|e| e.attribute(name)).map(str::to_owned);
        out.leaf(format!("{path}.@{name}"), value(a), value(b));
    }
    let (text_a, text_b) = (a.and_then(Element::text), b.and_then(Element::text));
    if text_a.is_some() || text_b.is_some() {
        out.leaf(path.to_owned(), text_a, text_b);
    }
    let (kids_a, kids_b) = (children(a), children(b));
    let tags = union(
        kids_a.iter().map(|e| e.tag.as_str()),
        kids_b.iter().map(|e| e.tag.as_str()),
    );
    for child in tags {
        let (list_a, list_b) = (with_tag(&kids_a, child), with_tag(&kids_b, child));
        let many = list_a.len().max(list_b.len());
        for n in 0..many {
            let name = if many == 1 {
                format!("{path}.{child}")
            } else {
                format!("{path}.{child}[{n}]")
            };
            diff_element(&name, list_a.get(n).copied(), list_b.get(n).copied(), out);
        }
    }
}

fn children(element: Option<&Element>) -> Vec<&Element> {
    element.map_or_else(Vec::new, |e| e.elements().collect())
}

fn with_tag<'a>(kids: &[&'a Element], tag: &str) -> Vec<&'a Element> {
    kids.iter().filter(|e| e.tag == tag).copied().collect()
}

#[cfg(test)]
mod tests;
