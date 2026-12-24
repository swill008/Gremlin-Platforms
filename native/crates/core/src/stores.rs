// SPDX-License-Identifier: GPL-3.0-only

//! Reading and writing the saved files other than the profile XML, with the
//! same MEANING as the retired old program (user decision 3a in
//! `claude/plans/rust-port.md`; layout may differ). Covered: settings
//! (`configuration.json`), module files and `device.json`, History lines,
//! the Device Library list and its index, recovery copies, the control
//! endpoint file, driver job files, and the device journal.
//!
//! Open shapes (settings, module files, History entries, the library list,
//! the journal) are kept as `serde_json` objects in their file order, so a
//! field this code does not know survives a round trip, as it does in
//! the old program, whose readers keep whole dicts. Closed shapes (endpoint, recovery
//! copy, driver files) are typed; the old program rewrote only their known fields and
//! so does this module. [`same_json`] ports the golden comparison.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::device_pack::xml_error::{plain_read_reason, FileKind};
use crate::error::{ErrorText, GremlinError, Result};

mod old_pack; // ONE-TIME (OT-8): the pack's shape test (16 S279)
pub use old_pack::wires_are_old_layout;

fn bad(what: &str, why: &str) -> GremlinError {
    // UNLOGGED: Rust's reader of the store files; the old program read these with its own
    // ValueError/returned reasons, no GremlinError is made there.
    GremlinError::Gremlin(ErrorText::unlogged(format!("{what}: {why}")))
}

/// A pack-reading reason text: the old reader returned it as a string.
fn pack_reason(text: impl Into<String>) -> GremlinError {
    // UNLOGGED: the old program returned these reasons as text, it made no GremlinError.
    GremlinError::Gremlin(ErrorText::unlogged(text))
}

fn parse(text: &str, what: &str) -> Result<Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    crate::pyjson::parse(text).map_err(|e| bad(what, &e))
}

fn parse_object(text: &str, what: &str) -> Result<Map<String, Value>> {
    match parse(text, what)? {
        Value::Object(map) => Ok(map),
        _ => Err(bad(what, "not a JSON object")),
    }
}

/// An object written with 2-space indent and a final newline (module files,
/// library list, driver files).
fn pretty(map: &Map<String, Value>) -> String {
    let mut text = crate::device_zip::dumps_indent2(&Value::Object(map.clone()));
    text.push('\n');
    text
}

// ---- same_json (the golden comparison) ----------------------

#[cfg(test)]
const MAX_DIFFS: usize = 50;

#[cfg(test)]
fn num_eq(a: &serde_json::Number, b: &serde_json::Number) -> bool {
    if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64()) {
        return x == y;
    }
    if let (Some(x), Some(y)) = (a.as_u64(), b.as_u64()) {
        return x == y;
    }
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

#[cfg(test)]
fn json_diffs(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    if out.len() >= MAX_DIFFS {
        return;
    }
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            if !num_eq(x, y) {
                out.push(format!("{path}: {x} != {y}"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            let mut only_a: Vec<&String> = x.keys().filter(|k| !y.contains_key(*k)).collect();
            only_a.sort();
            for key in only_a {
                out.push(format!("{path}.{key}: only in the first"));
            }
            let mut only_b: Vec<&String> = y.keys().filter(|k| !x.contains_key(*k)).collect();
            only_b.sort();
            for key in only_b {
                out.push(format!("{path}.{key}: only in the second"));
            }
            for (key, va) in x {
                if let Some(vb) = y.get(key) {
                    json_diffs(va, vb, &format!("{path}.{key}"), out);
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                out.push(format!("{path}: {} items != {} items", x.len(), y.len()));
            }
            for (i, (va, vb)) in x.iter().zip(y).enumerate() {
                json_diffs(va, vb, &format!("{path}[{i}]"), out);
            }
        }
        _ => {
            if a != b {
                out.push(format!("{path}: {a} != {b}"));
            }
        }
    }
}

/// Differences in meaning between two parsed JSON values (empty when the
/// same): object key order is ignored, array order and strings are exact,
/// numbers compare by value (`1` equals `1.0`), booleans are not numbers.
#[cfg(test)]
pub fn same_json(a: &Value, b: &Value) -> Vec<String> {
    let mut out = Vec::new();
    json_diffs(a, b, "$", &mut out);
    out
}

// ---- Settings (configuration.json) -----------------------------------------

/// One saved setting: `data_type`, `expose`, `properties` and the value as
/// text in `str()` form (`"True"`, `"1e-05"`, `"42"`).
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub data_type: String,
    pub expose: bool,
    pub properties: Map<String, Value>,
    pub value: String,
    /// Fields this code does not know, kept for the next save.
    pub extra: Map<String, Value>,
}

impl Setting {
    fn from_value(value: &Value) -> Option<Setting> {
        let mut map = value.as_object()?.clone();
        let data_type = map.remove("data_type")?.as_str()?.to_string();
        let value = map.remove("value")?.as_str()?.to_string();
        let expose = map
            .remove("expose")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let properties = match map.remove("properties") {
            Some(Value::Object(p)) => p,
            _ => Map::new(),
        };
        Some(Setting {
            data_type,
            expose,
            properties,
            value,
            extra: map,
        })
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("data_type".into(), self.data_type.clone().into());
        map.insert("expose".into(), self.expose.into());
        map.insert("properties".into(), Value::Object(self.properties.clone()));
        map.insert("value".into(), self.value.clone().into());
        for (k, v) in &self.extra {
            map.insert(k.clone(), v.clone());
        }
        Value::Object(map)
    }

    /// The value of an `int` setting.
    #[cfg(test)]
    pub fn as_int(&self) -> Option<i64> {
        self.value.trim().parse().ok()
    }

    /// The value of a `float` setting (`float()` forms, `inf` too).
    #[cfg(test)]
    pub fn as_float(&self) -> Option<f64> {
        self.value.trim().parse().ok()
    }

    /// The value of a `bool` setting (`"True"` or `"False"`).
    pub fn as_bool(&self) -> Option<bool> {
        match self.value.as_str() {
            "True" => Some(true),
            "False" => Some(false),
            _ => None,
        }
    }
}

/// The settings file: sections of groups of named settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigFile {
    root: Map<String, Value>,
}

