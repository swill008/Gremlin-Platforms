// SPDX-License-Identifier: GPL-3.0-only

//! What drives what, for the Device Mapping Editor's chips and the mapped-control models
//! (`map_refs`, `_maps_of`, `_labels_of`, `_mapped_rows`, `chips_for_guid`, `chips_key`,
//! `deviceControls`, the mapped-model rows and `destLabel`). A pool row's
//! `dest` text is the chips' binding text ([`labels::pool_text`], 07 G12).
//!
//! The uses of an input are `gremlin_core::usages::Ref`s (owned by the core usages
//! module). What the program holds live is reached through [`Pairing`]: the open
//! profile's inputs of a device, the device names, the output modules' facts the vJoy and Xbox
//! short destination texts are made from (`gremlin_core::dest_text`), the module file's
//! stamp and the OSC addresses.

use std::collections::{BTreeMap, BTreeSet};

use gremlin_core::dest_error::DestError;
use gremlin_core::dest_text::{self, DestFacts};
use gremlin_core::py_repr::str_repr;
use gremlin_core::usages::Ref;
use serde_json::{json, Map, Value};

use super::labels::{self, Kind, LabelProfile};

mod error;
pub use error::ChipsError;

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
}

/// What the program holds live.
pub trait Pairing {
    /// `pairing.items_for_guid(guid)`.
    fn items_for_guid(&self, guid: &str) -> Vec<ItemView>;
    /// The device's inputs with their kind and id and no uses (`refs` empty): what the chips
    /// and the pool read, which never look at what an input sends. The program's override
    /// skips the usage walk; the default keeps `items_for_guid`.
    fn inputs_for_guid(&self, guid: &str) -> Vec<ItemView> {
        self.items_for_guid(guid)
    }
    /// `items_for_guid` narrowed to one kind, for the model that shows only that kind: the
    /// program's override works out the uses of that kind's inputs alone.
    fn items_of_kind(&self, guid: &str, kind: ItemKind) -> Vec<ItemView> {
        let mut items = self.items_for_guid(guid);
        items.retain(|item| item.kind == kind);
        items
    }
    /// `pairing._vjoy_guid(vjoy_id)`.
    fn vjoy_guid(&self, vjoy_id: i64) -> String;
    /// `pairing.device_name(guid)`.
    fn device_name(&self, guid: &str) -> String;
    /// `output.vjoy_module_name(vjoy_id)`.
    fn vjoy_module_name(&self, vjoy_id: i64) -> String;
    /// `output.vjoy_claim(vjoy_id)`: the claim dict.
    fn vjoy_claim(&self, vjoy_id: i64) -> Value;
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

/// The output facts of a [`Pairing`], for `gremlin_core::dest_text`.
struct Facts<'a>(&'a dyn Pairing);

impl DestFacts for Facts<'_> {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.0.vjoy_module_name(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: i64) -> Value {
        self.0.vjoy_claim(vjoy_id)
    }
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

/// `InputType(number)` succeeds for the seven values it has.
fn known_type(number: i64) -> bool {
    (1..=7).contains(&number)
}

