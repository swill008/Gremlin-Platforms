// SPDX-License-Identifier: GPL-3.0-only

//! What drives what, for the Device Mapping Editor's chips and the mapped-control models
//! (`gremlin/pairing.py`: `map_refs`, `_maps_of`, `_labels_of`, `_mapped_rows`;
//! `gremlin/ui/hardware_profile.py`: `_output_labels`, `_label_for`, `chips_for_guid`,
//! `chips_key`, `deviceControls`; `gremlin/ui/input_pairing.py`: the `_MappedModel` rows and
//! `destLabel`).
//!
//! The uses of an input are `gremlin_core::usages::Ref`s (the core owner of
//! `gremlin/usages.py`). What the program holds live is reached through [`Pairing`]: the open
//! profile's inputs of a device, the device names, the vJoy and Xbox short destination texts
//! (`gremlin/modules/wiring.py`, not in core yet: merge note), the module file's stamp and the
//! OSC addresses.

use std::collections::{BTreeMap, BTreeSet};

use gremlin_core::py_repr::str_repr;
use gremlin_core::usages::Ref;
use serde_json::{json, Map, Value};

/// What Python raised (`ValueError` or `TypeError`) where it is not caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PyError;

/// A control's kind as the chips name it (`InputType` of a joystick control).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Button,
    Axis,
    Hat,
    Key,
    Mouse,
}

/// One binding of the open profile, as these rules read it.
#[derive(Debug, Clone)]
pub struct ItemView {
    pub kind: ItemKind,
    /// None: `int(item.input_id)` fails.
    pub input_id: Option<i64>,
    /// `usages.item_usages(None, item)`.
    pub refs: Vec<Ref>,
    /// Each sequence's walked actions as (tag, name); None: no root action.
    pub sequences: Vec<Option<Vec<(String, String)>>>,
}

/// What the program holds live.
pub trait Pairing {
    /// `pairing.items_for_guid(guid)`.
    fn items_for_guid(&self, guid: &str) -> Vec<ItemView>;
    /// `pairing._vjoy_guid(vjoy_id)`.
    fn vjoy_guid(&self, vjoy_id: i64) -> String;
    /// `pairing.device_name(guid)`.
    fn device_name(&self, guid: &str) -> String;
    /// `wiring.vjoy_dest(id, InputType(type), control, short=True)`; Err: `TypeError` /
    /// `ValueError`.
    fn vjoy_short(&self, vjoy_id: i64, input_type: i64, control: i64) -> Result<String, PyError>;
    /// `wiring.xbox_dest(pad, target, short=True)`.
    fn xbox_short(&self, pad: i64, target: &str) -> Result<String, PyError>;
    /// `store.read(name, guid)`: the module file's document.
    fn read_doc(&self, name: &str, guid: &str) -> Map<String, Value>;
    /// `store.device_input_ids(guid)`: what the connected device reports.
    fn reported_ids(&self, guid: &str) -> (Vec<i64>, Vec<i64>, Vec<i64>);
    /// `store.connected_input_ids(guid)`: None when the device isn't connected.
    fn connected_ids(&self, guid: &str) -> Option<(BTreeSet<i64>, BTreeSet<i64>, BTreeSet<i64>)>;
    /// `_osc_names(guid)`: {"btn:1": "/fire"}.
    fn osc_names(&self, guid: &str) -> BTreeMap<String, String>;
    /// The module file's `st_mtime_ns` and `st_size`; None when it can't be read.
    fn module_stamp(&self, name: &str, guid: &str) -> Option<(i128, u64)>;
    /// `_profile_generation`.
    fn profile_generation(&self) -> u64;
}

const MAP_TAGS: [&str; 2] = ["map-to-vjoy", "map-to-xbox"];

/// `map_refs`: the sends of Map to vJoy and Map to Xbox actions themselves.
pub fn map_refs(refs: &[Ref]) -> Vec<&Ref> {
    refs.iter()
        .filter(|r| {
            r.usage.role == "sends-output"
                && r.usage.own
                && MAP_TAGS.contains(&r.usage.action_tag.as_str())
        })
        .collect()
}

