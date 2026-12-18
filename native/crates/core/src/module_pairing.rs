// SPDX-License-Identifier: GPL-3.0-only

//! LIB-VIEW: the lists of the vJoy Viewer and the Device Mapping Editor's device list
//! (`gremlin/ui/module_pairing.py`: `device_rows`, `_module_pair_rows`;
//! `gremlin/ui/viewer_devices.py`: `device_rows`). The rules live here; what only the program
//! knows (the device lists, the module files, the output modules' documents, the Home cards'
//! names, the built-in inputs' own labels) comes through [`ModulePairingPort`], on top of
//! [`PairingPort`] for the open profile's inputs and their refs.
//!
//! Golden: `test/golden_files/module_pairing_expected.json`, made by
//! `make_module_pairing_expected.py` from the frozen Python modules, which records what each
//! seam answered for each call; the Rust test answers the same calls from that record.

use std::collections::HashSet;

use serde_json::Value as Json;

use crate::dest_text::{axis_short, claim_allows, claim_ids, kind_of_type, vjoy_dest_short};
use crate::error::{ErrorText, GremlinError, Result};
use crate::modules::{always_forwarded, guid_key};
use crate::pairing::{device_name, identifier_of, maps_of, PairingPort};

/// What the lists read outside themselves, by the Python seam each answers.
pub trait ModulePairingPort: PairingPort {
    /// `device_initialization.physical_devices()`: (`str(device_guid)`, name).
    fn physical_devices(&self) -> Vec<(String, String)>;
    /// `device_initialization.input_devices()`.
    fn input_devices(&self) -> Vec<(String, String)>;
    /// `device_initialization.joystick_devices()`.
    fn joystick_devices(&self) -> Vec<(String, String)>;
    /// `str(device_id)` of each device of the open profile's inputs, in the profile's order
    /// (`None`: no profile is open).
    fn profile_devices(&self) -> Option<Vec<String>>;
    /// `device_class.device_kind(guid, name)`.
    fn device_kind(&self, guid: &str, name: &str) -> String;
    /// `device_class.home_key(kind)`: the Home card's key of a built-in kind, "" for none.
    fn home_key(&self, kind: &str) -> String;
    /// `device_class.class_of_kind(kind) is DeviceClass.INTERNAL_INPUT`.
    fn is_internal_kind(&self, kind: &str) -> bool;
    /// `device_class.display_name(kind)`.
    fn kind_display_name(&self, kind: &str) -> String;
    /// Every input module that has its own folder: (id, shown name), in folder order. The ids
    /// are the folders' own, so a device that isn't plugged in is found by them (03 S150).
    fn module_devices(&self) -> Vec<(String, String)>;
    /// `device_class.INTERNAL_INPUTS`: (`str(guid)`, name), in the order the dict holds.
    fn internal_inputs(&self) -> Vec<(String, String)>;
    /// `store.exists(name, guid)`.
    fn store_exists(&self, name: &str, guid: &str) -> bool;
    /// `store.read(name, guid)`: the module file's document, `None` when it has none.
    fn store_read(&self, name: &str, guid: &str) -> Option<Json>;
    /// `registry.output_for_vjoy(vjoy_id)`: `None` when no output module drives it, else
    /// its document (`None` inside when it has none).
    fn output_module(&self, vjoy_id: i64) -> Option<Option<Json>>;
    /// `device_aliases.display_name(key, default)`.
    fn display_name(&self, key: &str, default: &str) -> String;
    /// `module_pairing._builtin_label(kind, input_type, hid)`: OSC's and the Logical
    /// Device's own names for an input, "" for others.
    fn builtin_label(&self, kind: &str, input_type: i64, hid: i64) -> String;
    /// `claim._osc_uid(kind, number)`: the permanent uid of an OSC input, "" for none.
    fn osc_uid(&self, kind: &str, number: i64) -> String;
}

