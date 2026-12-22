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
//!   the same identity gets `#2`, `#3`...): its `action_name`, `osc_uid`, and each binding as
//!   `configs[<n>]` with its `behavior`, `virtual_button...` and the binding's action, followed
//!   into the library: `configs[<n>].actions[<k>].button` is a field of the k-th action under
//!   the binding's root action. Library ids are not compared (a profile names its actions with
//!   ids of its own); an action no binding reaches is `library.<id>...`.
//! - Inside an element: `@name` is an attribute, a child element is `.tag` (`.tag[<n>]` when
//!   either side has more than one), the text of an element is the element's own path.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::error::{GremlinError, Quiet, Result};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{self, Element, Input, Node, Profile};

/// How deep an action is followed into the library (a loop of references stops sooner).
const MAX_DEPTH: usize = 32;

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
    let a = profile_xml::read(a)?;
    let b = profile_xml::read(b)?;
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

type Library<'a> = HashMap<String, &'a Element>;

fn library_of(profile: &Profile) -> Library<'_> {
    let mut library = Library::new();
    for action in &profile.library {
        if let Some(id) = action.attribute("id") {
            library.entry(normalize_uuid(id)).or_insert(action);
        }
    }
    library
}

/// An action with every `<action-id>` reference inside it replaced by the library action it
/// names (the action's own `id` is left in; the compare skips it). The ids reached go in `used`.
fn expand(
    element: &Element,
    library: &Library<'_>,
    used: &mut HashSet<String>,
    stack: &mut Vec<String>,
) -> Element {
    let mut out = Element {
        tag: element.tag.clone(),
        attributes: element.attributes.clone(),
        children: Vec::new(),
    };
    for node in &element.children {
        let Node::Element(child) = node else {
            out.children.push(node.clone());
            continue;
        };
        if child.tag == "action-id" {
            let id = child.text().map(|t| normalize_uuid(&t));
            if let Some((id, found)) = id.and_then(|id| library.get(&id).map(|e| (id, *e))) {
                if stack.len() < MAX_DEPTH && !stack.contains(&id) {
                    used.insert(id.clone());
                    stack.push(id);
                    out.children
                        .push(Node::Element(expand(found, library, used, stack)));
                    stack.pop();
                    continue;
                }
            }
        }
        out.children
            .push(Node::Element(expand(child, library, used, stack)));
    }
    out
}

/// The library action `id` with its references followed.
fn resolve(id: &str, library: &Library<'_>, used: &mut HashSet<String>) -> Option<Element> {
    let id = normalize_uuid(id);
    let found = *library.get(&id)?;
    used.insert(id.clone());
    Some(expand(found, library, used, &mut vec![id]))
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
    let (lib_a, lib_b) = (library_of(a), library_of(b));
    let (mut used_a, mut used_b) = (HashSet::new(), HashSet::new());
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
        let count = |i: Option<&Input>| i.map_or(0, |i| i.bindings.len());
        for n in 0..count(ia).max(count(ib)) {
            let (ba, bb) = (
                ia.and_then(|i| i.bindings.get(n)),
                ib.and_then(|i| i.bindings.get(n)),
            );
            let config = format!("{prefix}.configs[{n}]");
            out.leaf(
                format!("{config}.behavior"),
                ba.map(|x| x.behavior.clone()),
                bb.map(|x| x.behavior.clone()),
            );
            diff_element(
                &format!("{config}.virtual_button"),
                ba.and_then(|x| x.virtual_button.as_ref()),
                bb.and_then(|x| x.virtual_button.as_ref()),
                out,
            );
            let root_a = ba.and_then(|x| resolve(&x.root_action, &lib_a, &mut used_a));
            let root_b = bb.and_then(|x| resolve(&x.root_action, &lib_b, &mut used_b));
            diff_element(&config, root_a.as_ref(), root_b.as_ref(), out);
        }
    }
    // Library actions no binding reaches.
    let loose = |library: &Library<'_>, used: &HashSet<String>| {
        let mut left: Vec<(String, Element)> = Vec::new();
        for (id, action) in library {
            if !used.contains(id) {
                let mut scratch = HashSet::new();
                left.push((
                    id.clone(),
                    expand(action, library, &mut scratch, &mut vec![id.clone()]),
                ));
            }
        }
        left.sort_by(|x, y| x.0.cmp(&y.0));
        left
    };
    let (left_a, left_b) = (loose(&lib_a, &used_a), loose(&lib_b, &used_b));
    let ids = union(
        left_a.iter().map(|(id, _)| id.as_str()),
        left_b.iter().map(|(id, _)| id.as_str()),
    );
    let pick = |left: &[(String, Element)], id: &str| {
        left.iter().find(|(x, _)| x == id).map(|(_, e)| e.clone())
    };
    for id in ids {
        diff_element(
            &format!("library.{id}"),
            pick(&left_a, id).as_ref(),
            pick(&left_b, id).as_ref(),
            out,
        );
    }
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
        // A profile names its own actions with ids; they say nothing about the action.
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
    if tag == "actions" {
        // An action list is compared by position.
        for n in 0..kids_a.len().max(kids_b.len()) {
            diff_element(
                &format!("{path}[{n}]"),
                kids_a.get(n).copied(),
                kids_b.get(n).copied(),
                out,
            );
        }
        return;
    }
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