/// One entry of `_maps_of`: (vJoy id or pad, input type name for a vJoy, control).
pub type MapEntry = (i64, Option<i64>, i64);

/// `InputType(number)` succeeds for the seven values Python has.
fn known_type(number: i64) -> bool {
    (1..=7).contains(&number)
}

/// `_maps_of`; Err when a vJoy target's type is no `InputType` (Python's `ValueError`).
pub fn maps_of(refs: &[Ref]) -> Result<Vec<MapEntry>, PyError> {
    use gremlin_core::references::Target;
    let mut out = Vec::new();
    for r in map_refs(refs) {
        match &r.target {
            Target::Vjoy(id, kind, control) => {
                if !known_type(*kind) {
                    return Err(PyError);
                }
                out.push((*id, Some(*kind), *control));
            }
            Target::Xbox(pad, _) => out.push((*pad, None, 0)),
            _ => return Err(PyError),
        }
    }
    Ok(out)
}

/// `_labels_of`: short destination labels of the Map to vJoy / Map to Xbox actions.
pub fn labels_of(refs: &[Ref], p: &dyn Pairing) -> Vec<String> {
    use gremlin_core::references::Target;
    let mut labels = Vec::new();
    for r in map_refs(refs) {
        let text = match &r.target {
            Target::Vjoy(id, kind, control) => {
                if !known_type(*kind) {
                    continue;
                }
                p.vjoy_short(*id, *kind, *control)
            }
            Target::Xbox(pad, target) => p.xbox_short(*pad, target),
            _ => continue,
        };
        if let Ok(text) = text {
            if !text.is_empty() {
                labels.push(text);
            }
        }
    }
    labels
}

/// `axis_names.short_name`.
pub fn short_axis(number: i64) -> String {
    const SHORT: [&str; 8] = ["X", "Y", "Z", "Rx", "Ry", "Rz", "S1", "S2"];
    usize::try_from(number - 1)
        .ok()
        .and_then(|i| SHORT.get(i))
        .map_or_else(|| format!("A{number}"), |s| (*s).to_owned())
}

/// One row of `_mapped_rows` (the roles `identifier`, `label`, `vjoyId`, `vjoyInput`,
/// `vjoyLabel`, `vjoyGuid` of the models).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedRow {
    pub identifier: i64,
    pub label: String,
    pub vjoy_id: i64,
    pub vjoy_input: i64,
    pub vjoy_label: String,
    pub vjoy_guid: String,
}

impl MappedRow {
    /// The row as `{identifier, label, ...}` JSON, the roles' names.
    pub fn to_value(&self) -> Value {
        json!({
            "identifier": self.identifier, "label": self.label, "vjoyId": self.vjoy_id,
            "vjoyInput": self.vjoy_input, "vjoyLabel": self.vjoy_label, "vjoyGuid": self.vjoy_guid,
        })
    }
}

/// `_mapped_rows`; Err for Python's `ValueError` on a vJoy type that is no `InputType`.
pub fn mapped_rows(p: &dyn Pairing, guid: &str, kind: ItemKind) -> Result<Vec<MappedRow>, PyError> {
    let mut rows: Vec<MappedRow> = Vec::new();
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    for item in p.items_for_guid(guid) {
        if item.kind != kind {
            continue;
        }
        let Some(identifier) = item.input_id else {
            continue;
        };
        let dests = labels_of(&item.refs, p);
        let vjoy_maps: Vec<MapEntry> = maps_of(&item.refs)?
            .into_iter()
            .filter(|m| m.1.is_some())
            .collect();
        if dests.is_empty() && vjoy_maps.is_empty() {
            continue;
        }
        if !seen.insert(identifier) {
            continue;
        }
        let label = match kind {
            ItemKind::Axis => short_axis(identifier),
            ItemKind::Hat => format!("H{identifier}"),
            _ => identifier.to_string(),
        };
        let vjoy_id = vjoy_maps.first().map_or(0, |m| m.0);
        let vjoy_input = vjoy_maps.first().map_or(0, |m| m.2);
        rows.push(MappedRow {
            identifier,
            label,
            vjoy_id,
            vjoy_input,
            vjoy_label: dests.join(" + "),
            vjoy_guid: if vjoy_id != 0 {
                p.vjoy_guid(vjoy_id)
            } else {
                String::new()
            },
        });
    }
    rows.sort_by_key(|r| (r.identifier, r.vjoy_id, r.vjoy_input));
    Ok(rows)
}

