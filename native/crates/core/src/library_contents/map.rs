// SPDX-License-Identifier: GPL-3.0-only

//! The Device Map as a configuration holds it, and beside it what each of its controls does in
//! a mode (10 S79).

use super::*;
use crate::device_pack::member_kind;

/// A map to draw: the layers as they are stored, and the pictures they name as
/// `pictures/<file>`.
#[derive(Debug, Clone, PartialEq)]
pub struct MapDoc {
    pub nodes: Value,
    pub pictures: Vec<(String, Vec<u8>)>,
    pub labels: Vec<MapLabel>,
}

/// What one control of the map does, and its place as parts of the page (0 to 1).
#[derive(Debug, Clone, PartialEq)]
pub struct MapLabel {
    /// "Button 1".
    pub input: String,
    /// The user's name for it ("" for none).
    pub name: String,
    /// "vJoy 1 \u{b7} Button 1" ("" for no binding).
    pub output: String,
    pub fx: f64,
    pub fy: f64,
}

impl MapLabel {
    pub fn json(&self) -> Value {
        json!({"input": self.input, "name": self.name, "output": self.output,
               "fx": self.fx, "fy": self.fy})
    }
}

type Control = (&'static str, i64);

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

/// Where a chip of the map points: its hotspot, else the chip itself.
fn place_of(node: &Value) -> (f64, f64) {
    let at = |key: &str| node.get(key).and_then(Value::as_f64);
    let hidden = node.get("hotHidden").and_then(Value::as_bool) == Some(true);
    let spot = |hot: &str, chip: &str| {
        let hot = at(hot).filter(|_| !hidden);
        hot.or_else(|| at(chip)).unwrap_or(0.5)
    };
    (spot("hotFx", "chipFx"), spot("hotFy", "chipFy"))
}

/// The controls a layer of the map is for, each with its place. One in a group: the group's
/// chip, moved by its own place in it.
fn places_of(node: &Value) -> Vec<(Control, (f64, f64))> {
    let own = control_of(kind_of(node), node).map(|control| (control, place_of(node)));
    let mut out: Vec<(Control, (f64, f64))> = own.into_iter().collect();
    let part = |value: &Value, key: &str| value.get(key).and_then(Value::as_f64);
    let members = node.get("members").and_then(Value::as_array);
    for member in members.into_iter().flatten() {
        let Some(control) = control_of(member_kind(node, member), member) else {
            continue;
        };
        let x = part(node, "chipFx").unwrap_or(0.5) + part(member, "ox").unwrap_or(0.0);
        let y = part(node, "chipFy").unwrap_or(0.5) + part(member, "oy").unwrap_or(0.0);
        out.push((control, (x, y)));
    }
    out
}

/// The controls a layer of the map is for: its own, or those of its group.
pub(super) fn controls_of(node: &Value) -> Vec<Control> {
    places_of(node)
        .into_iter()
        .map(|(control, _)| control)
        .collect()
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

    /// The map as it is stored. `show` "does": with what each control does in `mode`, once
    /// for a control that is on it twice; "names": only the map.
    pub fn map(&self, mode: &str, show: &str) -> MapDoc {
        let mut nodes = self.doc.get("nodes").cloned().unwrap_or_else(|| json!([]));
        let mut used: BTreeSet<String> = BTreeSet::new();
        self.point_at_pictures(&mut nodes, &mut used);
        let mut labels: Vec<MapLabel> = Vec::new();
        if show == "does" {
            let chain = self.mode_chain(mode);
            let names = friendly_names(&self.doc);
            let numbered = has_numbered_axes(&self.doc);
            let mut seen: BTreeSet<Control> = BTreeSet::new();
            let places = nodes.as_array().into_iter().flatten().flat_map(places_of);
            for ((kind, number), (fx, fy)) in places {
                if !seen.insert((kind, number)) {
                    continue;
                }
                labels.push(MapLabel {
                    input: base_name(kind, &number.to_string(), numbered),
                    name: control_friendly(&names, kind, number),
                    output: self.does(kind, number, &chain),
                    fx,
                    fy,
                });
            }
        }
        let pictures = self.pictures.iter().filter(|(name, _)| used.contains(name));
        MapDoc {
            nodes,
            pictures: pictures.cloned().collect(),
            labels,
        }
    }

    /// The mode ("" is Default) and the modes it takes bindings from, nearest first (the core
    /// rule, `profile_xml::mode_chain`).
    fn mode_chain(&self, mode: &str) -> Vec<String> {
        let start = if mode.is_empty() { DEFAULT } else { mode };
        let parent = |name: &str| {
            let (_, parent) = self.modes.iter().find(|(m, _)| m == name)?;
            Some(Some(parent.as_str()).filter(|p| !p.is_empty()))
        };
        crate::profile_xml::mode_chain(start, parent)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// "vJoy 1 \u{b7} Button 1", "" for no binding. A mode's own binding hides its parent's.
    fn does(&self, kind: &str, number: i64, chain: &[String]) -> String {
        let row = chain.iter().find_map(|mode| {
            let mut rows = self.rows.iter();
            rows.find(|r| r.acts && r.mode == *mode && r.kind == kind && r.order.1 == number)
        });
        row.map(Row::text).unwrap_or_default()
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