impl ConfigFile {
    /// Reads the file text; a section, group or setting of an unknown shape
    /// is kept as it is.
    pub fn read(text: &str) -> Result<ConfigFile> {
        Ok(ConfigFile {
            root: parse_object(text, "configuration.json")?,
        })
    }

    /// The setting `section/group/name`, when saved and well formed.
    pub fn get(&self, section: &str, group: &str, name: &str) -> Option<Setting> {
        Setting::from_value(self.root.get(section)?.get(group)?.get(name)?)
    }

    /// Saves one setting, making its section and group when missing.
    pub fn set(&mut self, section: &str, group: &str, name: &str, setting: &Setting) {
        let sect = self
            .root
            .entry(section.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !sect.is_object() {
            *sect = Value::Object(Map::new());
        }
        if let Some(sect) = sect.as_object_mut() {
            let grp = sect
                .entry(group.to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !grp.is_object() {
                *grp = Value::Object(Map::new());
            }
            if let Some(grp) = grp.as_object_mut() {
                grp.insert(name.to_string(), setting.to_value());
            }
        }
    }

    /// The whole file as a JSON value (for comparing).
    pub fn to_value(&self) -> Value {
        Value::Object(self.root.clone())
    }

    /// The file text (4-space indent, keys as held).
    pub fn write(&self) -> String {
        // `json.JSONEncoder(sort_keys=True, indent=4).encode(...)`.
        let mut text = crate::pyjson::dumps(
            &Value::Object(self.root.clone()),
            &crate::pyjson::Style::indent(4).sorted(),
        );
        text.push('\n');
        text
    }
}

// ---- Module files and device.json -------------------------------------------

/// A module file (`modules/<device>/module.json`): kept whole, in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleFile {
    pub doc: Map<String, Value>,
}

impl ModuleFile {
    pub fn read(text: &str) -> Result<ModuleFile> {
        Ok(ModuleFile {
            doc: parse_object(text, "module file")?,
        })
    }

    /// 2-space indent and a final newline, keys in file order.
    pub fn write(&self) -> String {
        pretty(&self.doc)
    }

    /// The module's `kind` (`control.hardware`).
    pub fn kind(&self) -> Option<&str> {
        self.doc.get("kind")?.as_str()
    }

    /// The device name the file is for.
    pub fn device(&self) -> Option<&str> {
        self.doc.get("device")?.as_str()
    }

    /// The nodes drawn for the device.
    pub fn nodes(&self) -> Option<&Vec<Value>> {
        self.doc.get("nodes")?.as_array()
    }

    /// The OSC `server` block, when the file has one.
    pub fn server(&self) -> Option<&Map<String, Value>> {
        self.doc.get("server")?.as_object()
    }
}

/// `modules/<device>/device.json`: format, the stored GUID key and the name.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceIdentity {
    pub format: i64,
    pub id: String,
    pub name: String,
}

impl DeviceIdentity {
    pub fn read(text: &str) -> Result<DeviceIdentity> {
        let map = parse_object(text, "device.json")?;
        let text_of = |key: &str| map.get(key).and_then(Value::as_str).map(str::to_string);
        Ok(DeviceIdentity {
            format: map
                .get("format")
                .and_then(Value::as_i64)
                .ok_or_else(|| bad("device.json", "no format"))?,
            id: text_of("id").ok_or_else(|| bad("device.json", "no id"))?,
            name: text_of("name").ok_or_else(|| bad("device.json", "no name"))?,
        })
    }

    pub fn write(&self) -> String {
        let mut map = Map::new();
        map.insert("format".into(), self.format.into());
        map.insert("id".into(), self.id.clone().into());
        map.insert("name".into(), self.name.clone().into());
        pretty(&map)
    }
}

// ---- History (JSON Lines) ---------------------------------------------------

/// Times a History line may hold (the latest allowed time).
const HISTORY_LATEST: f64 = 1e11;
/// How deep a History line may nest.
const HISTORY_DEEPEST: usize = 64;

fn shallow(value: &Value) -> bool {
    let mut stack = vec![(value, 0usize)];
    while let Some((v, depth)) = stack.pop() {
        if depth > HISTORY_DEEPEST {
            return false;
        }
        match v {
            Value::Array(items) => stack.extend(items.iter().map(|i| (i, depth + 1))),
            Value::Object(map) => stack.extend(map.values().map(|i| (i, depth + 1))),
            _ => {}
        }
    }
    true
}

fn subject_ok(value: Option<&Value>) -> bool {
    matches!(value, None | Some(Value::Null) | Some(Value::Object(_)))
}

/// Mirrors `history._sound`: an entry whose fields have the types the
/// History window reads.
fn history_sound(entry: &Value) -> bool {
    let Some(map) = entry.as_object() else {
        return false;
    };
    if !map.get("id").is_some_and(Value::is_string) || !shallow(entry) {
        return false;
    }
    match map.get("at") {
        None | Some(Value::Null) => {}
        Some(Value::Number(n)) => {
            let at = n.as_f64().unwrap_or(f64::NAN);
            if !(-HISTORY_LATEST < at && at < HISTORY_LATEST) {
                return false;
            }
        }
        Some(_) => return false,
    }
    if !subject_ok(map.get("subject")) {
        return false;
    }
    if map.get("kind").and_then(Value::as_str) == Some("group") {
        for side in ["before", "after"] {
            match map.get(side) {
                None | Some(Value::Null) => {}
                Some(Value::Array(parts)) => {
                    for part in parts {
                        match part.as_object() {
                            Some(p) if subject_ok(p.get("subject")) => {}
                            _ => return false,
                        }
                    }
                }
                Some(_) => return false,
            }
        }
    }
    true
}