/// One wired input of a source module (`_module_pair_rows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairRow {
    pub identifier: i64,
    pub label: String,
    pub vjoy_id: i64,
    pub vjoy_input: i64,
    pub vjoy_label: String,
    pub vjoy_guid: String,
    pub dest_claimed: bool,
}

/// A source module with vJoy wires (`module_pairing.device_rows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairDevice {
    pub guid: String,
    pub name: String,
    pub device_name: String,
    pub pair_label: String,
    pub dest_empty: bool,
}

/// A device of the Device Mapping Editor's list (`viewer_devices.device_rows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewerDevice {
    pub guid: String,
    pub name: String,
    pub pair_label: String,
    pub mapped: bool,
    /// Plugged in now (a built-in always is); false for a device with only its module.
    pub connected: bool,
}

/// What the Device Mapping Editor's list adds to the name of a device that isn't plugged in
/// (07 S5); the row's `name` stays the device's own.
pub const NOT_CONNECTED_SUFFIX: &str = " (Not connected)";

fn raised(class: &str, text: &str) -> GremlinError {
    // UNLOGGED: `class` is a Python builtin exception (TypeError, ValueError, IndexError...), not a GremlinError.
    GremlinError::Gremlin(ErrorText::unlogged(format!("{class}: {text}")))
}

/// `str(value)` of a document field that should be text.
fn text_of(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// Python truthiness of a document field.
fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Json::String(s)) => !s.is_empty(),
        Some(Json::Array(a)) => !a.is_empty(),
        Some(Json::Object(o)) => !o.is_empty(),
    }
}

/// `read_claim(doc)`'s claim, as the dict `doc["claim"]` is (`claim_ids` reads it clean).
pub fn claim_of(doc: Option<&Json>) -> Json {
    match doc.and_then(|d| d.get("claim")) {
        Some(c @ Json::Object(_)) => c.clone(),
        _ => Json::Object(serde_json::Map::new()),
    }
}

pub fn ids(claim: &Json, kind: &str) -> Vec<i128> {
    claim_ids(claim, kind).unwrap_or_default()
}

/// `claim.claim_friendly(claim, kind, hid)`: the user's name for a claimed input, "" for none.
pub fn claim_friendly(port: &dyn ModulePairingPort, claim: &Json, kind: &str, hid: i64) -> String {
    let empty = serde_json::Map::new();
    let names = claim
        .get("friendly")
        .and_then(Json::as_object)
        .unwrap_or(&empty);
    let value = if names.keys().any(|k| k.starts_with("osc:")) {
        let uid = port.osc_uid(kind, hid);
        if uid.is_empty() {
            return String::new();
        }
        names.get(&format!("osc:{uid}"))
    } else {
        names.get(&format!("{kind}:{hid}"))
    };
    if truthy(value) {
        crate::pytext::strip(&text_of(value)).to_owned()
    } else {
        String::new()
    }
}

/// What `_dest_for_vjoy` gives: the output's shown name, its id and its claim.
struct Dest {
    name: String,
    guid: String,
    claim: Json,
}

fn dest_for_vjoy(port: &dyn ModulePairingPort, vjoy_id: i64) -> Dest {
    let name = format!("vJoy {vjoy_id}");
    let guid = port.vjoy_guid(vjoy_id);
    let doc = match port.output_module(vjoy_id) {
        Some(doc) => doc,
        None => port.store_read(&name, &guid),
    };
    let doc = doc.filter(|d| truthy(Some(d)));
    let shown =
        crate::pytext::strip(&text_of(doc.as_ref().and_then(|d| d.get("device")))).to_owned();
    Dest {
        name: if shown.is_empty() { name } else { shown },
        guid,
        claim: claim_of(doc.as_ref()),
    }
}

/// `_vjoy_maps_only(item)` for item `index` of the last `items()` answer.
fn vjoy_maps(port: &dyn ModulePairingPort, index: usize) -> Result<Vec<(Json, i64, i64)>> {
    let refs = port.item_refs(index)?;
    let maps = maps_of(&refs).map_err(|r| raised(r.class, &r.text))?;
    Ok(maps
        .into_iter()
        .filter_map(|(target, kind, control)| kind.map(|k| (target, k, control)))
        .collect())
}

