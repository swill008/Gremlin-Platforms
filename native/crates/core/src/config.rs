// SPDX-License-Identifier: GPL-3.0-only

//! The settings (Python `gremlin.config.Configuration`): a registry of options with types and
//! defaults, read and written as `configuration.json`, and the start-up purge of options nobody
//! registered. The file keeps the Python meaning: `section -> group -> name -> {data_type,
//! expose, properties, value}`, scalar values as Python `str()` text (`"42"`, `"True"`,
//! `"1e-05"`), lists and dicts as JSON. Layout is the same as Python's (sorted keys, four-space
//! indent, ASCII escapes) except that lines end with LF.
//!
//! What stays with the layers above (Python `use()` hooks): the deferred one-second save (this
//! module only says [`Config::is_dirty`] and writes in [`Config::save_if_dirty`]), the activity
//! trace and the History record. The two notices the user is told once (a damaged file, a failed
//! write) are handed over by [`Config::take_notices`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Number, Value as Json};
use time::format_description::FormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

use crate::clock::Clock;
use crate::error::{GremlinError, Result};
use crate::profile_xml::{parse_py_float, py_bool, py_float};
use crate::sync::lock;

/// A setting's key: section, group, name.
pub type Key = (String, String, String);

/// Python `PropertyType`, with the names the settings file uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyType {
    String,
    Int,
    Float,
    Bool,
    AxisValue,
    IntRange,
    FloatRange,
    AxisRange,
    InputType,
    KeyboardKey,
    MouseInput,
    Uuid,
    AxisMode,
    HatDirection,
    List,
    Selection,
    ActivationMode,
    Point2D,
    ScriptVariableType,
    Path,
    Dict,
}

const TYPE_NAMES: [(PropertyType, &str); 21] = [
    (PropertyType::String, "string"),
    (PropertyType::Int, "int"),
    (PropertyType::Float, "float"),
    (PropertyType::Bool, "bool"),
    (PropertyType::AxisValue, "axis_value"),
    (PropertyType::IntRange, "int_range"),
    (PropertyType::FloatRange, "float_range"),
    (PropertyType::AxisRange, "axis_range"),
    (PropertyType::InputType, "input_type"),
    (PropertyType::KeyboardKey, "keyboard_key"),
    (PropertyType::MouseInput, "mouse_input"),
    (PropertyType::Uuid, "uuid"),
    (PropertyType::AxisMode, "axis_mode"),
    (PropertyType::HatDirection, "hat_direction"),
    (PropertyType::List, "list"),
    (PropertyType::Selection, "selection"),
    (PropertyType::ActivationMode, "activation-mode"),
    (PropertyType::Point2D, "point2d"),
    (PropertyType::ScriptVariableType, "plugin_variable_type"),
    (PropertyType::Path, "path"),
    (PropertyType::Dict, "dict"),
];

impl PropertyType {
    /// The name in the settings file (Python `PropertyType.to_string`).
    pub fn name(self) -> &'static str {
        TYPE_NAMES
            .iter()
            .find(|(t, _)| *t == self)
            .map_or("", |(_, n)| n)
    }

    /// Python `PropertyType.to_enum` (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_lowercase();
        TYPE_NAMES
            .iter()
            .find(|(_, n)| *n == lower)
            .map(|(t, _)| *t)
    }

    /// Types an option can be registered with (Python `_required_properties`).
    fn registrable(self) -> bool {
        matches!(
            self,
            Self::Bool
                | Self::Int
                | Self::Float
                | Self::List
                | Self::String
                | Self::Selection
                | Self::HatDirection
                | Self::Path
                | Self::Dict
        )
    }

    /// Kept in the file as text (Python `util._property_to_string`) rather than raw JSON.
    fn is_text_form(self) -> bool {
        matches!(
            self,
            Self::String
                | Self::Int
                | Self::Float
                | Self::Bool
                | Self::InputType
                | Self::AxisMode
                | Self::HatDirection
                | Self::Uuid
                | Self::Selection
                | Self::ActivationMode
                | Self::Point2D
                | Self::Path
        )
    }
}

/// Python `HatDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HatDirection {
    Center,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

const HAT_NAMES: [(HatDirection, &str); 9] = [
    (HatDirection::Center, "center"),
    (HatDirection::North, "north"),
    (HatDirection::NorthEast, "north-east"),
    (HatDirection::East, "east"),
    (HatDirection::SouthEast, "south-east"),
    (HatDirection::South, "south"),
    (HatDirection::SouthWest, "south-west"),
    (HatDirection::West, "west"),
    (HatDirection::NorthWest, "north-west"),
];

impl HatDirection {
    pub fn name(self) -> &'static str {
        HAT_NAMES
            .iter()
            .find(|(d, _)| *d == self)
            .map_or("", |(_, n)| n)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_lowercase();
        HAT_NAMES.iter().find(|(_, n)| *n == lower).map(|(d, _)| *d)
    }
}

/// A setting's value. `Text` holds String, Selection, Path and the other text-form types;
/// `Json` holds List, Dict and the types the file keeps raw.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Hat(HatDirection),
    Json(Json),
}

impl Value {
    fn fits(&self, data_type: PropertyType) -> bool {
        use PropertyType as T;
        match (self, data_type) {
            (Self::Int(_), T::Int)
            | (Self::Float(_), T::Float)
            | (Self::Bool(_), T::Bool)
            | (Self::Hat(_), T::HatDirection) => true,
            (Self::Text(_), t) => matches!(
                t,
                T::String
                    | T::Selection
                    | T::Path
                    | T::InputType
                    | T::AxisMode
                    | T::ActivationMode
                    | T::Uuid
                    | T::Point2D
            ),
            (Self::Json(j), T::List) => j.is_array(),
            (Self::Json(j), T::Dict) => j.is_object(),
            (Self::Json(_), t) => !t.is_text_form(),
            _ => false,
        }
    }

    /// The value as the file stores it.
    fn to_json(&self) -> Json {
        match self {
            Self::Text(s) => Json::String(s.clone()),
            Self::Int(i) => Json::String(i.to_string()),
            Self::Float(f) => Json::String(py_float(*f)),
            Self::Bool(b) => Json::String(py_bool(*b).to_owned()),
            Self::Hat(h) => Json::String(h.name().to_owned()),
            Self::Json(j) => j.clone(),
        }
    }
}

