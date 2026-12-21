// SPDX-License-Identifier: GPL-3.0-only

//! Profile files: reading and writing the XML of a profile (Python
//! `gremlin.profile.Profile.from_xml` / `_xml_text`).
//!
//! User decision 3a (`claude/plans/rust-port.md`): the saved file keeps its
//! MEANING, not its layout. Values are kept as the text they were read as, so
//! Python's number spellings (`1e-05`, `inf`, `True`) survive a save; a value
//! the program changes is written with [`py_float`] / [`py_bool`].
//!
//! Every action is an [`Element`] tree kept as read until the actions are
//! ported, so known and unknown action types (Python `unknown_action.py`)
//! both round-trip. Raw XML with mixed content is written without added
//! indentation, so repeated saves do not grow it (to-do 168, Python quirk Q1).

use std::collections::HashSet;

use crate::error::{ErrorText, GremlinError, Result};

/// The version a new profile is written with (Python `Profile.current_version`).
pub const CURRENT_VERSION: u32 = 16;
/// The versions that can be read (Python `Profile.readable_versions`).
pub const READABLE_VERSIONS: [u32; 3] = [14, 15, 16];

const BOM: char = '\u{feff}';

/// One piece of an element's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

/// An XML element kept as read: tag, attributes in file order, content.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn new(tag: &str) -> Self {
        Self {
            tag: tag.to_owned(),
            ..Self::default()
        }
    }

    /// An element holding only `text`.
    pub fn with_text(tag: &str, text: &str) -> Self {
        let mut element = Self::new(tag);
        element.set_text(text);
        element
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Sets an attribute, keeping its place when it already exists.
    pub fn set_attribute(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|(key, _)| key == name) {
            Some(slot) => slot.1 = value.to_owned(),
            None => self.attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    /// The child elements, in order.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    /// The first child element named `tag`.
    pub fn child(&self, tag: &str) -> Option<&Element> {
        self.elements().find(|element| element.tag == tag)
    }

    /// The text of an element with no child elements ("" when empty); None
    /// when it has child elements.
    pub fn text(&self) -> Option<String> {
        let mut out = String::new();
        for node in &self.children {
            match node {
                Node::Text(text) => out.push_str(text),
                Node::Element(_) => return None,
            }
        }
        Some(out)
    }

    /// Replaces the content with `text` ("" leaves the element empty).
    pub fn set_text(&mut self, text: &str) {
        self.children.clear();
        if !text.is_empty() {
            self.children.push(Node::Text(text.to_owned()));
        }
    }

    /// Writes a changed float value in Python `str()` form.
    pub fn set_float(&mut self, value: f64) {
        self.set_text(&py_float(value));
    }

    /// Writes a changed bool value in Python `str()` form.
    pub fn set_bool(&mut self, value: bool) {
        self.set_text(py_bool(value));
    }

    fn child_text(&self, tag: &str) -> Option<String> {
        self.child(tag).and_then(Element::text)
    }

    fn required_text(&self, tag: &str) -> Result<String> {
        self.child_text(tag)
            // Python `read_subelement` raises ProfileError here (logged when made).
            .ok_or_else(|| GremlinError::profile(format!("<{}> has no <{tag}> entry", self.tag)))
    }

    fn is_mixed(&self) -> bool {
        let has_text = self.children.iter().any(|n| matches!(n, Node::Text(_)));
        has_text && self.elements().next().is_some()
    }
}

/// One mode; `parent` names the mode it inherits from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub parent: Option<String>,
}

/// One binding of an input (`<action-configuration>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub root_action: String,
    pub behavior: String,
    /// Axis- or hat-as-button settings, kept as read.
    pub virtual_button: Option<Element>,
}

/// One bound input (`<input>`); values are the text as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub device_id: String,
    pub input_type: String,
    pub mode: String,
    pub input_id: String,
    pub osc_uid: Option<String>,
    pub bindings: Vec<Binding>,
    pub action_name: String,
}

/// One entry of the device list (`<device>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub device_id: String,
    pub device_name: String,
}

