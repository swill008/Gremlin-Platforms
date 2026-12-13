// SPDX-License-Identifier: GPL-3.0-only

//! DEV-DB: the device database of `gremlin/input_cache.py` (`DeviceDatabase`,
//! `DeviceMapping`, `layout_of`): the names a few known sticks (WinWing panels and the like)
//! give their axes, buttons and hats, read from `device_db.json` next to the program.
//!
//! Python reads the file once, on the first lookup, validates it against a JSON schema and
//! keeps the whole database empty (every lookup answers "no mapping") when the file is
//! missing, unreadable, not JSON or not valid; an error is logged to the system log. A
//! device is matched by vendor and product id: the first listed device that matches decides;
//! when its mapping name is not in the file the lookup logs a warning and answers none (the
//! devices after it are not tried). The shown name of an input follows Options > Input
//! names (`ui/general/display-mode`): "Numerical" the base name, "Numerical and Label"
//! `"<base> - <label>"`, "Label" the label; any other value the base name; an input with no
//! label (or a blank one) the base name.
//!
//! Golden: `test/golden_files/device_database_expected.json`
//! (`make_device_database_expected.py`, the Python class over the real file and made-up ones),
//! replayed by `device_database/tests.rs`.
//!
//! Differences from Python (accepted, user 2026-12-12; page 14 DEV-DB):
//! - The text of the "error loading device database" line after the path is serde_json's
//!   (the JSON library's error), not jsonschema's multi-line report; the level and the start
//!   of the line are Python's, and what the file makes of the database is the same (the
//!   golden covers 40 files).
//! - A JSON string with a lone surrogate escape (`"\ud800"`) is an error for serde_json and
//!   loads in Python; no shipped or sensible file holds one.
//! - The lookup by device id (`get_mapping_by_uuid`, `DILL.get_device_information_by_guid`)
//!   is the program's device list's job (app `device_names`), not this owner's.
//! - `DeviceMapping::input_name` answers `None` for a keyboard input (Python would look the
//!   key's name up; the database has no keyboard entries and no caller asks).

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value as Json};

use crate::event::InputType;
use crate::pytext;

/// The name of the setting the shown names follow (`ui`, `general`, `display-mode`).
pub const DISPLAY_MODE: (&str, &str, &str) = ("ui", "general", "display-mode");

/// `Configuration().value("ui", "general", "display-mode")`, as the names are formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    /// "Numerical".
    Numerical,
    /// "Numerical and Label".
    NumericalAndLabel,
    /// "Label".
    Label,
    /// Any other value (or none): the base name.
    Other,
}

impl DisplayMode {
    /// The mode a stored value means (Python compares the value with the three texts; any
    /// other value, a non-text one too, formats like the base name).
    pub fn of(value: &Json) -> Self {
        match value.as_str() {
            Some("Numerical") => Self::Numerical,
            Some("Numerical and Label") => Self::NumericalAndLabel,
            Some("Label") => Self::Label,
            _ => Self::Other,
        }
    }
}

/// One device of the database (`devices[i]`); an id that is not a whole number a `u32`-sized
/// id could equal (a huge float) is `None` and matches nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    vendor_id: Option<i64>,
    product_id: Option<i64>,
    mapping: String,
}

/// The labels of one mapping: `(type, index)` to the text of the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceMapping {
    labels: HashMap<(InputType, i128), String>,
}

/// The result of a device lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// No device of the database matches.
    NoDevice,
    /// A device matches, but the file has no mapping of the name it names.
    MappingMissing,
    Found(DeviceMapping),
}

/// What the file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceDatabase {
    devices: Vec<Entry>,
    mappings: HashMap<String, DeviceMapping>,
}

impl DeviceMapping {
    /// `DeviceMapping.input_name((type, index))` for a stick's input: the name the screens
    /// show under `mode`. `None` for a keyboard input (see the module notes).
    pub fn input_name(&self, kind: InputType, index: i64, mode: DisplayMode) -> Option<String> {
        let base = ui_name(kind, index)?;
        let label = self
            .labels
            .get(&(kind, i128::from(index)))
            .map_or("", |text| pytext::strip(text));
        if label.is_empty() || mode == DisplayMode::Numerical {
            return Some(base);
        }
        match mode {
            DisplayMode::NumericalAndLabel => Some(format!("{base} - {label}")),
            DisplayMode::Label => Some(label.to_owned()),
            _ => Some(base),
        }
    }

    /// How many inputs the mapping names.
    pub fn len(&self) -> usize {
        self.labels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }
}