/// One setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub value: Value,
    pub data_type: PropertyType,
    pub description: String,
    pub properties: Map<String, Json>,
    pub expose: bool,
    /// Set by `register`; `purge_unused` removes entries that never got it.
    pub registered: bool,
}

/// Something the user is told once (the layer above shows it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub message: String,
}

struct Inner {
    data: BTreeMap<Key, Entry>,
    last_reload: Option<Duration>,
    dirty: bool,
    damaged_copy: String,
    write_failure_told: bool,
    notices: Vec<Notice>,
}

/// The settings, loaded from and saved to one file.
pub struct Config {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    inner: Mutex<Inner>,
}

const RELOAD_SKIP: Duration = Duration::from_secs(1);
const VERSION_KEY: (&str, &str, &str) = ("global", "internal", "settings-version");

fn err(message: impl Into<String>) -> GremlinError {
    GremlinError::Gremlin(message.into())
}

fn key_text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

impl Config {
    /// Loads `path` (no file or an empty one: no settings).
    pub fn open(path: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> Self {
        let config = Self {
            path: path.into(),
            clock,
            inner: Mutex::new(Inner {
                data: BTreeMap::new(),
                last_reload: None,
                dirty: false,
                damaged_copy: String::new(),
                write_failure_told: false,
                notices: Vec::new(),
            }),
        };
        config.load();
        config
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file again, unless it was read less than a second ago (Python `load`).
    pub fn load(&self) {
        {
            let inner = lock(&self.inner);
            if let Some(at) = inner.last_reload {
                if self.clock.monotonic().saturating_sub(at) < RELOAD_SKIP {
                    return;
                }
            }
        }
        log::info!(target: "system", "Loading configuration from {}.", self.path.display());
        let json = self.read_file();
        let mut data = BTreeMap::new();
        let mut skipped: Vec<String> = Vec::new();
        for (section, sec_data) in &json {
            let Some(sec_data) = sec_data.as_object() else {
                skipped.push(section.clone());
                continue;
            };
            for (group, grp_data) in sec_data {
                let Some(grp_data) = grp_data.as_object() else {
                    skipped.push(format!("{section}/{group}"));
                    continue;
                };
                for (name, entry) in grp_data {
                    let key = (section.clone(), group.clone(), name.clone());
                    match parse_entry(entry) {
                        Ok(parsed) => {
                            data.insert(key, parsed);
                        }
                        // A bad setting falls back to its default (register).
                        Err(_) => skipped.push(format!("{section}/{group}/{name}")),
                    }
                }
            }
        }
        if !skipped.is_empty() {
            log::warn!(
                target: "system",
                "Settings with a value that could not be read use their default: {}",
                skipped.join(", ")
            );
        }
        let mut inner = lock(&self.inner);
        inner.data = data;
        inner.last_reload = Some(self.clock.monotonic());
    }

    /// The file's top-level object; an unreadable file is kept aside and gives none.
    fn read_file(&self) -> Map<String, Json> {
        if !self.path.is_file() {
            return Map::new();
        }
        let parsed = std::fs::read(&self.path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()))
            .and_then(|text| {
                if text.trim().is_empty() {
                    // An empty file holds no settings: the same as no file.
                    return Ok(Map::new());
                }
                match serde_json::from_str::<Json>(&text).map_err(|e| e.to_string())? {
                    Json::Object(map) => Ok(map),
                    _ => Err("not a settings file".to_owned()),
                }
            });
        match parsed {
            Ok(map) => map,
            Err(reason) => {
                self.keep_damaged_file(&reason);
                Map::new()
            }
        }
    }

    /// Moves an unreadable settings file aside so nothing overwrites it.
    fn keep_damaged_file(&self, reason: &str) {
        let utc = OffsetDateTime::from(self.clock.now());
        let local = UtcOffset::local_offset_at(utc).map_or(utc, |o| utc.to_offset(o));
        const STAMP: &[FormatItem<'static>] =
            format_description!("[year][month][day]-[hour][minute][second]");
        let stamp = local.format(STAMP).unwrap_or_default();
        let mut copy_name = self.path.clone().into_os_string();
        copy_name.push(format!(".bad-{stamp}"));
        let copy = PathBuf::from(copy_name);
        let kept = std::fs::rename(&self.path, &copy).is_ok();
        let copy_text = if kept {
            copy.display().to_string()
        } else {
            String::new()
        };
        lock(&self.inner).damaged_copy = if kept {
            copy_text.clone()
        } else {
            self.path.display().to_string()
        };
        let kept_text = if kept {
            format!(" The file was kept as {copy_text}.")
        } else {
            String::new()
        };
        log::error!(
            target: "system",
            "Settings file could not be read ({reason}); defaults are used.{kept_text}"
        );
    }

    /// Notices not yet handed over: a damaged file (once, when the main window is up) and the
    /// first failed write of the session.
    pub fn take_notices(&self) -> Vec<Notice> {
        let mut inner = lock(&self.inner);
        let mut notices = std::mem::take(&mut inner.notices);
        if !inner.damaged_copy.is_empty() {
            let copy = std::mem::take(&mut inner.damaged_copy);
            notices.insert(
                0,
                Notice {
                    title: "Settings Reset".to_owned(),
                    message: format!(
                        "Your settings file could not be read, so Gremlin-Platforms started \
                         with default settings. The old file was kept as:\n{copy}"
                    ),
                },
            );
        }
        notices
    }

    /// True when a change has not been written yet.
    pub fn is_dirty(&self) -> bool {
        lock(&self.inner).dirty
    }

    pub fn save_if_dirty(&self) -> Result<()> {
        if self.is_dirty() {
            self.save_now()
        } else {
            Ok(())
        }
    }

    /// Writes the file now: a temporary file, then a swap, so a crash mid-write leaves the old
    /// file. A failure is logged every time and noticed once per session.
    pub fn save_now(&self) -> Result<()> {
        let text = {
            let inner = lock(&self.inner);
            to_file_text(&inner.data)
        };
        match write_atomic(&self.path, &text) {
            Ok(()) => {
                lock(&self.inner).dirty = false;
                Ok(())
            }
            Err(e) => {
                let reason = e.to_string();
                log::error!(target: "system", "Settings could not be saved: {reason}");
                let mut inner = lock(&self.inner);
                if !inner.write_failure_told {
                    inner.write_failure_told = true;
                    inner.notices.push(Notice {
                        title: "Settings Not Saved".to_owned(),
                        message: format!("Settings could not be saved: {reason}"),
                    });
                }
                Err(GremlinError::Io {
                    context: format!("writing {}", self.path.display()),
                    source: e,
                })
            }
        }
    }

    /// Adds an option, or updates the one the file already holds (its value is kept; a changed
    /// type, properties or `expose` replace the old ones).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors Python Configuration.register"
    )]
    pub fn register(
        &self,
        section: &str,
        group: &str,
        name: &str,
        data_type: PropertyType,
        initial: Value,
        description: &str,
        properties: Map<String, Json>,
        expose: bool,
    ) -> Result<()> {
        validate_names(section, group, name)?;
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        if !data_type.registrable() {
            return Err(err(format!(
                "Attempting to register an entry with unsupported data type: {data_type:?} in {key:?}"
            )));
        }
        check_properties(data_type, &properties, &key)?;
        if !initial.fits(data_type) {
            return Err(err(format!(
                "Initial value does not fit data type {data_type:?} in entry {key:?}"
            )));
        }
        let mut inner = lock(&self.inner);
        let mut changed = false;
        if let Some(entry) = inner.data.get_mut(&key) {
            if entry.properties != properties {
                log::warn!(target: "system", "Properties for parameter '{key:?}' changed, updating");
                entry.properties = properties;
                changed = true;
            }
            if entry.data_type != data_type {
                log::warn!(
                    target: "system",
                    "Data type for parameter '{key:?}' changed, updating from '{:?}' to '{data_type:?}'",
                    entry.data_type
                );
                entry.data_type = data_type;
                if !entry.value.fits(data_type) {
                    entry.value = initial;
                }
                changed = true;
            }
            if entry.expose != expose {
                entry.expose = expose;
                changed = true;
            }
            description.clone_into(&mut entry.description);
            entry.registered = true;
        } else {
            inner.data.insert(
                key,
                Entry {
                    value: initial,
                    data_type,
                    description: description.to_owned(),
                    properties,
                    expose,
                    registered: true,
                },
            );
            changed = true;
        }
        if changed {
            inner.dirty = true;
        }
        Ok(())
    }

