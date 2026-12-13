// SPDX-License-Identifier: GPL-3.0-only

//! J1-D1: `gremlin/pairing.py`, what drives what: an input's bindings read as refs, Map to
//! vJoy / Xbox destinations and labels, device labels, and the one "bindings changed" notice
//! (`Topic::BindingsChanged`, D-01-OWNER-NOTICES).
//!
//! The rules live here. What only the program knows comes through [`PairingPort`]: the open
//! profile's inputs of a device and each one's refs (`gremlin.usages` over the open profile,
//! which the profile owner keeps until stage D2), the vJoy claims, the device names. The
//! notice goes through the notice hub and the burst timer ([`crate::burst`]): a burst of the
//! nine signals that can change what drives what sends `BindingsChanged` once, on the main
//! thread, at the event loop's next turn, after the notices already queued (the zero-length
//! timer; d3368926's viewer fix rests on that order).
//!
//! Golden: `test/golden_files/pairing_expected.json`, made by the frozen Python module.

use std::sync::{Arc, Weak};

use serde_json::Value as Json;

use crate::burst::{Burst, Turns};
use crate::dest_text::{axis_short, int_of, vjoy_dest_short, xbox_dest_short, DestFacts, PyRaise};
use crate::device_aliases::{id_upper, python_uuid};
use crate::error::Result;
use crate::notices::{Delivery, Notice, NoticeHub, Origin, Topic};

/// One use of an input, as `gremlin.usages` gives it: `ref.usage.role`, `.own`,
/// `.action_tag` and `ref.target`.
#[derive(Debug, Clone, PartialEq)]
pub struct RefRow {
    pub role: String,
    pub own: bool,
    pub action_tag: String,
    /// `("vjoy", id, input type, control)` or `("xbox", pad, target)`.
    pub target: Vec<Json>,
    /// An Xbox target that already has a label (an `XboxTarget` rather than text): Python
    /// asks `XboxTarget.from_string` (and logs its error) only for a bare text.
    pub xbox_labelled: bool,
}

/// One input of the open profile: its `input_type` (an `InputType` value) and `input_id`.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemRow {
    pub input_type: Option<i64>,
    pub input_id: Json,
}

/// A Map to vJoy / Map to Xbox the refs hold: (vJoy id or pad, input type, control); the
/// type is `None` for an Xbox pad.
pub type Mapping = (Json, Option<i64>, i64);

/// One row of an input type's mapped list (`_mapped_rows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedRow {
    pub identifier: i64,
    pub label: String,
    pub vjoy_id: i64,
    pub vjoy_input: i64,
    pub vjoy_label: String,
    pub vjoy_guid: String,
}

/// What pairing reads outside itself.
pub trait PairingPort: DestFacts + Send + Sync {
    /// The open profile's inputs of device `guid` (`_items_for_guid`): none when no profile
    /// is open or `guid` is not an id.
    fn items(&self, guid: &str) -> Result<Vec<ItemRow>>;
    /// `item_refs(item)` of item `index` of the [`PairingPort::items`] answer.
    fn item_refs(&self, index: usize) -> Result<Vec<RefRow>>;
    /// `_vjoy_guid(vjoy_id)`: the id of the vJoy device, "" when unknown or unreadable.
    fn vjoy_guid(&self, vjoy_id: i64) -> String;
    /// `device_initialization.device_name(uid) or ""` (`uid`: lower-case dashed).
    fn init_device_name(&self, uid: &str) -> Result<String>;
    /// `INTERNAL_INPUTS[uid][0]` for a built-in device.
    fn internal_name(&self, uid: &str) -> Option<String>;
    /// `device_aliases.shown_name(uid)`.
    fn shown_name(&self, uid: &str) -> Result<String>;
    /// The failure the owner just handled (Python caught it) is not raised to the caller.
    fn handled(&self) {}
    /// Whether a call of the port (or of its `DestFacts`) raised: the facts have no way to
    /// answer with an error, so the steps check this after each one.
    fn failed(&self) -> bool {
        false
    }
}

/// `_MAP_TAGS`.
const MAP_TAGS: [&str; 2] = ["map-to-vjoy", "map-to-xbox"];

/// `map_refs`: the sends of Map to vJoy and Map to Xbox actions themselves (not a macro's
/// vJoy steps), in binding order; as indices into `refs`.
pub fn map_refs(refs: &[RefRow]) -> Vec<usize> {
    refs.iter()
        .enumerate()
        .filter(|(_, r)| {
            r.role == "sends-output" && r.own && MAP_TAGS.contains(&r.action_tag.as_str())
        })
        .map(|(i, _)| i)
        .collect()
}