/// `common.input_to_ui_string` for the inputs of a stick ("X Axis", "Button 3", "Hat 1").
fn ui_name(kind: InputType, index: i64) -> Option<String> {
    match kind {
        InputType::Keyboard => None,
        InputType::JoystickAxis => Some(crate::references::axis_long_name(
            &crate::references::IdKey::Num(index),
        )),
        other => {
            let name = other.name();
            let mut chars = name.chars();
            let head = chars.next()?.to_uppercase().collect::<String>();
            Some(format!("{head}{} {index}", chars.as_str().to_lowercase()))
        }
    }
}

impl DeviceDatabase {
    /// The database of a file that is missing or not valid: no device, no mapping.
    pub fn empty() -> Self {
        Self::default()
    }

    /// `DeviceDatabase.__init__` for the file at `path`: absent file, silently empty; an
    /// unreadable or invalid one empty with an error in the system log.
    pub fn load_file(path: &Path) -> Self {
        if !path.is_file() {
            return Self::empty();
        }
        match std::fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| Self::parse(&bytes))
        {
            Ok(database) => database,
            Err(error) => {
                log::error!(
                    target: "system",
                    "{}",
                    load_error_text(&path.to_string_lossy(), &error)
                );
                Self::empty()
            }
        }
    }

    /// The database a file's bytes make, or why not (the JSON or schema error).
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let json: Json = serde_json::from_str(text).map_err(|error| error.to_string())?;
        Self::from_json(&json)
    }

    /// Validates against `_device_database_schema` and makes the database
    /// (`_parse_database`).
    pub fn from_json(json: &Json) -> Result<Self, String> {
        let root = json.as_object().ok_or("not an object")?;
        for key in root.keys() {
            if !matches!(key.as_str(), "revision" | "devices" | "mapping") {
                return Err(format!("Additional properties are not allowed ('{key}')"));
            }
        }
        let revision = root.get("revision").ok_or("'revision' is required")?;
        if !is_integer(revision) {
            return Err("'revision' is not of type 'integer'".to_owned());
        }
        let devices = root
            .get("devices")
            .ok_or("'devices' is required")?
            .as_array()
            .ok_or("'devices' is not of type 'array'")?;
        let mappings = root
            .get("mapping")
            .ok_or("'mapping' is required")?
            .as_object()
            .ok_or("'mapping' is not of type 'object'")?;
        let devices = devices
            .iter()
            .map(entry_of)
            .collect::<Result<Vec<_>, _>>()?;
        let mut parsed = HashMap::new();
        for (name, labels) in mappings {
            let labels = labels
                .as_object()
                .ok_or("a mapping is not of type 'object'")?;
            parsed.insert(name.clone(), mapping_of(labels)?);
        }
        Ok(Self {
            devices,
            mappings: parsed,
        })
    }

    /// `_device_matches` over the list, in order: the first device with the ids decides.
    pub fn lookup(&self, vendor_id: i64, product_id: i64) -> Lookup {
        for device in &self.devices {
            if device.product_id == Some(product_id) && device.vendor_id == Some(vendor_id) {
                return match self.mappings.get(&device.mapping) {
                    Some(mapping) => Lookup::Found(mapping.clone()),
                    None => Lookup::MappingMissing,
                };
            }
        }
        Lookup::NoDevice
    }

    /// `get_mapping(device)`: the device's mapping; a device the file lists with a mapping
    /// the file lacks logs a warning to the system log (and answers none).
    pub fn get_mapping(&self, vendor_id: i64, product_id: i64) -> Option<DeviceMapping> {
        match self.lookup(vendor_id, product_id) {
            Lookup::Found(mapping) => Some(mapping),
            Lookup::MappingMissing => {
                log::warn!(target: "system", "{}", missing_mapping_text(vendor_id, product_id));
                None
            }
            Lookup::NoDevice => None,
        }
    }

    /// How many devices the file lists.
    pub fn device_count(&self) -> usize {
        self.devices.len()
    }
}

/// The system log line of a file that could not be used.
pub fn load_error_text(path: &str, error: &str) -> String {
    format!("There was an error loading device database {path}: {error}")
}

/// The system log line of a device whose mapping the file lacks.
pub fn missing_mapping_text(vendor_id: i64, product_id: i64) -> String {
    format!(
        "Device database lacks a mapping for device with pid: {product_id} and vid: {vendor_id}."
    )
}

/// jsonschema's `integer` (2020-12): a whole number, a whole float too, never a boolean.
fn is_integer(value: &Json) -> bool {
    match value {
        Json::Number(n) => n.is_i64() || n.is_u64() || n.as_f64().is_some_and(|f| f.fract() == 0.0),
        _ => false,
    }
}