/// A profile file as a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The version read; a new profile has [`CURRENT_VERSION`].
    pub version: u32,
    pub inputs: Vec<Input>,
    /// `<settings>` kept as read.
    pub settings: Element,
    /// The `<action>` elements of `<library>`, kept as read.
    pub library: Vec<Element>,
    /// Modes in Python's saved order (each parent before its children).
    pub modes: Vec<Mode>,
    /// `<scripts>` kept as read.
    pub scripts: Element,
    pub devices: Vec<Device>,
}

impl Default for Profile {
    /// A new profile, as Python writes it (`test/golden_files/profile/empty.xml`).
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            inputs: Vec::new(),
            settings: default_settings(),
            library: Vec::new(),
            modes: vec![Mode {
                name: "Default".to_owned(),
                parent: None,
            }],
            scripts: Element::new("scripts"),
            devices: Vec::new(),
        }
    }
}

impl Profile {
    /// The library action with this id.
    pub fn action(&self, id: &str) -> Option<&Element> {
        self.library.iter().find(|a| a.attribute("id") == Some(id))
    }

    /// `name` and the modes it inherits from, nearest first.
    pub fn mode_chain(&self, name: &str) -> Vec<&str> {
        let mut chain: Vec<&str> = Vec::new();
        let mut next = self.modes.iter().find(|m| m.name == name);
        while let Some(mode) = next {
            if chain.contains(&mode.name.as_str()) {
                break;
            }
            chain.push(&mode.name);
            next = mode
                .parent
                .as_deref()
                .and_then(|p| self.modes.iter().find(|m| m.name == p));
        }
        chain
    }
}

fn default_settings() -> Element {
    let mut settings = Element::new("settings");
    for (tag, text) in [
        ("startup-mode", "Last Active"),
        ("macro-default-delay", "0.05"),
        ("macro-delay-source", "options"),
    ] {
        settings
            .children
            .push(Node::Element(Element::with_text(tag, text)));
    }
    settings
}

/// Python `str(value)` for a bool.
pub fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

/// Python `str(value)` / `repr(value)` for a float: shortest round-trip
/// digits, exponent form below 1e-4 and from 1e16 (`1e-05`, `1e+16`), `.0` on
/// whole numbers, `inf`, `-inf`, `nan`.
pub fn py_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .to_owned();
    }
    // Rust's `{:e}` gives the same shortest round-trip digits as Python's repr.
    let sci = format!("{value:e}");
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let body = if !(-4..16).contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let mantissa = if rest.is_empty() {
            first.to_owned()
        } else {
            format!("{first}.{rest}")
        };
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{exp_sign}{:02}", exponent.unsigned_abs())
    } else if exponent >= 0 {
        let whole = usize::try_from(exponent).unwrap_or(0) + 1;
        if digits.len() <= whole {
            format!("{digits}{}.0", "0".repeat(whole - digits.len()))
        } else {
            let (int_part, frac) = digits.split_at(whole);
            format!("{int_part}.{frac}")
        }
    } else {
        let zeros = usize::try_from(-exponent - 1).unwrap_or(0);
        format!("0.{}{digits}", "0".repeat(zeros))
    };
    format!("{sign}{body}")
}

/// Python's `float(text)` of a profile value (`lambda x: float(x.text)`, `PropertyType.Float`,
/// `util.read_property`): the one owner is [`crate::pyfloat::python_float`], so `1_0.5` and
/// full-width digits read and a stray character does not.
pub use crate::pyfloat::python_float as parse_py_float;

// ---------------------------------------------------------------- reading

/// Reads a profile file's text (a leading byte order mark is allowed).
pub fn read(text: &str) -> Result<Profile> {
    read_with_warnings(text).map(|(profile, _)| profile)
}

/// [`read`], and what Python's `Profile._read_root` puts in `load_warnings`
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

