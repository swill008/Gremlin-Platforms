// SPDX-License-Identifier: GPL-3.0-only

//! The remembered Devices list (12 S43): the device key, cleaning, merging after Refresh Devices,
//! the "Not found" texts and the device choices.

use gremlin_core::py_repr::value_str as py_str;
use gremlin_core::pytime::datetime_fromisoformat;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use super::options::{AUTOMATIC, MANUAL};
use super::parse::{py_float, text_of, LocalTime};
use super::{py_strip, py_truthy};

/// Maker, model, interface (MI) and collection (Col) of a Windows id, "" for each one absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceNumbers {
    pub maker: String,
    pub model: String,
    pub interface: String,
    pub collection: String,
}

/// The first `PREFIX` + hex run after one of `separators` in `hardware` (a regex search for
/// `PREFIX[sep]([0-9A-F]+)`).
fn find_hex(hardware: &str, prefix: &str, separators: &[char]) -> String {
    let mut from = 0;
    while let Some(at) = hardware[from..].find(prefix) {
        let start = from + at + prefix.len();
        let mut rest = hardware[start..].chars();
        let skip = match prefix {
            "VID" | "PID" => match rest.next() {
                Some(c) if separators.contains(&c) => c.len_utf8(),
                _ => {
                    from += at + 1;
                    continue;
                }
            },
            _ => 0,
        };
        let run: String = hardware[start + skip..]
            .chars()
            .take_while(|c| matches!(c, '0'..='9' | 'A'..='F'))
            .collect();
        if !run.is_empty() {
            return run;
        }
        from += at + 1;
    }
    String::new()
}

fn last_four(text: String) -> String {
    let chars: Vec<char> = text.chars().collect();
    let from = chars.len().saturating_sub(4);
    chars[from..].iter().collect()
}

/// `device_numbers(instance_id)`.
pub fn device_numbers(instance_id: &str) -> DeviceNumbers {
    let upper = instance_id.to_uppercase();
    let parts: Vec<&str> = upper.split('\\').collect();
    let hardware = if parts.len() > 1 { parts[1] } else { parts[0] };
    DeviceNumbers {
        maker: last_four(find_hex(hardware, "VID", &['_', '&'])),
        model: last_four(find_hex(hardware, "PID", &['_', '&'])),
        interface: find_hex(hardware, "&MI_", &[]),
        collection: find_hex(hardware, "&COL", &[]),
    }
}

/// `has_numbers`.
pub fn has_numbers(n: &DeviceNumbers) -> bool {
    !n.maker.is_empty() && !n.model.is_empty()
}

/// `device_key(name, instance_id)` (S43).
pub fn device_key(name: &str, instance_id: &str) -> String {
    let numbers = device_numbers(instance_id);
    let full = py_strip(instance_id).to_uppercase();
    if !has_numbers(&numbers) {
        return full;
    }
    let mut shown = py_strip(name).to_owned();
    if shown.to_uppercase() == full {
        shown.clear();
    }
    [
        numbers.maker.as_str(),
        numbers.model.as_str(),
        numbers.interface.as_str(),
        numbers.collection.as_str(),
        shown.as_str(),
    ]
    .join("|")
}

// The remembered Devices list (S27, S35, S43) --------------------------------------------------

const VIRTUAL_NAMES: [&str; 4] = ["VJOY", "VIRTUAL JOYSTICK", "VIGEM", "VIRTUAL GAMEPAD"];
const VIRTUAL_IDS: [&str; 4] = [
    "VID_1234&PID_BEAD",
    "VIGEM",
    "ROOT\\",
    "HID_DEVICE_SYSTEM_VHF",
];

/// `is_virtual_device`: a software device Screen Saver Mode never switches off (S12).
pub fn is_virtual_device(name: &str, instance_id: &str) -> bool {
    let (n, i) = (name.to_uppercase(), instance_id.to_uppercase());
    VIRTUAL_NAMES.iter().any(|m| n.contains(m)) || VIRTUAL_IDS.iter().any(|m| i.contains(m))
}

/// A remembered device (a cleaned `_device_row`).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub key: String,
    pub name: String,
    pub instance_ids: Vec<String>,
    /// 0 = the last Refresh Devices didn't find it.
    pub rate: f64,
    pub choice: String,
    pub virtual_: bool,
    pub last_seen: String,
}

