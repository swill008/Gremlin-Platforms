// SPDX-License-Identifier: GPL-3.0-only

//! Writing a profile file: a [`Profile`] and [`Element`] trees into XML text.

use super::{Element, Input, Node, Profile, CURRENT_VERSION};

/// The profile as XML text, in the old layout (header, four-space indent);
/// no byte order mark (see [`to_file_bytes`]).
pub fn write(profile: &Profile) -> String {
    write_filtered(profile, &|_| true)
}

/// [`write`] leaving out the actions `keep` refuses (as the old library writer left out
/// what is not valid). What the refused actions hold is still written when an input
/// reaches it: the file gets the actions an input uses, valid or not decided one by one.
pub fn write_filtered(profile: &Profile, keep: &dyn Fn(&Element) -> bool) -> String {
    let mut root = Element::new("profile");
    // Always the current version, whatever version was read
    // (`version` is set to the current version).
    root.set_attribute("version", &CURRENT_VERSION.to_string());
    let mut inputs = Element::new("inputs");
    for input in profile.inputs.iter().filter(|i| !i.bindings.is_empty()) {
        inputs.children.push(Node::Element(input_element(input)));
    }
    // Only what an input uses:
    // deleted, replaced and draft actions stay out of the file.
    let roots: Vec<String> = profile
        .inputs
        .iter()
        .flat_map(|i| i.bindings.iter().map(|b| b.root_action.clone()))
        .collect();
    let used: std::collections::HashSet<&str> =
        crate::profile_model::actions::reachable(&profile.library, &roots)
            .into_iter()
            .collect();
    let mut library = Element::new("library");
    library.children.extend(
        profile
            .library
            .iter()
            .filter(|a| a.attribute("id").is_some_and(|id| used.contains(id)))
            .filter(|a| keep(a))
            .cloned()
            .map(Node::Element),
    );
    let mut modes = Element::new("modes");
    for mode in &profile.modes {
        let mut node = Element::with_text("mode", &mode.name);
        if let Some(parent) = &mode.parent {
            node.set_attribute("parent", parent);
        }
        modes.children.push(Node::Element(node));
    }
    let mut devices = Element::new("devices");
    for device in &profile.devices {
        let mut node = Element::new("device");
        push_text(&mut node, "device-id", &device.device_id);
        push_text(&mut node, "device-name", &device.device_name);
        devices.children.push(Node::Element(node));
    }
    for section in [
        inputs,
        profile.settings.clone(),
        library,
        modes,
        profile.scripts.clone(),
        devices,
    ] {
        root.children.push(Node::Element(section));
    }
    qualify_namespaces(&mut root);
    let mut out = String::from("<?xml version=\"1.0\" ?>\n");
    write_pretty(&mut out, &root, 0);
    out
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

/// One binding's input as the file writes it: the one writer
/// the profile file, snapshots, Device Pack blocks and the `.gmap` wires all use.
pub fn input_element(input: &Input) -> Element {
    let mut node = Element::new("input");
    push_text(&mut node, "device-id", &input.device_id);
    push_text(&mut node, "input-type", &input.input_type);
    push_text(&mut node, "mode", &input.mode);
    push_text(&mut node, "input-id", &input.input_id);
    if let Some(uid) = &input.osc_uid {
        push_text(&mut node, "osc-uid", uid);
    }
    for binding in &input.bindings {
        let mut entry = Element::new("action-configuration");
        push_text(&mut entry, "root-action", &binding.root_action);
        push_text(&mut entry, "behavior", &binding.behavior);
        if let Some(vb) = &binding.virtual_button {
            entry.children.push(Node::Element(vb.clone()));
        }
        node.children.push(Node::Element(entry));
    }
    if !input.action_name.is_empty() {
        push_text(&mut node, "action-name", &input.action_name);
    }
    node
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
