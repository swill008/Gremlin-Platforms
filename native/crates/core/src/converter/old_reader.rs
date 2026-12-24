// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the old layout, read by the converter alone (04 S25). Its own frozen table
//! of the list tags each old action held (the registry replaced `usages::children_of`, so nothing
//! here may use it). A list is found by its tag, never by its place among the children: a
//! Tempo's long list may come before its short one in the file.

use std::collections::HashMap;

use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Node};

/// ONE-TIME (OT-8): each old kind with named lists: the list's tag and the point it becomes.
pub(super) const OLD_LISTS: [(&str, &[(&str, &str)]); 9] = [
    (
        "axis-delta",
        &[
            ("positive-actions", "positive"),
            ("negative-actions", "negative"),
        ],
    ),
    (
        "condition",
        &[("true-actions", "true"), ("false-actions", "false")],
    ),
    (
        "double-tap",
        &[("single-actions", "single"), ("double-actions", "double")],
    ),
    (
        "dual-axis-deadzone",
        &[("output1-actions", "first"), ("output2-actions", "second")],
    ),
    ("merge-axis", &[("actions", "out")]),
    ("root", &[("actions", "out")]),
    ("smart-toggle", &[("actions", "out")]),
    (
        "split-axis",
        &[("lower-actions", "lower"), ("upper-actions", "upper")],
    ),
    (
        "tempo",
        &[("short-actions", "short"), ("long-actions", "long")],
    ),
];

/// ONE-TIME (OT-8): Hat as Buttons' lists, each named by its direction, as its points are.
pub(super) const COMPASS: [&str; 9] = [
    "North",
    "North-East",
    "East",
    "South-East",
    "South",
    "South-West",
    "West",
    "North-West",
    "Center",
];

/// ONE-TIME (OT-8): the old run objects that changed the value they were given, so the actions
/// after them in the same list got the changed value (05 S152; Merge Axis set the merged value
/// before its own list ran).
pub(super) const CHANGED_THE_VALUE: [&str; 3] =
    ["response-curve", "axis-sensitivity", "merge-axis"];

/// The Reference action: a placeholder that ran nothing (05 Q3) and is gone (16 S310).
pub(super) const REFERENCE: &str = "reference";
pub(super) const ROOT: &str = "root";
const ACTION_ID: &str = "action-id";
const CHAIN_PREFIX: &str = "chain-";

/// One old list: the point it becomes and the action ids it held, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OldList {
    pub point: String,
    pub ids: Vec<String>,
}

/// The kind of an old action (`type`).
pub(super) fn kind_of(action: &Element) -> &str {
    action.attribute("type").unwrap_or("")
}

fn ids_in(list: &Element) -> Vec<String> {
    list.elements()
        .filter(|e| e.tag == ACTION_ID)
        .filter_map(Element::text)
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect()
}

fn holds_ids(element: &Element) -> bool {
    element.elements().any(|e| e.tag == ACTION_ID)
}

/// A Chain's `chain-N` lists in the order of N (empty ones too): the k-th is step k (16 S23).
fn chain_lists(action: &Element) -> Vec<&Element> {
    let mut numbered: Vec<(u64, &Element)> = action
        .elements()
        .filter_map(|e| {
            let number = e.tag.strip_prefix(CHAIN_PREFIX)?;
            if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            Some((number.parse().ok()?, e))
        })
        .collect();
    numbered.sort_by_key(|(n, _)| *n);
    numbered.into_iter().map(|(_, e)| e).collect()
}

/// The Chain's step count from its old lists: at least 1 (a Chain with none had one empty step).
pub(super) fn chain_steps(action: &Element) -> usize {
    chain_lists(action).len().max(1)
}

/// True when `child` of an old action of `kind` is one of its lists (it leaves the settings).
pub(super) fn is_list(kind: &str, child: &Element) -> bool {
    if child.tag == ACTION_ID {
        return true;
    }
    if let Some((_, lists)) = OLD_LISTS.iter().find(|(k, _)| *k == kind) {
        return lists.iter().any(|(tag, _)| *tag == child.tag);
    }
    match kind {
        "chain" => child
            .tag
            .strip_prefix(CHAIN_PREFIX)
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
        "hat-buttons" => COMPASS.contains(&child.tag.as_str()),
        _ => child.tag != "property" && holds_ids(child),
    }
}