/// `_src_label(input_type, hid, claim, kind)`.
fn src_label(
    port: &dyn ModulePairingPort,
    input_type: i64,
    hid: i64,
    claim: &Json,
    kind: &str,
) -> String {
    let custom = claim_friendly(port, claim, kind_of_type(input_type), hid);
    if !custom.is_empty() {
        return custom;
    }
    let builtin = port.builtin_label(kind, input_type, hid);
    if !builtin.is_empty() {
        return builtin;
    }
    match input_type {
        2 => axis_short(hid),
        4 => format!("H{hid}"),
        _ => hid.to_string(),
    }
}

/// `_module_pair_rows(guid, device_name, input_type)`: the wired inputs of one kind of a
/// source module, one row per input, in the profile's order.
pub fn module_pair_rows(
    port: &dyn ModulePairingPort,
    guid: &str,
    name: &str,
    input_type: i64,
) -> Result<Vec<PairRow>> {
    let src_claim = claim_of(port.store_read(name, guid).as_ref());
    // OSC and the Logical Device need no claim (03 S90b): every wired input is listed.
    // Others list only what their module claims.
    let allowed: Option<Vec<i128>> = if always_forwarded().contains(&guid_key(guid)) {
        None
    } else {
        let claimed = ids(&src_claim, kind_of_type(input_type));
        if claimed.is_empty() {
            return Ok(Vec::new());
        }
        Some(claimed)
    };
    let src_kind = port.device_kind(guid, name);
    let items = port.items(guid)?;
    let mut rows = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        if item.input_type != Some(input_type) {
            continue;
        }
        let Some(identifier) = identifier_of(&item.input_id) else {
            continue;
        };
        if allowed
            .as_ref()
            .is_some_and(|a| !a.contains(&i128::from(identifier)))
            || seen.contains(&identifier)
        {
            continue;
        }
        let maps = vjoy_maps(port, index)?;
        let Some((target, kind, vinput)) = maps.first().cloned() else {
            continue;
        };
        seen.insert(identifier);
        let vjoy_id = identifier_of(&target).unwrap_or(0);
        let dest = dest_for_vjoy(port, vjoy_id);
        let dest_kind = kind_of_type(kind);
        let dest_claimed = claim_allows(&dest.claim, dest_kind, vinput).unwrap_or(false);
        let dest_custom = claim_friendly(port, &dest.claim, dest_kind, vinput);
        // The output's own name when it has one; otherwise the shared short label, which
        // also says "(not claimed)".
        let vjoy_label = if dest_claimed && !dest_custom.is_empty() {
            dest_custom
        } else {
            vjoy_dest_short(port, vjoy_id, kind, vinput).map_err(|r| raised(r.class, &r.text))?
        };
        rows.push(PairRow {
            identifier,
            label: src_label(port, input_type, identifier, &src_claim, &src_kind),
            vjoy_id,
            vjoy_input: vinput,
            vjoy_label,
            vjoy_guid: if dest.guid.is_empty() {
                port.vjoy_guid(vjoy_id)
            } else {
                dest.guid
            },
            dest_claimed,
        });
    }
    Ok(rows)
}

/// `_shown_title(device_name, guid)`: the user's name for the device, else the module file's.
fn shown_title(port: &dyn ModulePairingPort, name: &str, guid: &str) -> String {
    let doc = port.store_read(name, guid);
    let raw = crate::pytext::strip(&text_of(doc.as_ref().and_then(|d| d.get("device")))).to_owned();
    let title = if raw.is_empty() {
        crate::pytext::strip(name).to_owned()
    } else {
        raw
    };
    let slug = port.home_key(&port.device_kind(guid, ""));
    let key = if slug.is_empty() {
        guid.to_owned()
    } else {
        slug
    };
    if key.is_empty() {
        title
    } else {
        port.display_name(&key, &title)
    }
}

