// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the old layout, read by the converter alone (04 S25). Its own frozen table
//! of the list tags each old action held (the registry replaced `usages::children_of`, so nothing
//! here may use it). A list is found by its tag, never by its place among the children: a
//! Tempo's long list may come before its short one in the file.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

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

/// ONE-TIME (OT-8): the old root with a fresh id from `new_id` on each library action that has
/// none, or whose id an earlier action already has (Q3 F5): every action is then converted, and
/// only one that can't be is listed (16 S296; box review E-4, E-5). No binding can name such an
/// action, so it is a box nothing reaches. The root itself when every action has its own id.
pub(super) fn with_own_ids<'r>(
    root: &'r Element,
    new_id: &mut dyn FnMut() -> String,
) -> Cow<'r, Element> {
    let own_key = |action: &Element| {
        action
            .attribute("id")
            .filter(|id| !id.trim().is_empty())
            .map(key)
    };
    let mut seen = HashSet::new();
    if library_actions(root).all(|a| own_key(a).is_some_and(|k| seen.insert(k))) {
        return Cow::Borrowed(root);
    }
    let mut taken: HashSet<String> = library_actions(root).filter_map(own_key).collect();
    let mut seen = HashSet::new();
    let mut root = root.clone();
    let libraries = root.children.iter_mut().filter_map(|node| match node {
        Node::Element(e) if e.tag == "library" => Some(e),
        _ => None,
    });
    for library in libraries {
        for node in &mut library.children {
            let Node::Element(action) = node else {
                continue;
            };
            if action.tag != "action" || own_key(action).is_some_and(|k| seen.insert(k)) {
                continue;
            }
            let mut id = new_id();
            while !taken.insert(key(&id)) {
                id = new_id();
            }
            seen.insert(key(&id));
            action.set_attribute("id", &id);
        }
    }
    Cow::Owned(root)
}

/// The inputs of an old profile root.
pub(super) fn inputs_of(root: &Element) -> impl Iterator<Item = &Element> {
    root.elements()
        .filter(|e| e.tag == "inputs")
        .flat_map(|s| s.elements().filter(|e| e.tag == "input"))
}

/// ONE-TIME (OT-8): why an old action no binding reaches is not carried over.
pub(super) const UNUSED_ROOT: &str = "no input used this Root, and a Root is not a box any more";
pub(super) const UNUSED_LOOP: &str = "it is part of a loop of actions holding each other";

/// ONE-TIME (OT-8): the old actions no binding reaches (box review E-4, the lead's reading):
/// kept as boxes nothing reaches, so nothing is lost. The conversion and the check work them
/// out the same way.
pub(super) struct Unreached<'a> {
    /// The unreached actions no other unreached action holds, in file order: each becomes a box
    /// nothing reaches, and what it holds follows it.
    pub heads: Vec<&'a Element>,
    /// Every unreached action kept that way (the heads and what they hold), in file order.
    pub kept: Vec<&'a Element>,
    /// The unreached actions not carried over, in file order, with why.
    pub left_out: Vec<(&'a Element, &'static str)>,
}

/// True when the action `id`, or one it holds, holds itself (its walk would never end).
/// `clean`: the actions already found to hold no loop.
fn holds_itself(
    library: &OldLibrary<'_>,
    id: &str,
    path: &mut Vec<String>,
    clean: &mut HashSet<String>,
) -> bool {
    let Some(action) = library.get(id) else {
        return false;
    };
    let key = key(id);
    if path.contains(&key) {
        return true;
    }
    if clean.contains(&key) {
        return false;
    }
    path.push(key.clone());
    let found = lists_of(action)
        .iter()
        .flat_map(|l| l.ids.iter())
        .any(|child| holds_itself(library, child, path, clean));
    path.pop();
    if !found {
        clean.insert(key);
    }
    found
}

/// ONE-TIME (OT-8): the actions of `actions` (the file's, in order) that none of the bindings'
/// roots `bound` reach.
pub(super) fn unreached<'a>(
    library: &OldLibrary<'a>,
    actions: &[&'a Element],
    bound: &[String],
) -> Unreached<'a> {
    let mut reached: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = bound.to_vec();
    while let Some(id) = pending.pop() {
        let Some(action) = library.get(&id) else {
            continue;
        };
        if reached.insert(key(&id)) {
            pending.extend(lists_of(action).into_iter().flat_map(|l| l.ids));
        }
    }
    let mut seen = HashSet::new();
    let unused: Vec<&Element> = actions
        .iter()
        .copied()
        .filter(|a| kind_of(a) != REFERENCE)
        .filter(|a| {
            a.attribute("id")
                .map(key)
                .is_some_and(|k| !reached.contains(&k) && seen.insert(k))
        })
        .collect();
    let id_key = |a: &Element| key(a.attribute("id").unwrap_or_default());
    let held: HashSet<String> = unused
        .iter()
        .filter(|a| kind_of(a) != ROOT)
        .flat_map(|a| lists_of(a).into_iter().flat_map(|l| l.ids))
        .map(|id| key(&id))
        .collect();
    let mut heads = Vec::new();
    let mut clean = HashSet::new();
    for action in unused.iter().filter(|a| kind_of(a) != ROOT) {
        let id = action.attribute("id").unwrap_or_default();
        if !held.contains(&id_key(action))
            && !holds_itself(library, id, &mut Vec::new(), &mut clean)
        {
            heads.push(*action);
        }
    }
    let mut covered: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = heads
        .iter()
        .map(|a| a.attribute("id").unwrap_or_default().to_owned())
        .collect();
    while let Some(id) = pending.pop() {
        let Some(action) = library.get(&id) else {
            continue;
        };
        if covered.insert(key(&id)) {
            pending.extend(lists_of(action).into_iter().flat_map(|l| l.ids));
        }
    }
    let mut kept = Vec::new();
    let mut left_out = Vec::new();
    for action in unused {
        if kind_of(action) == ROOT {
            left_out.push((action, UNUSED_ROOT));
        } else if covered.contains(&id_key(action)) {
            kept.push(action);
        } else {
            left_out.push((action, UNUSED_LOOP));
        }
    }
    Unreached {
        heads,
        kept,
        left_out,
    }
}

/// ONE-TIME (OT-8): the mode an old profile lists first, the lane of a box nothing reaches
/// (04 S14); "Default" when it lists none (the version 17 reader adds Default then).
pub(super) fn first_mode(root: &Element) -> String {
    root.elements()
        .filter(|e| e.tag == "modes")
        .flat_map(|m| m.elements().filter(|e| e.tag == "mode"))
        .filter_map(Element::text)
        .map(|t| t.trim().to_owned())
        .find(|t| !t.is_empty())
        .unwrap_or_else(|| "Default".to_owned())
}

/// ONE-TIME (OT-8): the Note an old Root's label becomes: its label, except the old program's
/// default label "Root", which nobody typed (Stage 1 question 1 a: dropped).
pub(super) fn root_note(root: &Element) -> String {
    property_value(root, "action-label")
        .filter(|label| label != "Root")
        .unwrap_or_default()
}

/// ONE-TIME (OT-8): the plugin command an old Root carried (15 S10), trimmed; none when empty.
pub(super) fn plugin_command(root: &Element) -> Option<String> {
    (kind_of(root) == ROOT)
        .then(|| property_value(root, "plugin-command"))
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}
