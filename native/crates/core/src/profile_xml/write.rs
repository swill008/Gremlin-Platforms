// SPDX-License-Identifier: GPL-3.0-only

//! Writing a profile file: a [`Profile`] and [`Element`] trees into XML text, version 17
//! (16 S3): each input's binding starts with their places, gate places and connections, the
//! boxes with their settings, places, connections and lanes, and the inherited chips' places.

use std::collections::{HashMap, HashSet};

use crate::flow::xml::{
    add_connection, connections_of, free_control_element, lane_of, lane_place_element,
    remove_connection, set_gate_places, set_lane, set_place,
};
use crate::flow::{FlowGraph, Lane, OUT};

use super::{Binding, Element, Input, Node, Profile, CURRENT_VERSION};

/// The profile as XML text, version 17 (header, four-space indent); no byte order mark (see
/// [`to_file_bytes`]).
pub fn write(profile: &Profile) -> String {
    write_filtered(profile, &|_| true)
}

/// [`write`] leaving out the boxes `keep` refuses (the unfinished ones), each with the
/// connections into it (04 S14). The boxes after a refused box are still written.
///
/// What the file gets (04 S14, S31, S68): every box a binding start or a box with a `<lane>`
/// reaches ([`FlowGraph::held`]), in the library's order; every start with a connection that is
/// written (not one into a left-out box) or with a box whose `<lane binding>` names it, in its
/// input's order; an input with no start written is left out.
/// A box nothing reaches and no lane holds (deleted, replaced) stays out. A written box that the
/// left-out boxes leave with no connection into it gets the `<lane>` of the binding that reached
/// it, as every box no connection reaches carries one (04 S14).
pub fn write_filtered(profile: &Profile, keep: &dyn Fn(&Element) -> bool) -> String {
    let written = Written::of(profile, keep);
    let mut root = Element::new("profile");
    // Always the current version, whatever version was read.
    root.set_attribute("version", &CURRENT_VERSION.to_string());
    let mut inputs = Element::new("inputs");
    for input in &profile.inputs {
        let starts: Vec<&Binding> = input
            .bindings
            .iter()
            .filter(|b| written.starts.contains(b.id.as_str()))
            .collect();
        if !starts.is_empty() {
            let node = input_node(input, &starts, &|to| !written.refused.contains(to));
            inputs.children.push(Node::Element(node));
        }
    }
    // The free control boxes, after the inputs (16 S63, D-16-FREE-CONTROL).
    for free in &profile.free_controls {
        inputs
            .children
            .push(Node::Element(free_control_element(free)));
    }
    // GRID hook (D-16-NO-BANDS): the ruler guides, after the free control boxes.
    inputs.children.extend(
        crate::flow::grid::guide_elements(&profile.guides)
            .into_iter()
            .map(Node::Element),
    );
    let mut library = Element::new("library");
    library.children.extend(
        profile
            .library
            .iter()
            .filter(|a| {
                a.attribute("id")
                    .is_some_and(|id| written.boxes.contains(id))
            })
            .map(|a| Node::Element(written.box_element(a))),
    );
    let mut modes = Element::new("modes");
    for mode in &profile.modes {
        let mut node = Element::with_text("mode", &mode.name);
        if let Some(parent) = &mode.parent {
            node.set_attribute("parent", parent);
        }
        modes.children.push(Node::Element(node));
    }
    // The inherited chips' places, in the modes' order (D-16-MOVE-ANY).
    for mode in &profile.modes {
        if let Some(place) = profile.lane_places.get(&mode.name) {
            let node = lane_place_element(&mode.name, *place);
            modes.children.push(Node::Element(node));
        }
    }
    // FRAMES (pf9/frames, D-16-FRAMES): the labelled frames, after the modes, only when there is
    // one (a profile with none is written as it was).
    let frames = crate::flow::frames::frames_element(&profile.frames);
    let mut devices = Element::new("devices");
    for device in &profile.devices {
        let mut node = Element::new("device");
        push_text(&mut node, "device-id", &device.device_id);
        push_text(&mut node, "device-name", &device.device_name);
        devices.children.push(Node::Element(node));
    }
    for section in [
        Some(inputs),
        Some(profile.settings.clone()),
        Some(library),
        Some(modes),
        frames,
        Some(profile.scripts.clone()),
        Some(devices),
    ]
    .into_iter()
    .flatten()
    {
        root.children.push(Node::Element(section));
    }
    // Only when it holds something, so a profile without it is written as before.
    if let Some(layout) = profile
        .flow_layout
        .as_ref()
        .filter(|l| l.elements().next().is_some())
    {
        root.children.push(Node::Element(layout.clone()));
    }
    qualify_namespaces(&mut root);
    let mut out = String::from("<?xml version=\"1.0\" ?>\n");
    write_pretty(&mut out, &root, 0);
    out
}

