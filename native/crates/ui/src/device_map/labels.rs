// SPDX-License-Identifier: GPL-3.0-only

//! Action labels for the Device Mapping Editor's chips (`gremlin/ui/device_map_labels.py`):
//! what each control does in a mode.
//!
//! A control's label is made from the actions the profile runs for it in that mode, or, when
//! the mode has none for it, in the nearest parent mode that has. A Description action can stand
//! for the whole binding; otherwise each action gives a short text. The profile is read through
//! the plain [`LabelProfile`] data: the model fills it from the profile it has (the actions of
//! each sequence already walked, `pairing.walk_actions`, and `wiring.dest_label(action,
//! short=True)` already asked for the output actions).

use std::collections::{HashMap, HashSet};

use gremlin_core::pytext;
use serde_json::Value;

/// One action as the label rules read it.
#[derive(Debug, Clone, Default)]
pub struct LabelAction {
    pub tag: String,
    /// A Description action's text.
    pub description: String,
    /// Map to Keyboard: the keys' names.
    pub keys: Vec<String>,
    /// Map to vJoy / Map to Xbox: `wiring.dest_label(action, short=True)`.
    pub dest_label: String,
    /// Change Mode: the change type's name ("Cycle", "Previous", "Unwind", ...).
    pub change_type: String,
    pub target_modes: Vec<String>,
    /// Text to Speech: the text.
    pub text: String,
}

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
    /// Each sequence's walked actions; None: a sequence with no root action.
    pub sequences: Vec<Option<Vec<LabelAction>>>,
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

/// `_FIXED`: short fixed texts for actions whose settings say little at a glance.
fn fixed(tag: &str) -> &'static str {
    match tag {
        "map-to-mouse" => "Mouse",
        "macro" => "Macro",
        "load-profile" => "Load profile",
        "run-command" => "Run command",
        "play-sound" => "Sound",
        "pause-resume" => "Pause / resume",
        "map-to-logical-device" => "Logical Device",
        "send-osc" => "Send OSC",
        _ => "",
    }
}

/// `_guid`: `uuid.UUID(str(value or "").strip().strip("{}"))` as the 32 lower-case hex digits,
/// None when Python's `UUID()` raises.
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

/// `_parent_chain`: the mode, then its parent, its parent's parent...
fn parent_chain(profile: &LabelProfile, mode: &str) -> Vec<String> {
    let mut chain = vec![mode.to_owned()];
    let Some(modes) = &profile.modes else {
        return chain;
    };
    let Some(mut node) = modes.iter().find(|n| n.value == mode) else {
        return chain;
    };
    while !node.parent.is_empty() {
        chain.push(node.parent.clone());
        match modes.iter().find(|n| n.value == node.parent) {
            Some(parent) if chain.len() <= modes.len() => node = parent,
            _ => break,
        }
    }
    chain
}

/// `action_text`: short text for one action; "" when it says nothing on its own.
pub fn action_text(action: &LabelAction) -> String {
    match action.tag.as_str() {
        "description" => pytext::strip(&action.description).to_owned(),
        "map-to-keyboard" => action
            .keys
            .iter()
            .filter(|k| !k.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("+"),
        "map-to-vjoy" | "map-to-xbox" => action.dest_label.clone(),
        "change-mode" => {
            let targets = action.target_modes.join("/");
            let any = !action.target_modes.is_empty();
            match action.change_type.as_str() {
                "Cycle" if any => format!("Cycle {targets}"),
                "Cycle" => "Cycle modes".to_owned(),
                "Previous" => "Previous mode".to_owned(),
                "Unwind" => "Unwind mode".to_owned(),
                _ if any => format!("\u{2192} {targets}"),
                _ => "Change mode".to_owned(),
            }
        }
        "text-to-speech" => {
            let said = pytext::strip(&action.text);
            if said.is_empty() {
                "Speak".to_owned()
            } else {
                format!("Say \u{201c}{said}\u{201d}")
            }
        }
        other => fixed(other).to_owned(),
    }
}

/// `_has_actions`: whether the item runs anything; one without actions leaves the parent mode's
/// binding in place.
fn has_actions(item: &LabelItem) -> bool {
    item.sequences
        .iter()
        .flatten()
        .any(|walked| walked.iter().any(|a| a.tag != "root"))
}

/// `_texts_for_item`.
fn texts_for_item(item: &LabelItem, prefer_description: bool) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    let mut descriptions: Vec<String> = Vec::new();
    for walked in item.sequences.iter().flatten() {
        for action in walked {
            let text = action_text(action);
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
    let mut labels: Vec<(String, String)> = Vec::new();
    // The nearest mode first: a child's own binding hides its parent's.
    for name in parent_chain(profile, mode).iter().rev() {
        for (key, item) in by_mode.get(name.as_str()).map_or(&[][..], Vec::as_slice) {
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

fn strings_of(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|s| s.as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn action_of(spec: &Value) -> LabelAction {
    let s = |k: &str| spec.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    LabelAction {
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
