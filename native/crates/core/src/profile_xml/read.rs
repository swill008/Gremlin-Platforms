// SPDX-License-Identifier: GPL-3.0-only

//! Reading a profile file: the XML text into a [`Profile`] and [`Element`] trees. Only version
//! 17 is read (04 S25); the older layouts are refused with [`GremlinError::old_layout`].

use std::collections::BTreeMap;

use crate::error::{
    already_new_layout_sentence, ErrorText, GremlinError, Result, NESTED_TOO_DEEPLY_SENTENCE,
};
use crate::flow::xml::{
    connections_of, for_each_id, free_control_of, fresh_duplicate_ids, gate_places_of,
    gate_sizes_of, lane_place_of, place_of, size_of, FreshIds,
};
use crate::flow::{gate_leaders_of, Place};
use crate::profile_model::normalize_uuid;

use super::{
    default_settings, Binding, Device, Element, Input, LoadWarning, Mode, Node, Profile,
    WarningKind, BOM, CURRENT_VERSION, FLOW_LAYOUT, READABLE_VERSIONS,
};

/// ONE-TIME (OT-8): the versions of the layout before the Binding Flow Editor, each binding a
/// list of actions (04 S25). Once the converter goes they get the "only version 17" sentence.
pub(crate) const OLD_VERSIONS: [u32; 3] = [14, 15, 16];

/// The most levels of elements the reader takes, the root counted as 1. The deepest file the
/// program writes has 8; the reader and what works on its trees (each walks one level per
/// call) stay well inside Windows' 1 MB main-thread stack at this depth (about 2,500 levels
/// overflowed it).
pub const MAX_DEPTH: usize = 256;

/// Reads a profile file's text (a leading byte order mark is allowed).
pub fn read(text: &str) -> Result<Profile> {
    read_with_warnings(text).map(|(profile, _)| profile)
}

/// [`read`], and what the old profile loader put in `load_warnings`
/// from the mode list (`ModeHierarchy.from_xml`, 04 Q9): a mode with no name
/// left out, a name listed twice kept once, "Default" added when there are no
/// modes, a parent that isn't in the profile or makes a loop (gripe 87: said on screen, and
/// also written to the system log).
pub fn read_with_warnings(text: &str) -> Result<(Profile, Vec<LoadWarning>)> {
    read_mended(text, false).map(|(profile, warnings, _)| (profile, warnings))
}

/// [`read_with_warnings`] for the load: the duplicate-id repair ([`fresh_duplicate_ids`], the
/// one owner on every way in; the same file gives the same ids) runs on the blocks as read, and
/// what it did comes back for the load report (post-C batch 1, F1-F3).
pub fn read_with_fresh_ids(text: &str) -> Result<(Profile, Vec<LoadWarning>, FreshIds)> {
    read_mended(text, true)
}

fn read_mended(text: &str, mend: bool) -> Result<(Profile, Vec<LoadWarning>, FreshIds)> {
    let root = parse_element(text)?;
    let version = readable_version(&root)?;
    let warnings = mode_warnings(&root);
    for warning in &warnings {
        crate::log::open_line(warning);
    }
    let (profile, fresh) = read_root(&root, version, mend)?;
    Ok((profile, warnings, fresh))
}