/// The entries in a History file's text, in order. A damaged line (not JSON,
/// or not a sound entry) is skipped and the rest still read, as
/// `history._parse` does. Entries are kept whole (unknown fields stay).
pub fn history_parse(text: &str) -> Vec<Map<String, Value>> {
    text.split('\n')
        .filter(|raw| !raw.trim().is_empty())
        .filter_map(|raw| crate::pyjson::parse(raw).ok())
        .filter(history_sound)
        .filter_map(|v| match v {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .collect()
}

/// One History line: the entry as compact JSON (no escaping of non-ASCII)
/// and a line end.
pub fn history_line(entry: &Map<String, Value>) -> String {
    // `json.dumps(entry, ensure_ascii=False)`.
    let mut line = crate::pyjson::dumps(
        &Value::Object(entry.clone()),
        &crate::pyjson::Style::DEFAULT.utf8(),
    );
    line.push('\n');
    line
}

// ---- Device Library ----------------------------------------------------------

/// `library.json`: the Device Library list, kept whole.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryFile {
    pub doc: Map<String, Value>,
}

impl LibraryFile {
    pub fn read(text: &str) -> Result<LibraryFile> {
        Ok(LibraryFile {
            doc: parse_object(text, "library.json")?,
        })
    }

    pub fn write(&self) -> String {
        pretty(&self.doc)
    }

    /// The file's `format` number.
    pub fn format(&self) -> Option<i64> {
        self.doc.get("format")?.as_i64()
    }

    /// The device entries.
    pub fn devices(&self) -> &[Value] {
        self.doc
            .get("devices")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// The keys of the devices, in order.
    #[cfg(test)]
    pub fn device_keys(&self) -> Vec<&str> {
        self.devices()
            .iter()
            .filter_map(|d| d.get("key")?.as_str())
            .collect()
    }

    /// The setups of the device with `key`, as saved.
    pub fn setups(&self, key: &str) -> &[Value] {
        self.devices()
            .iter()
            .find(|d| d.get("key").and_then(Value::as_str) == Some(key))
            .and_then(|d| d.get("setups")?.as_array())
            .map_or(&[], Vec::as_slice)
    }
}

/// `index.json` of the library folder: pack member file name to the setup's
/// file path in the library.
#[cfg(test)]
pub fn library_index_read(text: &str) -> Result<Vec<(String, String)>> {
    let map = parse_object(text, "index.json")?;
    Ok(map
        .into_iter()
        .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
        .collect())
}

/// Writes the index (2-space indent, final newline).
#[cfg(test)]
pub fn library_index_write(entries: &[(String, String)]) -> String {
    let map: Map<String, Value> = entries
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    pretty(&map)
}

// ---- Recovery copy -------------------------------------------------------------

/// A profile's recovery copy (`recovery/<key>.json`): where it was saved
/// from, when (local time, no zone) and the XML text.
#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryCopy {
    pub path: String,
    pub saved_at: String,
    pub xml: String,
}

impl RecoveryCopy {
    pub fn read(text: &str) -> Result<RecoveryCopy> {
        let map = parse_object(text, "recovery copy")?;
        let field = |key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| bad("recovery copy", &format!("no {key}")))
        };
        Ok(RecoveryCopy {
            path: field("path")?,
            saved_at: field("savedAt")?,
            xml: field("xml")?,
        })
    }

    /// Keys in the order path, savedAt, xml, on one line.
    pub fn write(&self) -> String {
        let mut map = Map::new();
        map.insert("path".into(), self.path.clone().into());
        map.insert("savedAt".into(), self.saved_at.clone().into());
        map.insert("xml".into(), self.xml.clone().into());
        crate::pyjson::dumps(&Value::Object(map), &crate::pyjson::Style::DEFAULT)
    }
}

// ---- Control endpoint file -------------------------------------------------------

/// `api/endpoint.json`, read by outside programs (the MCP server, gremlin-ctl).
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    pub address: String,
    /// The pipe key as 32 hex characters.
    pub key: String,
    pub version: i64,
    pub pid: i64,
}

impl Endpoint {
    pub fn read(text: &str) -> Result<Endpoint> {
        let map = parse_object(text, "endpoint.json")?;
        let text_of = |key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| bad("endpoint.json", &format!("no {key}")))
        };
        let int_of = |key: &str| {
            map.get(key)
                .and_then(Value::as_i64)
                .ok_or_else(|| bad("endpoint.json", &format!("no {key}")))
        };
        Ok(Endpoint {
            address: text_of("address")?,
            key: text_of("key")?,
            version: int_of("version")?,
            pid: int_of("pid")?,
        })
    }

    /// The key as bytes; `None` when it is not valid hex.
    pub fn key_bytes(&self) -> Option<Vec<u8>> {
        hex::decode(&self.key).ok()
    }

    /// Keys in the order address, key, version, pid, on one line.
    pub fn write(&self) -> String {
        let mut map = Map::new();
        map.insert("address".into(), self.address.clone().into());
        map.insert("key".into(), self.key.clone().into());
        map.insert("version".into(), self.version.into());
        map.insert("pid".into(), self.pid.into());
        crate::pyjson::dumps(&Value::Object(map), &crate::pyjson::Style::DEFAULT)
    }
}

// ---- Device journal (devices.json) ---------------------------------------------------