impl DeviceRow {
    /// The stored form: `{"key", "name", "instance_ids", "rate", "choice", "virtual",
    /// "last_seen"}`.
    pub fn to_json(&self) -> Value {
        json!({
            "key": self.key,
            "name": self.name,
            "instance_ids": self.instance_ids,
            "rate": self.rate,
            "choice": self.choice,
            "virtual": self.virtual_,
            "last_seen": self.last_seen,
        })
    }
}

/// `_device_row`: a saved row, cleaned; `None` when it isn't one (no key).
pub fn device_row(row: &Value) -> Option<DeviceRow> {
    let row = row.as_object()?;
    if !row.get("key").is_some_and(py_truthy) {
        return None;
    }
    let name = text_of(row, "name");
    let ids: Vec<String> = match row.get("instance_ids") {
        Some(Value::Array(items)) => items.iter().filter(|i| py_truthy(i)).map(py_str).collect(),
        _ => Vec::new(),
    };
    Some(clean_device(
        py_str(&row["key"]),
        name,
        ids,
        py_float(row.get("rate").unwrap_or(&Value::Null)),
        row.get("virtual").is_some_and(py_truthy),
        row.get("choice") == Some(&Value::String(MANUAL.into())),
        text_of(row, "last_seen"),
    ))
}

fn clean_device(
    key: String,
    name: String,
    ids: Vec<String>,
    rate: f64,
    virtual_flag: bool,
    manual_choice: bool,
    last_seen: String,
) -> DeviceRow {
    let virtual_ = virtual_flag
        || if ids.is_empty() {
            is_virtual_device(&name, "")
        } else {
            ids.iter().any(|i| is_virtual_device(&name, i))
        };
    let manual = virtual_ || manual_choice;
    DeviceRow {
        key,
        name,
        instance_ids: ids,
        rate,
        choice: if manual { MANUAL } else { AUTOMATIC }.into(),
        virtual_,
        last_seen,
    }
}

/// `saved_devices`: the remembered devices as stored; the first row of a key wins.
pub fn saved_devices(raw: &Value) -> Vec<DeviceRow> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if let Value::Array(items) = raw {
        for row in items.iter().filter_map(device_row) {
            if seen.insert(row.key.clone()) {
                out.push(row);
            }
        }
    }
    out
}

/// `save_devices`: the list as `save_devices` stores it (each row cleaned again).
pub fn stored_devices(rows: &[DeviceRow]) -> Vec<Value> {
    rows.iter()
        .filter_map(|r| device_row(&r.to_json()))
        .map(|r| r.to_json())
        .collect()
}

/// A device's own key: its full Windows id, upper case (a twin's row, S43).
fn instance_key(instance_id: &str) -> String {
    py_strip(instance_id).to_uppercase()
}