/// `_maps_of`: (vJoy id, input type, control) per Map to vJoy; (pad, None, 0) per Map to
/// Xbox. Err: `InputType(target[2])` is not an input type (`ValueError`), or a short target.
pub fn maps_of(refs: &[RefRow]) -> std::result::Result<Vec<Mapping>, PyRaise> {
    let mut out = Vec::new();
    for index in map_refs(refs) {
        let target = &refs[index].target;
        if target.first().and_then(Json::as_str) == Some("vjoy") {
            let kind = input_type(target.get(2))?;
            let control = target.get(3).and_then(Json::as_i64).unwrap_or(0);
            out.push((
                target.get(1).cloned().unwrap_or(Json::Null),
                Some(kind),
                control,
            ));
        } else {
            out.push((target.get(1).cloned().unwrap_or(Json::Null), None, 0));
        }
    }
    Ok(out)
}

fn input_type(value: Option<&Json>) -> std::result::Result<i64, PyRaise> {
    let number = match value {
        Some(v) => int_of(v)?,
        None => None,
    };
    match number {
        Some(n) if (1..=7).contains(&n) => Ok(n as i64),
        _ => Err(PyRaise {
            class: "ValueError",
            text: format!(
                "{} is not a valid InputType",
                value.map_or("None".to_owned(), crate::py_repr::value_repr)
            ),
        }),
    }
}

/// `_labels_of`: short destination labels of the Map to vJoy / Map to Xbox actions; a
/// target Python can't read (`TypeError`, `ValueError`) gives none.
pub fn labels_of(port: &dyn PairingPort, refs: &[RefRow]) -> Result<Vec<String>> {
    let facts: &dyn DestFacts = port;
    let mut labels = Vec::new();
    for index in map_refs(refs) {
        let row = &refs[index];
        let target = &row.target;
        let number = |at: usize| -> Option<i64> {
            target
                .get(at)
                .and_then(|v| int_of(v).ok().flatten())
                .and_then(|n| i64::try_from(n).ok())
        };
        let text = if target.first().and_then(Json::as_str) == Some("vjoy") {
            let (Some(id), Some(control)) = (number(1), number(3)) else {
                continue;
            };
            let Ok(kind) = input_type(target.get(2)) else {
                continue;
            };
            match vjoy_dest_short(facts, id, kind, control) {
                Ok(text) => text,
                Err(_) => continue,
            }
        } else {
            let Some(pad) = number(1) else {
                continue;
            };
            let value = match target.get(2) {
                Some(Json::String(s)) => s.clone(),
                Some(Json::Null) | None => String::new(),
                Some(other) => crate::py_repr::value_str(other),
            };
            if row.xbox_labelled {
                xbox_dest_short(&NoLog(facts), pad, &value)
            } else {
                xbox_dest_short(facts, pad, &value)
            }
        };
        // A fact that raised stops the steps after it, as the exception did.
        if port.failed() {
            return Err(crate::error::GremlinError::gremlin(
                "a hook raised".to_owned(),
            ));
        }
        if !text.is_empty() {
            labels.push(text);
        }
    }
    Ok(labels)
}

/// The facts without the "unknown Xbox target" log (the target had a label already).
struct NoLog<'a>(&'a dyn DestFacts);

impl DestFacts for NoLog<'_> {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.0.vjoy_module_name(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        self.0.vjoy_claim(vjoy_id)
    }
    fn gremlin_error(&self, _text: &str) {}
}

/// `_guid(value)`: a device id as the lower-case dashed text, `None` when it is not one.
pub fn guid_text(value: &str) -> Option<String> {
    python_uuid(crate::pytext::strip(value).trim_matches(|c| c == '{' || c == '}'))
        .map(crate::device_aliases::uuid_text)
}

/// What `mapped_rows` needs of Python's `int(item.input_id)`: an `int` or a number string.
pub(crate) fn identifier_of(value: &Json) -> Option<i64> {
    int_of(value)
        .ok()
        .flatten()
        .and_then(|n| i64::try_from(n).ok())
}

/// The nine signals that can change which inputs drive which outputs, in connection order.
pub const BINDING_TOPICS: [Topic; 9] = [
    Topic::ProfileChanged,
    Topic::ActionsChanged,
    Topic::InputItemChanged,
    Topic::LogicalDeviceModified,
    Topic::LogicalDeviceReloaded,
    Topic::OscDeviceModified,
    Topic::OscDeviceReloaded,
    Topic::ModesChanged,
    Topic::ModeDeleted,
];