/// An id as an `i64`, `None` when it has no `i64` value (it then matches no device).
fn id_of(value: &Json) -> Option<i64> {
    let n = value.as_number()?;
    if let Some(i) = n.as_i64() {
        return Some(i);
    }
    match n.as_f64() {
        Some(f) if f.fract() == 0.0 && f.abs() < 9.0e18 => Some(f as i64),
        _ => None,
    }
}

fn text_of<'a>(device: &'a Map<String, Json>, key: &str) -> Result<&'a str, String> {
    let text = device
        .get(key)
        .ok_or_else(|| format!("'{key}' is required"))?
        .as_str()
        .ok_or_else(|| format!("'{key}' is not of type 'string'"))?;
    if text.is_empty() {
        return Err(format!("'{key}' should be non-empty"));
    }
    Ok(text)
}

/// One `devices` item (`$defs/device`).
fn entry_of(device: &Json) -> Result<Entry, String> {
    let device = device
        .as_object()
        .ok_or("a device is not of type 'object'")?;
    for key in device.keys() {
        if !matches!(
            key.as_str(),
            "vendor_id" | "product_id" | "name" | "mapping"
        ) {
            return Err(format!("Additional properties are not allowed ('{key}')"));
        }
    }
    let mut ids = [None, None];
    for (slot, key) in ids.iter_mut().zip(["vendor_id", "product_id"]) {
        let value = device
            .get(key)
            .ok_or_else(|| format!("'{key}' is required"))?;
        if !is_integer(value) {
            return Err(format!("'{key}' is not of type 'integer'"));
        }
        *slot = id_of(value);
    }
    text_of(device, "name")?;
    Ok(Entry {
        vendor_id: ids[0],
        product_id: ids[1],
        mapping: text_of(device, "mapping")?.to_owned(),
    })
}

/// `$defs/mappingEntry` and `_parse_database`: the keys `^Axis [1-8]$`, `^Button [1-9]\d*$`
/// and `^Hat [1-4]$` (`$` also matches before one final newline, `\d` is every script's
/// digit), the values texts; a later key that makes the same input wins.
fn mapping_of(labels: &Map<String, Json>) -> Result<DeviceMapping, String> {
    let mut parsed = HashMap::new();
    for (key, value) in labels {
        let text = value
            .as_str()
            .ok_or_else(|| format!("the value of '{key}' is not of type 'string'"))?;
        let (kind, index) =
            key_of(key).ok_or_else(|| format!("'{key}' does not match any of the regexes"))?;
        if let Some(index) = index {
            parsed.insert((kind, index), text.to_owned());
        }
    }
    Ok(DeviceMapping { labels: parsed })
}

/// A mapping key's input: `Some((type, Some(index)))`; an index too big for `i128` is
/// `Some((type, None))` (valid, never asked for); `None` when the key matches no pattern.
fn key_of(key: &str) -> Option<(InputType, Option<i128>)> {
    let body = key.strip_suffix('\n').unwrap_or(key);
    let (kind, digits) = if let Some(rest) = body.strip_prefix("Axis ") {
        (InputType::JoystickAxis, rest)
    } else if let Some(rest) = body.strip_prefix("Button ") {
        (InputType::JoystickButton, rest)
    } else {
        (InputType::JoystickHat, body.strip_prefix("Hat ")?)
    };
    let mut chars = digits.chars();
    let first = chars.next()?;
    let ok = match kind {
        InputType::JoystickAxis => matches!(first, '1'..='8') && chars.next().is_none(),
        InputType::JoystickHat => matches!(first, '1'..='4') && chars.next().is_none(),
        _ => matches!(first, '1'..='9') && chars.all(|c| pytext::decimal_digit(c).is_some()),
    };
    if !ok {
        return None;
    }
    let mut index: Option<i128> = Some(0);
    for c in digits.chars() {
        let digit = i128::from(pytext::decimal_digit(c)?);
        index = index
            .and_then(|i| i.checked_mul(10))
            .and_then(|i| i.checked_add(digit));
    }
    Some((kind, index))
}

/// `input_cache.Layout`: (axis ids in the reader's order, button count, hat count).
pub type Layout = (Vec<i64>, i64, i64);

/// `layout_of(info)`: a device's layout as the reader reports it, which a layout change
/// under the same id is told by (02 S143). `axis_map` is the driver's whole axis map (eight
/// entries, `axis_map[i].axis_index`); the first `axis_count` of it count. `None` when
/// `axis_count` is more than the map holds (Python's `IndexError`).
pub fn layout_of(
    axis_map: &[i64],
    axis_count: i64,
    button_count: i64,
    hat_count: i64,
) -> Option<Layout> {
    let wanted = usize::try_from(axis_count).unwrap_or(0);
    let axes = axis_map.get(..wanted)?.to_vec();
    Some((axes, button_count, hat_count))
}

#[cfg(test)]
mod tests;
