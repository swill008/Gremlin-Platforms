// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the Options window's list models (01 Options): [`RustOptionsWindowBackend`]
//! is [`OptionsBackend`] over the settings owner, the option rows, the notice hub and three
//! ports, as `gremlin.ui.option.OptionsWindowBackend` was over `Configuration`,
//! `MetaConfigOption`, `TTSManager` and `process_monitor`.
//!
//! - The sections, groups, titles and shown words are `gremlin/settings_layout.py`, ported in
//!   [`layout`]; its golden is `test/golden_files/options_backend.json`, made from Python's
//!   own answers (`make_options_backend.py`).
//! - The settings: [`SettingsView`] (the readers of `Configuration` that [`ConfigOwner`]
//!   lacks; implemented here for `core::config::Config`).
//! - The rows that are not stored settings (`MetaConfigOption`): [`RowOption`], given by
//!   J1-F's option registry.
//! - Ports to owners that are not Rust yet: [`StartupEntry`] (Start with Windows, J1-G's
//!   `startup_entry`), [`Speech`] (voices, the speech engine, J1-C's `speech`),
//!   [`ProcessList`] (J1-G's `process_paths`).
//!
//! A call that fails is logged as `Options: <call> raised: <Type>: <text>` and reads as
//! nothing there, as `PyOptionsWindowBackend` did.

pub mod layout;

use std::collections::BTreeSet;
use std::sync::Arc;

use gremlin_core::config::{Config, HatDirection, PropertyType, Value as Setting};
use gremlin_core::error::{GremlinError, Result as OwnerResult};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::owners::ConfigOwner;
use serde_json::{Map, Value as Json};

use crate::facade::python_exception;
use crate::options_window::{
    AutoLoad, DisplayGroup, EntryRole, GroupRow, Key, OptionsBackend, Section, Value,
};

const ACTION_KEY: (&str, &str, &str) = ("action", "general", "action-priorities");
const AUTO_LOADING_KEY: (&str, &str, &str) = ("profile", "automation", "entries-auto-loading");
const VOICE_KEY: (&str, &str, &str) = ("action", "text-to-speech", "voice");
const START_WITH_WINDOWS: (&str, &str, &str) = ("global", "general", "start-with-windows");

/// What `Configuration` also answers: the names it holds, a setting's description and
/// properties. Exposed settings only, as its defaults.
pub trait SettingsView: ConfigOwner {
    /// `Configuration().sections()`.
    fn sections(&self) -> Vec<String>;
    /// `Configuration().groups(section)`.
    fn groups(&self, section: &str) -> Vec<String>;
    /// `Configuration().entries(section, group)`.
    fn entries(&self, section: &str, group: &str) -> Vec<String>;
    /// `Configuration().description(...)`.
    fn description(&self, section: &str, group: &str, name: &str) -> OwnerResult<String>;
    /// `Configuration().properties(...)`.
    fn properties(&self, section: &str, group: &str, name: &str) -> OwnerResult<Map<String, Json>>;
}

impl SettingsView for Config {
    fn sections(&self) -> Vec<String> {
        Config::sections(self, true)
    }
    fn groups(&self, section: &str) -> Vec<String> {
        Config::groups(self, section, true)
    }
    fn entries(&self, section: &str, group: &str) -> Vec<String> {
        Config::entries(self, section, group, true)
    }
    fn description(&self, section: &str, group: &str, name: &str) -> OwnerResult<String> {
        Config::description(self, section, group, name)
    }
    fn properties(&self, section: &str, group: &str, name: &str) -> OwnerResult<Map<String, Json>> {
        Config::properties(self, section, group, name)
    }
}

/// A row of the Options window that is not a stored setting (`MetaConfigOption.register`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowOption {
    /// Where the row lives.
    pub key: Key,
    /// The row's description.
    pub description: String,
    /// The QML file of its control (`file:///...`), "" for a row that only explains.
    pub qml_path: String,
}

/// Start with Windows: Windows' own sign-in list (`startup_entry`, 01 S194).
pub trait StartupEntry: Send + Sync {
    /// Whether the entry is on; `None` when the real store is blocked (a test showing Options
    /// with no fake store), and the stored value is shown.
    fn read(&self) -> Option<bool>;
    /// The note shown as the row's description when Windows has it switched off.
    fn note(&self) -> Option<String>;
    /// Switches the entry; false when it was not done (Windows has it off and only the user
    /// can switch it on there: the Windows page opens and the entry stays as it is).
    fn write(&self, on: bool) -> bool;
}

