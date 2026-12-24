// SPDX-License-Identifier: GPL-3.0-only

//! Action labels for the Device Mapping Editor's chips:
//! what each control does in a mode.
//!
//! A control's label is made from the actions the profile runs for it in that mode, or, when
//! the mode has none for it, in the nearest parent mode that has (the core mode chain,
//! `profile_xml::mode_chain`). A Description action can stand for the whole binding; otherwise
//! each action gives its short text (`gremlin_core::binding_text`, the one owner of that text
//! for the chips and the pool, 07 G12). The profile is read through the plain [`LabelProfile`]
//! data: the model fills it from the profile it has (the actions of each sequence already
//! walked, `pairing.walk_actions`, and `wiring.dest_label(action, short=True)` already asked
//! for the output actions).

use std::collections::{HashMap, HashSet};

use gremlin_core::binding_text::{binding_text, search_text, BindingAction};
use gremlin_core::pytext;
use serde_json::Value;

/// What kind of control an item is (`InputType`), as the chips name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Button,
    Axis,
    Hat,
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Kind::Button => "btn",
            Kind::Axis => "axis",
            Kind::Hat => "hat",
        }
    }
}

/// One binding of the profile: a control in a mode.
#[derive(Debug, Clone)]
pub struct LabelItem {
    pub mode: String,
    /// None: a type the chips don't show (a key, a mouse button...).
    pub kind: Option<Kind>,
    /// None: the id is no whole number (`int(item.input_id)` fails).
    pub input_id: Option<i64>,
    /// Each sequence's walked actions; None: a walk the saved answers hold as null (the program
    /// always sends an array, empty for a start with no connection).
    pub sequences: Vec<Option<Vec<BindingAction>>>,
}

/// A mode and its parent's name ("" for none).
#[derive(Debug, Clone)]
pub struct ModeNode {
    pub value: String,
    pub parent: String,
}

/// The profile's modes and its inputs by device id (the 32 hex digits, lower case).
#[derive(Debug, Clone, Default)]
pub struct LabelProfile {
    /// None: the profile has no modes object.
    pub modes: Option<Vec<ModeNode>>,
    pub inputs: HashMap<String, Vec<LabelItem>>,
}

/// `_guid`: `uuid.UUID(str(value or "").strip().strip("{}"))` as the 32 lower-case hex digits,
/// None when `UUID()` raises.
pub fn guid_key(value: &str) -> Option<String> {
    let text = pytext::strip(value).trim_matches(['{', '}']);
    let hex = text.replace("urn:", "").replace("uuid:", "");
    let hex = hex.trim_matches(['{', '}']).replace('-', "");
    if hex.chars().count() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(hex.to_ascii_lowercase())
}

/// `mode_order`: the profile's modes, each parent followed by its children (sorted by name).
pub fn mode_order(profile: &LabelProfile) -> Vec<String> {
    let Some(modes) = &profile.modes else {
        return Vec::new();
    };
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for node in modes {
        children
            .entry(node.parent.as_str())
            .or_default()
            .push(node.value.as_str());
    }
    let mut out: Vec<String> = Vec::new();
    // `walk("")`, depth first; a mode met twice (a cycle) stops the walk there.
    fn walk<'a>(
        name: &str,
        children: &HashMap<&str, Vec<&'a str>>,
        seen: &mut HashSet<&'a str>,
        out: &mut Vec<String>,
    ) {
        let mut kids = children.get(name).cloned().unwrap_or_default();
        kids.sort_unstable();
        for child in kids {
            out.push(child.to_owned());
            if seen.insert(child) {
                walk(child, children, seen, out);
            }
        }
    }
    walk("", &children, &mut HashSet::new(), &mut out);
    out
}

/// `_has_actions`: whether the item runs anything; one without actions leaves the parent mode's
/// binding in place.
fn has_actions(item: &LabelItem) -> bool {
    item.sequences
        .iter()
        .flatten()
        .any(|walked| !walked.is_empty())
}

/// `_texts_for_item`.
fn texts_for_item(item: &LabelItem, prefer_description: bool) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    let mut descriptions: Vec<String> = Vec::new();
    for walked in item.sequences.iter().flatten() {
        for action in walked {
            let text = binding_text(action);
            if text.is_empty() {
                continue;
            }
            if action.tag == "description" {
                descriptions.push(text);
            } else {
                texts.push(text);
            }
        }
    }
    if prefer_description && !descriptions.is_empty() {
        return descriptions;
    }
    texts.extend(descriptions);
    texts
}