/// One device in the journal of devices the program turned off.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalEntry {
    pub name: String,
    pub state: String,
    pub time: String,
    pub result: String,
    pub extra: Map<String, Value>,
}

/// `devices.json`: instance id to entry, in file order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceJournal {
    pub entries: Vec<(String, JournalEntry)>,
}

impl DeviceJournal {
    pub fn read(text: &str) -> Result<DeviceJournal> {
        let map = parse_object(text, "devices.json")?;
        let mut entries = Vec::new();
        for (id, value) in map {
            let Value::Object(mut fields) = value else {
                continue;
            };
            let mut take = |key: &str| {
                fields
                    .remove(key)
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default()
            };
            let name = take("name");
            let state = take("state");
            let time = take("time");
            let result = take("result");
            entries.push((
                id,
                JournalEntry {
                    name,
                    state,
                    time,
                    result,
                    extra: fields,
                },
            ));
        }
        Ok(DeviceJournal { entries })
    }

    /// The state saved for an instance id.
    pub fn state(&self, id: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, e)| e.state.as_str())
    }

    /// 2-space indent, non-ASCII kept as it is.
    pub fn write(&self) -> String {
        let mut map = Map::new();
        for (id, e) in &self.entries {
            let mut m = Map::new();
            m.insert("name".into(), e.name.clone().into());
            m.insert("state".into(), e.state.clone().into());
            m.insert("time".into(), e.time.clone().into());
            m.insert("result".into(), e.result.clone().into());
            for (k, v) in &e.extra {
                m.insert(k.clone(), v.clone());
            }
            map.insert(id.clone(), Value::Object(m));
        }
        crate::pyjson::dumps(&Value::Object(map), &crate::pyjson::Style::indent(2).utf8())
    }
}

// -- Device Pack (.gmap, a zip) and History snapshots (zlib + base64) --

/// Most a pack may unpack to, all members together (`pack_checks.MAX_UNPACKED`).
pub const PACK_MAX_UNPACKED: u64 = 64 * 1024 * 1024;
/// Most members a pack may hold: a file with more is refused before any is read.
pub const PACK_MAX_ENTRIES: usize = 10_000;
/// The zip reader's cause for bytes that are no zip; the window shows the plain sentence.
const NOT_A_ZIP: &str = "Not a valid zip.";
const TOO_BIG: &str = "This file is too big to read.";
const TOO_MANY: &str = "This file has too many parts to read.";
const GMAP_JSON: &str = "gmap.json";
const GMAP_FORMAT: &str = "gremlin-device";
/// The device file's version: written in its `gmap.json`, and a file with a higher one is
/// refused as made by a newer program (08 S60). The one number for the Device Pack: 3 from the
/// Binding Flow Editor on (08 S55), whose wires hold boxes, connections and places; a pack in the
/// layout before it is found by its shape, not by this number ([`wires_are_old_layout`]).
pub const GMAP_VERSION: i64 = 3;
const MODULE_JSON: &str = "module.json";
const PACK_PICTURES: &str = "pictures/";
const PACK_WIRES: &str = "bindings/wires.json";
const PACK_OUTPUTS: &str = "bindings/outputs/";

/// A zip's members in file order: name and bytes (folder entries are empty).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackMembers {
    pub members: Vec<(String, Vec<u8>)>,
}

impl PackMembers {
    /// Opens a zip. Refuses a pack that declares more than
    /// [`PACK_MAX_UNPACKED`] before reading any member
    /// (`pack_checks.too_big`), and stops a member that inflates past it.
    pub fn read(bytes: &[u8]) -> Result<PackMembers> {
        use std::io::Read;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|_| bad("pack", NOT_A_ZIP))?;
        if zip.len() > PACK_MAX_ENTRIES {
            return Err(bad("pack", TOO_MANY));
        }
        let mut total: u64 = 0;
        for i in 0..zip.len() {
            let file = zip
                .by_index_raw(i)
                .map_err(|e| bad("pack", &e.to_string()))?;
            total = total.saturating_add(file.size());
        }
        if total > PACK_MAX_UNPACKED {
            let mb = 1024 * 1024;
            return Err(bad(
                "pack",
                &format!(
                    "This file is too big to read: it unpacks to {} MB and the most is {} MB.",
                    total / mb,
                    PACK_MAX_UNPACKED / mb
                ),
            ));
        }
        let mut budget = PACK_MAX_UNPACKED;
        let mut members = Vec::with_capacity(zip.len());
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).map_err(|e| bad("pack", &e.to_string()))?;
            let name = file
                .name()
                .map_err(|e| bad("pack", &e.to_string()))?
                .into_owned();
            let mut data = Vec::new();
            if !file.is_dir() {
                (&mut file)
                    .take(budget + 1)
                    .read_to_end(&mut data)
                    .map_err(|e| bad("pack", &e.to_string()))?;
                if data.len() as u64 > budget {
                    return Err(bad("pack", TOO_BIG));
                }
                budget -= data.len() as u64;
            }
            members.push((name, data));
        }
        Ok(PackMembers { members })
    }

    /// The zip bytes, every member deflated (as `zipfile.ZIP_DEFLATED`) and stamped with
    /// the call's local time, as `ZipFile.writestr` does (`time.localtime(time.time())`).
    pub fn write(&self) -> Result<Vec<u8>> {
        use crate::clock::Clock;
        self.write_at(local_zip_stamp(crate::clock::SystemClock.now()))
    }

    /// [`PackMembers::write`] with the stamp given: what `writestr` writes for a name
    /// (`ZipInfo` date and time, `external_attr` `0o600 << 16`, no extra field).
    pub fn write_at(&self, stamp: zip::DateTime) -> Result<Vec<u8>> {
        use std::io::Write;
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(stamp)
            .external_attributes(0o600 << 16);
        let mut out = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut out);
        for (name, data) in &self.members {
            zip.start_file(name.as_str(), options)
                .map_err(|e| bad("pack", &e.to_string()))?;
            zip.write_all(data)
                .map_err(|e| bad("pack", &e.to_string()))?;
        }
        zip.finish().map_err(|e| bad("pack", &e.to_string()))?;
        Ok(out.into_inner())
    }

    pub fn names(&self) -> Vec<&str> {
        self.members.iter().map(|(n, _)| n.as_str()).collect()
    }

    /// A member's bytes (the last one of that name, as `zipfile` does).
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.members
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.as_slice())
    }

    fn json(&self, name: &str) -> Result<Value> {
        let raw = self.get(name).unwrap_or_default();
        let text = std::str::from_utf8(raw)
            .map_err(|e| bad("pack", &format!("Its {name} couldn't be read ({e}).")))?;
        let value = crate::pyjson::parse(text)
            .map_err(|e| bad("pack", &format!("Its {name} couldn't be read ({e}).")))?;
        // The Library's limit, refused in F7's sentence, which the window shows as it is.
        if nested_too_deep(&value) {
            return Err(bad(
                "pack",
                &format!("{} (its {name})", crate::error::NESTED_TOO_DEEPLY_SENTENCE),
            ));
        }
        Ok(value)
    }
}