/// The speech engine's voices (`TTSManager`).
pub trait Speech: Send + Sync {
    /// Starts the engine and lists the installed voices' names.
    fn voices(&self) -> Vec<String>;
    /// `update_voice(name)`: the engine uses this voice ("" is the system default).
    fn update_voice(&self, name: &str);
}

/// The running processes (`process_monitor.list_current_processes`).
pub trait ProcessList: Send + Sync {
    /// The names of the running processes.
    fn processes(&self) -> Vec<String>;
}

/// The Options window's backend over the owners.
pub struct RustOptionsWindowBackend {
    config: Arc<dyn SettingsView>,
    rows: Vec<RowOption>,
    notices: Arc<dyn NoticeHub>,
    startup: Arc<dyn StartupEntry>,
    speech: Arc<dyn Speech>,
    processes: Arc<dyn ProcessList>,
}

/// `HatDirection.<member>` as `str(HatDirection.X)` prints it.
fn hat_text(hat: HatDirection) -> String {
    let member: String = hat
        .name()
        .split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect();
    format!("HatDirection.{member}")
}

/// A settings file value as the models carry it.
fn json_value(json: &Json) -> Value {
    match json {
        Json::Null => Value::None,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map(Value::Int)
            .or_else(|| n.as_f64().map(Value::Float))
            .unwrap_or_else(|| Value::Text(n.to_string())),
        Json::String(s) => Value::Text(s.clone()),
        Json::Array(items) => Value::List(items.iter().map(json_value).collect()),
        Json::Object(map) => Value::Map(
            map.iter()
                .map(|(k, v)| (k.clone(), json_value(v)))
                .collect(),
        ),
    }
}

/// A stored setting as the models carry it (what PySide made of the Python value).
fn setting_value(value: &Setting) -> Value {
    match value {
        Setting::Text(t) | Setting::Path(t) => Value::Text(t.clone()),
        Setting::Int(i) => Value::Int(*i),
        Setting::Float(f) => Value::Float(*f),
        Setting::Bool(b) => Value::Bool(*b),
        Setting::Hat(h) => Value::Text(hat_text(*h)),
        Setting::Json(j) => json_value(j),
    }
}