/// A whole XML document for `root` in the profile file's form: the `<?xml version="1.0" ?>`
/// header, then one element per line with a four-space indent (namespaced names qualified as
/// [`write`] does); no byte order mark. The one XML writer for other files that keep boxes
/// (the Action Library's `.gflow` files).
pub fn document_text(root: &Element) -> String {
    let mut root = root.clone();
    qualify_namespaces(&mut root);
    let mut out = String::from("<?xml version=\"1.0\" ?>\n");
    write_pretty(&mut out, &root, 0);
    out
}

/// Which starts and boxes the file gets, and the lanes the writer adds.
struct Written<'a> {
    starts: HashSet<&'a str>,
    boxes: HashSet<&'a str>,
    /// Boxes a start or a lane reaches that `keep` refused.
    refused: HashSet<&'a str>,
    /// Lanes for written boxes the refused boxes leave with no connection into them.
    lanes: HashMap<&'a str, Lane>,
}

impl<'a> Written<'a> {
    fn of(profile: &'a Profile, keep: &dyn Fn(&Element) -> bool) -> Self {
        let graph = FlowGraph::of(profile);
        let start_ids: Vec<&str> = profile
            .inputs
            .iter()
            .flat_map(|i| i.bindings.iter().map(|b| b.id.as_str()))
            .collect();
        let laned: Vec<(&str, Lane)> = profile
            .library
            .iter()
            .filter_map(|a| Some((a.attribute("id")?, lane_of(a)?)))
            .collect();
        // What the file holds: the one "still covered" rule (04 S14; 3.1).
        let reached: HashSet<String> = graph.held().into_iter().collect();
        let mut boxes = HashSet::new();
        let mut refused = HashSet::new();
        for action in &profile.library {
            let Some(id) = action.attribute("id").filter(|id| reached.contains(*id)) else {
                continue;
            };
            if keep(action) {
                boxes.insert(id);
            } else {
                refused.insert(id);
            }
        }
        let mut lanes = HashMap::new();
        if !refused.is_empty() {
            let is_start: HashSet<&str> = start_ids.iter().copied().collect();
            for action in &profile.library {
                let Some(id) = action.attribute("id").filter(|id| boxes.contains(*id)) else {
                    continue;
                };
                let reached_in_file = graph
                    .ins(id)
                    .iter()
                    .any(|c| is_start.contains(c.from.as_str()) || boxes.contains(c.from.as_str()));
                if lane_of(action).is_some() || reached_in_file {
                    continue;
                }
                if let Some(lane) = owner_lane(&graph, profile, &laned, id) {
                    lanes.insert(id, lane);
                }
            }
        }
        let named: HashSet<String> = profile
            .library
            .iter()
            .filter(|a| a.attribute("id").is_some_and(|id| boxes.contains(id)))
            .filter_map(lane_of)
            .chain(lanes.values().cloned())
            .filter_map(|lane| lane.binding)
            .collect();
        // A start with no connection left once the refused boxes go, and no box placed for it,
        // is not written (04 S68).
        let starts = profile
            .inputs
            .iter()
            .flat_map(|i| &i.bindings)
            .filter(|b| {
                b.connections
                    .iter()
                    .any(|c| !refused.contains(c.to.as_str()))
                    || named.contains(&b.id)
            })
            .map(|b| b.id.as_str())
            .collect();
        Self {
            starts,
            boxes,
            refused,
            lanes,
        }
    }

