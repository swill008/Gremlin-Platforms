// SPDX-License-Identifier: GPL-3.0-only

//! Reading and writing the saved files other than the profile XML, with the
//! same MEANING as today's Python program (user decision 3a in
//! `claude/plans/rust-port.md`; layout may differ). Covered: settings
//! (`configuration.json`), module files and `device.json`, History lines,
//! the Device Library list and its index, recovery copies, the control
//! endpoint file, driver job files, and the device journal.
//!
//! Open shapes (settings, module files, History entries, the library list,
//! the journal) are kept as `serde_json` objects in their file order, so a
//! field this code does not know survives a round trip, as it does in
//! Python, whose readers keep whole dicts. Closed shapes (endpoint, recovery
//! copy, driver files) are typed; Python rewrites only their known fields and
//! so does this module. [`same_json`] ports `test/golden_files/compare.py`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::device_pack::xml_error::{plain_read_reason, FileKind};
use crate::error::{ErrorText, GremlinError, Result};
use crate::fingerprint::python_json_dumps_sorted;

fn bad(what: &str, why: &str) -> GremlinError {
    // UNLOGGED: Rust's reader of the store files; Python reads these with its own
    // ValueError/returned reasons, no GremlinError is made there.
    GremlinError::Gremlin(ErrorText::unlogged(format!("{what}: {why}")))
}

/// A pack-reading reason text: Python `device_zip.read_gmap` returns it as a string.
fn pack_reason(text: impl Into<String>) -> GremlinError {
    // UNLOGGED: Python returns these reasons as text, it makes no GremlinError.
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

/// `json.dump(data, fh, indent=2)`: driver files, no final line end (`drivers._atomic_write_json`).
fn driver_text(map: &Map<String, Value>) -> String {
    crate::device_zip::dumps_indent2(&Value::Object(map.clone()))
}

// ---- same_json (port of test/golden_files/compare.py) ----------------------

const MAX_DIFFS: usize = 50;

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
pub fn same_json(a: &Value, b: &Value) -> Vec<String> {
    let mut out = Vec::new();
    json_diffs(a, b, "$", &mut out);
    out
}

// ---- Settings (configuration.json) -----------------------------------------

/// One saved setting: `data_type`, `expose`, `properties` and the value as
/// text in Python's `str()` form (`"True"`, `"1e-05"`, `"42"`).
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
    pub fn as_int(&self) -> Option<i64> {
        self.value.trim().parse().ok()
    }

    /// The value of a `float` setting (Python's `float()` forms, `inf` too).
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

/// Python's `str(float)`: `1e-05`, `1e+16`, `1.0`, `inf`, `nan`.
pub fn python_float_text(f: f64) -> String {
    if f.is_nan() {
        "nan".into()
    } else if f.is_infinite() {
        if f > 0.0 { "inf" } else { "-inf" }.into()
    } else {
        python_json_dumps_sorted(&Value::from(f))
    }
}

/// Python's `str(bool)`.
pub fn python_bool_text(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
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

/// Times a History line may hold (`_LATEST` in `gremlin/history.py`).
const HISTORY_LATEST: f64 = 1e11;
/// How deep a History line may nest (`_DEEPEST`).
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
pub fn library_index_read(text: &str) -> Result<Vec<(String, String)>> {
    let map = parse_object(text, "index.json")?;
    Ok(map
        .into_iter()
        .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
        .collect())
}

/// Writes the index (2-space indent, final newline).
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

// ---- Driver files ------------------------------------------------------------------

/// The version number of the driver job, result and lost files.
pub const DRIVER_FILE_VERSION: i64 = 1;
const JOB_OPS: [&str; 5] = ["install", "update", "remove", "vjoy_setup", "vjoy_restore"];
const RESULT_STATES: [&str; 4] = ["waiting", "running", "done", "failed"];

/// A vJoy device layout in a driver file.
#[derive(Debug, Clone, PartialEq)]
pub struct DriverDevice {
    pub id: i64,
    pub axes: Vec<String>,
    pub buttons: i64,
    pub hats: i64,
}

fn whole(value: Option<&Value>, what: &str) -> Result<i64> {
    match value {
        Some(Value::Number(n)) => n.as_i64().ok_or_else(|| bad(what, "not a whole number")),
        _ => Err(bad(what, "is not a whole number")),
    }
}

impl DriverDevice {
    fn from_value(value: &Value, where_: &str) -> Result<DriverDevice> {
        let map = value
            .as_object()
            .ok_or_else(|| bad(where_, "bad device entry"))?;
        let axes = match map.get("axes") {
            None => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|i| {
                    i.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| bad(where_, "axes is not a list of axis names"))
                })
                .collect::<Result<Vec<_>>>()?,
            Some(_) => return Err(bad(where_, "axes is not a list of axis names")),
        };
        Ok(DriverDevice {
            id: whole(map.get("id"), "device id")?,
            axes,
            buttons: match map.get("buttons") {
                None => 128,
                other => whole(other, "buttons")?,
            },
            hats: match map.get("hats") {
                None => 4,
                other => whole(other, "hats")?,
            },
        })
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), self.id.into());
        map.insert("axes".into(), self.axes.clone().into());
        map.insert("buttons".into(), self.buttons.into());
        map.insert("hats".into(), self.hats.into());
        Value::Object(map)
    }
}

fn devices_from(value: Option<&Value>, where_: &str) -> Result<Vec<DriverDevice>> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|d| DriverDevice::from_value(d, where_))
            .collect(),
        Some(_) => Err(bad(where_, "devices is not a list")),
    }
}

/// A file a job installs from (`kind` is `download` or `bundled`).
#[derive(Debug, Clone, PartialEq)]
pub struct JobFile {
    pub path: String,
    pub kind: String,
}