/// The "bindings changed" notice (the sole sender of `Topic::BindingsChanged`).
pub struct Pairing {
    burst: Arc<Burst>,
}

impl Pairing {
    /// The notice, sent through `hub` on `turns`' main thread.
    pub fn new(hub: Arc<dyn NoticeHub>, turns: Arc<dyn Turns>) -> Self {
        let send_hub = Arc::clone(&hub);
        let send: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            send_hub.send(Notice::Plain(Topic::BindingsChanged), Origin::Rust);
        });
        let listen: crate::burst::Listen = Arc::new(move |burst| {
            let me: Weak<Burst> = Arc::downgrade(burst);
            for topic in BINDING_TOPICS {
                let me = me.clone();
                hub.subscribe(
                    topic,
                    Delivery::Auto,
                    Arc::new(move |_| {
                        if let Some(burst) = me.upgrade() {
                            burst.ask();
                        }
                    }),
                );
            }
            Ok(())
        });
        Self {
            burst: Burst::new(send, Some(listen), turns),
        }
    }

    /// `watch_bindings()`: starts the notice (once, on the main thread); every reader of what
    /// drives what calls it. False without an application or off the main thread.
    pub fn watch_bindings(&self) -> Result<bool> {
        self.burst.watch()
    }

    /// `notify_bindings()`: which inputs drive which outputs may have changed; any thread.
    pub fn notify_bindings(&self) -> Result<()> {
        self.burst.notify()
    }
}

/// `_device_name(guid)`: a device's name by its id (the id text when unknown).
pub fn device_name(port: &dyn PairingPort, guid: &str) -> String {
    let hardware = guid.to_owned();
    let Some(uid) = guid_text(guid) else {
        return hardware;
    };
    match port.init_device_name(&uid) {
        Ok(name) if !name.is_empty() => name,
        Ok(_) => hardware,
        Err(_) => {
            port.handled();
            hardware
        }
    }
}

/// `device_label(guid)`: the name to show for a device: a built-in's own, else the one every
/// screen shows (alias, twin name, vJoy number), else the device's name.
pub fn device_label(port: &dyn PairingPort, guid: &str) -> String {
    if let Some(uid) = guid_text(guid) {
        if let Some(name) = port.internal_name(&uid) {
            return name;
        }
        let shown = match port.shown_name(&uid) {
            Ok(shown) => shown,
            Err(_) => {
                port.handled();
                String::new()
            }
        };
        if !shown.is_empty() {
            return shown;
        }
    }
    device_name(port, guid)
}

/// `_mapped_rows(guid, input_type)`: the inputs of one type that drive a vJoy or Xbox control,
/// one row per input, sorted by input, vJoy device and control.
pub fn mapped_rows(port: &dyn PairingPort, guid: &str, input_type: i64) -> Result<Vec<MappedRow>> {
    let items = port.items(guid)?;
    let mut rows: Vec<MappedRow> = Vec::new();
    let mut seen: Vec<i64> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if item.input_type != Some(input_type) {
            continue;
        }
        let Some(identifier) = identifier_of(&item.input_id) else {
            continue;
        };
        let refs = port.item_refs(index)?;
        let dests = labels_of(port, &refs)?;
        let vjoy_maps: Vec<Mapping> = match maps_of(&refs) {
            Ok(maps) => maps.into_iter().filter(|m| m.1.is_some()).collect(),
            Err(raise) => {
                return Err(crate::error::GremlinError::gremlin(format!(
                    "{}: {}",
                    raise.class, raise.text
                )))
            }
        };
        if dests.is_empty() && vjoy_maps.is_empty() {
            continue;
        }
        if seen.contains(&identifier) {
            continue;
        }
        seen.push(identifier);
        let src = match input_type {
            2 => axis_short(identifier),
            4 => format!("H{identifier}"),
            _ => identifier.to_string(),
        };
        let (vjoy_id, vjoy_input) = vjoy_maps
            .first()
            .map_or((0, 0), |m| (identifier_of(&m.0).unwrap_or(0), m.2));
        rows.push(MappedRow {
            identifier,
            label: src,
            vjoy_id,
            vjoy_input,
            vjoy_label: dests.join(" + "),
            vjoy_guid: if vjoy_id != 0 {
                port.vjoy_guid(vjoy_id)
            } else {
                String::new()
            },
        });
    }
    rows.sort_by_key(|r| (r.identifier, r.vjoy_id, r.vjoy_input));
    Ok(rows)
}

/// The id of a device as the lower-case dashed text (`str(uid)`), for the facade.
pub fn upper_id(text: &str) -> Option<String> {
    id_upper(text)
}

#[cfg(test)]
mod tests;