/// `module_pairing.device_rows()`: the source modules that have vJoy wires, in the order they
/// are found.
pub fn device_rows(port: &dyn ModulePairingPort) -> Result<Vec<PairDevice>> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut roster: Vec<(String, String)> = Vec::new();
    let devices = port
        .physical_devices()
        .into_iter()
        .chain(port.input_devices());
    for (guid, name) in devices {
        if name.to_lowercase().starts_with("vjoy") {
            continue;
        }
        let key = guid_key(&guid);
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        roster.push((guid, name));
    }
    if let Some(ids) = port.profile_devices() {
        for device_id in ids {
            let key = guid_key(&device_id);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            let items = port.items(&device_id)?;
            let mut any = false;
            for index in 0..items.len() {
                if !vjoy_maps(port, index)?.is_empty() {
                    any = true;
                    break;
                }
            }
            if !any {
                continue;
            }
            // A built-in (OSC, the Logical Device) by its fixed name: DILL knows only
            // hardware, and the file is found by that name.
            let kind = port.device_kind(&device_id, "");
            let name = if port.is_internal_kind(&kind) {
                port.kind_display_name(&kind)
            } else {
                device_name(port, &device_id)
            };
            seen.insert(key);
            roster.push((device_id, name));
        }
    }
    let forwarded = always_forwarded();
    let mut rows = Vec::new();
    for (guid, raw_name) in roster {
        // OSC and the Logical Device need no module file (03 S90b; gap 33).
        if !forwarded.contains(&guid_key(&guid)) && !port.store_exists(&raw_name, &guid) {
            continue;
        }
        let items = port.items(&guid)?;
        let mut dest_ids: Vec<i64> = Vec::new();
        for index in 0..items.len() {
            for (target, _kind, _control) in vjoy_maps(port, index)? {
                dest_ids.push(identifier_of(&target).unwrap_or(0));
            }
        }
        dest_ids.sort_unstable();
        dest_ids.dedup();
        if dest_ids.is_empty() {
            continue;
        }
        let dests: Vec<Dest> = dest_ids.iter().map(|id| dest_for_vjoy(port, *id)).collect();
        let dest_empty = dests.iter().all(|d| {
            ["button", "axis", "hat"]
                .iter()
                .all(|kind| ids(&d.claim, kind).is_empty())
        });
        rows.push(PairDevice {
            name: shown_title(port, &raw_name, &guid),
            device_name: raw_name,
            pair_label: dests
                .iter()
                .map(|d| d.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
            guid,
            dest_empty,
        });
    }
    Ok(rows)
}

/// `viewer_devices._pair_label(items)`: the outputs a device's inputs are wired to; Xbox pads
/// are Xbox pads, not vJoy devices.
fn pair_label(port: &dyn ModulePairingPort, count: usize) -> Result<String> {
    let mut vjoy: Vec<i64> = Vec::new();
    let mut xbox: Vec<i64> = Vec::new();
    for index in 0..count {
        let refs = port.item_refs(index)?;
        for (target, kind, _) in maps_of(&refs).map_err(|r| raised(r.class, &r.text))? {
            let id = identifier_of(&target).unwrap_or(0);
            if kind.is_none() {
                xbox.push(id);
            } else {
                vjoy.push(id);
            }
        }
    }
    vjoy.sort_unstable();
    vjoy.dedup();
    xbox.sort_unstable();
    xbox.dedup();
    let mut labels: Vec<String> = vjoy.iter().map(|v| format!("vJoy Device {v}")).collect();
    labels.extend(xbox.iter().map(|p| format!("Xbox 360 {p}")));
    Ok(labels.join(", "))
}