/// `merge_devices`: the remembered rows after a Refresh Devices that found `(name, instance
/// id, rate)` devices. New devices are Automatic; a row not found stays with its choice and
/// last seen, without a rate. Found rows first, highest rate first. Two or more devices found
/// at once with the same numbers, part and name (twins) each get a row of their own, keyed by
/// their Windows id; a twin's new row takes the choice of the row they shared, which lets go
/// of its id (S43).
pub fn merge_devices(
    saved: &[DeviceRow],
    found: &[(String, String, f64)],
    now: &LocalTime,
) -> Vec<DeviceRow> {
    let seen = now.iso();
    let mut rows: Vec<DeviceRow> = saved
        .iter()
        .map(|r| DeviceRow {
            rate: 0.0,
            ..r.clone()
        })
        .collect();
    let mut index: HashMap<String, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.key.clone(), i))
        .collect();
    let mut by_key: HashMap<String, HashSet<String>> = HashMap::new();
    for (name, instance_id, _) in found {
        if !instance_id.is_empty() {
            by_key
                .entry(device_key(name, instance_id))
                .or_default()
                .insert(instance_key(instance_id));
        }
    }
    let twins: HashSet<String> = by_key
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(key, _)| key)
        .collect();
    let mut fresh: HashSet<String> = HashSet::new();
    for (name, instance_id, rate) in found {
        if instance_id.is_empty() {
            continue;
        }
        let shared = device_key(name, instance_id);
        let own = instance_key(instance_id);
        let key = if index.contains_key(&own) || twins.contains(&shared) {
            own.clone()
        } else {
            shared.clone()
        };
        let at = match index.get(&key) {
            Some(&at) => at,
            None => {
                let choice = match index.get(&shared) {
                    Some(&was) if key != shared => rows[was].choice.clone(),
                    _ => AUTOMATIC.into(),
                };
                rows.push(DeviceRow {
                    key: key.clone(),
                    name: String::new(),
                    instance_ids: Vec::new(),
                    rate: 0.0,
                    choice,
                    virtual_: false,
                    last_seen: String::new(),
                });
                index.insert(key.clone(), rows.len() - 1);
                rows.len() - 1
            }
        };
        if key != shared {
            if let Some(&was) = index.get(&shared) {
                rows[was].instance_ids.retain(|i| instance_key(i) != own);
            }
        }
        let row = &mut rows[at];
        if fresh.insert(key) {
            row.name = name.clone();
            row.instance_ids.clear();
            row.last_seen = seen.clone();
        }
        if !row.instance_ids.contains(instance_id) {
            row.instance_ids.push(instance_id.clone());
        }
        row.rate = row.rate.max(*rate);
    }
    let mut cleaned: Vec<DeviceRow> = rows
        .iter()
        .filter_map(|r| device_row(&r.to_json()))
        .collect();
    cleaned.sort_by(|a, b| (-a.rate).total_cmp(&(-b.rate)));
    cleaned
}

/// `found_text`: "" for a found device, else "Not found · last seen …".
pub fn found_text(row: &DeviceRow, now: &LocalTime) -> String {
    if row.rate > 0.0 {
        return String::new();
    }
    let Some(seen) = datetime_fromisoformat(&row.last_seen) else {
        return "Not found".into();
    };
    let (y, mo, d, h, mi) = (seen.year, seen.month, seen.day, seen.hour, seen.minute);
    if (y, mo, d) == (now.year, now.month, now.day) {
        format!("Not found \u{b7} last seen today {h:02}:{mi:02}")
    } else {
        format!("Not found \u{b7} last seen {y:04}-{mo:02}-{d:02}")
    }
}

/// `_device_view`: a remembered device as the Devices tab shows it.
pub fn device_view(row: &DeviceRow, now: &LocalTime) -> Value {
    json!({
        "key": row.key,
        "name": row.name,
        "rate": row.rate,
        "choice": row.choice,
        "virtual": row.virtual_,
        "found": row.rate > 0.0,
        "foundText": found_text(row, now),
    })
}

fn counts(parts: &[(usize, &str)], join: &str) -> String {
    parts
        .iter()
        .filter(|(n, _)| *n != 0)
        .map(|(n, word)| format!("{n} {word}"))
        .collect::<Vec<_>>()
        .join(join)
}

/// `devices_summary` (S12): "4 automatic · 1 manual · 1 not found"; virtual ones don't count.
pub fn devices_summary(rows: &[DeviceRow]) -> String {
    let rows: Vec<&DeviceRow> = rows.iter().filter(|r| !r.virtual_).collect();
    if rows.is_empty() {
        return "No devices yet".into();
    }
    let automatic = rows.iter().filter(|r| r.choice == AUTOMATIC).count();
    let missing = rows.iter().filter(|r| r.rate <= 0.0).count();
    counts(
        &[
            (automatic, AUTOMATIC),
            (rows.len() - automatic, MANUAL),
            (missing, "not found"),
        ],
        " \u{b7} ",
    )
}

/// `checked_text` (S27): "Checked 16:27 · 4 found, 1 not found". `clock` is the "%H:%M" now.
pub fn checked_text(rows: &[DeviceRow], clock: &str) -> String {
    let found = rows.iter().filter(|r| r.rate > 0.0).count();
    let mut text = counts(&[(found, "found"), (rows.len() - found, "not found")], ", ");
    if text.is_empty() {
        text = "No device is sending reports all the time.".into();
    }
    format!("Checked {clock} \u{b7} {text}")
}