    /// The box as written: without its connections into refused boxes, with an added lane.
    fn box_element(&self, action: &Element) -> Element {
        let mut out = action.clone();
        for connection in connections_of(action) {
            if self.refused.contains(connection.to.as_str()) {
                remove_connection(&mut out, &connection.id);
            }
        }
        if let Some(lane) = action.attribute("id").and_then(|id| self.lanes.get(id)) {
            set_lane(&mut out, Some(lane.clone()));
        }
        out
    }
}

/// The lane of the first start, then the first box with a lane, that reaches `id`: the binding
/// and mode the box belongs to (04 S14).
fn owner_lane(
    graph: &FlowGraph,
    profile: &Profile,
    laned: &[(&str, Lane)],
    id: &str,
) -> Option<Lane> {
    let reaches = |from: &str| graph.reach(&[from]).iter().any(|b| b == id);
    let from_start = profile.inputs.iter().find_map(|input| {
        let start = input.bindings.iter().find(|b| reaches(b.id.as_str()))?;
        Some(Lane {
            mode: input.mode.clone(),
            binding: Some(start.id.clone()),
        })
    });
    from_start.or_else(|| {
        laned
            .iter()
            .find(|(from, _)| *from != id && reaches(from))
            .map(|(_, lane)| lane.clone())
    })
}

/// The bytes of the saved file: UTF-8 with a byte order mark, as the old program
/// wrote it (`utf-8-sig`).
#[cfg(test)]
pub fn to_file_bytes(profile: &Profile) -> Vec<u8> {
    let mut text = String::from(super::BOM);
    text.push_str(&write(profile));
    text.into_bytes()
}

/// What ElementTree's serializer does with namespaced names:
/// each `{uri}local` becomes `prefix:local`, prefixes `ns0`, `ns1`, ... in the
/// order the namespaces first appear (the well-known ones keep theirs, `xml`
/// is never declared), and the `xmlns:` declarations go first on `root`,
/// sorted by prefix text. Does nothing when no name has a namespace.
pub(crate) fn qualify_namespaces(root: &mut Element) {
    const KNOWN: [(&str, &str); 7] = [
        ("http://www.w3.org/XML/1998/namespace", "xml"),
        ("http://www.w3.org/1999/xhtml", "html"),
        ("http://www.w3.org/1999/02/22-rdf-syntax-ns#", "rdf"),
        ("http://schemas.xmlsoap.org/wsdl/", "wsdl"),
        ("http://www.w3.org/2001/XMLSchema", "xs"),
        ("http://www.w3.org/2001/XMLSchema-instance", "xsi"),
        ("http://purl.org/dc/elements/1.1/", "dc"),
    ];
    fn split(name: &str) -> Option<(&str, &str)> {
        name.strip_prefix('{')?.split_once('}')
    }
    fn find(element: &Element, declared: &mut Vec<(String, String)>) {
        let names = std::iter::once(element.tag.as_str())
            .chain(element.attributes.iter().map(|(k, _)| k.as_str()));
        for name in names {
            let Some((uri, _)) = split(name) else {
                continue;
            };
            if declared.iter().any(|(u, _)| u == uri) {
                continue;
            }
            let prefix = KNOWN.iter().find(|(u, _)| *u == uri).map_or_else(
                || {
                    // "xml" is written but never declared or counted.
                    let counted = declared.iter().filter(|(_, p)| p != "xml").count();
                    format!("ns{counted}")
                },
                |(_, p)| (*p).to_owned(),
            );
            declared.push((uri.to_owned(), prefix));
        }
        for child in element.elements() {
            find(child, declared);
        }
    }
    fn rename(element: &mut Element, declared: &[(String, String)]) {
        let apply = |name: &mut String| {
            if let Some((uri, local)) = split(name) {
                if let Some((_, prefix)) = declared.iter().find(|(u, _)| u == uri) {
                    *name = format!("{prefix}:{local}");
                }
            }
        };
        apply(&mut element.tag);
        for (key, _) in &mut element.attributes {
            apply(key);
        }
        for node in &mut element.children {
            if let Node::Element(child) = node {
                rename(child, declared);
            }
        }
    }
    let mut declared = Vec::new();
    find(root, &mut declared);
    if declared.is_empty() {
        return;
    }
    rename(root, &declared);
    let mut declarations: Vec<(String, String)> = declared
        .into_iter()
        .filter(|(_, prefix)| prefix != "xml")
        .map(|(uri, prefix)| (format!("xmlns:{prefix}"), uri))
        .collect();
    declarations.sort();
    root.attributes.splice(0..0, declarations);
}