    /// Removes the settings no option registered (run at start, once every option is
    /// registered). Settings saved by a newer program version are kept: an older copy does not
    /// know them. Calibration settings are always kept.
    pub fn purge_unused(&self, current_version: &str) -> Result<()> {
        let stored = {
            let inner = lock(&self.inner);
            match inner.data.get(&version_key()).map(|e| &e.value) {
                Some(Value::Text(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            }
        };
        let newer = stored
            .as_deref()
            .is_some_and(|stored| is_newer(stored, current_version));
        self.register(
            VERSION_KEY.0,
            VERSION_KEY.1,
            VERSION_KEY.2,
            PropertyType::String,
            Value::Text(current_version.to_owned()),
            "The newest program version that has used these settings.",
            Map::new(),
            false,
        )?;
        if newer {
            log::info!(
                target: "system",
                "Settings were last used by version {}; settings this version ({current_version}) \
                 does not know are kept.",
                stored.unwrap_or_default()
            );
            return Ok(());
        }
        if stored.as_deref() != Some(current_version) {
            self.set(
                VERSION_KEY.0,
                VERSION_KEY.1,
                VERSION_KEY.2,
                Value::Text(current_version.to_owned()),
            )?;
        }
        let mut inner = lock(&self.inner);
        let doomed: Vec<Key> = inner
            .data
            .iter()
            .filter(|(key, entry)| !entry.registered && key.0 != "calibration")
            .map(|(key, _)| key.clone())
            .collect();
        for key in &doomed {
            // A retired setting: cleanup, not a problem.
            log::info!(target: "system", "Removed setting {}: no longer used.", key_text(key));
            inner.data.remove(key);
        }
        if !doomed.is_empty() {
            inner.dirty = true;
        }
        Ok(())
    }

    /// Sets a value of the registered type; an unchanged value is not a change.
    pub fn set(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        let mut inner = lock(&self.inner);
        let Some(entry) = inner.data.get_mut(&key) else {
            return Err(err(format!("No parameter with key '{key:?}' exists.")));
        };
        if !value.fits(entry.data_type) {
            return Err(err(format!(
                "Value has wrong data type, expected: '{:?}' got '{value:?}'",
                entry.data_type
            )));
        }
        if entry.value != value {
            entry.value = value;
            inner.dirty = true;
        }
        Ok(())
    }

    fn entry<T>(
        &self,
        section: &str,
        group: &str,
        name: &str,
        f: impl Fn(&Entry) -> T,
    ) -> Result<T> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        lock(&self.inner)
            .data
            .get(&key)
            .map(f)
            .ok_or_else(|| err(format!("No parameter with key {key:?} exists.")))
    }

    pub fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        lock(&self.inner).data.contains_key(&key)
    }

    pub fn count(&self) -> usize {
        lock(&self.inner).data.len()
    }

    pub fn value(&self, section: &str, group: &str, name: &str) -> Result<Value> {
        self.entry(section, group, name, |e| e.value.clone())
    }

    pub fn data_type(&self, section: &str, group: &str, name: &str) -> Result<PropertyType> {
        self.entry(section, group, name, |e| e.data_type)
    }

    pub fn description(&self, section: &str, group: &str, name: &str) -> Result<String> {
        self.entry(section, group, name, |e| e.description.clone())
    }

    pub fn properties(&self, section: &str, group: &str, name: &str) -> Result<Map<String, Json>> {
        self.entry(section, group, name, |e| e.properties.clone())
    }

    pub fn expose(&self, section: &str, group: &str, name: &str) -> Result<bool> {
        self.entry(section, group, name, |e| e.expose)
    }

    /// Sorted names of the entries in a group.
    pub fn entries(&self, section: &str, group: &str, only_exposed: bool) -> Vec<String> {
        lock(&self.inner)
            .data
            .iter()
            .filter(|(k, e)| k.0 == section && k.1 == group && (!only_exposed || e.expose))
            .map(|(k, _)| k.2.clone())
            .collect()
    }