/// A zip entry's stamp for `at`, in local time (UTC when the offset can't be read).
pub fn local_zip_stamp(at: std::time::SystemTime) -> zip::DateTime {
    use time::{OffsetDateTime, UtcOffset};
    let utc = OffsetDateTime::from(at);
    let local = UtcOffset::local_offset_at(utc).map_or(utc, |offset| utc.to_offset(offset));
    u16::try_from(local.year())
        .ok()
        .and_then(|year| {
            zip::DateTime::from_date_and_time(
                year,
                u8::from(local.month()),
                local.day(),
                local.hour(),
                local.minute(),
                local.second(),
            )
            .ok()
        })
        .unwrap_or_default()
}

/// A pictures/ member's plain file name; "" for anything else (folders,
/// "..", deeper paths): `device_zip._safe_member`.
pub fn pack_safe_member(name: &str) -> &str {
    if !name.starts_with(PACK_PICTURES) || name.ends_with('/') {
        return "";
    }
    let rest = &name[PACK_PICTURES.len()..];
    if rest.is_empty() || rest.contains('/') || rest.contains('\\') || rest == "." || rest == ".." {
        return "";
    }
    // A name Windows keeps for a device, or one that names a stream (":") or ends in a dot or
    // a space, is not a picture file (A2-7).
    if is_reserved_file_name(rest) || rest.contains(':') || rest.ends_with(['.', ' ']) {
        return "";
    }
    rest
}

/// What `device_zip.read_gmap` returns for a good pack. `wires.json` is kept
/// as read; its shape check (`pack_checks.wires_problem`) is not ported here.
#[derive(Debug, Clone, PartialEq)]
pub struct DevicePack {
    pub gmap: Value,
    /// `None` when exported damaged; an empty object with no folder part.
    pub module: Option<Value>,
    pub module_bytes: Vec<u8>,
    pub pictures: BTreeMap<String, Vec<u8>>,
    pub wires: Option<Value>,
    pub outputs: BTreeMap<String, Value>,
    pub output_pictures: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    pub bytes: usize,
}

impl DevicePack {
    /// Reads a .gmap with `device_zip.read_gmap`'s checks; the error text is
    /// the reason the old program showed.
    pub fn read(bytes: &[u8]) -> Result<DevicePack> {
        Self::read_with(bytes, false)
    }

    /// The old pack reader as the Library reads a pack: the same
    /// pack, but a gmap.json with no `format` and a missing module.json are accepted
    /// (the module is read as `{}`); the reasons it can't be read come from
    /// [`read_pack_problem`], which the caller asks first.
    pub fn read_lenient(bytes: &[u8]) -> Result<DevicePack> {
        Self::read_with(bytes, true)
    }

