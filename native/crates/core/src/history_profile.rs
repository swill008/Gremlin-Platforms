// SPDX-License-Identifier: GPL-3.0-only

//! History of profile saves: what each save changed, input
//! by input. Every input whose actions changed (added, changed or removed) gets an entry,
//! as does every other part of the profile that changed (Profile Settings, the modes, the
//! scripts). Inputs are compared by what their actions are, not by the actions' ids (an
//! editor's OK gives them new ids). Each save also keeps the whole profile before and after
//! (compressed), so a whole profile can be put back.
//!
//! The comparison runs on History's writer thread ([`record_save`] from a queued job). The
//! profile texts are read as `ElementTree` reads them: text and tails kept as they
//! are, comments and processing instructions dropped; an element's XML is
//! `ElementTree.tostring(element, encoding="unicode")`, which ends with the element's tail.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value};

use crate::event::InputType;
use crate::flow::strip_places_text;
use crate::history::{made_by, History};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::{normalize_uuid, InputKey as ModelKey, InputSnapshot};
use crate::profile_xml::{Element, Node};
use crate::references::{axis_long_name, IdKey};
use crate::stores::history_pack_text;

use crate::pytext::{is_space as py_space, strip};

pub mod old_entry;
pub(crate) mod reached;

/// The parts of a profile compared as a whole, with the words a title uses (`SECTIONS`).
/// The Logical Device and OSC are not here: each has its own module file.
pub const SECTIONS: [(&str, &str); 3] = [
    ("settings", "Profile Settings"),
    ("modes", "the modes"),
    ("scripts", "the scripts"),
];

/// An input type in a title; any other is capitalized.
const WORDS: [(&str, &str); 4] = [
    ("button", "Button"),
    ("axis", "Axis"),
    ("hat", "Hat"),
    ("key", "Key"),
];

/// One change a save made (`changes()` item): kind "input" or "section".
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub kind: String,
    pub title: String,
    pub subject: Map<String, Value>,
    pub before: Value,
    pub after: Value,
}

// ---- ElementTree's model ---------------------------------------------------------

/// An element as `ElementTree` holds it: `text` before the first child, each child's
/// `tail` after it. Empty text is `None`, as the tree builder leaves it.
#[derive(Debug, Clone, Default)]
struct XElem {
    tag: String,
    attrib: Vec<(String, String)>,
    text: Option<String>,
    tail: Option<String>,
    children: Vec<XElem>,
}

impl XElem {
    fn get(&self, name: &str) -> Option<&str> {
        self.attrib
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// `find(tag)`: the first child named `tag`.
    fn find(&self, tag: &str) -> Option<&XElem> {
        self.children.iter().find(|c| c.tag == tag)
    }

    /// `findall(tag)`: the children named `tag`.
    fn findall<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a XElem> + 'a {
        self.children.iter().filter(move |c| c.tag == tag)
    }

    /// `findall("./a/b")`.
    fn findall2<'a>(&'a self, a: &'a str, b: &'a str) -> impl Iterator<Item = &'a XElem> + 'a {
        self.findall(a).flat_map(move |x| x.findall(b))
    }

    /// `findtext(tag)`: the first child's text ("" without text); `None` without the child.
    fn findtext(&self, tag: &str) -> Option<&str> {
        self.find(tag).map(|c| c.text.as_deref().unwrap_or(""))
    }

    /// `iter()`: this element, then every element inside it, in document order.
    fn iter(&self) -> Vec<&XElem> {
        let mut out = Vec::new();
        let mut stack = vec![self];
        while let Some(e) = stack.pop() {
            out.push(e);
            stack.extend(e.children.iter().rev());
        }
        out
    }

    /// The element as `profile_xml` holds it (text nodes, tails after each child), without
    /// its own tail.
    fn to_element(&self) -> Element {
        let mut element = Element::new(&self.tag);
        element.attributes = self.attrib.clone();
        if let Some(text) = self.text.as_deref().filter(|t| !t.is_empty()) {
            element.children.push(Node::Text(text.to_owned()));
        }
        for child in &self.children {
            element.children.push(Node::Element(child.to_element()));
            if let Some(tail) = child.tail.as_deref().filter(|t| !t.is_empty()) {
                element.children.push(Node::Text(tail.to_owned()));
            }
        }
        element
    }

    /// `ElementTree.tostring(self, encoding="unicode")`: the element and its tail.
    fn tostring(&self) -> String {
        let mut out = et_tostring(&self.to_element());
        if let Some(tail) = &self.tail {
            escape_text(tail, &mut out);
        }
        out
    }
}

fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

/// ElementTree's name for a namespaced tag or attribute: `{uri}local`.
fn qualified(namespace: Option<&str>, local: &str) -> String {
    match namespace {
        Some(uri) => format!("{{{uri}}}{local}"),
        None => local.to_owned(),
    }
}

fn convert(node: roxmltree::Node<'_, '_>) -> XElem {
    let tag = node.tag_name();
    let mut element = XElem {
        tag: qualified(tag.namespace(), tag.name()),
        attrib: node
            .attributes()
            .map(|a| (qualified(a.namespace(), a.name()), a.value().to_owned()))
            .collect(),
        ..XElem::default()
    };
    // Text between children goes to the text (before the first) or the last child's tail;
    // comments and processing instructions are dropped, the text on both sides joined.
    let mut pending = String::new();
    for child in node.children() {
        if child.is_element() {
            let text = std::mem::take(&mut pending);
            if !text.is_empty() {
                match element.children.last_mut() {
                    Some(last) => last.tail = Some(text),
                    None => element.text = Some(text),
                }
            }
            element.children.push(convert(child));
        } else if child.is_text() {
            pending.push_str(child.text().unwrap_or(""));
        }
    }
    if !pending.is_empty() {
        match element.children.last_mut() {
            Some(last) => last.tail = Some(pending),
            None => element.text = Some(pending),
        }
    }
    element
}

/// `_parse(text)`: the profile's root; `None` for no text or XML that can't be read.
fn parse(text: Option<&str>) -> Option<XElem> {
    let text = text.filter(|t| !t.is_empty())?;
    let text = text.trim_start_matches('\u{feff}');
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(text, options).ok()?;
    Some(convert(doc.root_element()))
}

// ---- String helpers ---------------------------------------------------------

/// `" ".join(text.split())`.
fn squeezed(text: &str) -> String {
    text.split(py_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `str.capitalize()`: the first character upper case, the rest lower case.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.as_str().to_lowercase().chars())
            .collect(),
        None => String::new(),
    }
}

// ---- the comparison ------------------------------------------------------------------

/// An input's (device id, type, number, mode) as the profile file holds them.
type InputTuple = (String, String, String, String);

/// `_names(root)`: device names by lower-case id.
fn names(root: Option<&XElem>, out: &mut HashMap<String, String>) {
    let Some(root) = root else { return };
    for node in root.findall2("devices", "device") {
        let key = strip(node.findtext("device-id").unwrap_or("")).to_lowercase();
        if !key.is_empty() {
            out.insert(key, squeezed(node.findtext("device-name").unwrap_or("")));
        }
    }
}

/// `_inputs(root)`: the inputs by (device id, type, number, mode), sorted.
fn inputs(root: Option<&XElem>) -> BTreeMap<InputTuple, &XElem> {
    let mut out = BTreeMap::new();
    if let Some(root) = root {
        for node in root.findall2("inputs", "input") {
            let text = |tag: &str| strip(node.findtext(tag).unwrap_or("")).to_owned();
            let mode = match node.findtext("mode") {
                Some(m) if !m.is_empty() => strip(m).to_owned(),
                _ => "Default".to_owned(),
            };
            let key = (
                text("device-id").to_lowercase(),
                text("input-type"),
                text("input-id"),
                mode,
            );
            out.insert(key, node);
        }
    }
    out
}