    /// Sorted names of the groups of a section that have entries.
    pub fn groups(&self, section: &str, only_exposed: bool) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.inner)
            .data
            .iter()
            .filter(|(k, e)| k.0 == section && (!only_exposed || e.expose))
            .map(|(k, _)| k.1.clone())
            .collect();
        names.dedup();
        names
    }

    /// Sorted names of the sections that have groups.
    pub fn sections(&self, only_exposed: bool) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.inner)
            .data
            .iter()
            .filter(|(_, e)| !only_exposed || e.expose)
            .map(|(k, _)| k.0.clone())
            .collect();
        names.dedup();
        names
    }

    /// Registers an axis's calibration (Python `init_calibration`; the id is upper-cased).
    pub fn init_calibration(&self, device_uuid: &str, axis_id: u32) -> Result<()> {
        let uuid = device_uuid.to_uppercase();
        let axis = axis_id.to_string();
        if self.exists("calibration", &uuid, &axis) {
            return Ok(());
        }
        let default = serde_json::json!([-32768, 0, 0, 32767, true]);
        self.register(
            "calibration",
            &uuid,
            &axis,
            PropertyType::List,
            Value::Json(default),
            "",
            Map::new(),
            false,
        )
    }

    /// `(min, center_low, center_high, max, reversed)`, the default when none is stored.
    pub fn get_calibration(&self, device_uuid: &str, axis_id: u32) -> (i64, i64, i64, i64, bool) {
        const DEFAULT: (i64, i64, i64, i64, bool) = (-32768, 0, 0, 32767, true);
        let uuid = device_uuid.to_uppercase();
        let Ok(Value::Json(Json::Array(list))) =
            self.value("calibration", &uuid, &axis_id.to_string())
        else {
            return DEFAULT;
        };
        match list.as_slice() {
            [a, b, c, d, e] => {
                match (a.as_i64(), b.as_i64(), c.as_i64(), d.as_i64(), e.as_bool()) {
                    (Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e),
                    _ => DEFAULT,
                }
            }
            _ => DEFAULT,
        }
    }

    pub fn set_calibration(
        &self,
        device_uuid: &str,
        axis_id: u32,
        data: (i64, i64, i64, i64, bool),
    ) -> Result<()> {
        self.set(
            "calibration",
            &device_uuid.to_uppercase(),
            &axis_id.to_string(),
            Value::Json(serde_json::json!([data.0, data.1, data.2, data.3, data.4])),
        )
    }
}

fn version_key() -> Key {
    (
        VERSION_KEY.0.to_owned(),
        VERSION_KEY.1.to_owned(),
        VERSION_KEY.2.to_owned(),
    )
}

/// Python `updater.is_newer`: dotted integers compared as tuples; unreadable is not newer.
fn is_newer(latest: &str, running: &str) -> bool {
    fn tuple(text: &str) -> Option<Vec<i64>> {
        text.split('.').map(|p| p.trim().parse().ok()).collect()
    }
    matches!((tuple(latest), tuple(running)), (Some(l), Some(r)) if l > r)
}

/// Python `Configuration._validate`: names are lower-case letters, digits and `-`
/// (calibration keys are free).
fn validate_names(section: &str, group: &str, name: &str) -> Result<()> {
    if section == "calibration" {
        return Ok(());
    }
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    if !ok(section) {
        return Err(err(format!("Invalid section name '{section}'.")));
    }
    if !ok(group) {
        return Err(err(format!("Invalid group name '{group}'.")));
    }
    if !ok(name) {
        return Err(err(format!("Invalid name '{name}'.")));
    }
    Ok(())
}