/// The lists of an old action, in its kind's order. A kind this table doesn't know keeps each
/// element holding `<action-id>`s as a point named by its tag (its run object ran nothing, so
/// its connections carry nothing either, 16 S5), and loose `<action-id>`s as `out`.
pub(super) fn lists_of(action: &Element) -> Vec<OldList> {
    let kind = kind_of(action);
    let list = |point: &str, element: Option<&Element>| OldList {
        point: point.to_owned(),
        ids: element.map(ids_in).unwrap_or_default(),
    };
    if let Some((_, lists)) = OLD_LISTS.iter().find(|(k, _)| *k == kind) {
        return lists
            .iter()
            .map(|(tag, point)| list(point, action.child(tag)))
            .filter(|l| !l.ids.is_empty())
            .collect();
    }
    match kind {
        "chain" => chain_lists(action)
            .into_iter()
            .enumerate()
            .map(|(k, e)| list(&(k + 1).to_string(), Some(e)))
            .filter(|l| !l.ids.is_empty())
            .collect(),
        "hat-buttons" => COMPASS
            .iter()
            .map(|name| list(name, action.child(name)))
            .filter(|l| !l.ids.is_empty())
            .collect(),
        REFERENCE => Vec::new(),
        _ => {
            let mut out: Vec<OldList> = action
                .elements()
                .filter(|e| e.tag != "property" && e.tag != ACTION_ID && holds_ids(e))
                .map(|e| list(&e.tag, Some(e)))
                .collect();
            let loose = ids_in(action);
            if !loose.is_empty() {
                out.push(OldList {
                    point: crate::flow::OUT.to_owned(),
                    ids: loose,
                });
            }
            out
        }
    }
}

/// The old action without its lists and without its `id`: what both layouts call its settings.
pub(super) fn settings_of_old(action: &Element) -> Element {
    let kind = kind_of(action).to_owned();
    let mut out = action.clone();
    out.attributes.retain(|(name, _)| name != "id");
    out.children
        .retain(|node| !matches!(node, Node::Element(child) if is_list(&kind, child)));
    out
}

/// A property's value text (`<property><name>..</name><value>..</value>`).
pub(super) fn property_value(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

/// One old binding (`<action-configuration>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OldBinding {
    pub root: String,
    pub behavior: String,
    pub virtual_button: Option<Element>,
}

/// The input's old bindings, in order.
pub(super) fn bindings_of(input: &Element) -> Vec<OldBinding> {
    input
        .elements()
        .filter(|e| e.tag == "action-configuration")
        .map(|entry| {
            let text = |tag: &str| entry.child(tag).and_then(Element::text).unwrap_or_default();
            OldBinding {
                root: text("root-action").trim().to_owned(),
                behavior: text("behavior"),
                virtual_button: entry.child("virtual-button").cloned(),
            }
        })
        .collect()
}

/// The old library: actions by their normalised id, in file order.
pub(super) struct OldLibrary<'a> {
    by_key: HashMap<String, &'a Element>,
}

impl<'a> OldLibrary<'a> {
    pub(super) fn new(actions: impl Iterator<Item = &'a Element>) -> Self {
        let mut by_key = HashMap::new();
        for action in actions {
            if let Some(id) = action.attribute("id") {
                by_key.entry(key(id)).or_insert(action);
            }
        }
        Self { by_key }
    }

    /// The action an old id names (ids compared as UUIDs, as the old loader did).
    pub(super) fn get(&self, id: &str) -> Option<&'a Element> {
        self.by_key.get(&key(id)).copied()
    }
}

/// The key an old id is compared by.
pub(super) fn key(id: &str) -> String {
    normalize_uuid(id)
}

/// The actions of an old profile root, every `<library>` together.
pub(super) fn library_actions(root: &Element) -> impl Iterator<Item = &Element> {
    root.elements()
        .filter(|e| e.tag == "library")
        .flat_map(|l| l.elements().filter(|a| a.tag == "action"))
}

/// The inputs of an old profile root.
pub(super) fn inputs_of(root: &Element) -> impl Iterator<Item = &Element> {
    root.elements()
        .filter(|e| e.tag == "inputs")
        .flat_map(|s| s.elements().filter(|e| e.tag == "input"))
}