/// The boxes of a profile's library: the elements as `profile_xml` holds them, beside the
/// `ElementTree` copies the entries' texts are made from.
struct Library<'a> {
    texts: Vec<&'a XElem>,
    elements: Vec<Element>,
}

/// `_actions(root)`: the library's boxes (`<action>`), in file order.
fn library(root: Option<&XElem>) -> Library<'_> {
    let texts: Vec<&XElem> = root
        .into_iter()
        .flat_map(|root| root.findall2("library", "action"))
        .collect();
    let elements = texts.iter().map(|x| x.to_element()).collect();
    Library { texts, elements }
}

/// What one input covers (08 S142): the boxes its starts reach, in reach order, and its shape
/// for comparing (ids and places left out, 08 S3, S141).
fn covered(node: &XElem, library: &Library<'_>) -> (Vec<usize>, String) {
    let input = node.to_element();
    let boxes = reached::reached(&input, &library.elements);
    let shape = reached::shape(&input, &library.elements, &boxes);
    (boxes, et_tostring(&shape))
}

/// The entry's side for an input: its text and the text of every box it covers, places and
/// all, so a restore puts them back (16 S97).
fn input_doc(node: Option<&XElem>, library: &Library<'_>) -> Value {
    let Some(node) = node else {
        return Value::Null;
    };
    let (boxes, _) = covered(node, library);
    let mut doc = Map::new();
    doc.insert("input".into(), Value::String(node.tostring()));
    doc.insert(
        "actions".into(),
        Value::Array(
            boxes
                .into_iter()
                .map(|i| Value::String(library.texts[i].tostring()))
                .collect(),
        ),
    );
    Value::Object(doc)
}

/// A device's shown name by the one naming rule (02 S151): `name(device id, held)`, `held`
/// being the name the saved profile stored for it ("" when none).
pub type DeviceNames<'a> = &'a dyn Fn(&str, &str) -> String;

/// "EVO L Button 3 in Run": a control as History names it (an axis reads its name from the one
/// axis table, "X Axis", 02 S150, gripe 94; the other inputs are "<Type> <number>").
pub fn control_title(device: &str, kind: &str, number: &str, mode: &str) -> String {
    let word = WORDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or_else(|| capitalize(kind), |(_, w)| (*w).to_owned());
    let control = match (kind, number.parse::<i64>()) {
        ("axis", Ok(id)) => axis_long_name(&IdKey::Num(id)),
        _ => format!("{word} {number}"),
    };
    format!("{device} {control} in {mode}")
}

/// "Added the actions of EVO L Button 3 in Run".
fn input_title(verb: &str, device: &str, kind: &str, number: &str, mode: &str) -> String {
    format!(
        "{verb} the actions of {}",
        control_title(device, kind, number, mode)
    )
}