/// `_MappedModel.destLabel(identifier)`: the label of the row with that identifier, "".
pub fn dest_label(rows: &[MappedRow], identifier: i64) -> String {
    rows.iter()
        .find(|r| r.identifier == identifier)
        .map(|r| r.vjoy_label.clone())
        .unwrap_or_default()
}

/// `_output_labels(item)`: what an input drives, joined with " + ".
pub fn output_labels(item: &ItemView, p: &dyn Pairing) -> String {
    let mut labels: Vec<String> = Vec::new();
    let mut add = |text: &str| {
        let label = gremlin_core::pytext::strip(text);
        if !label.is_empty() && !labels.iter().any(|l| l == label) {
            labels.push(label.to_owned());
        }
    };
    for text in labels_of(&item.refs, p) {
        add(&text);
    }
    for walked in item.sequences.iter().flatten() {
        for (tag, name) in walked {
            if matches!(tag.as_str(), "" | "root" | "map-to-vjoy" | "map-to-xbox") {
                continue;
            }
            if name.is_empty() {
                add(&tag.replace('-', " "));
            } else {
                add(name);
            }
        }
    }
    labels.join(" + ")
}

/// `_label_for(guid, kind, hw_id)`: kind "axis", "hat" or anything else for a button.
pub fn label_for(p: &dyn Pairing, guid: &str, kind: &str, hw_id: i64) -> String {
    let wanted = match kind {
        "axis" => ItemKind::Axis,
        "hat" => ItemKind::Hat,
        _ => ItemKind::Button,
    };
    let mut labels = Vec::new();
    for item in p.items_for_guid(guid) {
        if item.input_id != Some(hw_id) || item.kind != wanted {
            continue;
        }
        let text = output_labels(&item, p);
        if !text.is_empty() {
            labels.push(text);
        }
    }
    labels.join(" + ")
}

/// `_profile_input_ids`: (buttons, axes, hats) the open profile has bindings for, sorted.
pub fn profile_input_ids(p: &dyn Pairing, guid: &str) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let (mut b, mut a, mut h) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for item in p.items_for_guid(guid) {
        let Some(n) = item.input_id.filter(|n| *n > 0) else {
            continue;
        };
        match item.kind {
            ItemKind::Axis => a.insert(n),
            ItemKind::Hat => h.insert(n),
            ItemKind::Button => b.insert(n),
            ItemKind::Key | ItemKind::Mouse => continue,
        };
    }
    (
        b.into_iter().collect(),
        a.into_iter().collect(),
        h.into_iter().collect(),
    )
}

/// `claim._ints` then `claim_ids`: the claim's positive whole numbers of one bucket, sorted,
/// without repeats. A bucket that is no list is empty here (Python raises for a number).
pub fn claim_ids(claim: &Value, bucket: &str) -> Vec<i64> {
    let ids: BTreeSet<i64> = claim
        .get(bucket)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(py_int).filter(|n| *n > 0).collect())
        .unwrap_or_default();
    ids.into_iter().collect()
}

/// Python `int(x)` of a JSON value; None for `TypeError` / `ValueError`.
fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.trunc() as i64)
        }),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::String(s) => gremlin_core::pytext::strip(s)
            .replace('_', "")
            .parse::<i64>()
            .ok(),
        _ => None,
    }
}