/// Python `ModeHierarchy.from_xml`'s returned warnings.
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
        // UNLOGGED: Python's `ElementTree.parse` raises its own ParseError, not a GremlinError.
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
        // Python compares UUIDs (`library.has_action(uuid)`) and names them as
        // `str(UUID)`, the input by `InputItem.descriptor()`.
        let wanted = crate::profile_model::normalize_uuid(&root_action);
        if !known.contains(&wanted) {
            return Err(GremlinError::profile(format!(
                "{} links to an invalid library item {wanted}",
                crate::profile_model::python_descriptor_of(&device_id, &input_type, &input_id)
            )));
        }
        let behavior = entry.required_text("behavior")?;
        // Only an axis or hat used as a button has one (Python
        // InputItemBinding._parse_virtual_button).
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

/// Python `ModeHierarchy.from_xml` then `to_xml`'s order: unnamed modes left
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

// ---------------------------------------------------------------- writing

/// The profile as XML text, in Python's layout (header, four-space indent);
/// no byte order mark (see [`to_file_bytes`]).
pub fn write(profile: &Profile) -> String {
    write_filtered(profile, &|_| true)
}

/// [`write`] leaving out the actions `keep` refuses (Python `Library.to_xml` leaves out
/// what is not valid). What the refused actions hold is still written when an input
/// reaches it: the file gets the actions an input uses, valid or not decided one by one.
pub fn write_filtered(profile: &Profile, keep: &dyn Fn(&Element) -> bool) -> String {
    let mut root = Element::new("profile");
    // Always the current version, whatever version was read (Python
    // `_xml_text`: `root.set("version", str(Profile.current_version))`).
    root.set_attribute("version", &CURRENT_VERSION.to_string());
    let mut inputs = Element::new("inputs");
    for input in profile.inputs.iter().filter(|i| !i.bindings.is_empty()) {
        inputs.children.push(Node::Element(input_element(input)));
    }
    // Only what an input uses (Python `Library.to_xml(actions_in_use())`):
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

/// The bytes of the saved file: UTF-8 with a byte order mark, as Python
/// writes it (`utf-8-sig`).
#[cfg(test)]
pub fn to_file_bytes(profile: &Profile) -> Vec<u8> {
    let mut text = String::from(BOM);
    text.push_str(&write(profile));
    text.into_bytes()
}

/// What ElementTree's serializer does with namespaced names (`_namespaces`):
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

/// One binding's input as the file writes it (Python `InputItem.to_xml`): the one writer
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const SAMPLES: [(&str, &str); 4] = [
        (
            "actions_all.xml",
            include_str!("../../../../test/golden_files/profile/actions_all.xml"),
        ),
        (
            "devices_mixed.xml",
            include_str!("../../../../test/golden_files/profile/devices_mixed.xml"),
        ),
        (
            "empty.xml",
            include_str!("../../../../test/golden_files/profile/empty.xml"),
        ),
        (
            "raw_xml.xml",
            include_str!("../../../../test/golden_files/profile/raw_xml.xml"),
        ),
    ];

    // ---- Port of test/golden_files/compare.py same_xml (ElementTree view:
    // text before the first child, a tail after each child; comments and
    // processing instructions dropped, as ElementTree's default parser does).

    const MAX_DIFFS: usize = 50;

    struct Et {
        tag: String,
        attrib: BTreeMap<String, String>,
        text: Option<String>,
        kids: Vec<(Et, Option<String>)>,
    }

    fn et(node: roxmltree::Node<'_, '_>) -> Et {
        let name = |ns: Option<&str>, local: &str| match ns {
            Some(ns) => format!("{{{ns}}}{local}"),
            None => local.to_owned(),
        };
        let mut out = Et {
            tag: name(node.tag_name().namespace(), node.tag_name().name()),
            attrib: node
                .attributes()
                .map(|a| (name(a.namespace(), a.name()), a.value().to_owned()))
                .collect(),
            text: None,
            kids: Vec::new(),
        };
        for child in node.children() {
            if child.is_element() {
                out.kids.push((et(child), None));
            } else if child.is_text() {
                let text = child.text().unwrap_or("");
                let slot = match out.kids.last_mut() {
                    Some((_, tail)) => tail,
                    None => &mut out.text,
                };
                slot.get_or_insert_with(String::new).push_str(text);
            }
        }
        out
    }

    fn norm(text: &Option<String>) -> String {
        text.as_deref()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn element_diffs(a: &Et, b: &Et, path: &str, out: &mut Vec<String>) {
        if out.len() >= MAX_DIFFS {
            return;
        }
        if a.tag != b.tag {
            out.push(format!("{path}: tag {:?} != {:?}", a.tag, b.tag));
            return;
        }
        if a.attrib != b.attrib {
            out.push(format!(
                "{path}: attributes {:?} != {:?}",
                a.attrib, b.attrib
            ));
        }
        let has_kids = !a.kids.is_empty() || !b.kids.is_empty();
        if has_kids {
            if norm(&a.text) != norm(&b.text) {
                out.push(format!(
                    "{path}: text {:?} != {:?}",
                    norm(&a.text),
                    norm(&b.text)
                ));
            }
        } else if a.text.as_deref().unwrap_or("") != b.text.as_deref().unwrap_or("") {
            out.push(format!("{path}: text {:?} != {:?}", a.text, b.text));
        }
        if a.kids.len() != b.kids.len() {
            let tags = |e: &Et| e.kids.iter().map(|k| k.0.tag.clone()).collect::<Vec<_>>();
            out.push(format!(
                "{path}: {} children {:?} != {} children {:?}",
                a.kids.len(),
                tags(a),
                b.kids.len(),
                tags(b)
            ));
        }
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for ((ka, tail_a), (kb, tail_b)) in a.kids.iter().zip(b.kids.iter()) {
            let n = seen.entry(ka.tag.as_str()).or_insert(0);
            *n += 1;
            let child_path = format!("{path}/{}[{n}]", ka.tag);
            element_diffs(ka, kb, &child_path, out);
            if has_kids && norm(tail_a) != norm(tail_b) {
                out.push(format!(
                    "{child_path}: tail {:?} != {:?}",
                    norm(tail_a),
                    norm(tail_b)
                ));
            }
        }
    }

    /// Differences in meaning between two XML texts (empty when the same).
    fn same_xml(a: &str, b: &str) -> Vec<String> {
        let a = a.strip_prefix(BOM).unwrap_or(a);
        let b = b.strip_prefix(BOM).unwrap_or(b);
        let da = roxmltree::Document::parse(a).unwrap();
        let db = roxmltree::Document::parse(b).unwrap();
        let (ra, rb) = (et(da.root_element()), et(db.root_element()));
        let mut out = Vec::new();
        element_diffs(&ra, &rb, &format!("/{}", ra.tag), &mut out);
        out
    }

    // ---- Golden samples

    #[test]
    fn every_golden_sample_keeps_its_meaning() {
        for (name, text) in SAMPLES {
            let written = write(&read(text).unwrap());
            assert_eq!(same_xml(text, &written), Vec::<String>::new(), "{name}");
        }
    }

    #[test]
    fn read_write_read_gives_an_equal_model() {
        for (name, text) in SAMPLES {
            let first = read(text).unwrap();
            let again = read(&write(&first)).unwrap();
            assert_eq!(first, again, "{name}");
        }
    }

    #[test]
    fn repeated_saves_do_not_grow() {
        // To-do 168 / quirk Q1: Python's writer adds blank lines to raw XML
        // on every save. This writer gives the same bytes every time.
        for (name, text) in SAMPLES {
            let first = write(&read(text).unwrap());
            let second = write(&read(&first).unwrap());
            let third = write(&read(&second).unwrap());
            assert_eq!(first, second, "{name}");
            assert_eq!(second, third, "{name}");
        }
    }

    #[test]
    fn layout_of_plain_samples_matches_python() {
        // Not required by decision 3a, but the writer follows minidom's
        // layout, so samples without mixed content come out byte for byte.
        for (name, text) in SAMPLES.iter().filter(|(n, _)| *n != "raw_xml.xml") {
            let bytes = to_file_bytes(&read(text).unwrap());
            assert_eq!(String::from_utf8(bytes).unwrap(), *text, "{name}");
        }
    }

    fn sample(name: &str) -> &'static str {
        SAMPLES.iter().find(|(n, _)| *n == name).unwrap().1
    }

    fn library_action<'a>(root: roxmltree::Node<'a, 'a>, kind: &str) -> roxmltree::Node<'a, 'a> {
        root.descendants()
            .find(|n| n.has_tag_name("action") && n.attribute("type") == Some(kind))
            .unwrap()
    }

    #[test]
    fn unknown_action_survives_with_the_same_meaning() {
        let text = sample("raw_xml.xml");
        let profile = read(text).unwrap();
        let gizmo = profile
            .library
            .iter()
            .find(|a| a.attribute("type") == Some("future-gizmo"))
            .unwrap();
        let settings = gizmo.child("settings").unwrap();
        let order: Vec<&str> = settings
            .attributes
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(order, ["zeta", "alpha", "mid"]);

        let written = write(&profile);
        let a_doc = roxmltree::Document::parse(text.strip_prefix(BOM).unwrap()).unwrap();
        let b_doc = roxmltree::Document::parse(&written).unwrap();
        for kind in ["future-gizmo", "macro"] {
            let (a, b) = (
                et(library_action(a_doc.root_element(), kind)),
                et(library_action(b_doc.root_element(), kind)),
            );
            let mut diffs = Vec::new();
            element_diffs(&a, &b, "/action", &mut diffs);
            assert_eq!(diffs, Vec::<String>::new(), "{kind}");
        }
        // Mixed content keeps its text exactly, not only its meaning.
        let deep = settings.child("deep").unwrap();
        let again = read(&written).unwrap();
        let deep_again = again
            .action(gizmo.attribute("id").unwrap())
            .and_then(|g| g.child("settings"))
            .and_then(|s| s.child("deep"))
            .unwrap();
        assert_eq!(deep, deep_again);
        assert!(written.contains("zeta=\"1\" alpha=\"2\" mid=\"3\""));
    }

    #[test]
    fn python_number_spellings_are_kept() {
        let written = write(&read(sample("devices_mixed.xml")).unwrap());
        for spelling in [
            "<value>1e-05</value>",
            "<value>inf</value>",
            "<value>True</value>",
            "<lower-limit>-0.30000000000000004</lower-limit>",
        ] {
            assert!(written.contains(spelling), "{spelling}");
        }
        let written = write(&read(sample("actions_all.xml")).unwrap());
        for spelling in ["1e+16", "0.30000000000000004", "inf"] {
            assert!(written.contains(spelling), "{spelling}");
        }
    }

    #[test]
    fn py_float_matches_python_str() {
        for (value, text) in [
            (1e-5, "1e-05"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e16, "1e+16"),
            (1.5e16, "1.5e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.05, "0.05"),
            (1.0, "1.0"),
            (-2.5, "-2.5"),
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (123.456, "123.456"),
            (1.2345e-7, "1.2345e-07"),
            (1e100, "1e+100"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
            (f64::NAN, "nan"),
        ] {
            assert_eq!(py_float(value), text);
            if !value.is_nan() {
                assert_eq!(parse_py_float(text), Some(value));
            }
        }
        assert_eq!(py_bool(true), "True");
        assert_eq!(py_bool(false), "False");
    }

    #[test]
    fn profile_floats_are_read_by_pythons_float_rules() {
        // Python's float() takes an underscore between digits and any script's digits...
        assert_eq!(parse_py_float("1_0.5"), Some(10.5));
        assert_eq!(parse_py_float("\u{ff11}\u{ff12}.5"), Some(12.5));
        assert_eq!(parse_py_float(" \t-2.5e1\n"), Some(-25.0));
        // ...and refuses what is not a number, including Unicode text that is not a digit.
        assert_eq!(parse_py_float("1__0"), None);
        assert_eq!(parse_py_float("_1"), None);
        assert_eq!(parse_py_float("1_"), None);
        assert_eq!(parse_py_float("\u{1c}1"), None);
        assert_eq!(parse_py_float("1.5\u{e9}"), None);
        assert_eq!(parse_py_float(""), None);
    }

    #[test]
    fn a_changed_value_is_written_in_python_form() {
        let mut profile = read(sample("empty.xml")).unwrap();
        let mut delay = Element::new("delay");
        delay.set_float(0.00001);
        let mut flag = Element::new("flag");
        flag.set_bool(true);
        profile.settings.children.push(Node::Element(delay));
        profile.settings.children.push(Node::Element(flag));
        let written = write(&profile);
        assert!(written.contains("<delay>1e-05</delay>"));
        assert!(written.contains("<flag>True</flag>"));
    }

    #[test]
    fn modes_keep_their_parents() {
        let profile = read(sample("actions_all.xml")).unwrap();
        assert_eq!(
            profile.mode_chain("Landing"),
            ["Landing", "Combat", "Default"]
        );
        assert_eq!(profile.mode_chain("Default"), ["Default"]);
        assert!(profile.mode_chain("Nope").is_empty());
    }

    fn with_modes(modes: &str) -> String {
        format!("<profile version=\"16\"><modes>{modes}</modes></profile>")
    }

    #[test]
    fn modes_are_read_as_python_reads_them() {
        let names = |p: &Profile| -> Vec<(String, Option<String>)> {
            p.modes
                .iter()
                .map(|m| (m.name.clone(), m.parent.clone()))
                .collect()
        };
        // Loop, missing parent, duplicate, unnamed; saved depth-first.
        let profile = read(&with_modes(
            "<mode parent=\"C\">B</mode><mode>A</mode><mode parent=\"B\">C</mode>\
             <mode parent=\"Gone\">D</mode><mode>A</mode><mode> </mode>\
             <mode parent=\"A\">E</mode>",
        ))
        .unwrap();
        let own = |n: &str, p: Option<&str>| (n.to_owned(), p.map(str::to_owned));
        assert_eq!(
            names(&profile),
            [
                own("A", None),
                own("E", Some("A")),
                own("C", None),
                own("B", Some("C")),
                own("D", None)
            ]
        );
        let empty = read(&with_modes("")).unwrap();
        assert_eq!(names(&empty), [own("Default", None)]);
    }

    #[test]
    fn versions_outside_the_readable_ones_are_refused() {
        for text in [
            "<profile version=\"13\"/>",
            "<profile/>",
            "<profile version=\"x\"/>",
        ] {
            assert!(
                matches!(read(text), Err(GremlinError::Profile(_))),
                "{text}"
            );
        }
        assert_eq!(read("<profile version=\"14\"/>").unwrap().version, 14);
    }

    #[test]
    fn a_binding_to_a_missing_action_is_refused() {
        let text = "<profile version=\"16\"><inputs><input><device-id>d</device-id>\
            <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
            <action-configuration><root-action>nope</root-action><behavior>button</behavior>\
            </action-configuration></input></inputs></profile>";
        assert!(matches!(read(text), Err(GremlinError::Profile(_))));
    }

    #[test]
    fn new_profile_is_python_empty_profile() {
        let written = String::from_utf8(to_file_bytes(&Profile::default())).unwrap();
        assert_eq!(written, sample("empty.xml"));
    }

    #[test]
    fn awkward_text_and_attributes_round_trip() {
        let mut profile = Profile::default();
        let mut odd = Element::new("odd");
        odd.set_attribute("a", "x\r\n\t\"<&>'y");
        let mut leaf = Element::with_text("leaf", "  a\r\nb <&> \"q\"  ");
        leaf.set_attribute("b", "");
        odd.children.push(Node::Element(leaf));
        odd.children
            .push(Node::Element(Element::with_text("space", " ")));
        profile.settings.children.push(Node::Element(odd));
        let again = read(&write(&profile)).unwrap();
        assert_eq!(profile, again);
    }

    #[test]
    fn compare_helper_sees_differences() {
        let a = "<r x=\"1\" y=\"2\"><c>t</c><c/></r>";
        let same = "<?xml version=\"1.0\" ?>\n<r y=\"2\" x=\"1\">\n  <c>t</c>\n  <c></c>\n</r>";
        assert!(same_xml(a, same).is_empty());
        assert!(!same_xml(a, "<r x=\"1\" y=\"2\"><c>t </c><c/></r>").is_empty());
        assert!(!same_xml(a, "<r x=\"1\" y=\"2\"><c/><c>t</c></r>").is_empty());
        // Mixed content: white space collapsed, text and tails compared.
        assert!(same_xml("<r> a <b/> c </r>", "<r>a<b/>  c</r>").is_empty());
        assert!(!same_xml("<r>a<b/>c</r>", "<r>a<b/>d</r>").is_empty());
    }

    // ---- Gap fixes: RUST-PROFILE-PRUNE, -VERSION, -SECTIONS, -LOAD-WARNINGS. Expected
    // text is what Python's `_xml_text` (ElementTree + minidom) wrote for the same input.

    const GAP_FILE: &str = r#"<profile version="14" xmlns:x="urn:a" xmlns:y="urn:b">
    <extra>dropped</extra>
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <action-configuration>
                <root-action>aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa</root-action>
                <behavior>button</behavior>
            </action-configuration>
        </input>
    </inputs>
    <library>
        <action id="aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa" type="root">
            <actions>
                <action-id>bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb</action-id>
            </actions>
        </action>
        <action id="bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb" type="zz" x:foo="1" y:bar="2" xml:lang="en">
            <x:child y:k="v">t</x:child>
        </action>
        <action id="cccccccc-cccc-4ccc-8ccc-cccccccccccc" type="zz"/>
    </library>
</profile>"#;

    #[test]
    fn write_prunes_unused_actions_and_writes_version_16() {
        let profile = read(GAP_FILE).unwrap();
        assert_eq!(profile.version, 14);
        assert_eq!(profile.library.len(), 3);
        let written = write(&profile);
        assert!(written.contains("version=\"16\""), "{written}");
        assert!(!written.contains("cccccccc"), "{written}");
        // The unused action is gone, the one reached through the root action stays.
        assert!(written.contains("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb\" type=\"zz\""));
        let again = read(&written).unwrap();
        assert_eq!(again.library.len(), 2);
        assert_eq!(again.version, 16);
    }

    #[test]
    fn unknown_sections_go_and_namespaces_are_written_as_elementtree_does() {
        let written = write(&read(GAP_FILE).unwrap());
        assert!(!written.contains("extra"), "{written}");
        assert!(
            written.contains("<profile xmlns:ns0=\"urn:a\" xmlns:ns1=\"urn:b\" version=\"16\">"),
            "{written}"
        );
        assert!(
            written.contains(
                "<action id=\"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb\" type=\"zz\" ns0:foo=\"1\" \
                 ns1:bar=\"2\" xml:lang=\"en\">"
            ),
            "{written}"
        );
        assert!(
            written.contains("<ns0:child ns1:k=\"v\">t</ns0:child>"),
            "{written}"
        );
        // Written text reads again to the same model.
        assert_eq!(
            read(&written).unwrap(),
            read(&write(&read(&written).unwrap())).unwrap()
        );
    }

    #[test]
    fn mode_load_warnings_are_the_ones_python_returns() {
        let text =
            |modes: &str| format!("<profile version=\"16\"><modes>{modes}</modes></profile>");
        let warnings = |modes: &str| read_with_warnings(&text(modes)).unwrap().1;
        assert_eq!(
            warnings("<mode>A</mode><mode>A</mode><mode> </mode><mode></mode><mode>B</mode>"),
            [
                "The mode 'A' is listed more than once; it is kept once.",
                "A mode with no name was left out.",
                "A mode with no name was left out.",
            ]
        );
        assert_eq!(
            warnings(""),
            ["This profile has no modes; the mode Default was added."]
        );
        assert_eq!(
            warnings("<mode> </mode>"),
            [
                "A mode with no name was left out.",
                "This profile has no modes; the mode Default was added."
            ]
        );
        // 87: a parent that isn't there, and a loop of parents, are said too.
        assert_eq!(
            warnings("<mode>A</mode><mode parent=\"Nope\">B</mode>"),
            ["Mode 'B' names a parent mode 'Nope' that isn't in the profile; it is kept as a top-level mode."]
        );
        let looped = warnings("<mode parent=\"B\">A</mode><mode parent=\"A\">B</mode>");
        assert_eq!(looped.len(), 1, "{looped:?}");
        assert!(looped[0].contains("makes a loop of parents"), "{looped:?}");
    }
}