/// One job in `jobs.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub op: String,
    pub driver: String,
    pub files: Vec<JobFile>,
    pub devices: Vec<DriverDevice>,
}

fn driver_doc(text: &str, what: &str) -> Result<Map<String, Value>> {
    let map = parse_object(text, what)?;
    if map.get("version").and_then(Value::as_i64) != Some(DRIVER_FILE_VERSION) {
        return Err(bad(what, "no version 1"));
    }
    Ok(map)
}

/// Reads a job file; an error for a bad file (Python raises `ValueError`).
pub fn jobs_read(text: &str) -> Result<Vec<Job>> {
    let doc = driver_doc(text, "job file")?;
    let raw_jobs = doc
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("job file", "no job list"))?;
    let mut jobs = Vec::new();
    for (i, raw) in raw_jobs.iter().enumerate() {
        let n = i + 1;
        let map = raw
            .as_object()
            .ok_or_else(|| bad("job file", &format!("job {n} is not an object")))?;
        let op = map.get("op").and_then(Value::as_str).unwrap_or("");
        if !JOB_OPS.contains(&op) {
            return Err(bad("job file", &format!("job {n}: unknown op {op:?}")));
        }
        let driver = map
            .get("driver")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("job file", &format!("job {n}: unknown driver")))?;
        let files = match map.get("files") {
            None => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|f| {
                    let path = f.get("path").and_then(Value::as_str);
                    let kind = f.get("kind").and_then(Value::as_str);
                    match (path, kind) {
                        (Some(p), Some(k)) => Ok(JobFile {
                            path: p.to_string(),
                            kind: k.to_string(),
                        }),
                        _ => Err(bad("job file", &format!("job {n}: bad file entry"))),
                    }
                })
                .collect::<Result<Vec<_>>>()?,
            Some(_) => return Err(bad("job file", &format!("job {n}: files is not a list"))),
        };
        jobs.push(Job {
            op: op.to_string(),
            driver: driver.to_string(),
            files,
            devices: devices_from(map.get("devices"), "job")?,
        });
    }
    Ok(jobs)
}

/// Writes a job file.
pub fn jobs_write(jobs: &[Job]) -> String {
    let list: Vec<Value> = jobs
        .iter()
        .map(|job| {
            let mut map = Map::new();
            map.insert("op".into(), job.op.clone().into());
            map.insert("driver".into(), job.driver.clone().into());
            let files: Vec<Value> = job
                .files
                .iter()
                .map(|f| {
                    let mut m = Map::new();
                    m.insert("path".into(), f.path.clone().into());
                    m.insert("kind".into(), f.kind.clone().into());
                    Value::Object(m)
                })
                .collect();
            map.insert("files".into(), files.into());
            let devices: Vec<Value> = job.devices.iter().map(DriverDevice::to_value).collect();
            map.insert("devices".into(), devices.into());
            Value::Object(map)
        })
        .collect();
    let mut doc = Map::new();
    doc.insert("version".into(), DRIVER_FILE_VERSION.into());
    doc.insert("jobs".into(), list.into());
    driver_text(&doc)
}

/// The outcome of one job in `jobs-results.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct JobResult {
    pub state: String,
    pub message: String,
    pub restart: bool,
    pub used: String,
    pub lost: Vec<DriverDevice>,
    pub added: Vec<i64>,
}

/// Reads a results file: the results and the finished flag; `([], false)`
/// when it is bad or partial, as `drivers.read_results` does.
pub fn results_read(text: &str) -> (Vec<JobResult>, bool) {
    fn read(text: &str) -> Result<(Vec<JobResult>, bool)> {
        let doc = driver_doc(text, "results file")?;
        let items = doc
            .get("jobs")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("results file", "no jobs"))?;
        let mut results = Vec::new();
        for item in items {
            let state = item
                .get("state")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("results file", "no state"))?;
            if !RESULT_STATES.contains(&state) {
                return Err(bad("results file", "unknown state"));
            }
            let text_of = |key: &str| {
                item.get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            let added = match item.get("added") {
                None => Vec::new(),
                Some(Value::Array(ids)) => ids
                    .iter()
                    .map(|i| whole(Some(i), "added id"))
                    .collect::<Result<Vec<_>>>()?,
                Some(_) => return Err(bad("results file", "added is not a list")),
            };
            results.push(JobResult {
                state: state.to_string(),
                message: text_of("message"),
                restart: item
                    .get("restart")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                used: text_of("used"),
                lost: match item.get("lost") {
                    None => Vec::new(),
                    Some(Value::Array(items)) => items
                        .iter()
                        .map(|d| DriverDevice::from_value(d, "result"))
                        .collect::<Result<Vec<_>>>()?,
                    Some(_) => return Err(bad("results file", "lost is not a list")),
                },
                added,
            });
        }
        let finished = doc
            .get("finished")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Ok((results, finished))
    }
    read(text).unwrap_or((Vec::new(), false))
}

/// Writes a results file.
pub fn results_write(results: &[JobResult], finished: bool) -> String {
    let list: Vec<Value> = results
        .iter()
        .map(|r| {
            let mut map = Map::new();
            map.insert("state".into(), r.state.clone().into());
            map.insert("message".into(), r.message.clone().into());
            map.insert("restart".into(), r.restart.into());
            map.insert("used".into(), r.used.clone().into());
            let lost: Vec<Value> = r.lost.iter().map(DriverDevice::to_value).collect();
            map.insert("lost".into(), lost.into());
            map.insert("added".into(), r.added.clone().into());
            Value::Object(map)
        })
        .collect();
    let mut doc = Map::new();
    doc.insert("version".into(), DRIVER_FILE_VERSION.into());
    doc.insert("finished".into(), finished.into());
    doc.insert("jobs".into(), list.into());
    driver_text(&doc)
}