/// Python `_required_properties`.
fn check_properties(data_type: PropertyType, props: &Map<String, Json>, key: &Key) -> Result<()> {
    type Check = fn(&Json) -> bool;
    let required: &[(&str, Check)] = match data_type {
        PropertyType::Int => &[
            ("min", |v| v.is_i64() || v.is_u64()),
            ("max", |v| v.is_i64() || v.is_u64()),
        ],
        PropertyType::Float => &[("min", Json::is_f64), ("max", Json::is_f64)],
        PropertyType::Selection => &[("valid_options", Json::is_array)],
        PropertyType::Path => &[("is_folder", Json::is_boolean)],
        _ => &[],
    };
    for (name, check) in required {
        match props.get(*name) {
            None => {
                return Err(err(format!("Missing property '{name}' in entry '{key:?}'")));
            }
            Some(v) if !check(v) => {
                return Err(err(format!(
                    "Incorrect type for property '{name}' in entry {key:?}"
                )));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Python truthiness of a JSON value (`bool(entry["expose"])`).
fn truthy(v: &Json) -> bool {
    match v {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Json::String(s) => !s.is_empty(),
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
    }
}

/// Python `int(text)` for text: sign, digits, surrounding blanks, `_` between digits.
fn parse_py_int(text: &str) -> Option<i64> {
    let t = text.trim();
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return None;
    }
    t.replace('_', "").parse().ok()
}

/// One saved setting as held in memory (Python `_parse_entry`); an error means the setting
/// can't be read and falls back to its default.
fn parse_entry(entry: &Json) -> std::result::Result<Entry, String> {
    let obj = entry.as_object().ok_or("not an entry")?;
    let type_name = obj
        .get("data_type")
        .and_then(Json::as_str)
        .ok_or("data_type")?;
    let data_type = PropertyType::from_name(type_name).ok_or("unknown data_type")?;
    let raw = obj.get("value").ok_or("value")?;
    let value = parse_value(data_type, raw)?;
    let properties = obj
        .get("properties")
        .and_then(Json::as_object)
        .ok_or("properties")?
        .clone();
    let expose = truthy(obj.get("expose").ok_or("expose")?);
    Ok(Entry {
        value,
        data_type,
        description: String::new(),
        properties,
        expose,
        registered: false,
    })
}

fn parse_value(data_type: PropertyType, raw: &Json) -> std::result::Result<Value, String> {
    use PropertyType as T;
    let bad = || format!("not a {} value: {raw}", data_type.name());
    if !data_type.is_text_form() {
        return Ok(Value::Json(raw.clone()));
    }
    match data_type {
        T::Bool => {
            // Saved as "True"/"False": anything else is unreadable, not False.
            match raw {
                Json::Bool(b) => Ok(Value::Bool(*b)),
                Json::String(s) if s.eq_ignore_ascii_case("true") => Ok(Value::Bool(true)),
                Json::String(s) if s.eq_ignore_ascii_case("false") => Ok(Value::Bool(false)),
                _ => Err(bad()),
            }
        }
        T::Int => match raw {
            Json::String(s) => parse_py_int(s).map(Value::Int).ok_or_else(bad),
            Json::Number(n) => number_to_int(n).map(Value::Int).ok_or_else(bad),
            Json::Bool(b) => Ok(Value::Int(i64::from(*b))),
            _ => Err(bad()),
        },
        T::Float => match raw {
            Json::String(s) => parse_py_float(s).map(Value::Float).ok_or_else(bad),
            Json::Number(n) => n.as_f64().map(Value::Float).ok_or_else(bad),
            Json::Bool(b) => Ok(Value::Float(f64::from(u8::from(*b)))),
            _ => Err(bad()),
        },
        T::HatDirection => raw
            .as_str()
            .and_then(HatDirection::from_name)
            .map(Value::Hat)
            .ok_or_else(bad),
        T::String | T::Selection => match raw {
            // An empty value has no text; it loads as "".
            Json::Null => Ok(Value::Text(String::new())),
            Json::String(s) => Ok(Value::Text(s.clone())),
            _ => Err(bad()),
        },
        _ => raw
            .as_str()
            .map(|s| Value::Text(s.to_owned()))
            .ok_or_else(bad),
    }
}

/// Python `int(number)`: a float is cut toward zero.
fn number_to_int(n: &Number) -> Option<i64> {
    if let Some(i) = n.as_i64() {
        return Some(i);
    }
    let f = n.as_f64()?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "range checked just above; Python int() cuts toward zero"
    )]
    (f.is_finite() && f.abs() < 9.0e18).then(|| f.trunc() as i64)
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    std::fs::write(&tmp, text.as_bytes())?;
    std::fs::rename(&tmp, path)
}

/// The file text: Python `json.JSONEncoder(sort_keys=True, indent=4).encode`.
fn to_file_text(data: &BTreeMap<Key, Entry>) -> String {
    let mut root = Map::new();
    for ((section, group, name), entry) in data {
        let mut item = Map::new();
        item.insert("value".to_owned(), entry.value.to_json());
        item.insert(
            "data_type".to_owned(),
            Json::String(entry.data_type.name().to_owned()),
        );
        item.insert(
            "properties".to_owned(),
            Json::Object(entry.properties.clone()),
        );
        item.insert("expose".to_owned(), Json::Bool(entry.expose));
        let Json::Object(sec) = root
            .entry(section.clone())
            .or_insert_with(|| Json::Object(Map::new()))
        else {
            continue;
        };
        let Json::Object(grp) = sec
            .entry(group.clone())
            .or_insert_with(|| Json::Object(Map::new()))
        else {
            continue;
        };
        grp.insert(name.clone(), Json::Object(item));
    }
    let mut out = String::new();
    write_json(&Json::Object(root), 0, &mut out);
    out
}

fn write_json(value: &Json, level: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(n) => {
            if n.is_i64() || n.is_u64() {
                out.push_str(&n.to_string());
            } else {
                out.push_str(&py_float(n.as_f64().unwrap_or(0.0)));
            }
        }
        Json::String(s) => write_json_string(s, out),
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                out.push_str(if i == 0 { "\n" } else { ",\n" });
                out.push_str(&" ".repeat(4 * (level + 1)));
                write_json(item, level + 1, out);
            }
            out.push('\n');
            out.push_str(&" ".repeat(4 * level));
            out.push(']');
        }
        Json::Object(map) if map.is_empty() => out.push_str("{}"),
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                out.push_str(if i == 0 { "\n" } else { ",\n" });
                out.push_str(&" ".repeat(4 * (level + 1)));
                write_json_string(key, out);
                out.push_str(": ");
                if let Some(item) = map.get(key) {
                    write_json(item, level + 1, out);
                }
            }
            out.push('\n');
            out.push_str(&" ".repeat(4 * level));
            out.push('}');
        }
    }
}