/// `action_labels`: {"btn:5": "Gear up", ...} for one device in one mode, in the order the
/// dict gets them.
pub fn action_labels(
    profile: Option<&LabelProfile>,
    guid: &str,
    mode: &str,
    prefer_description: bool,
    join_all: bool,
) -> Vec<(String, String)> {
    let Some(profile) = profile else {
        return Vec::new();
    };
    let Some(key) = guid_key(guid) else {
        return Vec::new();
    };
    let empty = Vec::new();
    let items = profile.inputs.get(&key).unwrap_or(&empty);
    // by mode: key -> item, a later item of the same key replacing the earlier in its place.
    let mut by_mode: HashMap<&str, Vec<(String, &LabelItem)>> = HashMap::new();
    for item in items {
        let Some(kind) = item.kind else { continue };
        let Some(id) = item.input_id else { continue };
        let key = format!("{}:{id}", kind.prefix());
        let slot = by_mode.entry(item.mode.as_str()).or_default();
        match slot.iter_mut().find(|(k, _)| *k == key) {
            Some(existing) => existing.1 = item,
            None => slot.push((key, item)),
        }
    }
    // The mode and its parents (the core rule); a profile with no modes object has only the
    // mode.
    let modes = profile.modes.as_deref().unwrap_or_default();
    let parent = |name: &str| {
        let node = modes.iter().find(|n| n.value == name)?;
        Some(Some(node.parent.as_str()).filter(|p| !p.is_empty()))
    };
    let chain = gremlin_core::profile_xml::mode_chain(mode, parent);
    let mut labels: Vec<(String, String)> = Vec::new();
    // The farthest mode first: a child's own binding hides its parent's.
    for name in chain.iter().rev() {
        for (key, item) in by_mode.get(name).map_or(&[][..], Vec::as_slice) {
            if !has_actions(item) {
                continue;
            }
            let mut unique: Vec<String> = Vec::new();
            for text in texts_for_item(item, prefer_description) {
                if !unique.contains(&text) {
                    unique.push(text);
                }
            }
            if unique.is_empty() {
                labels.retain(|(k, _)| k != key);
                continue;
            }
            let label = if join_all {
                unique.join(" + ")
            } else {
                unique[0].clone()
            };
            match labels.iter_mut().find(|(k, _)| k == key) {
                Some(existing) => existing.1 = label,
                None => labels.push((key.clone(), label)),
            }
        }
    }
    labels
}

/// The pool's text for one control (`dest`, what its search box finds it by, S45): what every
/// binding of it does, in every mode, each action's [`search_text`] once, joined with " + ".
pub fn pool_text(profile: Option<&LabelProfile>, guid: &str, kind: Kind, hw_id: i64) -> String {
    let (Some(profile), Some(key)) = (profile, guid_key(guid)) else {
        return String::new();
    };
    let mut texts: Vec<String> = Vec::new();
    let items = profile.inputs.get(&key).map_or(&[][..], Vec::as_slice);
    for item in items {
        if item.kind != Some(kind) || item.input_id != Some(hw_id) {
            continue;
        }
        for action in item.sequences.iter().flatten().flatten() {
            let text = search_text(action);
            if !text.is_empty() && !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
    texts.join(" + ")
}

fn strings_of(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|s| s.as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn action_of(spec: &Value) -> BindingAction {
    let s = |k: &str| spec.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    BindingAction {
        tag: s("tag"),
        description: s("description"),
        keys: strings_of(spec.get("keys")),
        dest_label: s("dest_label"),
        change_type: s("change_type"),
        target_modes: strings_of(spec.get("target_modes")),
        text: s("text"),
    }
}

/// The profile as plain JSON (`{"modes": [{value, parent}] | null, "inputs": {guid: [{mode,
/// kind: "btn" | "axis" | "hat" | other, input_id: int | null, sequences: [[action] | null]}]}}`,
/// each action `{tag, description, keys, dest_label, change_type, target_modes, text}`): what
/// the model's backend reads from the open profile, and the golden file's form. None for no
/// profile (`null`).
pub fn profile_from_json(spec: &Value) -> Option<LabelProfile> {
    if spec.is_null() {
        return None;
    }
    let modes = spec.get("modes").and_then(Value::as_array).map(|a| {
        a.iter()
            .map(|m| ModeNode {
                value: m["value"].as_str().unwrap_or("").to_owned(),
                parent: m["parent"].as_str().unwrap_or("").to_owned(),
            })
            .collect()
    });
    let mut inputs: HashMap<String, Vec<LabelItem>> = HashMap::new();
    let empty = serde_json::Map::new();
    for (guid, items) in spec["inputs"].as_object().unwrap_or(&empty) {
        let Some(key) = guid_key(guid) else { continue };
        let rows = items
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|i| LabelItem {
                mode: i["mode"].as_str().unwrap_or("").to_owned(),
                kind: match i["kind"].as_str().unwrap_or("") {
                    "btn" => Some(Kind::Button),
                    "axis" => Some(Kind::Axis),
                    "hat" => Some(Kind::Hat),
                    _ => None,
                },
                input_id: i["input_id"].as_i64(),
                sequences: i["sequences"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|seq| seq.as_array().map(|a| a.iter().map(action_of).collect()))
                    .collect(),
            })
            .collect();
        inputs.insert(key, rows);
    }
    Some(LabelProfile { modes, inputs })
}

#[cfg(test)]
mod tests;