/// Reads `vjoy_lost.json`: the devices a vJoy update lost, sorted by id;
/// empty for a bad file (as `drivers.read_lost`).
pub fn lost_read(text: &str) -> Vec<DriverDevice> {
    let read = || -> Result<Vec<DriverDevice>> {
        let doc = driver_doc(text, "lost file")?;
        devices_from(doc.get("devices"), "lost")
    };
    let mut devices = read().unwrap_or_default();
    devices.sort_by_key(|d| d.id);
    devices
}

/// Writes `vjoy_lost.json` (devices sorted by id).
pub fn lost_write(devices: &[DriverDevice]) -> String {
    let mut sorted: Vec<&DriverDevice> = devices.iter().collect();
    sorted.sort_by_key(|d| d.id);
    let list: Vec<Value> = sorted.into_iter().map(DriverDevice::to_value).collect();
    let mut doc = Map::new();
    doc.insert("version".into(), DRIVER_FILE_VERSION.into());
    doc.insert("devices".into(), list.into());
    driver_text(&doc)
}

/// Reads `drivers/pending.json`: a non-empty object, else `None`.
pub fn pending_read(text: &str) -> Option<Map<String, Value>> {
    parse_object(text, "pending.json")
        .ok()
        .filter(|m| !m.is_empty())
}