/// A JSON string as Python writes it with `ensure_ascii`.
fn write_json_string(text: &str, out: &mut String) {
    use std::fmt::Write as _;
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (' '..='~').contains(&c) || c == '\u{7f}' => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SystemClock;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A fresh temporary folder, removed at the end of the test.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("gremlin-config-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap_or_default();
            Self(path)
        }

        fn file(&self) -> PathBuf {
            self.0.join("configuration.json")
        }

        fn bad_copies(&self) -> Vec<PathBuf> {
            std::fs::read_dir(&self.0)
                .map(|rd| {
                    rd.filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| {
                            p.file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| n.starts_with("configuration.json.bad-"))
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn open(dir: &Dir) -> Config {
        Config::open(dir.file(), Arc::new(SystemClock))
    }

    fn props(v: Json) -> Map<String, Json> {
        v.as_object().cloned().unwrap_or_default()
    }

    fn int_range() -> Map<String, Json> {
        props(json!({"min": 0, "max": 100}))
    }

    fn entry(data_type: &str, value: Json) -> Json {
        json!({"data_type": data_type, "value": value, "properties": {}, "expose": false})
    }

    fn write(dir: &Dir, text: &str) {
        std::fs::write(dir.file(), text).unwrap_or_default();
    }

    fn reg_int(cfg: &Config, name: &str, default: i64) {
        cfg.register(
            "global",
            "general",
            name,
            PropertyType::Int,
            Value::Int(default),
            "",
            int_range(),
            false,
        )
        .unwrap_or_default();
    }

    #[test]
    fn set_and_read_values() {
        let dir = Dir::new();
        let cfg = open(&dir);
        cfg.register(
            "test",
            "case",
            "1",
            PropertyType::Int,
            Value::Int(42),
            "",
            props(json!({"min": 1, "max": 20})),
            false,
        )
        .unwrap_or_default();
        cfg.register(
            "test",
            "case",
            "2",
            PropertyType::Bool,
            Value::Bool(false),
            "",
            Map::new(),
            false,
        )
        .unwrap_or_default();
        cfg.register(
            "test",
            "case",
            "3",
            PropertyType::HatDirection,
            Value::Hat(HatDirection::NorthEast),
            "",
            Map::new(),
            false,
        )
        .unwrap_or_default();
        assert_eq!(cfg.value("test", "case", "1").ok(), Some(Value::Int(42)));
        cfg.set("test", "case", "1", Value::Int(37))
            .unwrap_or_default();
        cfg.set("test", "case", "2", Value::Bool(true))
            .unwrap_or_default();
        cfg.set("test", "case", "3", Value::Hat(HatDirection::SouthWest))
            .unwrap_or_default();
        assert_eq!(cfg.value("test", "case", "1").ok(), Some(Value::Int(37)));
        assert_eq!(cfg.value("test", "case", "2").ok(), Some(Value::Bool(true)));
        assert_eq!(
            cfg.value("test", "case", "3").ok(),
            Some(Value::Hat(HatDirection::SouthWest))
        );
    }

    #[test]
    fn exceptions() {
        let dir = Dir::new();
        let cfg = open(&dir);
        reg_int(&cfg, "one", 42);
        assert!(cfg
            .set("global", "general", "one", Value::Float(2.5))
            .is_err());
        assert!(cfg
            .set("test", "some", "other", Value::Text("x".into()))
            .is_err());
        assert!(cfg.value("does", "not", "exist").is_err());
        // Names, required properties and types are checked.
        let reg = |s: &str, t: PropertyType, p: Map<String, Json>, v: Value| {
            cfg.register(s, "g", "n", t, v, "", p, false)
        };
        assert!(reg(
            "Bad Name",
            PropertyType::Bool,
            Map::new(),
            Value::Bool(true)
        )
        .is_err());
        assert!(reg("ok", PropertyType::Int, Map::new(), Value::Int(1)).is_err());
        assert!(reg(
            "ok",
            PropertyType::Int,
            props(json!({"min": 0.5, "max": 1})),
            Value::Int(1)
        )
        .is_err());
        assert!(reg(
            "ok",
            PropertyType::Float,
            props(json!({"min": 0, "max": 1})),
            Value::Float(0.5)
        )
        .is_err());
        assert!(reg(
            "ok",
            PropertyType::Selection,
            Map::new(),
            Value::Text("a".into())
        )
        .is_err());
        assert!(reg(
            "ok",
            PropertyType::Path,
            Map::new(),
            Value::Text("a".into())
        )
        .is_err());
        assert!(reg(
            "ok",
            PropertyType::InputType,
            Map::new(),
            Value::Text("a".into())
        )
        .is_err());
        assert!(reg(
            "calibration",
            PropertyType::Bool,
            Map::new(),
            Value::Bool(true)
        )
        .is_ok());
    }

    #[test]
    fn save_then_load_keeps_every_type() {
        let dir = Dir::new();
        let cfg = open(&dir);
        reg_int(&cfg, "int", 42);
        let list = Value::Json(json!([1, 2, 3, 4, 5]));
        cfg.register(
            "test",
            "case",
            "list",
            PropertyType::List,
            list.clone(),
            "d",
            Map::new(),
            true,
        )
        .unwrap_or_default();
        cfg.register(
            "test",
            "case",
            "dict",
            PropertyType::Dict,
            Value::Json(json!({"a": [1, "x"]})),
            "",
            Map::new(),
            false,
        )
        .unwrap_or_default();
        cfg.register(
            "test",
            "case",
            "flt",
            PropertyType::Float,
            Value::Float(1e-5),
            "",
            props(json!({"min": 0.0, "max": 1.0})),
            false,
        )
        .unwrap_or_default();
        cfg.register(
            "test",
            "case",
            "hat",
            PropertyType::HatDirection,
            Value::Hat(HatDirection::NorthEast),
            "",
            Map::new(),
            false,
        )
        .unwrap_or_default();
        cfg.register(
            "test",
            "case",
            "sel",
            PropertyType::Selection,
            Value::Text("b".into()),
            "",
            props(json!({"valid_options": ["a", "b"]})),
            false,
        )
        .unwrap_or_default();
        assert!(cfg.is_dirty());
        assert!(cfg.save_if_dirty().is_ok());
        assert!(!cfg.is_dirty());
        assert!(!dir.0.join("configuration.json.tmp").exists());

        let again = Config::open(dir.file(), Arc::new(SystemClock));
        assert_eq!(again.count(), 6);
        assert_eq!(
            again.value("global", "general", "int").ok(),
            Some(Value::Int(42))
        );
        assert_eq!(again.value("test", "case", "list").ok(), Some(list));
        assert_eq!(
            again.value("test", "case", "flt").ok(),
            Some(Value::Float(1e-5))
        );
        assert_eq!(
            again.value("test", "case", "hat").ok(),
            Some(Value::Hat(HatDirection::NorthEast))
        );
        assert_eq!(
            again.data_type("test", "case", "sel").ok(),
            Some(PropertyType::Selection)
        );
        assert_eq!(again.expose("test", "case", "list").ok(), Some(true));
        assert_eq!(again.expose("global", "general", "int").ok(), Some(false));
        // The description is not saved.
        assert_eq!(
            again.description("test", "case", "list").ok(),
            Some(String::new())
        );
    }

    #[test]
    fn bad_settings_fall_back_and_good_ones_are_kept() {
        let dir = Dir::new();
        write(
            &dir,
            &json!({
                "global": {
                    "general": {
                        "good": entry("int", json!("42")),
                        "bad-int": entry("int", json!("abc")),
                        "bad-bool": entry("bool", json!("maybe")),
                        "no-type": {"value": "1", "properties": {}, "expose": false},
                        "odd-type": entry("no-such-type", json!("1")),
                        "not-an-entry": "text"
                    },
                    "broken-group": "not a group"
                },
                "broken-section": 5
            })
            .to_string(),
        );
        let cfg = open(&dir);
        reg_int(&cfg, "good", 1);
        reg_int(&cfg, "bad-int", 7);
        cfg.register(
            "global",
            "general",
            "bad-bool",
            PropertyType::Bool,
            Value::Bool(true),
            "",
            Map::new(),
            false,
        )
        .unwrap_or_default();
        assert_eq!(
            cfg.value("global", "general", "good").ok(),
            Some(Value::Int(42))
        );
        assert_eq!(
            cfg.value("global", "general", "bad-int").ok(),
            Some(Value::Int(7))
        );
        assert_eq!(
            cfg.value("global", "general", "bad-bool").ok(),
            Some(Value::Bool(true))
        );
        assert!(dir.file().is_file(), "a partly bad file is not set aside");
        assert!(cfg.take_notices().is_empty());
    }

    #[test]
    fn unreadable_file_is_kept_aside_and_announced_once() {
        for text in ["[]", "{\"global\": {\"gen", "not json"] {
            let dir = Dir::new();
            write(&dir, text);
            let cfg = open(&dir);
            let copies = dir.bad_copies();
            assert_eq!(copies.len(), 1, "{text}");
            assert_eq!(
                std::fs::read_to_string(&copies[0]).unwrap_or_default(),
                text
            );
            assert!(!dir.file().exists());
            assert_eq!(cfg.count(), 0);
            let notices = cfg.take_notices();
            assert_eq!(notices.len(), 1);
            assert_eq!(notices[0].title, "Settings Reset");
            assert!(notices[0]
                .message
                .contains(&copies[0].display().to_string()));
            assert!(cfg.take_notices().is_empty());
        }
    }

    #[test]
    fn invalid_utf8_is_damage() {
        let dir = Dir::new();
        std::fs::write(dir.file(), [0xEF, 0xBB, 0xBF, b'{', b'}', 0xFF]).unwrap_or_default();
        let cfg = open(&dir);
        assert_eq!(dir.bad_copies().len(), 1);
        assert_eq!(cfg.take_notices().len(), 1);
    }

    #[test]
    fn empty_file_is_like_no_file() {
        for text in ["", "  \n"] {
            let dir = Dir::new();
            write(&dir, text);
            let cfg = open(&dir);
            assert!(dir.bad_copies().is_empty());
            assert!(cfg.take_notices().is_empty());
        }
    }

    #[test]
    fn saving_creates_the_settings_folder_and_a_failed_save_is_told_once() {
        let dir = Dir::new();
        let nested = dir.0.join("Gremlin Platforms").join("configuration.json");
        let cfg = Config::open(nested.clone(), Arc::new(SystemClock));
        assert!(cfg.save_now().is_ok());
        assert!(nested.is_file());

        // A file where the folder should be: the write fails.
        let blocked = dir.0.join("blocker");
        std::fs::write(&blocked, "x").unwrap_or_default();
        let cfg = Config::open(blocked.join("configuration.json"), Arc::new(SystemClock));
        assert!(cfg.save_now().is_err());
        assert!(cfg.save_now().is_err());
        let notices = cfg.take_notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Settings Not Saved");
    }

    #[test]
    fn purge_removes_unregistered_keeps_calibration_and_newer_versions() {
        let dir = Dir::new();
        let file = json!({"global": {"internal": {
            "old": entry("string", json!("x")),
            "settings-version": entry("string", json!("1.0.13")),
        }}, "calibration": {"ABC": {"1": entry("list", json!([1, 2, 3, 4, false]))}}});
        write(&dir, &file.to_string());
        let cfg = open(&dir);
        reg_int(&cfg, "kept", 3);
        assert!(cfg.purge_unused("1.0.15").is_ok());
        assert!(!cfg.exists("global", "internal", "old"));
        assert!(cfg.exists("global", "general", "kept"));
        assert!(cfg.exists("calibration", "ABC", "1"));
        assert_eq!(
            cfg.value("global", "internal", "settings-version").ok(),
            Some(Value::Text("1.0.15".into()))
        );
        assert!(cfg.is_dirty());

        // An older program keeps what a newer one wrote, and the newer version stays recorded.
        let dir = Dir::new();
        write(
            &dir,
            &json!({"global": {"internal": {
                "new-feature": entry("string", json!("x")),
                "settings-version": entry("string", json!("1.0.15")),
            }}})
            .to_string(),
        );
        let cfg = open(&dir);
        assert!(cfg.purge_unused("1.0.13").is_ok());
        assert!(cfg.exists("global", "internal", "new-feature"));
        assert_eq!(
            cfg.value("global", "internal", "settings-version").ok(),
            Some(Value::Text("1.0.15".into()))
        );

        // No stored version: cleaned and stamped.
        let dir = Dir::new();
        write(
            &dir,
            &json!({"global": {"internal": {"new-feature": entry("string", json!("x"))}}})
                .to_string(),
        );
        let cfg = open(&dir);
        assert!(cfg.purge_unused("1.0.15").is_ok());
        assert!(!cfg.exists("global", "internal", "new-feature"));
        assert_eq!(
            cfg.value("global", "internal", "settings-version").ok(),
            Some(Value::Text("1.0.15".into()))
        );
    }

    #[test]
    fn register_updates_changed_properties_type_and_expose_and_keeps_the_value() {
        let dir = Dir::new();
        write(
            &dir,
            &json!({"global": {"general": {"n": entry("int", json!("5"))}}}).to_string(),
        );
        let cfg = open(&dir);
        cfg.register(
            "global",
            "general",
            "n",
            PropertyType::Int,
            Value::Int(1),
            "d",
            int_range(),
            true,
        )
        .unwrap_or_default();
        assert_eq!(
            cfg.value("global", "general", "n").ok(),
            Some(Value::Int(5))
        );
        assert_eq!(cfg.expose("global", "general", "n").ok(), Some(true));
        assert_eq!(
            cfg.properties("global", "general", "n").ok(),
            Some(int_range())
        );
        assert!(cfg.is_dirty());
        cfg.save_now().unwrap_or_default();
        // Registered the same again: no change.
        cfg.register(
            "global",
            "general",
            "n",
            PropertyType::Int,
            Value::Int(1),
            "d",
            int_range(),
            true,
        )
        .unwrap_or_default();
        assert!(!cfg.is_dirty());
        // Type changed: the old value is kept only when it still fits.
        cfg.register(
            "global",
            "general",
            "n",
            PropertyType::Float,
            Value::Float(0.5),
            "d",
            props(json!({"min": 0.0, "max": 1.0})),
            true,
        )
        .unwrap_or_default();
        assert_eq!(
            cfg.value("global", "general", "n").ok(),
            Some(Value::Float(0.5))
        );
    }

    #[test]
    fn setting_the_same_value_is_not_a_change() {
        let dir = Dir::new();
        let cfg = open(&dir);
        cfg.register(
            "t",
            "c",
            "entries",
            PropertyType::List,
            Value::Json(json!([])),
            "",
            Map::new(),
            true,
        )
        .unwrap_or_default();
        cfg.save_now().unwrap_or_default();
        cfg.set(
            "t",
            "c",
            "entries",
            Value::Json(json!([["a.xml", "game.exe", true]])),
        )
        .unwrap_or_default();
        assert!(cfg.is_dirty());
        cfg.save_now().unwrap_or_default();
        cfg.set(
            "t",
            "c",
            "entries",
            Value::Json(json!([["a.xml", "game.exe", true]])),
        )
        .unwrap_or_default();
        assert!(!cfg.is_dirty());
    }

    #[test]
    fn listing_is_sorted_and_respects_expose() {
        let dir = Dir::new();
        let cfg = open(&dir);
        for (s, g, n, e) in [
            ("b", "x", "2", true),
            ("a", "y", "1", false),
            ("a", "x", "9", true),
            ("a", "x", "3", true),
        ] {
            cfg.register(
                s,
                g,
                n,
                PropertyType::Bool,
                Value::Bool(true),
                "",
                Map::new(),
                e,
            )
            .unwrap_or_default();
        }
        assert_eq!(cfg.sections(true), ["a", "b"]);
        assert_eq!(cfg.groups("a", true), ["x"]);
        assert_eq!(cfg.groups("a", false), ["x", "y"]);
        assert_eq!(cfg.entries("a", "x", true), ["3", "9"]);
        assert_eq!(cfg.entries("a", "y", true), Vec::<String>::new());
    }

    #[test]
    fn calibration_defaults_and_round_trip() {
        let dir = Dir::new();
        let cfg = open(&dir);
        assert_eq!(cfg.get_calibration("abc", 1), (-32768, 0, 0, 32767, true));
        assert!(cfg.init_calibration("abc", 1).is_ok());
        assert!(cfg.exists("calibration", "ABC", "1"));
        assert!(cfg
            .set_calibration("abc", 1, (-10, -1, 1, 10, false))
            .is_ok());
        assert_eq!(cfg.get_calibration("ABC", 1), (-10, -1, 1, 10, false));
    }

    #[test]
    fn a_second_load_within_a_second_is_skipped() {
        let dir = Dir::new();
        let cfg = open(&dir);
        write(
            &dir,
            &json!({"global": {"general": {"x": entry("int", json!("1"))}}}).to_string(),
        );
        cfg.load();
        assert_eq!(cfg.count(), 0);
    }

    #[test]
    fn python_value_forms_are_read() {
        assert_eq!(parse_py_int(" 4_2 "), Some(42));
        assert_eq!(parse_py_int("+7"), Some(7));
        assert_eq!(parse_py_int("4__2"), None);
        assert_eq!(parse_py_int("1.5"), None);
        assert_eq!(
            parse_value(PropertyType::Int, &json!(4.9)),
            Ok(Value::Int(4))
        );
        assert_eq!(
            parse_value(PropertyType::Int, &json!(-4.9)),
            Ok(Value::Int(-4))
        );
        assert_eq!(
            parse_value(PropertyType::Float, &json!("1e+16")),
            Ok(Value::Float(1e16))
        );
        assert_eq!(
            parse_value(PropertyType::Float, &json!("inf")),
            Ok(Value::Float(f64::INFINITY))
        );
        assert_eq!(
            parse_value(PropertyType::Bool, &json!("TRUE")),
            Ok(Value::Bool(true))
        );
        assert_eq!(
            parse_value(PropertyType::Bool, &json!(true)),
            Ok(Value::Bool(true))
        );
        assert!(parse_value(PropertyType::Bool, &json!("1")).is_err());
        assert!(parse_value(PropertyType::Bool, &json!(1)).is_err());
        assert_eq!(
            parse_value(PropertyType::String, &Json::Null),
            Ok(Value::Text(String::new()))
        );
        assert_eq!(
            parse_value(PropertyType::HatDirection, &json!("North-East")),
            Ok(Value::Hat(HatDirection::NorthEast))
        );
        assert!(parse_value(PropertyType::HatDirection, &json!("up")).is_err());
        assert_eq!(
            parse_value(PropertyType::List, &json!([1, "a"])),
            Ok(Value::Json(json!([1, "a"])))
        );
    }

    #[test]
    fn file_text_escapes_like_python() {
        let mut out = String::new();
        write_json_string(
            "Gr\u{f6}\u{df}e \u{65e5} \"q\" \\ \n \u{1}\u{1f600}\u{7f}",
            &mut out,
        );
        assert_eq!(
            out,
            "\"Gr\\u00f6\\u00dfe \\u65e5 \\\"q\\\" \\\\ \\n \\u0001\\ud83d\\ude00\u{7f}\""
        );
    }

    /// The golden sample written by the Python program (test/golden_files/stores/samples).
    fn sample() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../test/golden_files/stores/samples/configuration.json"
        );
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n")
    }

    #[test]
    fn golden_sample_is_read_and_written_back_byte_for_byte() {
        let text = sample();
        assert!(text.contains("\"hat_direction\""), "sample not found");
        let dir = Dir::new();
        write(&dir, &text);
        let cfg = open(&dir);
        assert_eq!(cfg.count(), 11);
        let get = |g: &str, n: &str| cfg.value("global", g, n).ok();
        assert_eq!(get("general", "count"), Some(Value::Int(42)));
        assert_eq!(get("general", "ratio"), Some(Value::Float(0.00001)));
        assert_eq!(get("general", "big"), Some(Value::Float(1e16)));
        assert_eq!(get("general", "whole"), Some(Value::Float(1.0)));
        assert_eq!(
            get("general", "hat"),
            Some(Value::Hat(HatDirection::NorthEast))
        );
        assert_eq!(get("general", "on"), Some(Value::Bool(true)));
        assert_eq!(get("general", "off"), Some(Value::Bool(false)));
        assert_eq!(get("general", "pick"), Some(Value::Text("b".into())));
        assert_eq!(
            get("general", "title"),
            Some(Value::Text("Gr\u{f6}\u{df}e \u{65e5}\u{672c} \"q\"".into()))
        );
        assert_eq!(
            get("paths", "folder"),
            Some(Value::Text("C:\\Users\\Test\\Gremlin Platforms".into()))
        );
        assert_eq!(cfg.expose("global", "general", "off").ok(), Some(true));
        assert_eq!(
            cfg.value("display", "window", "placement").ok(),
            Some(Value::Text(
                "{\"screen\": \"DISPLAY1\", \"x\": 10, \"y\": 20}".into()
            ))
        );
        assert!(cfg.save_now().is_ok());
        let saved = std::fs::read_to_string(dir.file()).unwrap_or_default();
        assert_eq!(saved.trim_end(), text.trim_end());
    }
}