    fn read_with(bytes: &[u8], lenient: bool) -> Result<DevicePack> {
        let pack = PackMembers::read(bytes).map_err(|e| match e {
            GremlinError::Gremlin(m) => {
                let why = m.strip_prefix("pack: ").unwrap_or(m.as_str()).to_string();
                if why.starts_with("This file is too big to read") {
                    // Already a plain sentence.
                    pack_reason(why)
                } else {
                    // Gripe 92: plain words in the window, the exact cause in the log.
                    log::warn!(target: "system", "A device file could not be read: {why}");
                    pack_reason(plain_read_reason(FileKind::DeviceFile, &why))
                }
            }
            other => other,
        })?;
        let cant = |why: &str| {
            log::warn!(target: "system", "A device file could not be read: {why}");
            pack_reason(plain_read_reason(FileKind::DeviceFile, why))
        };
        let names = pack.names();
        if !names.contains(&GMAP_JSON) {
            log::warn!(target: "system", "A device file could not be read: it has no gmap.json.");
            return Err(pack_reason(plain_read_reason(
                FileKind::DeviceFile,
                "it has no gmap.json",
            )));
        }
        let gmap = pack.json(GMAP_JSON).map_err(|e| cant(&strip_pack(e)))?;
        if !lenient && gmap.get("format").and_then(Value::as_str) != Some(GMAP_FORMAT) {
            log::warn!(target: "system", "A device file could not be read: its gmap.json is not one.");
            return Err(pack_reason(plain_read_reason(
                FileKind::DeviceFile,
                "its gmap.json is not one",
            )));
        }
        if let Some(newer) = newer_than(&gmap, GMAP_VERSION) {
            return Err(pack_reason(newer));
        }
        let has_folder = lenient
            || match gmap.get("parts") {
                Some(Value::Array(parts)) => parts.iter().any(|p| p == "folder"),
                _ => true,
            };
        let damaged = gmap.get("damaged").is_some_and(|d| match d {
            Value::Null | Value::Bool(false) => false,
            Value::String(t) => !t.is_empty(),
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            Value::Bool(true) => true,
        });
        let mut module = None;
        let mut module_bytes = Vec::new();
        if !has_folder {
            module = Some(Value::Object(Map::new()));
        } else if !names.contains(&MODULE_JSON) {
            if !lenient {
                return Err(cant("It has no module.json."));
            }
            module = Some(Value::Object(Map::new()));
        } else {
            module_bytes = pack.get(MODULE_JSON).unwrap_or_default().to_vec();
            if !damaged {
                let doc = pack.json(MODULE_JSON).map_err(|e| cant(&strip_pack(e)))?;
                if !doc.is_object() {
                    return Err(cant("Its module.json isn't a document."));
                }
                module = Some(doc);
            }
        }
        let wires = if names.contains(&PACK_WIRES) {
            Some(pack.json(PACK_WIRES).map_err(|e| cant(&strip_pack(e)))?)
        } else {
            None
        };
        // ONE-TIME (OT-8): a pack in the old layout, whatever its number (16 S279, S303; 08
        // S151): every reader (Import, the Device Library) gets the old-layout sentence.
        if wires.as_ref().is_some_and(wires_are_old_layout) {
            return Err(GremlinError::old_layout());
        }
        let mut outputs = BTreeMap::new();
        let mut pictures = BTreeMap::new();
        let mut output_pictures: BTreeMap<String, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
        for (name, data) in &pack.members {
            if let Some(rest) = name.strip_prefix(PACK_OUTPUTS) {
                if !rest.contains('/') && rest.to_lowercase().ends_with(".json") {
                    let doc = pack.json(name).map_err(|e| cant(&strip_pack(e)))?;
                    if !doc.is_object() {
                        return Err(cant(&format!("Its {name} isn't a document.")));
                    }
                    outputs.insert(rest[..rest.len() - ".json".len()].to_string(), doc);
                    continue;
                }
                let (slug, inner) = rest.split_once('/').unwrap_or((rest, ""));
                let file = pack_safe_member(inner);
                if !slug.is_empty()
                    && slug != "."
                    && slug != ".."
                    && !slug.contains('\\')
                    && !file.is_empty()
                {
                    output_pictures
                        .entry(slug.to_string())
                        .or_default()
                        .insert(file.to_string(), data.clone());
                }
                continue;
            }
            let file = pack_safe_member(name);
            if !file.is_empty() {
                pictures.insert(file.to_string(), data.clone());
            }
        }
        // Only the pictures of an output module that is in the file.
        output_pictures.retain(|slug, _| outputs.contains_key(slug));
        Ok(DevicePack {
            gmap,
            module,
            module_bytes,
            pictures,
            wires,
            outputs,
            output_pictures,
            bytes: bytes.len(),
        })
    }
}

/// Why a reader of format `reader` refuses a pack with this `gmap.json` as a newer program's
/// (08 S60), None when it reads it: `int(head.get("version") or 1)`, 1 when it is no number. The
/// released 2.0.7 is a reader of 2, so it refuses this program's packs (3) with this line.
fn newer_than(gmap: &Value, reader: i64) -> Option<String> {
    let version = match gmap.get("version") {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f.trunc() as i64))
            .unwrap_or(1),
        Some(Value::String(t)) => t.trim().parse().unwrap_or(1),
        _ => 1,
    };
    let version = if version == 0 { 1 } else { version };
    if version <= reader {
        return None;
    }
    let app = gmap.get("app").and_then(Value::as_str).unwrap_or("").trim();
    let by = if app.is_empty() {
        String::new()
    } else {
        format!(" (version {app})")
    };
    Some(format!(
        "This file was made by a newer Gremlin-Platforms{by}. Update the program to import it."
    ))
}

/// The `UnicodeDecodeError` text for `data` as UTF-8, the way `bytes.decode` words it.
fn py_utf8_error(data: &[u8], error: &std::str::Utf8Error) -> String {
    let start = error.valid_up_to();
    let first = data[start];
    match error.error_len() {
        Some(_) => {
            let why = if matches!(first, 0x80..=0xC1 | 0xF5..=0xFF) {
                "invalid start byte"
            } else {
                "invalid continuation byte"
            };
            format!("'utf-8' codec can't decode byte 0x{first:02x} in position {start}: {why}")
        }
        None => {
            let rest = &data[start..];
            if rest.len() == 1 {
                format!(
                    "'utf-8' codec can't decode byte 0x{first:02x} in position {start}: unexpected end of data"
                )
            } else {
                let bytes: Vec<String> = rest.iter().map(|b| format!("0x{b:02x}")).collect();
                format!(
                    "'utf-8' codec can't decode bytes {} in position {start}-{}: unexpected end of data",
                    bytes.join(" "),
                    data.len() - 1
                )
            }
        }
    }
}