/// Writes `drivers/pending.json`.
pub fn pending_write(data: &Map<String, Value>) -> String {
    driver_text(data)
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
const GMAP_VERSION: i64 = 1;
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
        crate::pyjson::parse(text)
            .map_err(|e| bad("pack", &format!("Its {name} couldn't be read ({e}).")))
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
    /// the reason Python shows.
    pub fn read(bytes: &[u8]) -> Result<DevicePack> {
        Self::read_with(bytes, false)
    }

    /// `device_library._read_pack` (+ `_too_new`) as the Library reads a pack: the same
    /// pack, but a gmap.json with no `format` and a missing module.json are accepted
    /// (Python reads the module as `{}`); the reasons it can't be read come from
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
        // `_too_new`: `int(head.get("version") or 1)`, 1 when it is no number.
        let version = match gmap.get("version") {
            Some(Value::Number(n)) => n
                .as_i64()
                .or_else(|| n.as_f64().map(|f| f.trunc() as i64))
                .unwrap_or(1),
            Some(Value::String(t)) => t.trim().parse().unwrap_or(1),
            _ => 1,
        };
        let version = if version == 0 { 1 } else { version };
        if version > GMAP_VERSION {
            let app = gmap.get("app").and_then(Value::as_str).unwrap_or("").trim();
            let by = if app.is_empty() {
                String::new()
            } else {
                format!(" (version {app})")
            };
            return Err(pack_reason(format!(
                "This file was made by a newer Gremlin-Platforms{by}. Update the program to import it."
            )));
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

/// Python's `UnicodeDecodeError` text for `data` as UTF-8, the way `bytes.decode` words it.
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

/// The file's name and why it wasn't written, in plain words (gripe 93).
fn save_failure_parts(path: &str, class: &str, text: &str) -> (String, &'static str) {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let name = if name.is_empty() { "The file" } else { name };
    let reason = if text.contains("WinError 32") || text.contains("used by another process") {
        "another program has the file open"
    } else if class == "PermissionError" {
        // "Read-only" only when the file really has that attribute; any other refusal is
        // the program not being allowed to write there.
        if std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) {
            "the file is read-only"
        } else {
            "the program isn't allowed to write there"
        }
    } else if class == "FileNotFoundError" {
        "its folder isn't there"
    } else if text.contains("Errno 28") || text.contains("No space left") {
        "the disk is full"
    } else {
        "it couldn't be written"
    };
    (name.to_owned(), reason)
}

/// The box's sentence for a file that was not written (gripe 93): "name.xml wasn't saved:
/// the file is read-only. Your changes are still open." The file's own name and the reason
/// in plain words; `class` and `text` are Python's error class and text, which the caller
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

/// The deepest nesting a document of a device file may have. Python's reader goes to 2998
/// levels, but everything that walks the document after it (describe, import) goes one stack
/// frame deeper for each, so a hostile file could end the program (A2-14). A module or wires
/// file is a few levels deep.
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

/// Why `device_library._read_pack` can't read `bytes` as a device file, in its own words
/// (`None`: it can). Python's order: the zip opens, the size, `gmap.json`, then each part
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
    // `_json_part`: the document, or the text of what went wrong with it.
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
/// (`history_profile.pack_text`). The bytes differ from Python's zlib but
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
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;
    use crate::fingerprint::{
        background_key, history_picture_name, library_device_key, profile_recovery_key,
        stored_guid_key,
    };

    macro_rules! sample {
        ($rel:literal) => {
            include_str!(concat!(
                "../../../../test/golden_files/stores/samples/",
                $rel
            ))
        };
    }

    const GUID: &str = "{6C3D1E20-1111-2222-3333-444455556666}";
    const STICK: &str = "Stick Größe 日本";
    const PNG_HEX: &str = "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360f8cfc0f01f0005000201a5f645400000000049454e44ae426082";

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    fn assert_same(a: &Value, b: &Value) {
        assert_eq!(same_json(a, b), Vec::<String>::new());
    }

    // -- same_json, the port of compare.py --

    #[test]
    fn same_json_follows_compare_py() {
        assert!(same_json(
            &json!({"a": 1, "b": [1, 2]}),
            &json!({"b": [1, 2], "a": 1.0})
        )
        .is_empty());
        assert!(same_json(&value("1"), &value("1.0")).is_empty());
        assert!(same_json(&value("1e16"), &value("10000000000000000")).is_empty());
        assert!(!same_json(&json!(true), &json!(1)).is_empty());
        assert!(!same_json(&json!(null), &json!(0)).is_empty());
        assert!(!same_json(&json!("1"), &json!(1)).is_empty());
        assert!(!same_json(&json!([1, 2]), &json!([2, 1])).is_empty());
        let diffs = same_json(&json!({"a": 1, "b": 2}), &json!({"b": 2, "c": 3}));
        assert_eq!(
            diffs,
            vec!["$.a: only in the first", "$.c: only in the second"]
        );
        let long: Vec<Value> = (0..200)
            .collect::<Vec<i32>>()
            .into_iter()
            .map(Value::from)
            .collect();
        let other: Vec<Value> = (1..201)
            .collect::<Vec<i32>>()
            .into_iter()
            .map(Value::from)
            .collect();
        assert_eq!(
            same_json(&Value::Array(long), &Value::Array(other)).len(),
            MAX_DIFFS
        );
    }

    // -- settings --

    #[test]
    fn settings_round_trip_and_values() {
        let sample = sample!("configuration.json");
        let cfg = ConfigFile::read(sample).unwrap();
        let g = |name: &str| cfg.get("global", "general", name).unwrap();
        assert_eq!(g("count").as_int(), Some(42));
        assert_eq!(g("ratio").as_float(), Some(1e-05));
        assert_eq!(g("big").as_float(), Some(1e16));
        assert_eq!(g("whole").as_float(), Some(1.0));
        assert_eq!(g("on").as_bool(), Some(true));
        assert_eq!(g("off").as_bool(), Some(false));
        assert!(g("off").expose);
        assert_eq!(g("title").value, "Größe 日本 \"q\"");
        assert_eq!(g("hat").value, "north-east");
        assert_eq!(g("big").properties["max"], json!(1e17));
        let placed = cfg.get("display", "window", "placement").unwrap();
        assert_eq!(
            value(&placed.value),
            json!({"screen": "DISPLAY1", "x": 10, "y": 20})
        );
        let again = ConfigFile::read(&cfg.write()).unwrap();
        assert_same(&value(sample), &again.to_value());
    }

    #[test]
    fn settings_value_forms_are_python_str_forms() {
        assert_eq!(python_float_text(1e-05), "1e-05");
        assert_eq!(python_float_text(1e16), "1e+16");
        assert_eq!(python_float_text(1.0), "1.0");
        assert_eq!(
            python_float_text(0.30000000000000004),
            "0.30000000000000004"
        );
        assert_eq!(python_float_text(f64::INFINITY), "inf");
        assert_eq!(python_bool_text(true), "True");
        let cfg = ConfigFile::read(sample!("configuration.json")).unwrap();
        for (name, f) in [("ratio", 1e-05), ("big", 1e16), ("whole", 1.0)] {
            assert_eq!(
                cfg.get("global", "general", name).unwrap().value,
                python_float_text(f)
            );
        }
    }

    #[test]
    fn settings_unknown_fields_and_new_settings_survive() {
        let text = r#"{"a":{"b":{"x":{"data_type":"int","expose":false,"properties":{},"value":"1","note":"hi"}}},"other":5}"#;
        let mut cfg = ConfigFile::read(text).unwrap();
        let mut s = cfg.get("a", "b", "x").unwrap();
        assert_eq!(s.extra["note"], json!("hi"));
        s.value = "2".into();
        cfg.set("a", "b", "x", &s);
        cfg.set("n", "g", "y", &s);
        let again = ConfigFile::read(&cfg.write()).unwrap();
        assert_eq!(again.get("a", "b", "x").unwrap().extra["note"], json!("hi"));
        assert_eq!(again.get("n", "g", "y").unwrap().as_int(), Some(2));
        assert_eq!(again.to_value()["other"], json!(5));
        assert!(ConfigFile::read("[1]").is_err());
    }

    // -- module files --

    #[test]
    fn module_files_round_trip_in_order() {
        for sample in [
            sample!("modules/stick/module.json"),
            sample!("modules/osc/module.json"),
        ] {
            let module = ModuleFile::read(sample).unwrap();
            let text = module.write();
            let again = ModuleFile::read(&text).unwrap();
            assert_same(&value(sample), &Value::Object(again.doc.clone()));
            let keys: Vec<&String> = again.doc.keys().collect();
            let want: Vec<&String> = module.doc.keys().collect();
            assert_eq!(keys, want, "insertion order is kept");
            assert_eq!(again.kind(), Some("control.hardware"));
        }
    }

    #[test]
    fn module_file_values() {
        let module = ModuleFile::read(sample!("modules/stick/module.json")).unwrap();
        assert_eq!(module.device(), Some(STICK));
        assert_eq!(
            module.doc["calibration"],
            json!({"1": [0, 100.5, 1e-05, 1e16]})
        );
        assert_eq!(
            module.doc["flags"],
            json!({"on": true, "off": false, "none": null})
        );
        assert_eq!(module.doc["claim"]["friendly"]["btn:2"], json!("Größe"));
        assert_eq!(module.nodes().map(Vec::len), Some(2));
        let osc = ModuleFile::read(sample!("modules/osc/module.json")).unwrap();
        let server = osc.server().unwrap();
        assert_eq!(server["port"], json!(9001));
        assert_eq!(server["allow_senders"], json!(["10.0.0.0/8"]));
        let ident = DeviceIdentity::read(sample!("modules/stick/device.json")).unwrap();
        assert_eq!(
            ident,
            DeviceIdentity {
                format: 1,
                id: "6C3D1E20111122223333444455556666".into(),
                name: STICK.into()
            }
        );
        assert_same(
            &value(sample!("modules/stick/device.json")),
            &value(&ident.write()),
        );
        assert_eq!(stored_guid_key(GUID), ident.id);
        assert!(ModuleFile::read("not json").is_err());
    }

    #[test]
    fn module_unknown_fields_survive() {
        let mut module = ModuleFile::read(sample!("modules/stick/module.json")).unwrap();
        module.doc.insert("futureField".into(), json!({"x": [1]}));
        let again = ModuleFile::read(&module.write()).unwrap();
        assert_eq!(again.doc["futureField"], json!({"x": [1]}));
    }

    // -- History --

    #[test]
    fn history_lines_round_trip() {
        for text in [
            sample!("history/modules.jsonl"),
            sample!("history/profile.jsonl"),
            sample!("history/settings.jsonl"),
        ] {
            let entries = history_parse(text);
            assert_eq!(entries.len(), 1);
            let written: String = entries.iter().map(history_line).collect();
            let want: Vec<Value> = text.lines().map(value).collect();
            let got: Vec<Value> = written.lines().map(value).collect();
            assert_same(&Value::Array(want), &Value::Array(got));
            assert!(written.ends_with('\n') && written.matches('\n').count() == 1);
        }
        let raw = history_line(&history_parse(sample!("history/modules.jsonl"))[0]);
        assert!(raw.contains("Größe 日本") && !raw.contains("\\u00f6"));
    }

    #[test]
    fn history_damaged_lines_are_skipped() {
        let good = sample!("history/settings.jsonl").trim_end().to_string();
        let text = format!(
            "{good}\n\n{{\"id\": \"a\", \"at\": 1e12}}\n{{\"id\": 5}}\n[1]\n{{\"id\": \"b\", \"subject\": 3}}\n{{cut\n{{\"id\": \"g\", \"kind\": \"group\", \"before\": [{{\"subject\": 1}}]}}\n{{\"id\": \"ok\", \"at\": null, \"subject\": null, \"later\": 1}}\n"
        );
        let entries = history_parse(&text);
        let ids: Vec<&str> = entries.iter().filter_map(|e| e["id"].as_str()).collect();
        assert_eq!(ids, vec!["00000000000000000000000000000003", "ok"]);
        assert_eq!(entries[1]["later"], json!(1));
        let deep = format!(
            "{{\"id\": \"d\", \"x\": {}1{}}}",
            "[".repeat(70),
            "]".repeat(70)
        );
        assert!(history_parse(&deep).is_empty());
    }

    #[test]
    fn history_picture_name_matches_sample() {
        let png = hex::decode(PNG_HEX).unwrap();
        let fp = value(sample!("fingerprints.json"));
        assert_eq!(
            history_picture_name(&png, "Photo.PNG"),
            fp["history_picture_name"].as_str().unwrap()
        );
        let entry = &history_parse(sample!("history/modules.jsonl"))[0];
        assert_eq!(entry["after"]["file"], fp["history_picture_name"]);
    }

    // -- Device Library --

    #[test]
    fn library_round_trips_and_key_matches() {
        let sample = sample!("library/library.json");
        let lib = LibraryFile::read(sample).unwrap();
        assert_eq!(lib.format(), Some(1));
        assert_eq!(lib.device_keys(), vec!["dev-6d30b8b5"]);
        let origins: Vec<&str> = lib
            .setups("dev-6d30b8b5")
            .iter()
            .filter_map(|s| s["origin"].as_str())
            .collect();
        assert_eq!(origins, vec!["user", "autosave"]);
        assert_same(&value(sample), &value(&lib.write()));
        let fp = value(sample!("fingerprints.json"));
        let device = &lib.devices()[0];
        let key = device["key"].as_str().unwrap();
        assert_eq!(key, fp["library_key_by_guid"].as_str().unwrap());
        assert_eq!(
            library_device_key(
                device["name"].as_str().unwrap(),
                device["guid"].as_str().unwrap()
            ),
            key
        );
        assert_eq!(
            library_device_key("  Some   Stick ", ""),
            fp["library_key_by_name"].as_str().unwrap()
        );
    }

    #[test]
    fn library_unknown_fields_survive() {
        let mut lib = LibraryFile::read(sample!("library/library.json")).unwrap();
        lib.doc.insert("future".into(), json!(true));
        assert_eq!(
            LibraryFile::read(&lib.write()).unwrap().doc["future"],
            json!(true)
        );
    }

    #[test]
    fn library_index_round_trips() {
        let sample = sample!("library/index.json");
        let index = library_index_read(sample).unwrap();
        assert_eq!(index.len(), 2);
        assert_eq!(index[0].0, "setup1.gmap.members.json");
        assert_same(&value(sample), &value(&library_index_write(&index)));
    }

    #[test]
    fn pack_member_lists_name_the_files() {
        // Zip reading is not in core; the sample lists what a pack holds.
        for (sample, exact) in [
            (sample!("library/setup1.gmap.members.json"), true),
            (sample!("library/setup2.gmap.members.json"), false),
        ] {
            let members = value(sample);
            let names: Vec<&str> = members
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            for want in ["gmap.json", "module.json", "pictures/photo.png"] {
                assert!(names.contains(&want), "{want}");
            }
            assert_eq!(names.contains(&"exact/module.json"), exact);
            let head = value(members["gmap.json"].as_str().unwrap());
            assert_eq!(head["format"], json!("gremlin-device"));
            assert_eq!(head["id"], json!("6C3D1E20111122223333444455556666"));
            let module = ModuleFile::read(members["module.json"].as_str().unwrap()).unwrap();
            assert_eq!(module.device(), Some(STICK));
            assert_eq!(
                hex::decode(members["pictures/photo.png"]["hex"].as_str().unwrap()).unwrap(),
                hex::decode(PNG_HEX).unwrap()
            );
        }
    }

    #[test]
    fn background_key_from_module_matches_sample() {
        let module = ModuleFile::read(sample!("modules/stick/module.json")).unwrap();
        let png = hex::decode(PNG_HEX).unwrap();
        let nodes: Vec<Value> = module
            .nodes()
            .unwrap()
            .iter()
            .filter(|n| n["plane"] == json!("background"))
            .cloned()
            .collect();
        let sizes = BTreeMap::from([("pictures/photo.png".to_string(), png.len() as i64)]);
        assert_eq!(
            background_key(1, &Value::Array(nodes), &sizes),
            value(sample!("fingerprints.json"))["background_key"]
                .as_str()
                .unwrap()
        );
    }

    // -- recovery, endpoint --

    #[test]
    fn recovery_copy_round_trips_and_name_matches() {
        let sample = sample!("recovery/profile-my_profile-b7082928bd7ebe14.json");
        let copy = RecoveryCopy::read(sample).unwrap();
        assert_eq!(copy.saved_at, "2026-12-11T10:30:00");
        assert!(copy.xml.contains("Größe 日本"));
        let text = copy.write();
        assert_eq!(RecoveryCopy::read(&text).unwrap(), copy);
        assert!(text.find("\"path\"") < text.find("\"savedAt\""));
        assert_same(&value(sample), &value(&text));
        let fp = value(sample!("fingerprints.json"));
        let key = profile_recovery_key(&copy.path, "C:\\Windows");
        assert_eq!(format!("{key}.json"), fp["recovery_name"].as_str().unwrap());
    }

    #[test]
    fn endpoint_round_trips() {
        let sample = sample!("api/endpoint.json");
        let ep = Endpoint::read(sample).unwrap();
        assert_eq!(ep.address, "\\\\.\\pipe\\gremlin-golden");
        assert_eq!((ep.version, ep.pid), (2, 4242));
        assert_eq!(ep.key_bytes().unwrap(), (0u8..16).collect::<Vec<_>>());
        let text = ep.write();
        assert_same(&value(sample), &value(&text));
        let order: Vec<String> = value(&text).as_object().unwrap().keys().cloned().collect();
        assert_eq!(order, ["address", "key", "version", "pid"]);
        assert!(Endpoint::read("{}").is_err());
    }

    // -- driver files --

    #[test]
    fn driver_jobs_round_trip() {
        let sample = sample!("drivers/jobs.json");
        let jobs = jobs_read(sample).unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].op, "vjoy_setup");
        assert_eq!(jobs[0].devices[0].id, 1);
        assert_eq!(jobs[0].files[0].kind, "bundled");
        assert_eq!(jobs[1].driver, "hidhide");
        assert_same(&value(sample), &value(&jobs_write(&jobs)));
        assert!(jobs_read(r#"{"version": 2, "jobs": []}"#).is_err());
        assert!(jobs_read(r#"{"version": 1, "jobs": [{"op": "x", "driver": "vjoy"}]}"#).is_err());
        assert!(jobs_read(r#"{"version": 1, "jobs": [{"op": "install", "driver": "v", "devices": [{"id": true}]}]}"#).is_err());
    }

    #[test]
    fn driver_results_round_trip() {
        let sample = sample!("drivers/jobs-results.json");
        let (results, finished) = results_read(sample);
        assert!(finished);
        assert_eq!(
            results.iter().map(|r| r.state.as_str()).collect::<Vec<_>>(),
            ["done", "failed"]
        );
        assert!(results[0].restart);
        assert_eq!(results[0].added, vec![1]);
        assert_eq!(results[1].message, "Größe");
        assert_same(&value(sample), &value(&results_write(&results, finished)));
        assert_eq!(
            results_read(r#"{"version": 1, "jobs": [{"state": "bogus"}]}"#),
            (vec![], false)
        );
        assert_eq!(results_read("nonsense"), (vec![], false));
    }

    #[test]
    fn driver_lost_and_pending_round_trip() {
        let sample = sample!("drivers/vjoy_lost.json");
        let lost = lost_read(sample);
        assert_eq!(lost.iter().map(|d| d.id).collect::<Vec<_>>(), vec![1]);
        assert_eq!(lost[0].axes, ["x", "y", "z"]);
        assert_same(&value(sample), &value(&lost_write(&lost)));
        assert!(lost_read("{}").is_empty());
        let sample = sample!("drivers/pending.json");
        let pending = pending_read(sample).unwrap();
        assert_eq!(pending["step"], json!(2));
        assert_same(&value(sample), &value(&pending_write(&pending)));
        assert!(pending_read("{}").is_none());
    }

    // -- device journal --

    #[test]
    fn device_journal_round_trips() {
        let sample = sample!("devices.json");
        let journal = DeviceJournal::read(sample).unwrap();
        assert_eq!(
            journal.state("HID\\VID_1234&PID_5678\\7&1"),
            Some("disabled")
        );
        let text = journal.write();
        assert!(text.contains("Größe"));
        assert_same(&value(sample), &value(&text));
        let mut kept = DeviceJournal::read(
            r#"{"a":{"name":"n","state":"s","time":"t","result":"r","more":1}}"#,
        )
        .unwrap();
        kept.entries[0].1.state = "enabled".into();
        let again = DeviceJournal::read(&kept.write()).unwrap();
        assert_eq!(again.entries[0].1.extra["more"], json!(1));
        assert_eq!(again.state("a"), Some("enabled"));
    }
    #[test]
    fn golden_packs_read_to_their_member_lists() {
        for (pack, list) in [
            (
                &include_bytes!(concat!(
                    "../../../../test/golden_files/stores/samples/",
                    "library/setup1.gmap"
                ))[..],
                sample!("library/setup1.gmap.members.json"),
            ),
            (
                &include_bytes!(concat!(
                    "../../../../test/golden_files/stores/samples/",
                    "library/setup2.gmap"
                ))[..],
                sample!("library/setup2.gmap.members.json"),
            ),
        ] {
            let want = value(list);
            let got = PackMembers::read(pack).unwrap();
            let want = want.as_object().unwrap();
            assert_eq!(got.names().len(), want.len());
            for (name, expect) in want {
                let bytes = got.get(name).unwrap_or_else(|| panic!("{name}"));
                match expect {
                    Value::String(text) => assert_eq!(bytes, text.as_bytes(), "{name}"),
                    other => assert_eq!(hex::encode(bytes), other["hex"].as_str().unwrap()),
                }
            }
            let read = DevicePack::read(pack).unwrap();
            assert_eq!(read.gmap["format"], json!("gremlin-device"));
            assert_eq!(read.pictures["photo.png"], hex::decode(PNG_HEX).unwrap());
            assert!(read.module.unwrap().is_object());
        }
    }

    #[test]
    fn written_pack_reads_back_the_same() {
        let pack = PackMembers {
            members: vec![
                (
                    "gmap.json".into(),
                    br#"{"format":"gremlin-device","version":1,"parts":["folder"]}"#.to_vec(),
                ),
                (
                    "module.json".into(),
                    b"{\"kind\":\"control.hardware\"}".to_vec(),
                ),
                ("pictures/a.png".into(), vec![0, 1, 2, 255, 0, 1, 2, 255]),
                ("bindings/outputs/x.json".into(), b"{}".to_vec()),
                ("bindings/outputs/x/pictures/b.png".into(), vec![9, 9]),
                ("bindings/outputs/y/pictures/c.png".into(), vec![1]),
            ],
        };
        let bytes = pack.write().unwrap();
        assert_eq!(PackMembers::read(&bytes).unwrap(), pack);
        let read = DevicePack::read(&bytes).unwrap();
        assert_eq!(read.pictures.len(), 1);
        assert_eq!(read.output_pictures.len(), 1);
        assert_eq!(read.output_pictures["x"]["b.png"], vec![9, 9]);
        assert_eq!(read.bytes, bytes.len());
    }

    #[test]
    fn pack_safe_member_matches_python() {
        assert_eq!(pack_safe_member("pictures/a.png"), "a.png");
        for bad_name in [
            "pictures/",
            "pictures/..",
            "pictures/.",
            "pictures/a/b",
            "pictures\\a",
            "pictures/a\\b",
            "other/a.png",
            "pictures/dir/",
        ] {
            assert_eq!(pack_safe_member(bad_name), "", "{bad_name}");
        }
    }

    #[test]
    fn pack_refusals_use_python_texts() {
        let msg = |members: Vec<(&str, &str)>| {
            let pack = PackMembers {
                members: members
                    .into_iter()
                    .map(|(n, d)| (n.to_string(), d.as_bytes().to_vec()))
                    .collect(),
            };
            DevicePack::read(&pack.write().unwrap())
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            PackMembers::read(b"nope").unwrap_err().to_string(),
            "pack: Not a valid zip."
        );
        assert_eq!(
            DevicePack::read(b"nope").unwrap_err().to_string(),
            "This isn't a device file."
        );
        assert_eq!(msg(vec![("x", "")]), "This isn't a device file.");
        assert_eq!(
            msg(vec![("gmap.json", r#"{"format":"x"}"#)]),
            "This isn't a device file."
        );
        assert_eq!(
            msg(vec![("gmap.json", r#"{"format":"gremlin-device","version":2,"app":"9.9"}"#)]),
            "This file was made by a newer Gremlin-Platforms (version 9.9). Update the program to import it."
        );
        assert_eq!(
            msg(vec![("gmap.json", r#"{"format":"gremlin-device"}"#)]),
            "This file can't be read. Check that it's the right file and try again."
        );
        assert_eq!(
            msg(vec![
                ("gmap.json", r#"{"format":"gremlin-device"}"#),
                ("module.json", "[]")
            ]),
            "This file can't be read. Check that it's the right file and try again."
        );
    }

    #[test]
    fn pack_too_big_is_refused_before_reading() {
        let big = vec![0u8; 65 * 1024 * 1024];
        let bytes = PackMembers {
            members: vec![("a".into(), big)],
        }
        .write()
        .unwrap();
        assert!(bytes.len() < 1024 * 1024);
        let err = PackMembers::read(&bytes).unwrap_err().to_string();
        assert!(
            err.contains("unpacks to 65 MB and the most is 64 MB"),
            "{err}"
        );
    }

    #[test]
    fn history_snapshot_golden_and_round_trip() {
        let entry = history_parse(sample!("history/profile.jsonl"));
        let before = entry[0]["before"].as_str().unwrap();
        let after = entry[0]["after"].as_str().unwrap();
        let text = history_unpack_text(before).unwrap().unwrap();
        assert!(text.starts_with('<'), "{text}");
        assert_ne!(history_unpack_text(after).unwrap().unwrap(), text);
        for t in [text.as_str(), "", "größe 日本 ".repeat(500).as_str()] {
            assert_eq!(
                history_unpack_text(&history_pack_text(t)).unwrap().unwrap(),
                t
            );
        }
        assert_eq!(history_unpack_text("").unwrap(), None);
        assert!(history_unpack_text("!!!").is_err());
        assert!(history_unpack_text("AAAA").is_err());
    }
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn readers_hold_python_values_and_use_python_error_text() {
        let doc = parse(
            r#"{"a": NaN, "b": 123456789012345678901234567890, "c": "\ud800"}"#,
            "x",
        )
        .unwrap();
        assert!(doc.get("a").is_some());
        let err = parse("{\"a\": ", "file").unwrap_err().to_string();
        assert!(
            err.contains("Expecting value: line 1 column 7 (char 6)"),
            "{err}"
        );
        // A history line holding NaN is a sound entry for Python.
        let lines = format!("{}\n", r#"{"id": "x", "v": NaN}"#);
        let _ = history_parse(&lines);
        assert!(crate::pyjson::parse(r#"{"v": NaN}"#).is_ok());
    }
}

#[cfg(test)]
mod pack_bytes_tests {
    use super::*;

    const PACKS: &str = include_str!("../../../../test/golden_files/pack_backend_expected.json");

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len() / 2)
            .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    }

    /// The date and time of a pack's first entry, as the zip header holds them.
    fn first_stamp(pack: &[u8]) -> zip::DateTime {
        let time = u16::from_le_bytes([pack[10], pack[11]]);
        let date = u16::from_le_bytes([pack[12], pack[13]]);
        zip::DateTime::try_from_msdos(date, time).unwrap()
    }

    /// J2W8-PACK-SIZE and RUST-GTEMPLATE-WIRE: writing the members of the packs Python's
    /// `ZipFile.writestr` made, with the stamp Python wrote, gives Python's bytes (the
    /// C zlib deflate, header fields, `external_attr`, central directory).
    #[test]
    fn writing_a_pythons_pack_again_gives_its_bytes() {
        let golden: Value = serde_json::from_str(PACKS).unwrap();
        let packs = golden["packs"].as_object().unwrap();
        assert!(packs.len() >= 3);
        for (name, hex) in packs {
            let pack = unhex(hex.as_str().unwrap());
            let members = PackMembers::read(&pack).unwrap();
            let again = members.write_at(first_stamp(&pack)).unwrap();
            assert_eq!(again, pack, "pack {name}");
        }
    }

    /// `write` stamps the call time (the local time of now), not 1980.
    #[test]
    fn write_stamps_the_call_time() {
        let members = PackMembers {
            members: vec![("a.json".to_owned(), b"{}".to_vec())],
        };
        let now = zip::DateTime::default();
        let bytes = members.write().unwrap();
        let stamp = first_stamp(&bytes);
        assert_ne!(stamp, now);
        assert!(stamp.year() >= 2026);
    }
}

#[cfg(test)]
mod plain_save_failure_tests {
    use super::plain_save_failure;

    /// Gripe 93: the file's name and the reason, each time. Fails on the old code: there was
    /// no such sentence, the box said "Not written. It is still only on this screen."
    #[test]
    fn a_failed_save_names_the_file_and_the_reason() {
        let dir = std::env::temp_dir().join(format!("gg4e2-ro-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("race.xml");
        std::fs::write(&file, "x").unwrap();
        let mut perms = std::fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&file, perms.clone()).unwrap();
        let ro = plain_save_failure(
            &file.to_string_lossy(),
            "PermissionError",
            "[Errno 13] Permission denied",
        );
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&file, perms).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            ro,
            "race.xml wasn't saved: the file is read-only. Your changes are still open."
        );
        // Refused, but the file isn't read-only (or isn't there): not the read-only wording.
        let refused = plain_save_failure("C:\\Profiles\\race.xml", "PermissionError", "[Errno 13]");
        assert_eq!(
            refused,
            "race.xml wasn't saved: the program isn't allowed to write there. Your changes are still open."
        );
        let gone = plain_save_failure("D:/x/a.xml", "FileNotFoundError", "[Errno 2] No such file");
        assert_eq!(
            gone,
            "a.xml wasn't saved: its folder isn't there. Your changes are still open."
        );
        let open = plain_save_failure(
            "a.xml",
            "PermissionError",
            "[WinError 32] The process cannot access the file because it is being used by another process",
        );
        assert!(open.starts_with("a.xml wasn't saved: another program has the file open."));
        let full = plain_save_failure("a.xml", "OSError", "[Errno 28] No space left on device");
        assert!(full.contains("the disk is full"));
        assert!(!ro.contains("Errno"));
    }
}

#[cfg(test)]
mod save_notice_belongs_to_its_save_tests {
    use super::{last_write_failure_notice, plain_save_failure_closed};
    use crate::clock::SystemClock;
    use crate::module_file_io::{begin_save, write_bytes, write_bytes_unnoted};

    fn blocked(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("gg4x2-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "x").unwrap();
        // A file where the folder should be: any write below it fails.
        (dir, blocker.join("inner.xml"))
    }

    /// Gripe 93: the notice belongs to the save. Fails on the old code: `begin_save` and
    /// `write_bytes_unnoted` did not exist; a failed History write replaced the file named, and
    /// a save that failed without writing showed the older save's file.
    #[test]
    fn a_save_that_does_not_write_shows_no_older_file_and_history_does_not_replace_it() {
        let (dir, target) = blocked("notice");
        let (dir2, other) = blocked("history");
        let clock = SystemClock;
        assert!(write_bytes(&target, b"a", &clock).is_err());
        assert!(last_write_failure_notice().starts_with("inner.xml wasn't saved: "));

        // History's own write fails on another file: the notice still names the save's file.
        assert!(write_bytes_unnoted(&other, b"b", &clock).is_err());
        assert!(last_write_failure_notice().starts_with("inner.xml wasn't saved: "));

        // The next save starts and fails without writing: no file from before is named.
        begin_save();
        assert!(last_write_failure_notice()
            .starts_with("The file couldn't be written, so nothing was saved."));
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(dir2);
    }

    #[test]
    fn the_closed_wording_leaves_out_the_open_changes_sentence() {
        let text = plain_save_failure_closed("C:/x/configuration.json", "OSError", "disk");
        assert_eq!(
            text,
            "configuration.json wasn't saved: it couldn't be written."
        );
    }
}

#[cfg(test)]
#[path = "stores_limits_tests.rs"]
mod stores_limits_tests;