/// `_automatic_rows`: Automatic rows that aren't virtual.
pub fn automatic_rows(rows: &[DeviceRow]) -> Vec<&DeviceRow> {
    rows.iter()
        .filter(|r| r.choice == AUTOMATIC && !r.virtual_)
        .collect()
}

/// `_row_of`: the remembered row a connected device belongs to (S43): the row that holds its
/// exact Windows id first, then by its numbers. `name_of` reads the device's name (called only
/// when rows with different names share its numbers; "" when it can't be read).
pub fn row_of<'a>(
    instance_id: &str,
    rows: &'a [DeviceRow],
    name_of: &dyn Fn(&str) -> String,
) -> Option<&'a DeviceRow> {
    let upper = instance_id.to_uppercase();
    if let Some(row) = rows
        .iter()
        .find(|r| r.instance_ids.iter().any(|i| i.to_uppercase() == upper))
    {
        return Some(row);
    }
    let numbers = device_numbers(instance_id);
    if !has_numbers(&numbers) {
        let key = device_key("", instance_id);
        return rows.iter().find(|r| r.key == key);
    }
    let same: Vec<&DeviceRow> = rows
        .iter()
        .filter(|r| r.instance_ids.iter().any(|i| device_numbers(i) == numbers))
        .collect();
    if same.len() <= 1 {
        return same.first().copied();
    }
    let name = name_of(instance_id);
    if name.is_empty() {
        return None;
    }
    let key = device_key(&name, instance_id);
    same.into_iter().find(|r| r.key == key)
}

/// `_saved_pairs`: the connected devices of the Automatic rows as `(name, id)` for
/// `DeviceDisabler.disable`, never a virtual one (S21, S35, S43). `present` are the connected
/// HID devices' instance ids in order.
pub fn saved_pairs(
    rows: &[DeviceRow],
    present: &[String],
    name_of: &dyn Fn(&str) -> String,
) -> Vec<(String, String)> {
    if automatic_rows(rows).is_empty() {
        return Vec::new();
    }
    let mut pairs = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    for instance_id in present {
        if instance_id.is_empty() || taken.contains(&instance_id.to_uppercase()) {
            continue;
        }
        let Some(row) = row_of(instance_id, rows, name_of) else {
            continue;
        };
        if row.choice != AUTOMATIC || row.virtual_ {
            continue;
        }
        if is_virtual_device(&row.name, instance_id) {
            continue;
        }
        taken.insert(instance_id.to_uppercase());
        pairs.push((row.name.clone(), instance_id.clone()));
    }
    pairs
}

/// `setDeviceChoice` (S35): the row's new choice and the trace line, or `None` when nothing
/// changes (unknown key, a virtual device, an unknown choice, the same choice).
pub fn set_device_choice(rows: &mut [DeviceRow], key: &str, choice: &str) -> Option<String> {
    let hit = rows.iter_mut().find(|r| r.key == key)?;
    if hit.virtual_ || (choice != AUTOMATIC && choice != MANUAL) || hit.choice == choice {
        return None;
    }
    let trace = format!("Devices: {}, {choice}", hit.name);
    hit.choice = choice.to_owned();
    Some(trace)
}

/// `removeDevice` (S27): the trace line and the rows without the removed one.
pub fn remove_device(rows: &[DeviceRow], key: &str) -> Option<(String, Vec<DeviceRow>)> {
    let hit = rows.iter().find(|r| r.key == key)?;
    let trace = format!("Devices: {}, removed", hit.name);
    let left = rows.iter().filter(|r| r.key != key).cloned().collect();
    Some((trace, left))
}

/// The result of Refresh Devices' program thread.
#[derive(Debug, Clone, PartialEq)]
pub enum DevicesResult {
    /// A message (a failed check, "couldn't start").
    Message(String),
    /// Found `(name, instance id, reports per second)`.
    Found(Vec<(String, String, f64)>),
    /// Stopped early: nothing was checked, the list stays.
    Stopped,
}

/// `refreshDevices`'s failure texts.
pub fn devices_failed_text(error: &str) -> String {
    format!("The devices couldn't be checked: {error}")
}

pub const DEVICES_NO_START_TEXT: &str = "The devices check couldn't start.";