/// `changes(before_text, after_text)`: what a save changed; each device is named by `name`.
pub fn changes(before: Option<&str>, after: &str, name: DeviceNames<'_>) -> Vec<Change> {
    let before = parse(before);
    let Some(after) = parse(Some(after)) else {
        return Vec::new();
    };
    let (old_library, new_library) = (library(before.as_ref()), library(Some(&after)));
    let mut all_names = HashMap::new();
    names(before.as_ref(), &mut all_names);
    names(Some(&after), &mut all_names);
    let (old_inputs, new_inputs) = (inputs(before.as_ref()), inputs(Some(&after)));
    let mut keys: Vec<&InputTuple> = old_inputs.keys().chain(new_inputs.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut out = Vec::new();
    for key in keys {
        let (old, new) = (old_inputs.get(key).copied(), new_inputs.get(key).copied());
        let shape = |n: Option<&XElem>, l: &Library<'_>| n.map(|n| covered(n, l).1);
        if shape(old, &old_library) == shape(new, &new_library) {
            continue;
        }
        let (device_id, kind, number, mode) = key;
        let device = name(
            device_id,
            all_names.get(device_id).map_or("", String::as_str),
        );
        let verb = match (old, new) {
            (None, _) => "Added",
            (_, None) => "Removed",
            _ => "Changed",
        };
        let mut subject = Map::new();
        subject.insert("device".into(), device.clone().into());
        subject.insert("deviceId".into(), device_id.clone().into());
        subject.insert("inputType".into(), kind.clone().into());
        subject.insert("inputId".into(), number.clone().into());
        subject.insert("mode".into(), mode.clone().into());
        out.push(Change {
            kind: "input".into(),
            title: input_title(verb, &device, kind, number, mode),
            subject,
            before: input_doc(old, &old_library),
            after: input_doc(new, &new_library),
        });
    }
    for (tag, label) in SECTIONS {
        let old = before
            .as_ref()
            .and_then(|b| b.find(tag))
            .map(XElem::tostring);
        let new = after.find(tag).map(XElem::tostring);
        if old == new {
            continue;
        }
        let mut subject = Map::new();
        subject.insert("section".into(), tag.into());
        out.push(Change {
            kind: "section".into(),
            title: format!("Changed {label}"),
            subject,
            before: old.map_or(Value::Null, Value::String),
            after: new.map_or(Value::Null, Value::String),
        });
    }
    out
}

fn packed(text: Option<&str>) -> Value {
    let mut side = Map::new();
    side.insert(
        "packed".into(),
        text.map_or(Value::Null, |t| Value::String(history_pack_text(t))),
    );
    Value::Object(side)
}

/// The control API changed this input since the last save (13 S7).
fn changed_by_api(change: &Change, by_api: &[ModelKey]) -> bool {
    if change.kind != "input" || by_api.is_empty() {
        return false;
    }
    let text = |k: &str| change.subject.get(k).and_then(Value::as_str).unwrap_or("");
    let device = normalize_uuid(text("deviceId"));
    let kind = InputType::from_name(text("inputType")).ok();
    let id = text("inputId").trim().parse::<i64>().ok();
    let mode = text("mode");
    by_api.iter().any(|k| {
        k.device_id == device
            && Some(k.input_type) == kind
            && Some(k.input_id) == id
            && k.mode == mode
    })
}

/// The two texts differ, and only in boxes' places (08 S141).
pub fn only_places_changed(before: Option<&str>, after: &str) -> bool {
    match before {
        Some(before) if before != after => strip_places_text(before) == strip_places_text(after),
        _ => false,
    }
}

/// `_record(path, before_text, after_text)`: the entries of one save, written at once
/// (`write_now`; runs on History's writer). `path` is `str(Path(path))`, `file_name`
/// `path.name`. The entries of the inputs in `by_api` are marked "(by API)" whoever saves
/// (13 S7); the others keep the save's own mark.
pub fn record_save(
    history: &History,
    path: &str,
    file_name: &str,
    before: Option<&str>,
    after: &str,
    name: DeviceNames<'_>,
    by_api: &[ModelKey],
) {
    // A save in which only places changed records nothing (08 S141, 16 S97), and leaves an Auto
    // Mapping Tool run's marks for the save that records.
    if only_places_changed(before, after) {
        return;
    }
    // An Auto Mapping Tool run's inputs are in its group entry already (08 S140).
    let run = history.take_run_marks(path);
    let mut found = changes(before, after, name);
    if !run.is_empty() {
        found.retain(|c| {
            if c.kind != "input" {
                return true;
            }
            let text = |k: &str| c.subject.get(k).and_then(Value::as_str).unwrap_or("");
            let key = (
                text("deviceId").to_owned(),
                text("inputType").to_owned(),
                text("inputId").to_owned(),
                text("mode").to_owned(),
            );
            // Skipped only while the input still has the actions the run left on it: one
            // edited again after the run is a change of its own, and gets its entry.
            let still = run
                .get(&key)
                .is_some_and(|left| left.get("actions") == c.after.get("actions"));
            !still
        });
    }
    let mut profile = Map::new();
    profile.insert("profile".into(), path.into());
    profile.insert("profileName".into(), file_name.into());
    for change in &found {
        let mut subject = profile.clone();
        for (k, v) in &change.subject {
            subject.insert(k.clone(), v.clone());
        }
        let write = || {
            history.write_now(
                "profile",
                &change.title,
                Value::Object(subject),
                change.before.clone(),
                change.after.clone(),
                &change.kind,
            )
        };
        if changed_by_api(change, by_api) {
            made_by("api", write);
        } else {
            write();
        }
    }
    let count = found.iter().filter(|c| c.kind == "input").count();
    let mut parts = Vec::new();
    if count > 0 {
        parts.push(format!(
            "{count} {}",
            if count == 1 { "input" } else { "inputs" }
        ));
    }
    for change in found.iter().filter(|c| c.kind == "section") {
        let tag = change.subject.get("section").and_then(Value::as_str);
        if let Some((_, label)) = SECTIONS.iter().find(|(t, _)| Some(*t) == tag) {
            parts.push((*label).to_owned());
        }
    }
    let summary = if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    };
    history.write_now(
        "profile",
        &format!("Saved {file_name}{summary}"),
        Value::Object(profile),
        packed(before),
        packed(Some(after)),
        "profile",
    );
}