/// The ids of every device that is there now: the driver's lists and the built-in inputs.
fn connected_keys(port: &dyn ModulePairingPort) -> HashSet<String> {
    let mut connected: HashSet<String> = HashSet::new();
    for list in [
        port.joystick_devices(),
        port.physical_devices(),
        port.input_devices(),
        port.internal_inputs(),
    ] {
        for (guid, _) in list {
            let key = guid_key(&guid);
            if !key.is_empty() {
                connected.insert(key);
            }
        }
    }
    connected
}

/// Whether any input of the device `guid` has a wire to an output.
fn has_wires(port: &dyn ModulePairingPort, guid: &str) -> Result<(usize, bool)> {
    let items = port.items(guid)?;
    for index in 0..items.len() {
        let refs = port.item_refs(index)?;
        if !maps_of(&refs)
            .map_err(|r| raised(r.class, &r.text))?
            .is_empty()
        {
            return Ok((items.len(), true));
        }
    }
    Ok((items.len(), false))
}

/// `viewer_devices.device_rows()` for the devices that are there now (the vJoy Viewer's rule,
/// 03 S122): the Device Mapping Editor's list adds the others through [`device_map_rows`].
pub fn viewer_device_rows(port: &dyn ModulePairingPort) -> Result<Vec<ViewerDevice>> {
    let connected = connected_keys(port);
    let internal = port.internal_inputs();
    let mut rows = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if let Some(ids) = port.profile_devices() {
        for guid in ids {
            let (count, any) = has_wires(port, &guid)?;
            if !any {
                continue;
            }
            let key = guid_key(&guid);
            if !connected.contains(&key) {
                continue;
            }
            let label = pair_label(port, count)?;
            rows.push(ViewerDevice {
                name: port.device_name(&guid),
                pair_label: label,
                mapped: true,
                connected: true,
                guid,
            });
            seen.insert(key);
        }
    }
    for (guid, name) in port.physical_devices() {
        if name.to_lowercase().starts_with("vjoy") {
            continue;
        }
        let key = guid_key(&guid);
        if key.is_empty() || !connected.contains(&key) || seen.contains(&key) {
            continue;
        }
        rows.push(ViewerDevice {
            name: if guid.is_empty() {
                name
            } else {
                port.device_name(&guid)
            },
            pair_label: String::new(),
            mapped: false,
            connected: true,
            guid,
        });
        seen.insert(key);
    }
    // The internal inputs (03 S90b), by name: Keyboard, Logical Device, OSC.
    let mut extras = internal;
    extras.sort_by(|a, b| a.1.cmp(&b.1));
    for (guid, label) in extras {
        let key = guid_key(&guid);
        if seen.contains(&key) {
            continue;
        }
        rows.push(ViewerDevice {
            guid,
            name: label,
            pair_label: String::new(),
            mapped: false,
            connected: true,
        });
        seen.insert(key);
    }
    Ok(rows)
}

/// The Device Mapping Editor's list (07 S5): the devices that are there now, as
/// [`viewer_device_rows`] has them, then every other device that has a module (03 S150), by
/// the order of its folders. The vJoy Viewer keeps [`viewer_device_rows`].
pub fn device_map_rows(port: &dyn ModulePairingPort) -> Result<Vec<ViewerDevice>> {
    let mut rows = viewer_device_rows(port)?;
    let mut seen: HashSet<String> = rows.iter().map(|r| guid_key(&r.guid)).collect();
    let connected = connected_keys(port);
    for (guid, name) in port.module_devices() {
        let key = guid_key(&guid);
        // A device known by its name only ("name:...") can't be told from another.
        if key.is_empty()
            || key.starts_with("name:")
            || connected.contains(&key)
            || seen.contains(&key)
            || !port.device_kind(&guid, &name).is_empty()
        {
            continue;
        }
        let (count, mapped) = has_wires(port, &guid)?;
        rows.push(ViewerDevice {
            pair_label: if mapped {
                pair_label(port, count)?
            } else {
                String::new()
            },
            mapped,
            connected: false,
            name,
            guid,
        });
        seen.insert(key);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests;