/// `chips_for_guid`: one chip per input this device's module reports, labeled from its outputs.
pub fn chips_for_guid(p: &dyn Pairing, guid: &str) -> Vec<Value> {
    let text = gremlin_core::pytext::strip(guid);
    if text.is_empty() {
        return Vec::new();
    }
    let name = p.device_name(text);
    let doc = if name.is_empty() {
        Map::new()
    } else {
        p.read_doc(&name, text)
    };
    let claim = match doc.get("claim") {
        Some(c @ Value::Object(_)) => c.clone(),
        _ => json!({}),
    };
    let reported = p.reported_ids(text);
    let stored = profile_input_ids(p, text);
    let groups = [
        ("btn", claim_ids(&claim, "buttons"), reported.0, stored.0),
        ("axis", claim_ids(&claim, "axes"), reported.1, stored.1),
        ("hat", claim_ids(&claim, "hats"), reported.2, stored.2),
    ];
    let names = p.osc_names(text);
    let mut rows = Vec::new();
    for (kind, claimed, live, saved) in groups {
        let ids = if !claimed.is_empty() {
            claimed
        } else if !live.is_empty() {
            live
        } else {
            saved
        };
        for hw_id in ids {
            let mut row = Map::new();
            row.insert("kind".into(), json!(kind));
            row.insert("hwId".into(), json!(hw_id));
            row.insert("dest".into(), json!(label_for(p, text, kind, hw_id)));
            if let Some(address) = names
                .get(&format!("{kind}:{hw_id}"))
                .filter(|a| !a.is_empty())
            {
                row.insert("hwName".into(), json!(address));
            }
            rows.push(Value::Object(row));
        }
    }
    rows
}

fn list_repr(v: &[i64]) -> String {
    format!(
        "[{}]",
        v.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// `chips_key`: what the pool rows depend on, cheaply (the module file's stamp, the profile's
/// generation, what the device reports, OSC's addresses).
pub fn chips_key(p: &dyn Pairing, guid: &str) -> String {
    let text = gremlin_core::pytext::strip(guid);
    if text.is_empty() {
        return String::new();
    }
    let name = p.device_name(text);
    let mut stamp = "-".to_owned();
    if !name.is_empty() {
        stamp = match p.module_stamp(&name, text) {
            Some((mtime, size)) => format!("{mtime}:{size}"),
            None => "missing".to_owned(),
        };
    }
    let osc = p.osc_names(text);
    let osc_part = if osc.is_empty() {
        String::new()
    } else {
        let items: Vec<String> = osc
            .iter()
            .map(|(k, v)| format!("({}, {})", str_repr(k), str_repr(v)))
            .collect();
        format!("|[{}]", items.join(", "))
    };
    let (b, a, h) = p.reported_ids(text);
    format!(
        "{text}|{name}|{stamp}|{}|({}, {}, {}){osc_part}",
        p.profile_generation(),
        list_repr(&b),
        list_repr(&a),
        list_repr(&h)
    )
}

/// `deviceControls(guid)`: the controls a device has, `{"known", "btn", "axis", "hat"}`.
pub fn device_controls(p: &dyn Pairing, guid: &str) -> Value {
    let text = gremlin_core::pytext::strip(guid);
    let reported = if text.is_empty() {
        None
    } else {
        p.connected_ids(text)
    };
    let (buttons, axes, hats): (Vec<i64>, Vec<i64>, Vec<i64>) = match reported {
        Some((b, a, h)) => (
            b.into_iter().collect(),
            a.into_iter().collect(),
            h.into_iter().collect(),
        ),
        None => {
            let rows = if text.is_empty() {
                Vec::new()
            } else {
                chips_for_guid(p, text)
            };
            let pick = |kind: &str| -> Vec<i64> {
                let ids: BTreeSet<i64> = rows
                    .iter()
                    .filter(|r| r["kind"] == kind)
                    .filter_map(|r| r["hwId"].as_i64())
                    .collect();
                ids.into_iter().collect()
            };
            (pick("btn"), pick("axis"), pick("hat"))
        }
    };
    let known = !(buttons.is_empty() && axes.is_empty() && hats.is_empty());
    json!({"known": known, "btn": buttons, "axis": axes, "hat": hats})
}

#[cfg(test)]
mod tests;