/// `_maps_of`; Err when a vJoy target's type is no `InputType`, or a target is no vJoy control
/// or Xbox pad.
pub fn maps_of(refs: &[Ref]) -> Result<Vec<MapEntry>, ChipsError> {
    use gremlin_core::references::Target;
    let mut out = Vec::new();
    for r in map_refs(refs) {
        match &r.target {
            Target::Vjoy(id, kind, control) => {
                if !known_type(*kind) {
                    return Err(ChipsError::UnknownControlType);
                }
                out.push((*id, Some(*kind), *control));
            }
            Target::Xbox(pad, _) => out.push((*pad, None, 0)),
            _ => return Err(ChipsError::NotAMapTarget),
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
                dest_text::vjoy_dest_short(&Facts(p), *id, *kind, *control)
            }
            Target::Xbox(pad, target) => Ok(dest_text::xbox_dest_short(*pad, target)),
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
    dest_text::axis_short(number)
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

/// `_mapped_rows`; Err when [`maps_of`] is.
pub fn mapped_rows(
    p: &dyn Pairing,
    guid: &str,
    kind: ItemKind,
) -> Result<Vec<MappedRow>, ChipsError> {
    let mut rows: Vec<MappedRow> = Vec::new();
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    for item in p.items_of_kind(guid, kind) {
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

/// `_profile_input_ids`: (buttons, axes, hats) the open profile has bindings for, sorted;
/// `items`: the device's inputs in the profile.
pub fn profile_input_ids(items: &[ItemView]) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let (mut b, mut a, mut h) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for item in items {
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

/// `claim.claim_ids(claim, kind)` (`gremlin_core::dest_text::claim_ids`): a bucket that is no
/// list reads as a list of its items would, and a bare number is a type error. Ids beyond 64 bits
/// are kept (the core wide int).
pub fn claim_ids(claim: &Value, kind: &str) -> Result<Vec<i128>, DestError> {
    dest_text::claim_ids(claim, kind)
}

/// `chips_for_guid`: one chip per input this device's module reports, its `dest` what the
/// open profile's bindings of it do (`profile`: the open profile as the chip labels read it,
/// [`labels::pool_text`]). Err: the claim's list is a bare number, raised out of the slot.
pub fn chips_for_guid(
    p: &dyn Pairing,
    guid: &str,
    profile: Option<&LabelProfile>,
) -> Result<Vec<Value>, DestError> {
    let text = gremlin_core::pytext::strip(guid);
    if text.is_empty() {
        return Ok(Vec::new());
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
    let items = p.inputs_for_guid(text);
    let stored = profile_input_ids(&items);
    let wide = |ids: Vec<i64>| -> Vec<i128> { ids.into_iter().map(i128::from).collect() };
    let groups = [
        (
            "btn",
            Kind::Button,
            claim_ids(&claim, "button")?,
            wide(reported.0),
            wide(stored.0),
        ),
        (
            "axis",
            Kind::Axis,
            claim_ids(&claim, "axis")?,
            wide(reported.1),
            wide(stored.1),
        ),
        (
            "hat",
            Kind::Hat,
            claim_ids(&claim, "hat")?,
            wide(reported.2),
            wide(stored.2),
        ),
    ];
    let names = p.osc_names(text);
    let mut rows = Vec::new();
    for (kind, label_kind, claimed, live, saved) in groups {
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
            row.insert("hwId".into(), dest_text::int_json(hw_id));
            // No input of the profile has an id beyond 64 bits: no text.
            let dest = i64::try_from(hw_id)
                .map(|id| labels::pool_text(profile, text, label_kind, id))
                .unwrap_or_default();
            row.insert("dest".into(), json!(dest));
            if let Some(address) = names
                .get(&format!("{kind}:{hw_id}"))
                .filter(|a| !a.is_empty())
            {
                row.insert("hwName".into(), json!(address));
            }
            rows.push(Value::Object(row));
        }
    }
    Ok(rows)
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
/// Err: [`chips_for_guid`]'s raise.
pub fn device_controls(p: &dyn Pairing, guid: &str) -> Result<Value, DestError> {
    let text = gremlin_core::pytext::strip(guid);
    let reported = if text.is_empty() {
        None
    } else {
        p.connected_ids(text)
    };
    let ints = |ids: BTreeSet<i64>| -> Vec<Value> { ids.into_iter().map(Value::from).collect() };
    let (buttons, axes, hats): (Vec<Value>, Vec<Value>, Vec<Value>) = match reported {
        Some((b, a, h)) => (ints(b), ints(a), ints(h)),
        None => {
            let rows = if text.is_empty() {
                Vec::new()
            } else {
                chips_for_guid(p, text, None)?
            };
            let pick = |kind: &str| -> Vec<Value> {
                let ids: BTreeSet<i128> = rows
                    .iter()
                    .filter(|r| r["kind"] == kind)
                    .filter_map(|r| dest_text::int_of(&r["hwId"]).ok().flatten())
                    .collect();
                ids.into_iter().map(dest_text::int_json).collect()
            };
            (pick("btn"), pick("axis"), pick("hat"))
        }
    };
    let known = !(buttons.is_empty() && axes.is_empty() && hats.is_empty());
    Ok(json!({"known": known, "btn": buttons, "axis": axes, "hat": hats}))
}

#[cfg(test)]
mod tests;