/// One input an Auto Mapping Tool run changed (08 S140): its key as the profile file holds it
/// and its copy before and after (None: not in the profile).
#[derive(Debug, Clone)]
pub struct RunInput {
    pub device_id: String,
    pub input_type: String,
    pub input_id: String,
    pub mode: String,
    pub before: Option<InputSnapshot>,
    pub after: Option<InputSnapshot>,
}

fn snapshot_value(snapshot: Option<&InputSnapshot>) -> Value {
    snapshot.map_or(Value::Null, |s| {
        let mut doc = Map::new();
        doc.insert("input".into(), Value::String(s.input.clone()));
        doc.insert(
            "actions".into(),
            Value::Array(s.actions.iter().cloned().map(Value::String).collect()),
        );
        Value::Object(doc)
    })
}

/// Records the inputs of one Auto Mapping Tool run, one input entry each, as the parts of the
/// group the caller has open (`History::begin_group`; they are one entry, its Restore puts
/// back every input, 08 S140), and notes them so the next save of the profile writes no
/// per-input entry for them again. `name` gives each device's shown name.
pub fn record_run(
    history: &History,
    path: &str,
    file_name: &str,
    inputs: &[RunInput],
    name: DeviceNames<'_>,
) {
    let mut marked = Vec::new();
    for input in inputs {
        let device_id = input
            .device_id
            .trim_matches(|c| c == '{' || c == '}')
            .to_lowercase();
        let verb = match (&input.before, &input.after) {
            (None, _) => "Added",
            (_, None) => "Removed",
            _ => "Changed",
        };
        let mut subject = Map::new();
        subject.insert("profile".into(), path.into());
        subject.insert("profileName".into(), file_name.into());
        let device = name(&device_id, "");
        subject.insert("device".into(), device.clone().into());
        subject.insert("deviceId".into(), device_id.clone().into());
        subject.insert("inputType".into(), input.input_type.clone().into());
        subject.insert("inputId".into(), input.input_id.clone().into());
        subject.insert("mode".into(), input.mode.clone().into());
        history.record(
            "profile",
            &input_title(
                verb,
                &device,
                &input.input_type,
                &input.input_id,
                &input.mode,
            ),
            Value::Object(subject),
            snapshot_value(input.before.as_ref()),
            snapshot_value(input.after.as_ref()),
            "input",
        );
        marked.push((
            (
                device_id,
                input.input_type.clone(),
                input.input_id.clone(),
                input.mode.clone(),
            ),
            snapshot_value(input.after.as_ref()),
        ));
    }
    history.mark_run_inputs(path, marked);
}

#[cfg(test)]
mod tests;
