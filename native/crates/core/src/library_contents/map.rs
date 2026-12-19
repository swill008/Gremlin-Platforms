// SPDX-License-Identifier: GPL-3.0-only

//! The Device Map as a configuration holds it, each label saying what its control does in a
//! mode, or its name (10 S79).

use super::*;
use crate::device_pack::member_kind;

/// A map to draw: the layers, and the pictures they name as `pictures/<file>`.
#[derive(Debug, Clone, PartialEq)]
pub struct MapDoc {
    pub nodes: Value,
    pub pictures: Vec<(String, Vec<u8>)>,
}

/// The control a chip of the map (or one in a group) is for.
fn control_of(kind: &str, chip: &Value) -> Option<(&'static str, i64)> {
    let kind = match kind {
        "btn" | "button" => "button",
        "axis" => "axis",
        "hat" => "hat",
        _ => return None,
    };
    let number = match chip.get("hwId")? {
        Value::String(text) => text.trim().parse().ok()?,
        other => other.as_i64()?,
    };
    Some((kind, number))
}

fn kind_of(node: &Value) -> &str {
    node.get("kind").and_then(Value::as_str).unwrap_or_default()
}

/// The controls a layer of the map is for: its own, or those of its group.
pub(super) fn controls_of(node: &Value) -> Vec<(&'static str, i64)> {
    let mut out: Vec<(&'static str, i64)> = control_of(kind_of(node), node).into_iter().collect();
    let members = node.get("members").and_then(Value::as_array);
    for member in members.into_iter().flatten() {
        out.extend(control_of(member_kind(node, member), member));
    }
    out
}

pub(super) fn control_count(doc: &Doc) -> usize {
    let nodes = doc.get("nodes").and_then(Value::as_array);
    let controls: BTreeSet<(&str, i64)> =
        nodes.into_iter().flatten().flat_map(controls_of).collect();
    controls.len()
}

impl Contents {
    pub(super) fn has_map(&self) -> bool {
        let nodes = self.doc.get("nodes").and_then(Value::as_array);
        nodes.is_some_and(|nodes| !nodes.is_empty())
    }

    /// The map for `mode`. `show`: "does" (what each control does there) or "names".
    pub fn map(&self, mode: &str, show: &str) -> MapDoc {
        let mut nodes = self.doc.get("nodes").cloned().unwrap_or_else(|| json!([]));
        let mut used: BTreeSet<String> = BTreeSet::new();
        self.point_at_pictures(&mut nodes, &mut used);
        let chain = self.mode_chain(mode);
        let words = |chip: &Value, (kind, number): (&str, i64)| {
            if show == "names" {
                self.name_label(kind, number, chip)
            } else {
                self.does_label(kind, number, &chain)
            }
        };
        for node in nodes.as_array_mut().into_iter().flatten() {
            if let Some(control) = control_of(kind_of(node), node) {
                let text = words(node, control);
                set_label(node, text);
            }
            let members = node.get("members").and_then(Value::as_array);
            let texts: Vec<Option<String>> = members
                .into_iter()
                .flatten()
                .map(|member| {
                    let control = control_of(member_kind(node, member), member)?;
                    Some(words(member, control))
                })
                .collect();
            let members = node.get_mut("members").and_then(Value::as_array_mut);
            for (member, text) in members.into_iter().flatten().zip(texts) {
                if let Some(text) = text {
                    set_label(member, text);
                }
            }
        }
        let pictures = self.pictures.iter().filter(|(name, _)| used.contains(name));
        MapDoc {
            nodes,
            pictures: pictures.cloned().collect(),
        }
    }

    /// The mode and the modes it takes bindings from, nearest first.
    fn mode_chain(&self, mode: &str) -> Vec<String> {
        let mut chain: Vec<String> = Vec::new();
        let mut next = if mode.is_empty() { DEFAULT } else { mode };
        while let Some((name, parent)) = self.modes.iter().find(|(name, _)| name == next) {
            if chain.contains(name) {
                break;
            }
            chain.push(name.clone());
            next = parent;
        }
        chain
    }

    /// The name a chip was given, else the user's name for the control, else its plain one.
    fn name_label(&self, kind: &str, number: i64, chip: &Value) -> String {
        let base = base_name(kind, &number.to_string(), has_numbered_axes(&self.doc));
        let own = chip.get("friendly").and_then(Value::as_str);
        let own = own.unwrap_or_default().trim();
        // A chip nobody renamed holds the control's plain name.
        if !own.is_empty() && own != base && own != base_name(kind, &number.to_string(), true) {
            return own.to_owned();
        }
        let given = control_friendly(&friendly_names(&self.doc), kind, number);
        if given.is_empty() {
            base
        } else {
            given
        }
    }

    /// "Button 1: vJoy 1 · Button 1". A mode's own binding hides its parent's.
    fn does_label(&self, kind: &str, number: i64, chain: &[String]) -> String {
        let base = base_name(kind, &number.to_string(), has_numbered_axes(&self.doc));
        let row = chain.iter().find_map(|mode| {
            let mut rows = self.rows.iter();
            rows.find(|r| r.acts && r.mode == *mode && r.kind == kind && r.order.1 == number)
        });
        match row {
            Some(row) => format!("{base}: {}", row.text()),
            None => format!("{base}: No binding"),
        }
    }

    /// Each picture of the file by its place in it, as a device folder names it.
    fn point_at_pictures(&self, value: &mut Value, used: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                let file = map.get("src").and_then(Value::as_str).map(path_name);
                if let Some(file) = file.filter(|f| self.pictures.iter().any(|(n, _)| n == f)) {
                    map.insert("src".into(), format!("pictures/{file}").into());
                    used.insert(file);
                }
                for inner in map.values_mut() {
                    self.point_at_pictures(inner, used);
                }
            }
            Value::Array(items) => {
                for inner in items {
                    self.point_at_pictures(inner, used);
                }
            }
            _ => {}
        }
    }
}

fn set_label(chip: &mut Value, text: String) {
    if let Some(chip) = chip.as_object_mut() {
        chip.insert("friendly".into(), text.into());
        chip.shift_remove("label");
    }
}