/// The Windows error code behind Python's error class and text: `[WinError n]` as it is, a
/// C-runtime `[Errno n]` as the Windows code it comes from, else the class's own code
/// (refused 5, not found 2). `None` when nothing names a cause.
///
/// The errno numbers are the Windows C runtime's (`os_errors::errno_text`), not Linux's: only
/// the five with one Windows code are mapped; any other errno (32 broken pipe, 12 not enough
/// space, 22 invalid argument, ...) falls to the class, so it never borrows an unrelated
/// Windows code's words.
fn recovered_code(class: &str, text: &str) -> Option<i32> {
    let number_after = |tag: &str| -> Option<i32> {
        let rest = &text[text.find(tag)? + tag.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    if let Some(code) = number_after("[WinError ").or_else(|| number_after("(os error ")) {
        return Some(code);
    }
    if text.contains("used by another process") {
        return Some(32);
    }
    let from_errno = match number_after("[Errno ") {
        Some(2) => Some(2),
        Some(13) => Some(5),
        Some(17) => Some(183),
        Some(28) => Some(112),
        Some(41) => Some(145),
        _ => None,
    };
    if from_errno.is_some() {
        return from_errno;
    }
    if text.contains("No space left") {
        return Some(112);
    }
    match class {
        "PermissionError" => Some(5),
        "FileNotFoundError" => Some(2),
        _ => None,
    }
}

/// The file's name and why it wasn't written, in plain words (gripe 93). The words come from
/// `os_errors::plain_reason`, the one owner (D-WRITE-PROBLEM-ONE), except "not found" (codes
/// 2 and 3): on a save that is the folder, so it reads "its folder isn't there", as Save
/// Diagnostics says "the folder isn't there", never "it isn't there".
fn save_failure_parts(path: &str, class: &str, text: &str) -> (String, String) {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let name = if name.is_empty() { "The file" } else { name };
    let reason = match recovered_code(class, text) {
        Some(2 | 3) => "its folder isn't there".to_owned(),
        Some(code) => {
            crate::os_errors::plain_reason(&std::io::Error::from_raw_os_error(code)).into_owned()
        }
        None => "it couldn't be written".to_owned(),
    };
    (name.to_owned(), reason)
}

/// The box's sentence for a file that was not written (gripe 93): "name.xml wasn't saved:
/// another program has it open. Your changes are still open." The file's own name and the
/// reason in `os_errors::plain_reason`'s words; `class` and `text` are the error class and text, which the caller
/// logs as the exact cause.
pub fn plain_save_failure(path: &str, class: &str, text: &str) -> String {
    let (name, reason) = save_failure_parts(path, class, text);
    format!("{name} wasn't saved: {reason}. Your changes are still open.")
}

/// [`plain_save_failure`] where nothing stays open after the failure (a file written by a
/// step that has no window to keep): the same sentence without "Your changes are still open."
pub fn plain_save_failure_closed(path: &str, class: &str, text: &str) -> String {
    let (name, reason) = save_failure_parts(path, class, text);
    format!("{name} wasn't saved: {reason}.")
}

/// The sentence for the last file this thread failed to write (module files, device maps,
/// calibrations, the OSC file all go through `module_file_io::write_bytes`): the same
/// [`plain_save_failure`] wording. With no failure on record the file is unnamed.
pub fn last_write_failure_notice() -> String {
    match crate::module_file_io::last_write_failure() {
        Some(f) => plain_save_failure(&f.path, f.class, &f.text),
        None => {
            "The file couldn't be written, so nothing was saved. Your changes are still open here."
                .to_owned()
        }
    }
}

/// [`last_write_failure_notice`] where nothing stays open after the failure.
pub fn last_write_failure_notice_closed() -> String {
    match crate::module_file_io::last_write_failure() {
        Some(f) => plain_save_failure_closed(&f.path, f.class, &f.text),
        None => "The file couldn't be written, so nothing was saved.".to_owned(),
    }
}

/// The deepest nesting a document of a device file may have. The old reader went to 2998
/// levels, but everything that walks the document after it (describe, import) goes one stack
/// frame deeper for each, so a hostile file could end the program (A2-14). A module or wires
/// file is a few levels deep. The ONE limit of both readers of a device file: the Library's check
/// ([`read_pack_problem`]) and the import window's ([`PackMembers::json`], as [`DevicePack::read`]
/// reads each part).
///
/// Beside the profile reader's XML limit, [`crate::profile_xml::MAX_DEPTH`] (256, F7): both keep
/// the walks that recurse once per level inside Windows' 1 MB main-thread stack, and both refuse,
/// never overflow. They differ because each is sized for its own files: a device file's JSON parts
/// are a few levels deep and 100 is the Library's refusal since A2-14, kept as it was; a profile's
/// XML is up to 8 levels as the program writes it, and F7 set 256, well under the about 2,500
/// levels that overflowed the stack. Neither is made from the other.
const MAX_NESTING: usize = 100;

/// Whether a JSON value nests more than [`MAX_NESTING`] levels (counted without recursion).
fn nested_too_deep(value: &Value) -> bool {
    let mut pending: Vec<(&Value, usize)> = vec![(value, 1)];
    while let Some((at, depth)) = pending.pop() {
        let inner: Vec<&Value> = match at {
            Value::Array(items) => items.iter().collect(),
            Value::Object(map) => map.values().collect(),
            _ => continue,
        };
        if depth > MAX_NESTING {
            return true;
        }
        pending.extend(inner.into_iter().map(|v| (v, depth + 1)));
    }
    false
}

/// Whether a file name is one Windows keeps for a device ("NUL.png", "com1", "CON"): writing a
/// file by it opens the device, not a file (A2-7).
pub fn is_reserved_file_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

/// Why the pack reader can't read `bytes` as a device file, in its own words
/// (`None`: it can). The old order: the zip opens, the size, `gmap.json`, then each part
/// it reads (module, wires, outputs), and last `testzip` for a member nothing read.
pub fn read_pack_problem(bytes: &[u8]) -> Option<String> {
    use std::io::Read;
    let could_not = |why: &str| Some(format!("It couldn't be read ({why})."));
    // `zipfile._EndRecData`: the end record is looked for in the last 64 KB.
    let tail = &bytes[bytes.len().saturating_sub(65_535 + 22)..];
    if !tail.windows(4).any(|w| w == b"PK\x05\x06") {
        return could_not("File is not a zip file");
    }
    let mut zip = match zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
        Ok(zip) => zip,
        Err(error) => return could_not(&error.to_string()),
    };
    if zip.len() > PACK_MAX_ENTRIES {
        return Some(TOO_MANY.to_owned());
    }
    let mut names: Vec<String> = Vec::new();
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let Ok(file) = zip.by_index_raw(i) else {
            return could_not("Bad magic number for central directory");
        };
        total = total.saturating_add(file.size());
        names.push(match file.name() {
            Ok(name) => name.into_owned(),
            Err(_) => file.name_raw().iter().map(|&b| b as char).collect(),
        });
    }
    if total > PACK_MAX_UNPACKED {
        let mb = 1024 * 1024;
        return Some(format!(
            "This file is too big to read: it unpacks to {} MB and the most is {} MB.",
            total / mb,
            PACK_MAX_UNPACKED / mb
        ));
    }
    if !names.iter().any(|n| n == GMAP_JSON) {
        return Some("It has no gmap.json.".to_owned());
    }
    // A member's bytes, or the answer for why not (`zf.read`: a bad CRC is a
    // `BadZipFile`, a corrupt deflate stream a `zlib.error`).
    let mut read = |name: &str| -> std::result::Result<Vec<u8>, String> {
        let mut file = zip
            .by_name(name)
            .map_err(|e| format!("It couldn't be read ({e})."))?;
        let mut data = Vec::new();
        // A member may be bigger than its header says: read no more than the limit.
        let read = (&mut file)
            .take(PACK_MAX_UNPACKED + 1)
            .read_to_end(&mut data);
        if data.len() as u64 > PACK_MAX_UNPACKED {
            return Err(TOO_BIG.to_owned());
        }
        match read {
            Ok(_) => Ok(data),
            Err(e) if e.to_string().to_lowercase().contains("checksum") => Err(format!(
                "It couldn't be read (Bad CRC-32 for file '{name}')."
            )),
            Err(_) => Err("It is damaged.".to_owned()),
        }
    };
    // The document, or the text of what went wrong with it.
    let mut json = |name: &str| -> std::result::Result<Value, String> {
        let data = read(name)?;
        let text = std::str::from_utf8(&data).map_err(|e| {
            format!(
                "It couldn't be read (its {name}: {}).",
                py_utf8_error(&data, &e)
            )
        })?;
        let value = crate::pyjson::parse(text)
            .map_err(|why| format!("It couldn't be read (its {name}: {why})."))?;
        if nested_too_deep(&value) {
            return Err(format!(
                "It couldn't be read (its {name} is nested too deeply)."
            ));
        }
        Ok(value)
    };
    let head = match json(GMAP_JSON) {
        Ok(head) => head,
        Err(text) => return Some(text),
    };
    let Some(head) = head.as_object() else {
        return Some("Its gmap.json isn't a document.".to_owned());
    };
    let damaged = match head.get("damaged") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(t)) => !t.is_empty(),
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::Bool(true)) => true,
    };
    if names.iter().any(|n| n == MODULE_JSON) && !damaged {
        match json(MODULE_JSON) {
            Ok(doc) if doc.is_object() => {}
            Ok(_) => return Some("Its module.json isn't a document.".to_owned()),
            Err(text) => return Some(text),
        }
    }
    if names.iter().any(|n| n == PACK_WIRES) {
        match json(PACK_WIRES) {
            Ok(wires) => {
                let problem = crate::device_pack::wires_problem(&wires);
                if !problem.is_empty() {
                    return Some(problem);
                }
            }
            Err(text) => return Some(text),
        }
    }
    for name in &names {
        if name.starts_with(PACK_OUTPUTS) && name.to_lowercase().ends_with(".json") {
            match json(name) {
                Ok(doc) if doc.is_object() => {}
                Ok(_) => return Some(format!("Its {name} isn't a JSON object.")),
                Err(text) => return Some(text),
            }
        }
    }
    // `zf.testzip()`: a member nothing read above is read now.
    for name in names.clone() {
        if let Err(text) = read(&name) {
            return Some(if text == "It is damaged." || text.contains("Bad CRC-32") {
                "It is damaged.".to_owned()
            } else {
                text
            });
        }
    }
    None
}