/// A value the user entered, as the setting owner takes it.
fn to_json(value: &Value) -> Json {
    match value {
        Value::None => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::Float(f) => serde_json::Number::from_f64(*f).map_or(Json::Null, Json::Number),
        Value::Text(t) => Json::String(t.clone()),
        Value::List(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Map(pairs) => {
            Json::Object(pairs.iter().map(|(k, v)| (k.clone(), to_json(v))).collect())
        }
    }
}

fn json_truthy(json: &Json) -> bool {
    match json {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64() != Some(0.0),
        Json::String(s) => !s.is_empty(),
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
    }
}

/// `ERROR: Options: <call> raised: <Type>: <text>` (RUST-H8-SLOT-RAISE).
fn log_raised(call: &str, error: &GremlinError) {
    log::error!(
        "Options: {call} raised: {}: {error}",
        python_exception(error).1
    );
}

fn log_failed(call: &str, kind: &str, text: &str) {
    log::error!("Options: {call} raised: {kind}: {text}");
}

fn tuple(key: (&str, &str, &str)) -> Key {
    (key.0.to_owned(), key.1.to_owned(), key.2.to_owned())
}

impl RustOptionsWindowBackend {
    /// `rows` are the registered `MetaConfigOption` rows.
    pub fn new(
        config: Arc<dyn SettingsView>,
        rows: Vec<RowOption>,
        notices: Arc<dyn NoticeHub>,
        startup: Arc<dyn StartupEntry>,
        speech: Arc<dyn Speech>,
        processes: Arc<dyn ProcessList>,
    ) -> Self {
        Self {
            config,
            rows,
            notices,
            startup,
            speech,
            processes,
        }
    }

    fn row(&self, key: &Key) -> Option<&RowOption> {
        self.rows.iter().find(|r| r.key == *key)
    }

    fn row_entries(&self, section: &str, group: &str) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| r.key.0 == section && r.key.1 == group)
            .map(|r| r.key.2.clone())
            .collect()
    }

    fn exists(&self, key: &Key) -> bool {
        self.config.exists(&key.0, &key.1, &key.2)
    }

    fn stored(&self, key: (&str, &str, &str)) -> OwnerResult<Setting> {
        self.config.value(key.0, key.1, key.2)
    }

    /// Every setting that can show in an Options window (`_shown_keys`).
    fn shown_keys(&self) -> BTreeSet<Key> {
        let mut keys: BTreeSet<Key> = self.rows.iter().map(|r| r.key.clone()).collect();
        for section in self.config.sections() {
            for group in self.config.groups(&section) {
                for name in self.config.entries(&section, &group) {
                    keys.insert((section.clone(), group.clone(), name));
                }
            }
        }
        keys.retain(|k| !layout::is_hidden(k));
        keys
    }

    /// `setting_enabled`: false while the row's setting has no effect.
    fn enabled(&self, key: &Key) -> bool {
        let Some((other, wanted)) = layout::enabled_when(key) else {
            return true;
        };
        if !self.exists(&other) {
            return true;
        }
        match self.config.value(&other.0, &other.1, &other.2) {
            Ok(Setting::Text(text)) => text == wanted,
            Ok(_) => false,
            Err(error) => {
                log_raised("entry_value", &error);
                true
            }
        }
    }

    /// Start with Windows as Options shows it: Windows' own list, or the stored value when
    /// the real store is blocked.
    fn start_with_windows(&self) -> Value {
        match self.startup.read() {
            Some(on) => Value::Bool(on),
            None => {
                let key = tuple(START_WITH_WINDOWS);
                let stored = self.config.value(&key.0, &key.1, &key.2);
                Value::Bool(match stored {
                    Ok(Setting::Bool(b)) => b,
                    Ok(Setting::Int(i)) => i != 0,
                    Ok(Setting::Float(f)) => f != 0.0,
                    Ok(Setting::Text(t) | Setting::Path(t)) => !t.is_empty(),
                    Ok(Setting::Json(j)) => json_truthy(&j),
                    Ok(Setting::Hat(_)) => true,
                    Err(_) => false,
                })
            }
        }
    }

    /// One role of a stored setting (the `exists` branch of `entry_value`).
    fn stored_role(&self, key: &Key, role: EntryRole) -> OwnerResult<Value> {
        let (s, g, n) = (key.0.as_str(), key.1.as_str(), key.2.as_str());
        let live = *key == tuple(START_WITH_WINDOWS);
        Ok(match role {
            EntryRole::Description => {
                let text = self.config.description(s, g, n)?;
                if live {
                    if let Some(note) = self.startup.note().filter(|n| !n.is_empty()) {
                        return Ok(Value::Text(note));
                    }
                }
                Value::Text(text)
            }
            EntryRole::Value => {
                if live {
                    return Ok(self.start_with_windows());
                }
                let value = self.config.value(s, g, n)?;
                match value {
                    Setting::Path(text) => Value::Text(self.path_text(key, text)?),
                    Setting::Text(text) => Value::Text(layout::shown_choice(key, &text)),
                    other => setting_value(&other),
                }
            }
            EntryRole::Properties => {
                let mut props = self.config.properties(s, g, n)?;
                if layout::has_shown_choices(key) {
                    let shown: Vec<Json> = props
                        .get("valid_options")
                        .and_then(Json::as_array)
                        .map(|options| {
                            options
                                .iter()
                                .map(|v| match v.as_str() {
                                    Some(text) => Json::String(layout::shown_choice(key, text)),
                                    None => v.clone(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    props.insert("valid_options".to_owned(), Json::Array(shown));
                } else if let Some(kind) = layout::picker_kind(key) {
                    props.insert("picker_kind".to_owned(), Json::String(kind.to_owned()));
                }
                json_value(&Json::Object(props))
            }
            EntryRole::DataType => Value::Text(self.config.data_type(s, g, n)?.name().to_owned()),
            EntryRole::Name | EntryRole::Enabled => Value::None,
        })
    }

    /// `path_text`: a file row with no file chosen shows empty, not Path("")'s "." (a
    /// folder's "." stays: its row reads it).
    fn path_text(&self, key: &Key, text: String) -> OwnerResult<String> {
        if text == "." {
            let props = self.config.properties(&key.0, &key.1, &key.2)?;
            let is_folder = props.get("is_folder").is_some_and(json_truthy);
            if !is_folder {
                return Ok(String::new());
            }
        }
        Ok(text)
    }

    /// `change_setting`: what the Options row and the control API both do.
    fn change(&self, key: &Key, value: &Value) -> OwnerResult<bool> {
        let (s, g, n) = (key.0.as_str(), key.1.as_str(), key.2.as_str());
        let data_type = self.config.data_type(s, g, n)?;
        let mut new = if data_type == PropertyType::Path {
            match value {
                Value::Text(text) => Setting::path(text),
                other => {
                    return Err(GremlinError::Gremlin(format!(
                        "expected str, bytes or os.PathLike object, not {}",
                        python_kind(other)
                    )))
                }
            }
        } else {
            match value {
                Value::Bool(b) => Setting::Bool(*b),
                Value::Int(i) => Setting::Int(*i),
                Value::Float(f) => Setting::Float(*f),
                Value::Text(t) => Setting::Text(layout::stored_choice(key, t)),
                other => Setting::Json(to_json(other)),
            }
        };
        if *key == tuple(START_WITH_WINDOWS) {
            let on = match &new {
                Setting::Bool(b) => *b,
                Setting::Int(i) => *i != 0,
                Setting::Text(t) => !t.is_empty(),
                _ => false,
            };
            if !self.startup.write(on) {
                if self.startup.note().is_none() {
                    log::warn!(
                        target: "system",
                        "Options: {} was not changed; the switch shows Windows' setting again",
                        layout::entry_title(n, "")
                    );
                }
                return Ok(false);
            }
            new = Setting::Bool(on);
        }
        self.config.set(s, g, n, new)?;
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
        Ok(true)
    }
}

/// The Python type name of a model value, for the error text.
fn python_kind(value: &Value) -> &'static str {
    match value {
        Value::None => "NoneType",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::Text(_) => "str",
        Value::List(_) => "list",
        Value::Map(_) => "dict",
    }
}

impl OptionsBackend for RustOptionsWindowBackend {
    fn sections(&self) -> Vec<Section> {
        layout::main_layout(&self.shown_keys())
    }

    fn group_rows(&self, section: &str, groups: Option<&[DisplayGroup]>) -> Vec<GroupRow> {
        if let Some(groups) = groups {
            return groups
                .iter()
                .map(|g| GroupRow {
                    heading: g.title.clone(),
                    keys: Some(g.keys.clone()),
                    stored: g.title.clone(),
                })
                .collect();
        }
        let mut names: BTreeSet<String> = self.config.groups(section).into_iter().collect();
        names.extend(
            self.rows
                .iter()
                .filter(|r| r.key.0 == section)
                .map(|r| r.key.1.clone()),
        );
        let mut ordered: Vec<String> = names.into_iter().collect();
        ordered.sort_by_key(|name| (layout::group_order(name), name.clone()));
        ordered
            .into_iter()
            .map(|name| GroupRow {
                heading: layout::group_heading(&name),
                keys: None,
                stored: name,
            })
            .collect()
    }

    fn entry_keys(&self, section: &str, group: &str, keys: Option<&[Key]>) -> Vec<Key> {
        let keys: Vec<Key> = match keys {
            Some(keys) => keys.to_vec(),
            None => {
                let mut names: BTreeSet<String> =
                    self.config.entries(section, group).into_iter().collect();
                names.extend(self.row_entries(section, group));
                names
                    .into_iter()
                    .map(|name| (section.to_owned(), group.to_owned(), name))
                    .collect()
            }
        };
        keys.into_iter().filter(|k| !layout::is_hidden(k)).collect()
    }

    fn entry_value(&self, key: &Key, role: EntryRole) -> Value {
        match role {
            EntryRole::Name => return Value::Text(layout::entry_title(&key.2, "")),
            EntryRole::Enabled => return Value::Bool(self.enabled(key)),
            _ => {}
        }
        // A custom widget wins over a stored value of the same name.
        if let Some(row) = self.row(key) {
            return match role {
                EntryRole::Description => Value::Text(row.description.clone()),
                EntryRole::Value => Value::Text(row.qml_path.clone()),
                EntryRole::DataType => Value::Text("meta_option".to_owned()),
                _ => Value::None,
            };
        }
        if !self.exists(key) {
            return Value::None;
        }
        self.stored_role(key, role).unwrap_or_else(|error| {
            log_raised("entry_value", &error);
            Value::None
        })
    }

    fn entry_description(&self, key: &Key) -> String {
        match self.entry_value(key, EntryRole::Description) {
            Value::Text(text) => text,
            _ => String::new(),
        }
    }

    fn full_title(&self, key: &Key) -> String {
        layout::entry_title(&key.2, &format!("{}/{}/{}", key.0, key.1, key.2))
    }

    fn search_text(&self, text: &str) -> String {
        gremlin_core::pytext::lower(layout::js_trim(text))
    }

    fn set_entry(&self, key: &Key, value: Value) -> Option<bool> {
        if !self.exists(key) {
            log_failed(
                "set_entry",
                "GremlinError",
                &format!(
                    "Cannot set data for non-config entry {}.{}.{}",
                    key.0, key.1, key.2
                ),
            );
            return None;
        }
        match self.change(key, &value) {
            Ok(changed) => Some(changed),
            Err(error) => {
                log_raised("set_entry", &error);
                None
            }
        }
    }

    fn depends_on(&self, key: &Key, changed: &Key) -> bool {
        layout::enabled_when(key).is_some_and(|(other, _)| other == *changed)
    }

    fn action_priorities(&self) -> Vec<(String, bool)> {
        let rows = self.rows_of(ACTION_KEY, "action_priorities", |row| {
            let [name, shown] = row.as_slice() else {
                return None;
            };
            Some((name.as_str()?.to_owned(), json_truthy(shown)))
        });
        rows.unwrap_or_default()
    }

    fn set_action_priorities(&self, rows: &[(String, bool)]) {
        let json = Json::Array(
            rows.iter()
                .map(|(name, shown)| {
                    Json::Array(vec![Json::String(name.clone()), Json::Bool(*shown)])
                })
                .collect(),
        );
        self.write_json(ACTION_KEY, "set_action_priorities", json);
    }

    fn auto_loading(&self) -> Vec<AutoLoad> {
        let rows = self.rows_of(AUTO_LOADING_KEY, "auto_loading", |row| {
            let [profile, executable, enabled] = row.as_slice() else {
                return None;
            };
            Some((
                profile.as_str()?.to_owned(),
                executable.as_str()?.to_owned(),
                json_truthy(enabled),
            ))
        });
        rows.unwrap_or_default()
    }

    fn set_auto_loading(&self, rows: &[AutoLoad]) {
        let json = Json::Array(
            rows.iter()
                .map(|(profile, executable, enabled)| {
                    Json::Array(vec![
                        Json::String(profile.clone()),
                        Json::String(executable.clone()),
                        Json::Bool(*enabled),
                    ])
                })
                .collect(),
        );
        self.write_json(AUTO_LOADING_KEY, "set_auto_loading", json);
    }

    fn voices(&self) -> Vec<String> {
        self.speech.voices()
    }

    fn saved_voice(&self) -> String {
        match self.stored(VOICE_KEY) {
            Ok(Setting::Text(name)) => name,
            Ok(_) => String::new(),
            Err(error) => {
                log_raised("saved_voice", &error);
                String::new()
            }
        }
    }

    fn set_voice(&self, name: &str) {
        if let Err(error) = self.config.set(
            VOICE_KEY.0,
            VOICE_KEY.1,
            VOICE_KEY.2,
            Setting::Text(name.to_owned()),
        ) {
            log_raised("set_voice", &error);
            return;
        }
        self.speech.update_voice(name);
    }

    fn processes(&self) -> Vec<String> {
        self.processes.processes()
    }
}

impl RustOptionsWindowBackend {
    /// The rows of a list setting; one row `parse` refuses fails the whole call, as the
    /// Python adapter's extract did.
    fn rows_of<T>(
        &self,
        key: (&str, &str, &str),
        call: &str,
        parse: impl Fn(&Vec<Json>) -> Option<T>,
    ) -> Option<Vec<T>> {
        let value = match self.stored(key) {
            Ok(Setting::Json(Json::Array(rows))) => rows,
            Ok(_) => {
                log_failed(call, "TypeError", "the setting is not a list");
                return None;
            }
            Err(error) => {
                log_raised(call, &error);
                return None;
            }
        };
        let mut out = Vec::with_capacity(value.len());
        for row in &value {
            let parsed = row.as_array().and_then(&parse);
            let Some(parsed) = parsed else {
                log_failed(call, "ValueError", "a row does not fit");
                return None;
            };
            out.push(parsed);
        }
        Some(out)
    }

    fn write_json(&self, key: (&str, &str, &str), call: &str, json: Json) {
        if let Err(error) = self.config.set(key.0, key.1, key.2, Setting::Json(json)) {
            log_raised(call, &error);
        }
    }
}

#[cfg(test)]
mod tests;