fn push_text(parent: &mut Element, tag: &str, text: &str) {
    parent
        .children
        .push(Node::Element(Element::with_text(tag, text)));
}

/// One input as the file writes it, with all its starts: the one writer the profile file,
/// snapshots, Device Pack blocks and the `.gmap` wires all use.
pub fn input_element(input: &Input) -> Element {
    let starts: Vec<&Binding> = input.bindings.iter().collect();
    input_node(input, &starts, &|_| true)
}

/// The input with these starts, each with its connections to the boxes `written` accepts.
fn input_node(input: &Input, starts: &[&Binding], written: &dyn Fn(&str) -> bool) -> Element {
    let mut node = Element::new("input");
    push_text(&mut node, "device-id", &input.device_id);
    push_text(&mut node, "input-type", &input.input_type);
    push_text(&mut node, "mode", &input.mode);
    push_text(&mut node, "input-id", &input.input_id);
    if let Some(uid) = &input.osc_uid {
        push_text(&mut node, "osc-uid", uid);
    }
    for binding in starts {
        node.children
            .push(Node::Element(binding_element(binding, written)));
    }
    if !input.action_name.is_empty() {
        push_text(&mut node, "action-name", &input.action_name);
    }
    node
}

/// A binding start (`<binding id>`): Treat as, the virtual button, the Note, the place, the gate
/// places and the connections from `out` in order, written by `flow::xml` (no `point` attribute on a start).
fn binding_element(binding: &Binding, written: &dyn Fn(&str) -> bool) -> Element {
    let mut entry = Element::new("binding");
    entry.set_attribute("id", &binding.id);
    if let Some(command) = &binding.plugin_command {
        entry.set_attribute("plugin-command", command);
    }
    push_text(&mut entry, "behavior", &binding.behavior);
    if let Some(vb) = &binding.virtual_button {
        entry.children.push(Node::Element(vb.clone()));
    }
    if !binding.note.is_empty() {
        push_text(&mut entry, "note", &binding.note);
    }
    set_place(&mut entry, binding.place);
    set_gate_places(&mut entry, binding.gate_places);
    for connection in binding
        .connections
        .iter()
        .filter(|c| written(c.to.as_str()))
    {
        add_connection(&mut entry, &connection.id, OUT, &connection.to, None);
    }
    entry
}

fn write_start(out: &mut String, element: &Element) {
    out.push('<');
    out.push_str(&element.tag);
    for (name, value) in &element.attributes {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_into(out, value, true);
        out.push('"');
    }
}

/// One element per line, indented; leaves and mixed content on one line.
fn write_pretty(out: &mut String, element: &Element, depth: usize) {
    out.push_str(&"    ".repeat(depth));
    if element.elements().next().is_some() && !element.is_mixed() {
        write_start(out, element);
        out.push_str(">\n");
        for child in element.elements() {
            write_pretty(out, child, depth + 1);
        }
        out.push_str(&"    ".repeat(depth));
        out.push_str("</");
        out.push_str(&element.tag);
        out.push('>');
    } else {
        write_compact(out, element);
    }
    out.push('\n');
}

/// The element exactly as held, nothing added: raw mixed content stays the
/// same size however often it is saved.
fn write_compact(out: &mut String, element: &Element) {
    write_start(out, element);
    if element.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for node in &element.children {
        match node {
            Node::Text(text) => escape_into(out, text, false),
            Node::Element(child) => write_compact(out, child),
        }
    }
    out.push_str("</");
    out.push_str(&element.tag);
    out.push('>');
}

fn escape_into(out: &mut String, text: &str, attribute: bool) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\t' if attribute => out.push_str("&#9;"),
            _ => out.push(c),
        }
    }
}