fn strip_pack(e: GremlinError) -> String {
    let m = e.to_string();
    m.strip_prefix("pack: ").unwrap_or(&m).to_string()
}

/// A History snapshot as stored: zlib level 9, then base64
/// (`history_profile.pack_text`). The bytes differ from the old zlib but
/// decode to the same text.
pub fn history_pack_text(text: &str) -> String {
    use base64::Engine;
    use std::io::Write;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(9));
    // Writing to a Vec cannot fail.
    let _ = enc.write_all(text.as_bytes());
    let packed = enc.finish().unwrap_or_default();
    base64::engine::general_purpose::STANDARD.encode(packed)
}

/// Reads a stored snapshot back; empty text gives `None`
/// (`history_profile.unpack_text`). Output is bounded by
/// [`PACK_MAX_UNPACKED`].
pub fn history_unpack_text(packed: &str) -> Result<Option<String>> {
    use base64::Engine;
    use std::io::Read;
    if packed.is_empty() {
        return Ok(None);
    }
    let raw = base64::engine::general_purpose::STANDARD
        .decode(packed)
        .map_err(|e| bad("snapshot", &e.to_string()))?;
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(raw.as_slice())
        .take(PACK_MAX_UNPACKED + 1)
        .read_to_end(&mut out)
        .map_err(|e| bad("snapshot", &e.to_string()))?;
    if out.len() as u64 > PACK_MAX_UNPACKED {
        return Err(bad("snapshot", "too big"));
    }
    String::from_utf8(out)
        .map(Some)
        .map_err(|e| bad("snapshot", &e.to_string()))
}

#[cfg(test)]
mod tests;
