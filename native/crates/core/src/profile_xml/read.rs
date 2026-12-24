// SPDX-License-Identifier: GPL-3.0-only

//! Reading a profile file: the XML text into a [`Profile`] and [`Element`] trees.

use std::collections::HashSet;

use crate::error::{ErrorText, GremlinError, Result};

use super::{
    default_settings, Binding, Device, Element, Input, Mode, Node, Profile, BOM, READABLE_VERSIONS,
};

/// Reads a profile file's text (a leading byte order mark is allowed).
pub fn read(text: &str) -> Result<Profile> {
    read_with_warnings(text).map(|(profile, _)| profile)
}

/// [`read`], and what the old profile loader put in `load_warnings`
/// from the mode list (`ModeHierarchy.from_xml`, 04 Q9): a mode with no name
/// left out, a name listed twice kept once, "Default" added when there are no
/// modes, a parent that isn't in the profile or makes a loop (gripe 87: said on screen, and
/// also written to the system log).
pub fn read_with_warnings(text: &str) -> Result<(Profile, Vec<String>)> {
    let root = parse_element(text)?;
    let warnings = mode_warnings(&root);
    for warning in &warnings {
        log::warn!(target: "system", "{warning}");
    }
    Ok((read_root(&root)?, warnings))
}

/// The warnings of reading the mode list.
pub fn mode_warnings(root: &Element) -> Vec<String> {
    let mut out = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for modes in root.elements().filter(|e| e.tag == "modes") {
        for node in modes.elements().filter(|e| e.tag == "mode") {
            let name = node.text().unwrap_or_default();
            if name.split_whitespace().next().is_none() {
                out.push("A mode with no name was left out.".to_owned());
            } else if names.contains(&name) {
                out.push(format!(
                    "The mode '{name}' is listed more than once; it is kept once."
                ));
            } else {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        out.push("This profile has no modes; the mode Default was added.".to_owned());
    }
    let (_, parents) = read_modes(
        root.elements()
            .filter(|e| e.tag == "modes")
            .flat_map(|s| s.elements()),
    );
    out.extend(parents);
    out
}

fn read_root(root: &Element) -> Result<Profile> {
    let version_text = root.attribute("version").unwrap_or("0");
    let version: u32 = version_text.trim().parse().map_err(|_| {
        GremlinError::profile(format!(
            "The profile version '{version_text}' isn't a number."
        ))
    })?;
    if !READABLE_VERSIONS.contains(&version) {
        let readable: Vec<String> = READABLE_VERSIONS.iter().map(u32::to_string).collect();
        return Err(GremlinError::profile(format!(
            "This profile is of version {version}; only versions {} can be read.",
            readable.join(" and ")
        )));
    }

    let sections = |tag: &'static str| root.elements().filter(move |e| e.tag == tag);
    let library: Vec<Element> = sections("library")
        .flat_map(|l| l.elements().filter(|a| a.tag == "action").cloned())
        .collect();
    let known = action_ids(&library);
    let mut inputs = Vec::new();
    for node in sections("inputs").flat_map(|s| s.elements().filter(|e| e.tag == "input")) {
        inputs.push(read_input(node, &known)?);
    }
    let (modes, _) = read_modes(sections("modes").flat_map(|s| s.elements()));
    let devices = sections("devices")
        .flat_map(|s| s.elements().filter(|e| e.tag == "device"))
        .map(|d| {
            Ok(Device {
                device_id: d.required_text("device-id")?,
                device_name: d.required_text("device-name")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Profile {
        version,
        inputs,
        settings: root
            .child("settings")
            .cloned()
            .unwrap_or_else(default_settings),
        library,
        modes,
        scripts: root
            .child("scripts")
            .cloned()
            .unwrap_or_else(|| Element::new("scripts")),
        devices,
    })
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
    Ok(convert(doc.root_element()))
}

fn convert(node: roxmltree::Node<'_, '_>) -> Element {
    let tag = node.tag_name();
    let mut element = Element::new(&qualified(tag.namespace(), tag.name()));
    element.attributes = node
        .attributes()
        .map(|a| (qualified(a.namespace(), a.name()), a.value().to_owned()))
        .collect();
    for child in node.children() {
        if child.is_element() {
            element.children.push(Node::Element(convert(child)));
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
    element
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

/// The ids of these actions, as `normalize_uuid` gives them.
pub(crate) fn action_ids(library: &[Element]) -> HashSet<String> {
    library
        .iter()
        .filter_map(|a| a.attribute("id").map(crate::profile_model::normalize_uuid))
        .collect()
}

/// An input block (`<input>`) over the actions it may name ([`action_ids`]).
pub(crate) fn read_input(node: &Element, known: &HashSet<String>) -> Result<Input> {
    let input_type = node.required_text("input-type")?;
    let device_id = node.required_text("device-id")?;
    let input_id = node.required_text("input-id")?;
    let mut bindings = Vec::new();
    for entry in node.elements().filter(|e| e.tag == "action-configuration") {
        let root_action = entry.required_text("root-action")?;
        // UUIDs are compared (`library.has_action(uuid)`) and named as
        // `str(UUID)`, the input by `InputItem.descriptor()`.
        let wanted = crate::profile_model::normalize_uuid(&root_action);
        if !known.contains(&wanted) {
            return Err(GremlinError::profile(format!(
                "{} links to an invalid library item {wanted}",
                crate::profile_model::python_descriptor_of(&device_id, &input_type, &input_id)
            )));
        }
        let behavior = entry.required_text("behavior")?;
        // Only an axis or hat used as a button has one
        // (the virtual button).
        let needs_virtual_button =
            matches!(input_type.as_str(), "axis" | "hat") && behavior == "button";
        let virtual_button = if needs_virtual_button {
            Some(entry.child("virtual-button").cloned().ok_or_else(|| {
                GremlinError::profile(format!(
                    "Missing virtual-button entry for input {input_id} of device {device_id}"
                ))
            })?)
        } else {
            None
        };
        bindings.push(Binding {
            root_action,
            behavior,
            virtual_button,
        });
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

/// The saved mode order: unnamed modes left
/// out, a name listed twice kept once, Default added when there is none, a
/// missing parent or a loop of parents makes a top-level mode; listed
/// depth-first, roots and children in file order.
/// Also the sentences for a parent that isn't in the profile and for a loop of parents.
fn read_modes<'a>(nodes: impl Iterator<Item = &'a Element>) -> (Vec<Mode>, Vec<String>) {
    let mut said: Vec<String> = Vec::new();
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
            said.push(format!(
                "Mode '{}' names a parent mode '{parent}' that isn't in the profile; \
                 it is kept as a top-level mode.",
                listed[i].name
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
            said.push(format!(
                "Mode '{}' names a parent mode '{parent}' that makes a loop of parents; \
                 it is kept as a top-level mode.",
                listed[i].name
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