/// The warnings of reading the mode list.
pub fn mode_warnings(root: &Element) -> Vec<LoadWarning> {
    let mut out = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for modes in root.elements().filter(|e| e.tag == "modes") {
        for node in modes.elements().filter(|e| e.tag == "mode") {
            let name = node.text().unwrap_or_default();
            if name.split_whitespace().next().is_none() {
                out.push(LoadWarning::new(
                    WarningKind::Dropped,
                    "A mode with no name was left out.",
                ));
            } else if names.contains(&name) {
                out.push(LoadWarning::new(
                    WarningKind::Dropped,
                    format!("The mode '{name}' is listed more than once; it is kept once."),
                ));
            } else {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        out.push(LoadWarning::new(
            WarningKind::Repaired,
            "This profile has no modes; the mode Default was added.",
        ));
    }
    let (_, parents) = read_modes(
        root.elements()
            .filter(|e| e.tag == "modes")
            .flat_map(|s| s.elements()),
    );
    out.extend(parents);
    out
}

/// The file's version when it can be read: version 17 only (04 S25, 09 S48). Versions 14, 15
/// and 16, and a file of any other version that has the old shape ([`is_old_layout`]), are the
/// old layout; any other version gets "This profile is of version N; only version 17 can be
/// read.". A file that says 14, 15 or 16 but has the new layout's shape and not the old one
/// ([`is_new_layout`]) gets [`already_new_layout_sentence`] (16 S279: found by shape; Update
/// would not convert it).
fn readable_version(root: &Element) -> Result<u32> {
    let version_text = root.attribute("version").unwrap_or("0");
    let version: u32 = version_text.trim().parse().map_err(|_| {
        GremlinError::profile(format!(
            "The profile version '{version_text}' isn't a number."
        ))
    })?;
    // ONE-TIME (OT-8): the old layout, by number and by shape (16 S279).
    let old_shape = is_old_layout(root);
    if OLD_VERSIONS.contains(&version) && !old_shape && is_new_layout(root) {
        return Err(GremlinError::profile(already_new_layout_sentence(version)));
    }
    if OLD_VERSIONS.contains(&version) || old_shape {
        return Err(GremlinError::old_layout());
    }
    if !READABLE_VERSIONS.contains(&version) {
        return Err(GremlinError::profile(format!(
            "This profile is of version {version}; only version {CURRENT_VERSION} can be read."
        )));
    }
    Ok(version)
}

/// ONE-TIME (OT-8): the old layout's shape (16 S279): an `<action-configuration>`, a
/// `<root-action>`, or an `<action-id>` inside an `<action>`, anywhere under `root` (`root`
/// itself included). The converter and every old-layout answer use it: it finds an old profile,
/// a Device Pack's or a Library configuration's profile part and a recovery copy's inner text
/// whatever number they carry.
pub fn is_old_layout(root: &Element) -> bool {
    fn old(element: &Element, in_action: bool) -> bool {
        match element.tag.as_str() {
            "action-configuration" | "root-action" => return true,
            "action-id" if in_action => return true,
            _ => {}
        }
        let in_action = in_action || element.tag == "action";
        element.elements().any(|child| old(child, in_action))
    }
    old(root, false)
}

/// ONE-TIME (OT-8): the new layout's shape (16 S279): a `<binding>` under an `<input>` of
/// `<inputs>`, or a `<connect>` or `<lane>` in an `<action>` of `<library>`. A file with this
/// shape and none of the old one ([`is_old_layout`]) is in the new layout whatever number it
/// says.
pub fn is_new_layout(root: &Element) -> bool {
    let sections = |tag: &'static str| root.elements().filter(move |e| e.tag == tag);
    let starts = sections("inputs")
        .flat_map(|s| s.elements().filter(|e| e.tag == "input"))
        .any(|input| input.child("binding").is_some());
    starts
        || sections("library")
            .flat_map(|l| l.elements().filter(|a| a.tag == "action"))
            .any(|action| action.child("connect").is_some() || action.child("lane").is_some())
}

fn read_root(root: &Element, version: u32, mend: bool) -> Result<(Profile, FreshIds)> {
    let sections = |tag: &'static str| root.elements().filter(move |e| e.tag == tag);
    let mut library: Vec<Element> = sections("library")
        .flat_map(|l| l.elements().filter(|a| a.tag == "action").cloned())
        .collect();
    library.iter_mut().for_each(canonical_ids);
    let mut nodes: Vec<Element> = sections("inputs")
        .flat_map(|s| s.elements().filter(|e| e.tag == "input").cloned())
        .collect();
    nodes.iter_mut().for_each(canonical_ids);
    let fresh = if mend {
        fresh_duplicate_ids(&mut nodes, &mut library)
    } else {
        FreshIds::default()
    };
    let mut inputs = Vec::new();
    for node in &nodes {
        inputs.push(read_input(node)?);
    }
    let (modes, _) = read_modes(sections("modes").flat_map(|s| s.elements()));
    let lane_places = lane_places_of(sections("modes").flat_map(|s| s.elements()), &modes);
    // The free control boxes of the modes the list keeps (16 S63, D-16-FREE-CONTROL).
    let free_controls = sections("inputs")
        .flat_map(|s| s.elements())
        .filter_map(free_control_of)
        .filter(|free| modes.iter().any(|m| m.name == free.mode))
        .collect();
    // FRAMES (pf9/frames, D-16-FRAMES): the labelled frames.
    let frames = crate::flow::frames::frames_of(sections(crate::flow::frames::SECTION));
    // Leaders (to-do 272): the loose leaders, their ids canonical as every id is; one whose
    // attached end names no start or box of the profile is left out.
    let mut leader_sections: Vec<Element> =
        sections(crate::flow::leader::SECTION).cloned().collect();
    leader_sections.iter_mut().for_each(canonical_ids);
    let mut leaders = crate::flow::leader::leaders_of(leader_sections.iter());
    leaders.retain(|leader| {
        let known = |id: &str| {
            library.iter().any(|a| a.attribute("id") == Some(id))
                || inputs
                    .iter()
                    .flat_map(|i: &Input| &i.bindings)
                    .any(|b| b.id == id)
        };
        let out_ok = match &leader.out {
            crate::flow::OutEnd::Point { from, .. } => known(from),
            crate::flow::OutEnd::Free(_) => true,
        };
        let in_ok = match &leader.into {
            crate::flow::InEnd::Box(to) => library.iter().any(|a| a.attribute("id") == Some(to)),
            crate::flow::InEnd::Free(_) => true,
        };
        out_ok && in_ok
    });
    let devices = sections("devices")
        .flat_map(|s| s.elements().filter(|e| e.tag == "device"))
        .map(|d| {
            Ok(Device {
                device_id: d.required_text("device-id")?,
                device_name: d.required_text("device-name")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let profile = Profile {
        version,
        inputs,
        settings: root
            .child("settings")
            .cloned()
            .unwrap_or_else(default_settings),
        library,
        modes,
        lane_places,
        free_controls,
        frames,
        leaders,
        // The View pass (D-16-VIEWS): the editor's views, tolerant of bad entries.
        views: crate::flow::views::views_of(root.child(crate::flow::views::SECTION)),
        // GRID hook (D-16-NO-BANDS): the ruler guides' layout entries in `<inputs>`.
        guides: crate::flow::grid::guides_of(sections("inputs").flat_map(|s| s.elements())),
        scripts: root
            .child("scripts")
            .cloned()
            .unwrap_or_else(|| Element::new("scripts")),
        devices,
        flow_layout: root.child(FLOW_LAYOUT).cloned(),
    };
    Ok((profile, fresh))
}

/// RF-5, the one owner: every id of a box, a start or a connection is made canonical
/// (`normalize_uuid`: lower case, no braces, no `urn:uuid:`) once, as it comes in, so every later
/// compare of two ids is a plain one and agrees with [`FlowGraph`](crate::flow::FlowGraph). Used by
/// every way in: the file reader, a kept copy, a Device Pack snapshot and a Library file. It covers
/// the ids of the one list, [`for_each_id`] (a box's and a start's `id`, a `<connect id>` and
/// `to`, a `<lane binding>`), anywhere under `node` (a box that loops is read as it is: it only
/// walks the tree, 06 S200). An id that is not a UUID stays as written. The starts [`read_input`]
/// returns are read from canonical text too.
pub(crate) fn canonical_ids(node: &mut Element) {
    for_each_id(node, &mut |id| *id = normalize_uuid(id));
}

/// Parses XML text into an [`Element`] tree. White space between the child
/// elements of an element without other text is layout and is dropped; text
/// of leaves and mixed content is kept exactly.
pub fn parse_element(text: &str) -> Result<Element> {
    let text = text.strip_prefix(BOM).unwrap_or(text);
    let doc = roxmltree::Document::parse(text)
        // UNLOGGED: the XML parser's own error, not a GremlinError.
        .map_err(|e| {
            GremlinError::Profile(ErrorText::unlogged(format!(
                "The profile's XML can't be read: {e}"
            )))
        })?;
    // UNLOGGED: like the parser's error, the caller logs why the file can't be read.
    convert(doc.root_element(), 1)
        .ok_or_else(|| GremlinError::Profile(ErrorText::unlogged(NESTED_TOO_DEEPLY_SENTENCE)))
}

/// One element and what it holds, `depth` levels down (the root is 1); None when an element is
/// deeper than [`MAX_DEPTH`] (F7): the file is refused, the walk never runs out of stack.
fn convert(node: roxmltree::Node<'_, '_>, depth: usize) -> Option<Element> {
    if depth > MAX_DEPTH {
        return None;
    }
    let tag = node.tag_name();
    let mut element = Element::new(&qualified(tag.namespace(), tag.name()));
    element.attributes = node
        .attributes()
        .map(|a| (qualified(a.namespace(), a.name()), a.value().to_owned()))
        .collect();
    for child in node.children() {
        if child.is_element() {
            element
                .children
                .push(Node::Element(convert(child, depth + 1)?));
        } else if let Some(text) = child.text().filter(|_| child.is_text()) {
            match element.children.last_mut() {
                Some(Node::Text(last)) => last.push_str(text),
                _ => element.children.push(Node::Text(text.to_owned())),
            }
        }
    }
    let has_elements = element.elements().next().is_some();
    let layout_only = element.children.iter().all(|n| match n {
        Node::Text(t) => t.chars().all(is_xml_space),
        Node::Element(_) => true,
    });
    if has_elements && layout_only {
        element.children.retain(|n| matches!(n, Node::Element(_)));
    }
    element
        .children
        .retain(|n| !matches!(n, Node::Text(t) if t.is_empty()));
    Some(element)
}

/// ElementTree's name for a namespaced tag or attribute: `{uri}local`.
fn qualified(namespace: Option<&str>, local: &str) -> String {
    match namespace {
        Some(uri) => format!("{{{uri}}}{local}"),
        None => local.to_owned(),
    }
}

fn is_xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// An input block (`<input>`) with its binding starts, in order. A connection is kept as read
/// even when no box has its `to` id: the model leaves it out when it opens the profile (04 S26).
pub(crate) fn read_input(node: &Element) -> Result<Input> {
    let input_type = node.required_text("input-type")?;
    let device_id = node.required_text("device-id")?;
    let input_id = node.required_text("input-id")?;
    let mut bindings = Vec::new();
    for entry in node.elements().filter(|e| e.tag == "binding") {
        // RF-5: the start is read from canonical text, so its id and connections are canonical.
        let mut entry = entry.clone();
        canonical_ids(&mut entry);
        bindings.push(read_binding(&entry, &device_id, &input_type, &input_id)?);
    }
    let osc_uid = node
        .child_text("osc-uid")
        .map(|u| u.trim().to_owned())
        .filter(|u| !u.is_empty());
    Ok(Input {
        device_id,
        mode: node.required_text("mode")?,
        input_type,
        input_id,
        osc_uid,
        bindings,
        action_name: node.child_text("action-name").unwrap_or_default(),
    })
}

/// One binding start (`<binding id>`): Treat as, the virtual button an axis or hat used as a
/// button needs (04 S69), the Note, the place and the connections from its point `out`
/// (read by `flow::xml`, the one reader of those children).
fn read_binding(
    entry: &Element,
    device_id: &str,
    input_type: &str,
    input_id: &str,
) -> Result<Binding> {
    let id = entry
        .attribute("id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| {
            GremlinError::profile(format!(
                "Missing binding id for input {input_id} of device {device_id}"
            ))
        })?
        .to_owned();
    let behavior = entry.required_text("behavior")?;
    // Only an axis or hat used as a button has one (the virtual button).
    let needs_virtual_button = matches!(input_type, "axis" | "hat") && behavior == "button";
    let virtual_button = if needs_virtual_button {
        Some(entry.child("virtual-button").cloned().ok_or_else(|| {
            GremlinError::profile(format!(
                "Missing virtual-button entry for input {input_id} of device {device_id}"
            ))
        })?)
    } else {
        None
    };
    Ok(Binding {
        id,
        behavior,
        virtual_button,
        note: entry.child_text("note").unwrap_or_default(),
        plugin_command: entry
            .attribute("plugin-command")
            .filter(|v| !v.is_empty())
            .map(str::to_owned),
        place: place_of(entry),
        gate_places: gate_places_of(entry),
        size: size_of(entry),
        gate_sizes: gate_sizes_of(entry),
        gate_leaders: gate_leaders_of(entry),
        connections: connections_of(entry),
    })
}

/// The inherited chips' places (`<modes><place mode x y>`, D-16-MOVE-ANY), each of a mode the
/// list keeps; the first of a mode wins, and one that isn't two whole numbers is left out.
fn lane_places_of<'a>(
    nodes: impl Iterator<Item = &'a Element>,
    modes: &[Mode],
) -> BTreeMap<String, Place> {
    let mut out = BTreeMap::new();
    for (mode, place) in nodes.filter_map(lane_place_of) {
        if modes.iter().any(|m| m.name == mode) && !out.contains_key(mode) {
            out.insert(mode.to_owned(), place);
        }
    }
    out
}

/// The saved mode order: unnamed modes left
/// out, a name listed twice kept once, Default added when there is none, a
/// missing parent or a loop of parents makes a top-level mode; listed
/// depth-first, roots and children in file order.
/// Also the sentences for a parent that isn't in the profile and for a loop of parents.
fn read_modes<'a>(nodes: impl Iterator<Item = &'a Element>) -> (Vec<Mode>, Vec<LoadWarning>) {
    let mut said: Vec<LoadWarning> = Vec::new();
    let mut listed: Vec<Mode> = Vec::new();
    for node in nodes.filter(|n| n.tag == "mode") {
        let name = node.text().unwrap_or_default();
        if name.split_whitespace().next().is_none() || listed.iter().any(|m| m.name == name) {
            continue;
        }
        listed.push(Mode {
            name,
            parent: node.attribute("parent").map(str::to_owned),
        });
    }
    if listed.is_empty() {
        return (Profile::default().modes, said);
    }
    let mut accepted: Vec<Option<String>> = vec![None; listed.len()];
    for i in 0..listed.len() {
        let Some(parent) = listed[i].parent.clone() else {
            continue;
        };
        if !listed.iter().any(|m| m.name == parent) {
            said.push(LoadWarning::new(
                WarningKind::Repaired,
                format!(
                    "Mode '{}' names a parent mode '{parent}' that isn't in the profile; \
                 it is kept as a top-level mode.",
                    listed[i].name
                ),
            ));
            continue;
        }
        // Walk up the parents accepted so far: reaching this mode is a loop.
        let mut cursor = Some(parent.clone());
        let mut looped = false;
        while let Some(name) = cursor {
            if name == listed[i].name {
                looped = true;
                break;
            }
            cursor = listed
                .iter()
                .position(|m| m.name == name)
                .and_then(|p| accepted[p].clone());
        }
        if looped {
            said.push(LoadWarning::new(
                WarningKind::Repaired,
                format!(
                    "Mode '{}' names a parent mode '{parent}' that makes a loop of parents; \
                 it is kept as a top-level mode.",
                    listed[i].name
                ),
            ));
        } else {
            accepted[i] = Some(parent);
        }
    }
    let mut ordered = Vec::with_capacity(listed.len());
    let mut stack: Vec<usize> = (0..listed.len())
        .filter(|i| accepted[*i].is_none())
        .rev()
        .collect();
    while let Some(i) = stack.pop() {
        ordered.push(Mode {
            name: listed[i].name.clone(),
            parent: accepted[i].clone(),
        });
        let children =
            (0..listed.len()).filter(|c| accepted[*c].as_deref() == Some(&listed[i].name));
        stack.extend(children.collect::<Vec<_>>().into_iter().rev());
    }
    (ordered, said)
}
