// SPDX-License-Identifier: GPL-3.0-only

//! The settings (Python `gremlin.config.Configuration`): a registry of options with types and
//! defaults, read and written as `configuration.json`, and the start-up purge of options nobody
//! registered. The file keeps the Python meaning: `section -> group -> name -> {data_type,
//! expose, properties, value}`, scalar values as Python `str()` text (`"42"`, `"True"`,
//! `"1e-05"`), lists and dicts as JSON. Layout is the same as Python's (sorted keys, four-space
//! indent, ASCII escapes) except that lines end with LF.
//!
//! What the layers above hand in (Python `use()`): [`Config::use_hooks`] gives the activity trace,
//! the names Options shows (History titles) and the [`History`] the changed settings are
//! recorded in; [`Config::defer_saves`] turns on Python's deferred save (one write about a second
//! after the last change, on the core [`Clock`]; [`Config::flush`] runs a waiting write on quit
//! and before a re-read). Without it a change only sets [`Config::is_dirty`] and the caller writes
//! with [`Config::save_if_dirty`]. The two notices the user is told once (a damaged file, a
//! failed write) are handed over by [`Config::take_notices`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Number, Value as Json};
use time::format_description::FormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

use crate::clock::Clock;
use crate::error::{ErrorText, GremlinError, Result};
use crate::fingerprint::windows_lower;
use crate::history::History;
use crate::profile_xml::{parse_py_float, py_bool, py_float};
use crate::py_repr::str_repr;
use crate::pyfloat::python_int as parse_py_int;
use crate::pyjson::{self, json_float};
use crate::sync::lock;
use crate::threads::TimerHandle;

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

    /// The Python member name, as `str(PropertyType.X)` shows after `PropertyType.`.
    fn python_member(self) -> &'static str {
        match self {
            Self::String => "String",
            Self::Int => "Int",
            Self::Float => "Float",
            Self::Bool => "Bool",
            Self::AxisValue => "AxisValue",
            Self::IntRange => "IntRange",
            Self::FloatRange => "FloatRange",
            Self::AxisRange => "AxisRange",
            Self::InputType => "InputType",
            Self::KeyboardKey => "KeyboardKey",
            Self::MouseInput => "MouseInput",
            Self::Uuid => "UUID",
            Self::AxisMode => "AxisMode",
            Self::HatDirection => "HatDirection",
            Self::List => "List",
            Self::Selection => "Selection",
            Self::ActivationMode => "ActionActivationMode",
            Self::Point2D => "Point2D",
            Self::ScriptVariableType => "ScriptVariableType",
            Self::Path => "Path",
            Self::Dict => "Dict",
        }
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

/// A setting's value. `Text` holds String, Selection and the other text-form types; `Path` holds
/// a Path setting (Python's `Path`, as `str(Path(text))` prints it: see [`Value::path`]; a plain
/// `str` is refused for one, as in Python); `Json` holds List, Dict and the types the file keeps raw.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Path(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Hat(HatDirection),
    Json(Json),
}

impl Value {
    /// Python's `Path(text)`: the text as `str(Path(text))` prints it (see [`normalise_path`]).
    pub fn path(text: &str) -> Self {
        Self::Path(normalise_path(text))
    }

    fn fits(&self, data_type: PropertyType) -> bool {
        use PropertyType as T;
        match (self, data_type) {
            (Self::Int(_), T::Int)
            | (Self::Float(_), T::Float)
            | (Self::Bool(_), T::Bool)
            // Python: `isinstance(True, int)`; the bool is stored as it is.
            | (Self::Bool(_), T::Int)
            | (Self::Path(_), T::Path)
            | (Self::Hat(_), T::HatDirection) => true,
            (Self::Text(_), t) => matches!(
                t,
                T::String
                    | T::Selection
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

    /// Python's `str(type(value))` for this value (`<class 'int'>`), held NaN / big ints
    /// counting as the float / int Python reads them as.
    fn python_type_text(&self) -> &'static str {
        match self {
            Self::Text(_) => "<class 'str'>",
            Self::Int(_) => "<class 'int'>",
            Self::Float(_) => "<class 'float'>",
            Self::Bool(_) => "<class 'bool'>",
            Self::Path(_) => "<class 'pathlib._local.WindowsPath'>",
            Self::Hat(_) => "<enum 'HatDirection'>",
            Self::Json(j) => match j {
                Json::Null => "<class 'NoneType'>",
                Json::Bool(_) => "<class 'bool'>",
                Json::Number(n) if n.is_f64() => "<class 'float'>",
                Json::Number(_) => "<class 'int'>",
                Json::String(_) if pyjson::json_float(j).is_some() => "<class 'float'>",
                Json::String(s) if pyjson::held_literal(s).is_some() => "<class 'int'>",
                Json::String(_) => "<class 'str'>",
                Json::Array(_) => "<class 'list'>",
                Json::Object(_) => "<class 'dict'>",
            },
        }
    }

    /// The value as a (kind, text) pair for a caller outside Rust: kind is `text`, `path`,
    /// `int`, `float`, `bool`, `hat` or `json` (the text is JSON as Python's `json.dumps`
    /// writes it); the text of a float is Python's `repr`.
    pub fn wire(&self) -> (&'static str, String) {
        match self {
            Self::Text(s) => ("text", s.clone()),
            Self::Path(s) => ("path", s.clone()),
            Self::Int(i) => ("int", i.to_string()),
            Self::Float(f) => ("float", py_float(*f)),
            Self::Bool(b) => ("bool", py_bool(*b).to_owned()),
            Self::Hat(h) => ("hat", h.name().to_owned()),
            Self::Json(j) => ("json", pyjson::dumps(j, &pyjson::Style::DEFAULT)),
        }
    }

    /// The value of a [`Value::wire`] pair, or the reason it can't be read.
    pub fn from_wire(kind: &str, text: &str) -> std::result::Result<Self, String> {
        let bad = || format!("not a {kind} value: {text}");
        match kind {
            "text" => Ok(Self::Text(text.to_owned())),
            "path" => Ok(Self::path(text)),
            "int" => parse_py_int(text).map(Self::Int).ok_or_else(bad),
            "float" => crate::pyfloat::python_float(text)
                .map(Self::Float)
                .ok_or_else(bad),
            "bool" => match text {
                "True" => Ok(Self::Bool(true)),
                "False" => Ok(Self::Bool(false)),
                _ => Err(bad()),
            },
            "hat" => HatDirection::from_name(text).map(Self::Hat).ok_or_else(bad),
            "json" => pyjson::parse(text).map(Self::Json),
            _ => Err(format!("unknown value kind: {kind}")),
        }
    }

    /// The value as the file stores it.
    fn to_json(&self) -> Json {
        match self {
            Self::Text(s) | Self::Path(s) => Json::String(s.clone()),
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
    /// The default the option was registered with (13 S-options.changed, 11a); `None` until
    /// registered (an entry read from the file has no default before its option registers).
    pub default: Option<Value>,
}

/// Something the user is told once (the layer above shows it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub message: String,
}

/// The activity trace hook: `(action, window, function, path, result)` (Python `use(trace=)`).
pub type TraceFn = Arc<dyn Fn(&str, &str, &str, &str, &str) + Send + Sync>;
/// The names Options shows: `(name, key)` to the title (Python `use(title=)`).
pub type TitleFn = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// Writes the settings file in place of the built-in safe write (tests replace it to make
/// a write fail).
pub type WriteFn = Arc<dyn Fn(&Path, &str) -> std::io::Result<()> + Send + Sync>;
/// Called after a change was made (see [`Config::use_on_change`]).
pub type ChangeFn = Arc<dyn Fn() + Send + Sync>;
/// Tells the user a notice at once (see [`Config::use_on_notice`]).
pub type NoticeFn = Arc<dyn Fn(Notice) + Send + Sync>;

/// The deferred save's delay (Python `deferred_write.schedule` default, 1000 ms).
pub const SAVE_DELAY: Duration = Duration::from_millis(1000);

#[derive(Default)]
struct Inner {
    data: BTreeMap<Key, Entry>,
    last_reload: Option<Duration>,
    dirty: bool,
    damaged_copy: String,
    write_failure_told: bool,
    notices: Vec<Notice>,
    /// Where a notice raised after the start goes (Python's `signal.showNotification.emit`).
    on_notice: Option<NoticeFn>,
    trace: Option<TraceFn>,
    title: Option<TitleFn>,
    history: Option<Arc<History>>,
    /// The settings History compares (Python `_history_view`): key text to the saved form.
    view: Option<BTreeMap<String, Json>>,
    /// The deferred save's delay; none: changes only set `dirty`.
    deferred: Option<Duration>,
    /// Called after every change, where Python's `Configuration.save()` was called (the
    /// watchdog's settings listener hangs on it).
    on_change: Option<ChangeFn>,
    writer: Option<WriteFn>,
    /// A deferred write is waiting (Python `deferred_write._pending`).
    pending: bool,
    timer: Option<TimerHandle>,
}

// Settings the user chooses go in History; window places, sizes and other things the program
// remembers for itself don't (Python `_HIDHIDE_PLACES`, `_NOT_IN_HISTORY`).
const HIDHIDE_PLACES: [&str; 4] = [
    "window-width",
    "window-height",
    "split-ratio",
    "module-links",
];
const NOT_IN_HISTORY: [(&str, &str, &str); 4] = [
    ("global", "general", "log-level"),
    ("global", "general", "log-when-not-responding"),
    ("display", "hidhide", "managed"),
    ("global", "trace", "keep-on"),
];

/// A setting's value as History compares it, or none for one History leaves out (Python
/// `_view_entry`).
fn view_entry(key: &Key, entry: &Entry) -> Option<Json> {
    let (section, group, name) = (key.0.as_str(), key.1.as_str(), key.2.as_str());
    if group == "internal" {
        return None;
    }
    if NOT_IN_HISTORY.contains(&(section, group, name))
        || (section, group) == ("global", "screen-saver-mode")
    {
        return None;
    }
    let hidhide = (section, group) == ("display", "hidhide");
    if !entry.expose && !hidhide {
        return None;
    }
    if hidhide && HIDHIDE_PLACES.contains(&name) {
        return None;
    }
    Some(entry.value.to_json())
}

fn settings_view(data: &BTreeMap<Key, Entry>) -> BTreeMap<String, Json> {
    data.iter()
        .filter_map(|(key, entry)| view_entry(key, entry).map(|v| (key_text(key), v)))
        .collect()
}

/// A setting that appears (registered the first time, or shown in Options from now on) is noted
/// with the value it starts with, so a change before the next save is still a change (Python
/// `_note_first_appearance`).
fn note_first_appearance(inner: &mut Inner, key: &Key) {
    let Some(entry) = inner.data.get(key) else {
        return;
    };
    let name = key_text(key);
    let shown = view_entry(key, entry);
    if let (Some(view), Some(shown)) = (inner.view.as_mut(), shown) {
        view.entry(name).or_insert(shown);
    }
}

/// The History baseline takes a setting's current value (a program-filled first-time default).
fn note_initial_value(inner: &mut Inner, key: &Key) {
    let Some(shown) = inner.data.get(key).and_then(|e| view_entry(key, e)) else {
        return;
    };
    if let Some(view) = inner.view.as_mut() {
        view.insert(key_text(key), shown);
    }
}

/// Tools > History title of a settings change (Python `settings_history_title`): the names
/// Options shows, a repeated name once.
pub fn settings_history_title(title: Option<&TitleFn>, keys: &[String]) -> String {
    let mut names: Vec<String> = Vec::new();
    for key in keys {
        let last = key.rsplit('/').next().unwrap_or(key);
        let name = title.map_or_else(|| last.to_owned(), |t| t(last, key));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    format!("Changed {}", names.join(", "))
}

/// The settings, loaded from and saved to one file.
pub struct Config {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    inner: Arc<Mutex<Inner>>,
}

const RELOAD_SKIP: Duration = Duration::from_secs(1);
const VERSION_KEY: (&str, &str, &str) = ("global", "internal", "settings-version");

fn err(message: impl Into<String>) -> GremlinError {
    GremlinError::gremlin(message)
}

/// A refusal Python has no `GremlinError` for (it indexes the value and gets a `TypeError` /
/// `IndexError`): the text is Rust-only, so nothing is logged when it is made.
fn plumbing(message: &str) -> GremlinError {
    // UNLOGGED: no Python GremlinError here; Python's list indexing raises TypeError / IndexError.
    GremlinError::Gremlin(ErrorText::unlogged(message))
}

/// Python's `str(key)` for the key tuple: `('a', 'b', 'c')`.
fn key_repr(key: &Key) -> String {
    format!(
        "({}, {}, {})",
        str_repr(&key.0),
        str_repr(&key.1),
        str_repr(&key.2)
    )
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
            inner: Arc::new(Mutex::new(Inner::default())),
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
        self.load_now();
    }

    /// Reads the file again whatever the time since the last read (the part of Python `load`
    /// after its skip check).
    pub fn load_now(&self) {
        // A save still waiting goes to disk first, so the file read is current.
        self.flush();
        log::info!(target: "system", "Loading configuration from {}.", self.path.display());
        let (json, result) = self.read_file();
        let trace = lock(&self.inner).trace.clone();
        if let Some(trace) = trace {
            trace(
                "READ",
                "Program Settings",
                "load",
                &self.path.display().to_string(),
                result,
            );
        }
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
        // A re-read keeps the defaults the options registered with (11a).
        for (key, entry) in &mut data {
            entry.default = inner.data.get(key).and_then(|e| e.default.clone());
        }
        inner.view = Some(settings_view(&data));
        inner.data = data;
        inner.last_reload = Some(self.clock.monotonic());
    }

    /// The file's top-level object; an unreadable file is kept aside and gives none.
    fn read_file(&self) -> (Map<String, Json>, &'static str) {
        if !self.path.is_file() {
            return (Map::new(), "missing");
        }
        let parsed = std::fs::read(&self.path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()))
            .and_then(|text| {
                if text.trim().is_empty() {
                    // An empty file holds no settings: the same as no file.
                    return Ok(Map::new());
                }
                match pyjson::parse(&text)? {
                    Json::Object(map) => Ok(map),
                    _ => Err("not a settings file".to_owned()),
                }
            });
        match parsed {
            Ok(map) => (map, "ok"),
            Err(reason) => {
                self.keep_damaged_file(&reason);
                (Map::new(), "damaged")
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
                        "Your settings file couldn't be read, so Gremlin-Platforms started \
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
    /// file. A failure is logged every time and noticed once per session. A write that went
    /// through is traced and the settings it changed go in History (Python `save_now`).
    pub fn save_now(&self) -> Result<()> {
        save_file(&self.path, &self.inner)
    }

    /// Turns the deferred save on (Python `Configuration.save`): from now on every change
    /// schedules one write `delay` later on the clock, a later change moves it later, and
    /// [`Config::flush`] writes a waiting one at once. `None` turns it off.
    pub fn defer_saves(&self, delay: Option<Duration>) {
        let mut inner = lock(&self.inner);
        inner.deferred = delay;
        if delay.is_none() {
            if let Some(timer) = inner.timer.take() {
                timer.cancel();
            }
        }
    }

    /// True while a deferred write is waiting (Python `deferred_write.pending`).
    pub fn save_pending(&self) -> bool {
        lock(&self.inner).pending
    }

    /// Runs the write waiting for its delay now, if there is one (Python
    /// `deferred_write.flush("configuration")`, also what `flush_all` does on quit).
    pub fn flush(&self) {
        let waiting = {
            let mut inner = lock(&self.inner);
            let waiting = std::mem::take(&mut inner.pending);
            if waiting {
                if let Some(timer) = inner.timer.take() {
                    timer.cancel();
                }
            }
            waiting
        };
        if waiting {
            // A failure is logged and noticed by `save_file`.
            let _ = save_file(&self.path, &self.inner);
        }
    }

    /// A change was made: with the deferred save on, one write is scheduled (the one waiting is
    /// moved later), as Python `save()` does after every change.
    fn after_change(&self) {
        let hook = lock(&self.inner).on_change.clone();
        if let Some(hook) = hook {
            hook();
        }
        let mut inner = lock(&self.inner);
        let Some(delay) = inner.deferred else {
            return;
        };
        if let Some(timer) = inner.timer.take() {
            timer.cancel();
        }
        inner.pending = true;
        let shared = Arc::clone(&self.inner);
        // The file as it is named now: a later path change cannot redirect it.
        let path = self.path.clone();
        inner.timer = Some(self.clock.call_after(
            "configuration save",
            delay,
            Box::new(move || {
                let waiting = std::mem::take(&mut lock(&shared).pending);
                if waiting {
                    let _ = save_file(&path, &shared);
                }
            }),
        ));
    }

    /// Hands the settings what the layers above give (Python `use()`): the activity trace, the
    /// names Options shows and the History the changed settings are recorded in. `None` keeps
    /// what was set.
    pub fn use_hooks(
        &self,
        trace: Option<TraceFn>,
        title: Option<TitleFn>,
        history: Option<Arc<History>>,
    ) {
        let mut inner = lock(&self.inner);
        if trace.is_some() {
            inner.trace = trace;
        }
        if title.is_some() {
            inner.title = title;
        }
        if history.is_some() {
            inner.history = history;
        }
    }

    /// Calls `hook` after every change, where Python's `Configuration.save()` is called
    /// (register that changed something, a set that changed the value, a purge that removed
    /// settings). It runs on the changing thread with no lock held.
    pub fn use_on_change(&self, hook: Option<ChangeFn>) {
        lock(&self.inner).on_change = hook;
    }

    /// Delivers the failed-write notice at the moment it is raised (Python's
    /// `_tell_write_failure` emitted `showNotification` there and then). Without a sink the
    /// notice waits for [`Config::take_notices`]; the program sets the sink once the start
    /// notices are told. It runs on the saving thread with no lock held.
    pub fn use_on_notice(&self, sink: Option<NoticeFn>) {
        lock(&self.inner).on_notice = sink;
    }

    /// Writes the file through `writer` instead of the built-in safe write.
    pub fn use_writer(&self, writer: Option<WriteFn>) {
        lock(&self.inner).writer = writer;
    }

    /// Where the unreadable settings file was kept (or the file's own name when it could not
    /// be moved), once; empty when nothing was damaged since the last call.
    pub fn take_damaged_copy(&self) -> String {
        std::mem::take(&mut lock(&self.inner).damaged_copy)
    }

    /// What History compares now (Python `_settings_view()`), not stored.
    pub fn current_view(&self) -> BTreeMap<String, Json> {
        settings_view(&lock(&self.inner).data)
    }

    /// Every setting as held, in key order (a copy).
    pub fn snapshot(&self) -> Vec<(Key, Entry)> {
        lock(&self.inner)
            .data
            .iter()
            .map(|(k, e)| (k.clone(), e.clone()))
            .collect()
    }

    /// Replaces every setting with `entries` as they are (no checks, no save): the settings
    /// the way a caller that held [`Config::snapshot`] puts them back.
    pub fn restore(&self, entries: Vec<(Key, Entry)>) {
        lock(&self.inner).data = entries.into_iter().collect();
    }

    /// One setting as held, if there is one.
    pub fn entry_raw(&self, key: &Key) -> Option<Entry> {
        lock(&self.inner).data.get(key).cloned()
    }

    /// The default the option registered with, if it has registered (11a).
    pub fn default_of(&self, key: &Key) -> Option<Value> {
        lock(&self.inner)
            .data
            .get(key)
            .and_then(|e| e.default.clone())
    }

    /// Puts one setting as it is (no checks, no save).
    pub fn put_raw(&self, key: Key, entry: Entry) {
        lock(&self.inner).data.insert(key, entry);
    }

    /// Writes the file to `path` now (Python `save_now(path)`: the file as it was named when
    /// the write was scheduled).
    pub fn save_now_to(&self, path: &Path) -> Result<()> {
        save_file(path, &self.inner)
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
                "Attempting to register an entry with unsupported data type: PropertyType.{} in {}",
                data_type.python_member(),
                key_repr(&key)
            )));
        }
        check_properties(data_type, &properties, &key)?;
        let mut inner = lock(&self.inner);
        let mut changed = false;
        // D-14: log lines are collected under the lock and written after it drops.
        let mut notes: Vec<String> = Vec::new();
        if let Some(entry) = inner.data.get_mut(&key) {
            if entry.properties != properties {
                notes.push(format!(
                    "Properties for parameter '{key:?}' changed, updating"
                ));
                entry.properties = properties;
                changed = true;
            }
            if entry.data_type != data_type {
                notes.push(format!(
                    "Data type for parameter '{key:?}' changed, updating from '{:?}' to '{data_type:?}'",
                    entry.data_type
                ));
                entry.data_type = data_type;
                changed = true;
            }
            if entry.expose != expose {
                entry.expose = expose;
                changed = true;
            }
            description.clone_into(&mut entry.description);
            entry.registered = true;
            // The file's value stays; the registered default is only recorded (11a).
            entry.default = Some(initial);
        } else {
            inner.data.insert(
                key.clone(),
                Entry {
                    value: initial.clone(),
                    default: Some(initial),
                    data_type,
                    description: description.to_owned(),
                    properties,
                    expose,
                    registered: true,
                },
            );
            changed = true;
        }
        note_first_appearance(&mut inner, &key);
        if changed {
            inner.dirty = true;
        }
        drop(inner);
        for note in &notes {
            log::warn!(target: "system", "{note}");
        }
        if changed {
            self.after_change();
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
            let changed = self.set_changed(
                VERSION_KEY.0,
                VERSION_KEY.1,
                VERSION_KEY.2,
                Value::Text(current_version.to_owned()),
            )?;
            // Python sets the very object it just registered, and setting the stored
            // object again counts as a change (`stored is value`): a save is made.
            if !changed {
                self.after_change();
            }
        }
        // D-14: log lines are collected under the lock and written after it drops.
        let mut notes: Vec<String> = Vec::new();
        let doomed: Vec<Key> = {
            let mut inner = lock(&self.inner);
            let doomed: Vec<Key> = inner
                .data
                .iter()
                .filter(|(key, entry)| !entry.registered && key.0 != "calibration")
                .map(|(key, _)| key.clone())
                .collect();
            for key in &doomed {
                // A retired setting: cleanup, not a problem.
                notes.push(format!(
                    "Removed setting {}: no longer used.",
                    key_text(key)
                ));
                inner.data.remove(key);
            }
            if !doomed.is_empty() {
                inner.dirty = true;
            }
            doomed
        };
        for note in &notes {
            log::info!(target: "system", "{note}");
        }
        if !doomed.is_empty() {
            self.after_change();
        }
        Ok(())
    }

    /// Sets a value of the registered type; an unchanged value is not a change.
    pub fn set(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()> {
        self.set_changed(section, group, name, value).map(|_| ())
    }

    /// [`Config::set`], telling whether the value was a change.
    pub fn set_changed(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: Value,
    ) -> Result<bool> {
        self.set_inner(section, group, name, value, false)
    }

    /// A first-time default the program fills in itself (not the user's change): set like
    /// [`Config::set`], and the History baseline takes the new value too, so the next save is
    /// not recorded as "Changed ..." (08 S16: History records the user's changes).
    pub fn set_initial(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()> {
        self.set_inner(section, group, name, value, true)
            .map(|_| ())
    }

    fn set_inner(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: Value,
        initial: bool,
    ) -> Result<bool> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        // The error is made (and logged) after the lock is released: no log line is written
        // while the Config mutex is held (D-14, logging outside locks).
        let outcome: std::result::Result<bool, String> = {
            let mut inner = lock(&self.inner);
            match inner.data.get_mut(&key) {
                None => Err(format!(
                    "No parameter with key '{}' exists.",
                    key_repr(&key)
                )),
                Some(entry) if !value.fits(entry.data_type) => Err(format!(
                    // Python's text, typo included (`gremlin/config.py` `set`).
                    "Value has wrong data type, expted: 'PropertyType.{}' got '{}'",
                    entry.data_type.python_member(),
                    value.python_type_text()
                )),
                Some(entry) => {
                    let changed = entry.value != value;
                    if changed {
                        entry.value = value;
                        inner.dirty = true;
                        if initial {
                            note_initial_value(&mut inner, &key);
                        }
                    }
                    Ok(changed)
                }
            }
        };
        let changed = outcome.map_err(err)?;
        if changed {
            self.after_change();
        }
        Ok(changed)
    }

    fn entry<T>(
        &self,
        section: &str,
        group: &str,
        name: &str,
        f: impl Fn(&Entry) -> T,
    ) -> Result<T> {
        let key: Key = (section.to_owned(), group.to_owned(), name.to_owned());
        // The guard is a statement of its own: the error is made (and logged) after it is
        // released (D-14, logging outside locks).
        let found = lock(&self.inner).data.get(&key).map(f);
        found.ok_or_else(|| err(format!("No parameter with key {} exists.", key_repr(&key))))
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
        // Python `get_calibration`: `exists` first, so a missing key is not an error line.
        if !self.exists("calibration", &uuid, &axis_id.to_string()) {
            return DEFAULT;
        }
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

/// Python `save_now`: the file written, the activity line, then History.
fn save_file(path: &Path, shared: &Mutex<Inner>) -> Result<()> {
    let (text, trace, writer) = {
        let inner = lock(shared);
        (
            to_file_text(&inner.data),
            inner.trace.clone(),
            inner.writer.clone(),
        )
    };
    let tell = |result: &str| {
        if let Some(trace) = &trace {
            trace(
                "SAVE",
                "Program Settings",
                "save",
                &path.display().to_string(),
                result,
            );
        }
    };
    let written = match writer {
        Some(writer) => writer(path, &text),
        None => write_atomic(path, &text),
    };
    match written {
        Ok(()) => {
            lock(shared).dirty = false;
            tell("ok");
            record_history(shared);
            Ok(())
        }
        Err(e) => {
            let reason = e.to_string();
            crate::module_file_io::note_io_failure(path, &e);
            let plain = crate::stores::plain_save_failure_closed(
                &path.to_string_lossy(),
                crate::module_file_io::error_class(&e),
                &reason,
            );
            tell("failed");
            log::error!(target: "system", "Settings could not be saved: {reason}");
            let mut inner = lock(shared);
            let mut deliver = None;
            if !inner.write_failure_told {
                inner.write_failure_told = true;
                let notice = Notice {
                    title: "Settings Not Saved".to_owned(),
                    message: plain,
                };
                match inner.on_notice.clone() {
                    Some(sink) => deliver = Some((sink, notice)),
                    None => inner.notices.push(notice),
                }
            }
            drop(inner);
            if let Some((sink, notice)) = deliver {
                sink(notice);
            }
            Err(GremlinError::Io {
                context: format!("writing {}", path.display()),
                source: e,
            })
        }
    }
}

/// Tools > History: the settings this save changed (only ones that were there before: a
/// setting appearing for the first time isn't a change) (Python `_record_history`).
fn record_history(shared: &Mutex<Inner>) {
    let (before, after, history, title) = {
        let mut inner = lock(shared);
        let after = settings_view(&inner.data);
        let before = inner.view.replace(after.clone());
        (before, after, inner.history.clone(), inner.title.clone())
    };
    let Some(before) = before else {
        return;
    };
    let changed: Vec<String> = after
        .iter()
        .filter(|(key, value)| before.get(*key).is_some_and(|old| old != *value))
        .map(|(key, _)| key.clone())
        .collect();
    if changed.is_empty() {
        return;
    }
    let pick = |view: &BTreeMap<String, Json>| {
        Json::Object(
            changed
                .iter()
                .filter_map(|key| view.get(key).map(|v| (key.clone(), v.clone())))
                .collect(),
        )
    };
    let Some(history) = history else {
        return;
    };
    history.record(
        "settings",
        &settings_history_title(title.as_ref(), &changed),
        serde_json::json!({ "keys": changed }),
        pick(&before),
        pick(&after),
        "save",
    );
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

fn is_float(value: &Json) -> bool {
    json_float(value).is_some()
}

/// Python `PureWindowsPath(text)` printed again (`str(Path(value))`, what `Path` settings
/// hold after a load): slashes become backslashes, repeated and trailing separators and `.`
/// parts go, an empty path is `.`; a drive, a root and a UNC share (`\\server\share\`) are kept.
pub fn normalise_path(text: &str) -> String {
    let unified = text.replace('/', "\\");
    let (drive, root, rest) = split_windows_root(&unified);
    let parts: Vec<&str> = rest
        .split('\\')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let mut out = format!("{drive}{root}{}", parts.join("\\"));
    if drive.is_empty() && root.is_empty() && parts.is_empty() {
        out.push('.');
    }
    out
}

/// `ntpath.splitroot` for a path whose slashes are already backslashes, plus pathlib's rule
/// that a UNC drive (`\\server\share`) takes the root separator.
fn split_windows_root(p: &str) -> (String, String, String) {
    let empty = String::new;
    let first = p.chars().next();
    let second = p.chars().nth(1);
    if first == Some('\\') {
        if second == Some('\\') {
            let start = if p
                .get(..8)
                .is_some_and(|h| h.eq_ignore_ascii_case("\\\\?\\UNC\\"))
            {
                8
            } else {
                2
            };
            let Some(index) = p[start..].find('\\').map(|i| i + start) else {
                return (p.to_owned(), empty(), empty());
            };
            let Some(index2) = p[index + 1..].find('\\').map(|i| i + index + 1) else {
                // `\\server\share` with nothing after: pathlib adds the root.
                return finish_unc(p, empty());
            };
            return (
                p[..index2].to_owned(),
                "\\".to_owned(),
                p[index2 + 1..].to_owned(),
            );
        }
        return (empty(), "\\".to_owned(), p[1..].to_owned());
    }
    if second == Some(':') {
        if p.chars().nth(2) == Some('\\') {
            return (p[..2].to_owned(), "\\".to_owned(), p[3..].to_owned());
        }
        return (p[..2].to_owned(), empty(), p[2..].to_owned());
    }
    (empty(), empty(), p.to_owned())
}

fn finish_unc(p: &str, rest: String) -> (String, String, String) {
    // ntpath returns the whole text as the drive; pathlib gives a four-part drive
    // (`\\server\share`) the root separator, and not `\\.\device` / `\\?\device`.
    let pieces = p.split('\\').count();
    let root = if (pieces == 4 && !matches!(p.split('\\').nth(2), Some("?" | "."))) || pieces == 6 {
        "\\"
    } else {
        ""
    };
    (p.to_owned(), root.to_owned(), rest)
}

/// Python `_required_properties`.
fn check_properties(data_type: PropertyType, props: &Map<String, Json>, key: &Key) -> Result<()> {
    // Python `_required_properties`: the property, the class `isinstance` is asked about.
    type Check = fn(&Json) -> bool;
    let int: (&str, Check) = ("<class 'int'>", |v| {
        v.is_i64() || v.is_u64() || v.is_boolean() || held_int(v)
    });
    let float: (&str, Check) = ("<class 'float'>", is_float);
    let required: Vec<(&str, (&str, Check))> = match data_type {
        PropertyType::Int => vec![("min", int), ("max", int)],
        PropertyType::Float => vec![("min", float), ("max", float)],
        PropertyType::Selection => {
            vec![("valid_options", ("<class 'list'>", |v| v.is_array()))]
        }
        PropertyType::Path => vec![("is_folder", ("<class 'bool'>", Json::is_boolean))],
        _ => Vec::new(),
    };
    for (name, (class, check)) in required {
        match props.get(name) {
            None => {
                return Err(err(format!(
                    "Missing property '{name}' of type {class} in entry '{}'",
                    key_repr(key)
                )));
            }
            Some(v) if !check(v) => {
                return Err(err(format!(
                    "Incorrect type for property '{name}', expected '{class}' but got '{}' in entry {}",
                    json_type_text(v),
                    key_repr(key)
                )));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// A big integer a file or a caller held as text (an `int` in Python).
fn held_int(v: &Json) -> bool {
    matches!(v, Json::String(s) if pyjson::held_literal(s).is_some() && !is_float(v))
}

/// Python's `str(type(value))` for a JSON value.
fn json_type_text(v: &Json) -> &'static str {
    Value::Json(v.clone()).python_type_text()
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
        default: None,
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
        T::Path => raw.as_str().map(Value::path).ok_or_else(bad),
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
        Json::String(s) => match pyjson::held_literal(s) {
            Some(literal) => out.push_str(literal),
            None => pyjson::write_string(s, out),
        },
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
                pyjson::write_string(key, out);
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

// --- the auto-load helpers (Python `get_profile`, `get_profile_with_regex`) ---

const AUTO_LOADING: (&str, &str, &str) = ("profile", "automation", "entries-auto-loading");

/// Python `os.path.normpath` on Windows: slashes become backslashes, `.` and empty parts go,
/// `..` removes the part before it (above a root it is dropped, in a relative path it stays),
/// an empty result is `.`.
fn py_normpath(text: &str) -> String {
    let unified = text.replace('/', "\\");
    let (drive, root, rest) = split_windows_root(&unified);
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if root.is_empty() {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("\\");
    if drive.is_empty() && root.is_empty() && joined.is_empty() {
        return ".".to_owned();
    }
    format!("{drive}{root}{joined}")
}

/// Paths name the same program whichever slashes or case were typed (Python `_same_program`).
pub fn same_program(a: &str, b: &str) -> bool {
    fn clean(path: &str) -> String {
        windows_lower(&py_normpath(path.trim())).replace('\\', "/")
    }
    !a.trim().is_empty() && clean(a) == clean(b)
}

/// The rows of "Auto-load profiles": `(profile path, program or pattern, ticked)`.
fn auto_loading_rows(config: &Config) -> Result<Vec<(String, String, bool)>> {
    let Value::Json(Json::Array(rows)) =
        config.value(AUTO_LOADING.0, AUTO_LOADING.1, AUTO_LOADING.2)?
    else {
        return Err(plumbing("entries-auto-loading is not a list"));
    };
    rows.iter()
        .map(|row| match row.as_array().map(Vec::as_slice) {
            Some([profile, program, ticked, ..]) => {
                Ok((json_text(profile), json_text(program), truthy(ticked)))
            }
            _ => Err(plumbing(
                "an entry of entries-auto-loading has fewer than three items",
            )),
        })
        .collect()
}

fn json_text(value: &Json) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// The profile ticked for exactly this program (Python `get_profile`), or none.
pub fn get_profile(config: &Config, exec_path: &str) -> Result<Option<String>> {
    Ok(auto_loading_rows(config)?
        .into_iter()
        .find(|(_, program, ticked)| *ticked && same_program(program, exec_path))
        .map(|(profile, _, _)| profile))
}

/// The profile for this program: the exact one first, then the first ticked pattern (rows sorted
/// by the pattern in lower case) that matches anywhere in the path, ignoring case (Python
/// `get_profile_with_regex`). A blank row, one that names a real file (exact only) and a pattern
/// that is not valid match nothing.
pub fn get_profile_with_regex(config: &Config, exec_path: &str) -> Result<Option<String>> {
    if let Some(profile) = get_profile(config, exec_path)? {
        log::info!(target: "system", "Found exact match for {exec_path}, returning {profile}");
        return Ok(Some(profile));
    }
    let mut rows = auto_loading_rows(config)?;
    rows.sort_by_key(|(_, program, _)| program.to_lowercase());
    for (profile, pattern, ticked) in rows {
        if !ticked || pattern.trim().is_empty() || Path::new(&pattern).exists() {
            continue;
        }
        let found = match fancy_regex::RegexBuilder::new(&pattern)
            .case_insensitive(true)
            .build()
        {
            Ok(re) => re.is_match(exec_path).unwrap_or(false),
            Err(_) => {
                log::warn!(target: "system", "Auto-load pattern {pattern:?} is not a valid pattern");
                continue;
            }
        };
        if found {
            log::info!(
                target: "system",
                "Found regex match in {pattern} for {exec_path}, returning {profile}"
            );
            return Ok(Some(profile));
        }
    }
    Ok(None)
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
        // Gripe 93: the file and the reason in the one wording; nothing stays open, and the
        // raw error text goes to the log only.
        let message = &notices[0].message;
        assert!(
            message.starts_with("configuration.json wasn't saved: ")
                && !message.contains("Settings could not")
                && !message.contains("still open"),
            "{message}"
        );
        // The same file is what a window asking for the last failure names.
        assert!(crate::stores::last_write_failure_notice_closed()
            .starts_with("configuration.json wasn't saved: "));
    }

    #[test]
    fn a_failed_save_after_the_start_is_delivered_at_once_and_only_once() {
        let dir = Dir::new();
        let blocked = dir.0.join("blocker");
        std::fs::write(&blocked, "x").unwrap_or_default();
        let cfg = Config::open(blocked.join("configuration.json"), Arc::new(SystemClock));
        let seen: Arc<Mutex<Vec<Notice>>> = Arc::default();
        let sink = Arc::clone(&seen);
        cfg.use_on_notice(Some(Arc::new(move |n| lock(&sink).push(n))));
        assert!(cfg.save_now().is_err());
        assert!(cfg.save_now().is_err());
        let got = lock(&seen).clone();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].title, "Settings Not Saved");
        // Delivered, so nothing is left waiting for the start's hand-over.
        assert!(cfg.take_notices().is_empty());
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
        // Type changed: the old value is kept as it is (Python `register` only
        // replaces the type).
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
            Some(Value::Int(5))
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
        // Full-width digits and non-breaking spaces: Python int() reads them.
        assert_eq!(
            parse_value(PropertyType::Int, &json!("\u{ff14}\u{ff12}")),
            Ok(Value::Int(42))
        );
        assert_eq!(
            parse_value(PropertyType::Int, &json!("\u{a0}7\u{a0}")),
            Ok(Value::Int(7))
        );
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
        pyjson::write_string(
            "Gr\u{f6}\u{df}e \u{65e5} \"q\" \\ \n \u{1}\u{1f600}\u{7f}",
            &mut out,
        );
        assert_eq!(
            out,
            "\"Gr\\u00f6\\u00dfe \\u65e5 \\\"q\\\" \\\\ \\n \\u0001\\ud83d\\ude00\\u007f\""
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
            Some(Value::Path("C:\\Users\\Test\\Gremlin Platforms".into()))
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

    // ---- Gap fixes (RUST-CFG-PATH, RUST-CFG-NAN): Python's values from `str(Path(text))` and
    // `json.loads` / `json.dumps`.

    #[test]
    fn path_values_are_normalised_as_python_does() {
        let cases: [(&str, &str); 28] = [
            ("", "."),
            (".", "."),
            ("a/b", "a\\b"),
            ("a//b/./c/", "a\\b\\c"),
            ("C:", "C:"),
            ("C:\\", "C:\\"),
            ("C:/x//y/", "C:\\x\\y"),
            ("C:rel/x", "C:rel\\x"),
            ("\\rooted\\x/", "\\rooted\\x"),
            ("\\\\srv\\share", "\\\\srv\\share\\"),
            ("\\\\srv\\share\\", "\\\\srv\\share\\"),
            ("\\\\srv\\share\\d\\..\\e", "\\\\srv\\share\\d\\..\\e"),
            ("\\\\srv", "\\\\srv"),
            ("//?/UNC/srv/share", "\\\\?\\UNC\\srv\\share\\"),
            ("\\\\?\\C:\\x", "\\\\?\\C:\\x"),
            ("\\\\.\\dev", "\\\\.\\dev"),
            ("./a/../b", "a\\..\\b"),
            (
                "c:/Users/Ünï/ファイル.json",
                "c:\\Users\\Ünï\\ファイル.json",
            ),
            ("  spaced  ", "  spaced  "),
            ("a\\\\b", "a\\b"),
            // UNC shares with a colon, recorded from Python's `str(Path(text))` (J2W1B-UNC-COLON).
            ("//localhost/C:/a.py", "\\\\localhost\\C:\\a.py"),
            ("//localhost/C:", "\\\\localhost\\C:\\"),
            ("//localhost/C:/", "\\\\localhost\\C:\\"),
            ("//srv/sh:are/x/y", "\\\\srv\\sh:are\\x\\y"),
            ("//srv/C:x", "\\\\srv\\C:x\\"),
            ("//?/C:/a", "\\\\?\\C:\\a"),
            ("//srv/share/C:/a", "\\\\srv\\share\\C:\\a"),
            ("//localhost/c:/a/../b.py", "\\\\localhost\\c:\\a\\..\\b.py"),
        ];
        for (text, want) in cases {
            assert_eq!(normalise_path(text), want, "{text:?}");
        }
        let dir = Dir::new();
        let doc = json!({"g": {"o": {"p": {
            "data_type": "path", "value": "C:/a//b/", "properties": {"is_folder": true},
            "expose": false}}}});
        std::fs::write(dir.file(), doc.to_string()).unwrap();
        let cfg = Config::open(dir.file(), Arc::new(SystemClock));
        assert_eq!(
            cfg.value("g", "o", "p").ok(),
            Some(Value::Path(r"C:\a\b".into()))
        );
    }

    #[test]
    fn python_constants_in_a_setting_do_not_damage_the_file() {
        let dir = Dir::new();
        // Python wrote: json.dumps({... "min": -inf, "max": nan, "list": [inf]})
        let text = r#"{"g": {"o": {
            "f": {"data_type": "float", "value": "1.5", "expose": false,
                  "properties": {"min": -Infinity, "max": NaN}},
            "l": {"data_type": "list", "value": [Infinity, 1, "NaN", 1e999], "expose": false,
                  "properties": {}}}}}"#;
        std::fs::write(dir.file(), text).unwrap();
        let cfg = Config::open(dir.file(), Arc::new(SystemClock));
        assert!(dir.bad_copies().is_empty());
        assert_eq!(cfg.value("g", "o", "f").ok(), Some(Value::Float(1.5)));
        let props = cfg.properties("g", "o", "f").unwrap();
        assert_eq!(json_float(&props["min"]), Some(f64::NEG_INFINITY));
        assert!(json_float(&props["max"]).is_some_and(f64::is_nan));
        // A real string "NaN" stays a string; the too-big number is infinity.
        let Ok(Value::Json(Json::Array(list))) = cfg.value("g", "o", "l") else {
            panic!("list");
        };
        assert_eq!(json_float(&list[0]), Some(f64::INFINITY));
        assert_eq!(list[2], json!("NaN"));
        assert_eq!(json_float(&list[3]), Some(f64::INFINITY));
        // Saved again as Python writes them.
        cfg.set("g", "o", "f", Value::Float(2.0)).unwrap();
        cfg.save_if_dirty().unwrap();
        let written = std::fs::read_to_string(dir.file()).unwrap();
        assert!(written.contains("\"min\": -Infinity"), "{written}");
        assert!(written.contains("\"max\": NaN"), "{written}");
        assert!(written.contains("Infinity,\n"), "{written}");
        assert!(written.contains("\"NaN\""), "{written}");
        assert!(!written.contains("py-float"), "{written}");
    }

    #[test]
    fn a_damaged_file_still_counts_as_damaged() {
        let dir = Dir::new();
        std::fs::write(dir.file(), r#"{"a": NaNa}"#).unwrap();
        let _cfg = Config::open(dir.file(), Arc::new(SystemClock));
        assert_eq!(dir.bad_copies().len(), 1);
    }

    // --- the hooks: History, trace, deferred save (Python `use()`, `save`, `_record_history`) ---

    use crate::clock::VirtualClock;
    use crate::history::{Entry as HistoryEntry, FolderFiles, HistoryHost, KeptFiles};
    use std::io;
    use std::time::UNIX_EPOCH;

    /// A History host that does nothing but name settings.
    struct Host;

    impl HistoryHost for Host {
        fn local_offset(&self, _at: f64) -> i64 {
            0
        }
        fn module_text(&self, _doc: &HistoryEntry, _shown: Option<&[String]>) -> String {
            String::new()
        }
        fn entry_title(&self, name: &str, _key: &str) -> String {
            name.to_owned()
        }
        fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Json) -> String {
            value.to_string()
        }
        fn settings_history_title(&self, keys: &[String]) -> String {
            keys.join(", ")
        }
        fn library_text(&self, _side: Option<&HistoryEntry>) -> String {
            String::new()
        }
        fn restore_library(&self, _e: &HistoryEntry, _s: Option<&HistoryEntry>) -> (bool, String) {
            (true, String::new())
        }
        fn restore_input(&self, _e: &HistoryEntry, _s: Option<&HistoryEntry>) -> (bool, String) {
            (true, String::new())
        }
        fn restore_module(
            &self,
            _e: &HistoryEntry,
            _s: &HistoryEntry,
            _k: &dyn KeptFiles,
        ) -> (bool, String) {
            (true, String::new())
        }
        fn settings_values(
            &self,
            _side: Option<&HistoryEntry>,
        ) -> std::result::Result<Vec<(String, String, String, Json)>, String> {
            Ok(Vec::new())
        }
        fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Json) {}
        fn file_exists(&self, _path: &Path) -> bool {
            false
        }
        fn inside_profiles_dir(&self, _folder: &Path) -> bool {
            false
        }
        fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
            Ok(())
        }
    }

    fn history_in(dir: &Dir, clock: Arc<dyn Clock>) -> Arc<History> {
        Arc::new(History::new(
            Box::new(FolderFiles::new(dir.0.join("history"))),
            Arc::new(Host),
            clock,
        ))
    }

    fn bool_option(cfg: &Config, group: &str, name: &str, initial: bool, expose: bool) {
        cfg.register(
            "global",
            group,
            name,
            PropertyType::Bool,
            Value::Bool(initial),
            "",
            Map::new(),
            expose,
        )
        .unwrap();
    }

    /// test_batch2_B1.py `test_a_change_before_a_new_settings_first_save_is_a_history_entry`.
    #[test]
    fn a_change_before_a_new_settings_first_save_is_a_history_entry() {
        let dir = Dir::new();
        let clock = Arc::new(VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000)));
        let cfg = Config::open(dir.file(), clock.clone());
        let history = history_in(&dir, clock);
        cfg.use_hooks(None, None, Some(Arc::clone(&history)));
        bool_option(&cfg, "general", "dark-mode", true, true);
        bool_option(&cfg, "general", "other", false, true);
        // Within the same second.
        cfg.set("global", "general", "dark-mode", Value::Bool(false))
            .unwrap();
        cfg.save_now().unwrap(); // one write
        let entries = history.entries(Some("settings"));
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e["area"], "settings");
        assert_eq!(e["title"], "Changed dark-mode");
        // The changed setting only: a first appearance isn't a change (08 S16).
        assert_eq!(e["subject"], json!({"keys": ["global/general/dark-mode"]}));
        assert_eq!(e["before"], json!({"global/general/dark-mode": "True"})); // stored as text
        assert_eq!(e["after"], json!({"global/general/dark-mode": "False"}));
        // Nothing changed since: a second save records nothing.
        cfg.save_now().unwrap();
        assert_eq!(history.entries(Some("settings")).len(), 1);
    }

    /// 08 S16, 01 S35: a first-time default the program fills in itself (`set_initial`) is not
    /// a History entry; the user's own change after it is. Fails on the old code, where the
    /// fill went through `set` and the next save recorded "Changed ..." (before the default).
    #[test]
    fn a_program_filled_first_time_default_is_not_a_history_entry() {
        let dir = Dir::new();
        let clock = Arc::new(VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000)));
        let cfg = Config::open(dir.file(), clock.clone());
        let history = history_in(&dir, clock);
        cfg.use_hooks(None, None, Some(Arc::clone(&history)));
        bool_option(&cfg, "general", "dark-mode", true, true);
        cfg.set_initial("global", "general", "dark-mode", Value::Bool(false))
            .unwrap();
        cfg.save_now().unwrap();
        assert!(history.entries(Some("settings")).is_empty());
        cfg.set("global", "general", "dark-mode", Value::Bool(true))
            .unwrap();
        cfg.save_now().unwrap();
        assert_eq!(history.entries(Some("settings")).len(), 1);
    }

    /// History is for configuration (config.py `_view_entry`): not window places, diagnostics,
    /// Screen Saver Mode, the keep-on trace, an unexposed setting or an internal one.
    #[test]
    fn history_leaves_out_what_the_program_remembers_for_itself() {
        let dir = Dir::new();
        let clock = Arc::new(VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000)));
        let cfg = Config::open(dir.file(), clock.clone());
        let history = history_in(&dir, clock);
        cfg.use_hooks(None, None, Some(Arc::clone(&history)));
        let int = |section: &str, group: &str, name: &str, expose: bool| {
            cfg.register(
                section,
                group,
                name,
                PropertyType::Int,
                Value::Int(1),
                "",
                int_range(),
                expose,
            )
            .unwrap();
        };
        int("global", "general", "log-level", true);
        int("global", "screen-saver-mode", "idle", true);
        int("global", "trace", "keep-on", true);
        int("global", "internal", "x", true);
        int("global", "general", "hidden", false);
        int("display", "hidhide", "window-width", false); // a place, even though HidHide
        int("display", "hidhide", "blocked", false); // HidHide settings need no expose
        int("global", "general", "shown", true);
        for (g, n) in [
            ("general", "log-level"),
            ("screen-saver-mode", "idle"),
            ("trace", "keep-on"),
            ("internal", "x"),
            ("general", "hidden"),
            ("general", "shown"),
        ] {
            cfg.set("global", g, n, Value::Int(2)).unwrap();
        }
        cfg.set("display", "hidhide", "window-width", Value::Int(2))
            .unwrap();
        cfg.set("display", "hidhide", "blocked", Value::Int(2))
            .unwrap();
        cfg.save_now().unwrap();
        let entries = history.entries(Some("settings"));
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0]["subject"],
            json!({"keys": ["display/hidhide/blocked", "global/general/shown"]})
        );
    }

    /// config.py `settings_history_title`: the names Options shows, a repeated name once.
    #[test]
    fn history_titles_use_the_names_options_shows() {
        let keys: Vec<String> = ["a/b/ui-scale", "a/c/tempo", "a/d/tempo"]
            .iter()
            .map(|k| (*k).to_owned())
            .collect();
        assert_eq!(
            settings_history_title(None, &keys),
            "Changed ui-scale, tempo"
        );
        let title: TitleFn = Arc::new(|name, key| match name {
            "ui-scale" => "UI scale".to_owned(),
            "tempo" => format!("Tempo {}", key.split('/').nth(1).unwrap_or("")),
            other => other.to_owned(),
        });
        assert_eq!(
            settings_history_title(Some(&title), &keys),
            "Changed UI scale, Tempo c, Tempo d"
        );
    }

    /// config.py `save()` through `deferred_write`: one write about a second after the last
    /// change; a later change moves it later; flush writes at once.
    #[test]
    fn the_deferred_save_waits_a_second_after_the_last_change() {
        let dir = Dir::new();
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let cfg = Config::open(dir.file(), Arc::new(clock.clone()));
        cfg.defer_saves(Some(SAVE_DELAY));
        let ms = Duration::from_millis;
        cfg.register(
            "global",
            "g",
            "n",
            PropertyType::Int,
            Value::Int(1),
            "",
            int_range(),
            false,
        )
        .unwrap();
        assert!(cfg.save_pending());
        clock.step(ms(900));
        assert!(!dir.file().exists());
        cfg.set("global", "g", "n", Value::Int(2)).unwrap(); // moves the write later
        clock.step(ms(900));
        assert!(!dir.file().exists(), "moved later");
        assert_eq!(clock.timers(), 1);
        clock.step(ms(100));
        assert!(dir.file().is_file());
        assert!(!cfg.is_dirty() && !cfg.save_pending());
        // An unchanged value schedules nothing.
        cfg.set("global", "g", "n", Value::Int(2)).unwrap();
        assert!(!cfg.save_pending());
        // flush (quit, or before a re-read) writes the waiting save at once.
        cfg.set("global", "g", "n", Value::Int(3)).unwrap();
        assert!(cfg.save_pending());
        cfg.flush();
        assert!(!cfg.save_pending() && !cfg.is_dirty());
        assert_eq!(clock.timers(), 0);
        assert!(std::fs::read_to_string(dir.file())
            .unwrap()
            .contains("\"3\""));
        // Removed settings are saved the same way.
        cfg.set("global", "g", "n", Value::Int(4)).unwrap();
        cfg.flush();
        let again = Config::open(dir.file(), Arc::new(clock));
        assert_eq!(again.value("global", "g", "n").ok(), Some(Value::Int(4)));
    }

    /// Python `load` flushes the waiting save first, so the file read is current.
    #[test]
    fn a_reload_writes_the_waiting_save_first() {
        let dir = Dir::new();
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let cfg = Config::open(dir.file(), Arc::new(clock.clone()));
        cfg.defer_saves(Some(SAVE_DELAY));
        cfg.register(
            "global",
            "g",
            "n",
            PropertyType::Int,
            Value::Int(7),
            "",
            int_range(),
            false,
        )
        .unwrap();
        clock.step(Duration::from_millis(1500)); // past the one-second skip
        cfg.register(
            "global",
            "g",
            "m",
            PropertyType::Int,
            Value::Int(8),
            "",
            int_range(),
            false,
        )
        .unwrap();
        // The step above wrote `n`; `m` waits. A load now keeps it.
        assert!(cfg.save_pending());
        cfg.load();
        assert_eq!(cfg.value("global", "g", "m").ok(), Some(Value::Int(8)));
    }

    type Calls = Arc<Mutex<Vec<[String; 5]>>>;

    fn recorder() -> (TraceFn, Calls) {
        let calls: Calls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let hook: TraceFn = Arc::new(move |a, b, c, d, e| {
            lock(&seen).push([a, b, c, d, e].map(str::to_owned));
        });
        (hook, calls)
    }

    /// config.py `_trace("READ"/"SAVE", "Program Settings", ...)`.
    #[test]
    fn load_and_save_are_traced() {
        let dir = Dir::new();
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let cfg = Config::open(dir.file(), Arc::new(clock.clone()));
        let (hook, calls) = recorder();
        cfg.use_hooks(Some(hook), None, None);
        let path = dir.file().display().to_string();
        let row = |a: &str, c: &str, r: &str| {
            [a, "Program Settings", c, path.as_str(), r].map(str::to_owned)
        };
        cfg.save_now().unwrap();
        assert_eq!(lock(&calls).last(), Some(&row("SAVE", "save", "ok")));
        // A second later: the file is read again.
        clock.step(Duration::from_millis(1100));
        cfg.load();
        assert_eq!(lock(&calls).last(), Some(&row("READ", "load", "ok")));
        // A file that can't be read is kept aside.
        std::fs::write(dir.file(), "{not json").unwrap();
        clock.step(Duration::from_millis(1100));
        cfg.load();
        assert_eq!(lock(&calls).last(), Some(&row("READ", "load", "damaged")));
        clock.step(Duration::from_millis(1100));
        cfg.load();
        assert_eq!(lock(&calls).last(), Some(&row("READ", "load", "missing")));
        // A write that fails.
        let blocked = dir.0.join("blocker");
        std::fs::write(&blocked, "x").unwrap();
        let bad = Config::open(blocked.join("configuration.json"), Arc::new(SystemClock));
        let (hook, calls) = recorder();
        bad.use_hooks(Some(hook), None, None);
        assert!(bad.save_now().is_err());
        assert_eq!(lock(&calls)[0][0], "SAVE");
        assert_eq!(lock(&calls)[0][4], "failed");
    }

    fn auto_loading(cfg: &Config, rows: Json) {
        cfg.register(
            "profile",
            "automation",
            "entries-auto-loading",
            PropertyType::List,
            Value::Json(json!([])),
            "",
            Map::new(),
            false,
        )
        .unwrap();
        cfg.set(
            "profile",
            "automation",
            "entries-auto-loading",
            Value::Json(rows),
        )
        .unwrap();
    }

    /// test_autoload_and_mode_prompts.py `test_typed_path_matches_whatever_the_slashes_and_case`.
    #[test]
    fn a_typed_path_matches_whatever_the_slashes_and_case() {
        let dir = Dir::new();
        let cfg = open(&dir);
        auto_loading(&cfg, json!([["game.xml", "C:\\Games\\Sim\\SIM.exe", true]]));
        assert_eq!(
            get_profile_with_regex(&cfg, "C:/Games/Sim/sim.exe").unwrap(),
            Some("game.xml".to_owned())
        );
        assert_eq!(
            get_profile(&cfg, "c:/games/./sim/../sim/sim.EXE").unwrap(),
            Some("game.xml".to_owned())
        );
        assert_eq!(get_profile(&cfg, "C:/Games/Other.exe").unwrap(), None);
        // An unticked row is never used.
        auto_loading(
            &cfg,
            json!([["game.xml", "C:\\Games\\Sim\\SIM.exe", false]]),
        );
        assert_eq!(get_profile(&cfg, "C:/Games/Sim/sim.exe").unwrap(), None);
    }

    /// test_autoload_and_mode_prompts.py `test_every_ticked_pattern_is_tried`.
    #[test]
    fn every_ticked_pattern_is_tried() {
        let dir = Dir::new();
        let cfg = open(&dir);
        auto_loading(
            &cfg,
            json!([
                ["a.xml", "alpha\\.exe$", true],
                ["b.xml", "bravo\\.exe$", true]
            ]),
        );
        assert_eq!(
            get_profile_with_regex(&cfg, "C:/x/bravo.exe").unwrap(),
            Some("b.xml".to_owned())
        );
        // Ignoring case; the exact path wins over a pattern.
        assert_eq!(
            get_profile_with_regex(&cfg, "C:/x/ALPHA.EXE").unwrap(),
            Some("a.xml".to_owned())
        );
        auto_loading(
            &cfg,
            json!([
                ["re.xml", "sim", true],
                ["exact.xml", "C:\\x\\sim.exe", true]
            ]),
        );
        assert_eq!(
            get_profile_with_regex(&cfg, "C:/x/sim.exe").unwrap(),
            Some("exact.xml".to_owned())
        );
    }

    /// test_autoload_and_mode_prompts.py `test_blank_and_broken_patterns_match_nothing`.
    #[test]
    fn blank_and_broken_patterns_match_nothing() {
        let dir = Dir::new();
        let cfg = open(&dir);
        auto_loading(
            &cfg,
            json!([
                ["blank.xml", "  ", true],
                ["broken.xml", "(unclosed", true],
                ["off.xml", "any", false]
            ]),
        );
        assert_eq!(
            get_profile_with_regex(&cfg, "C:/x/anything.exe").unwrap(),
            None
        );
        // Not registered: Python's `value` raises, so does this.
        let bare = Config::open(dir.0.join("none.json"), Arc::new(SystemClock));
        assert!(get_profile(&bare, "x").is_err());
        // Same program: blank never matches, normpath and case are ignored.
        assert!(!same_program("  ", "  "));
        assert!(same_program("C:\\A\\..\\B\\x.EXE ", "c:/b/x.exe"));
        assert!(!same_program("a.exe", "b.exe"));
    }

    /// Python's texts for a setting that does not exist (`Configuration.set` quotes the key
    /// tuple, `_retrieve_value` does not), the key printed as `str(tuple)` does; and Python's
    /// `isinstance(True, int)`: a bool is accepted for an Int setting, kept as a bool and saved
    /// as `"True"` (all checked against the program's own Python, 2026-12-11).
    #[test]
    fn missing_key_text_and_bool_in_an_int_setting_are_pythons() {
        let dir = Dir::new();
        let cfg = open(&dir);
        reg_int(&cfg, "int", 1);
        let text = |r: Result<()>| r.err().map(|e| e.to_string());
        assert_eq!(
            text(cfg.set("no", "such", "key", Value::Int(1))).as_deref(),
            Some("No parameter with key '('no', 'such', 'key')' exists.")
        );
        assert_eq!(
            text(cfg.set("it's", "g", "n", Value::Int(1))).as_deref(),
            Some(r#"No parameter with key '("it's", 'g', 'n')' exists."#)
        );
        assert_eq!(
            cfg.value("no", "such", "key")
                .err()
                .map(|e| e.to_string())
                .as_deref(),
            Some("No parameter with key ('no', 'such', 'key') exists.")
        );
        assert!(cfg
            .set("global", "general", "int", Value::Bool(true))
            .is_ok());
        assert_eq!(
            cfg.value("global", "general", "int").ok(),
            Some(Value::Bool(true))
        );
        assert!(cfg.save_now().is_ok());
        let saved: Json =
            serde_json::from_str(&std::fs::read_to_string(dir.file()).unwrap()).unwrap();
        assert_eq!(saved["global"]["general"]["int"]["value"], json!("True"));
    }

    /// Python's `Configuration.set` refusal texts (typo "expted" included), one per refused
    /// (setting type, value kind): generated with the program's own Python
    /// (`Configuration.register` then `set`, `GremlinError.value`), 87 cases.
    #[test]
    fn wrong_type_text_is_pythons() {
        const GOLDEN: [(&str, &str, &str); 87] = [
            (
                "Bool",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'int'>'"#,
            ),
            (
                "Bool",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'float'>'"#,
            ),
            (
                "Bool",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'str'>'"#,
            ),
            (
                "Bool",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'list'>'"#,
            ),
            (
                "Bool",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'dict'>'"#,
            ),
            (
                "Bool",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'NoneType'>'"#,
            ),
            (
                "Bool",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'int'>'"#,
            ),
            (
                "Bool",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'float'>'"#,
            ),
            (
                "Bool",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "Bool",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<enum 'HatDirection'>'"#,
            ),
            (
                "Int",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'float'>'"#,
            ),
            (
                "Int",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'str'>'"#,
            ),
            (
                "Int",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'list'>'"#,
            ),
            (
                "Int",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'dict'>'"#,
            ),
            (
                "Int",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'NoneType'>'"#,
            ),
            (
                "Int",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'float'>'"#,
            ),
            (
                "Int",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "Int",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.Int' got '<enum 'HatDirection'>'"#,
            ),
            (
                "Float",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'int'>'"#,
            ),
            (
                "Float",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'bool'>'"#,
            ),
            (
                "Float",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'str'>'"#,
            ),
            (
                "Float",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'list'>'"#,
            ),
            (
                "Float",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'dict'>'"#,
            ),
            (
                "Float",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'NoneType'>'"#,
            ),
            (
                "Float",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'int'>'"#,
            ),
            (
                "Float",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "Float",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.Float' got '<enum 'HatDirection'>'"#,
            ),
            (
                "List",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'int'>'"#,
            ),
            (
                "List",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'float'>'"#,
            ),
            (
                "List",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'bool'>'"#,
            ),
            (
                "List",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'str'>'"#,
            ),
            (
                "List",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'dict'>'"#,
            ),
            (
                "List",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'NoneType'>'"#,
            ),
            (
                "List",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'int'>'"#,
            ),
            (
                "List",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'float'>'"#,
            ),
            (
                "List",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "List",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.List' got '<enum 'HatDirection'>'"#,
            ),
            (
                "String",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'int'>'"#,
            ),
            (
                "String",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'float'>'"#,
            ),
            (
                "String",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'bool'>'"#,
            ),
            (
                "String",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'list'>'"#,
            ),
            (
                "String",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'dict'>'"#,
            ),
            (
                "String",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'NoneType'>'"#,
            ),
            (
                "String",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'int'>'"#,
            ),
            (
                "String",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'float'>'"#,
            ),
            (
                "String",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "String",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.String' got '<enum 'HatDirection'>'"#,
            ),
            (
                "Selection",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'int'>'"#,
            ),
            (
                "Selection",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'float'>'"#,
            ),
            (
                "Selection",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'bool'>'"#,
            ),
            (
                "Selection",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'list'>'"#,
            ),
            (
                "Selection",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'dict'>'"#,
            ),
            (
                "Selection",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'NoneType'>'"#,
            ),
            (
                "Selection",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'int'>'"#,
            ),
            (
                "Selection",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'float'>'"#,
            ),
            (
                "Selection",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "Selection",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<enum 'HatDirection'>'"#,
            ),
            (
                "HatDirection",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'int'>'"#,
            ),
            (
                "HatDirection",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'float'>'"#,
            ),
            (
                "HatDirection",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'bool'>'"#,
            ),
            (
                "HatDirection",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'str'>'"#,
            ),
            (
                "HatDirection",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'list'>'"#,
            ),
            (
                "HatDirection",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'dict'>'"#,
            ),
            (
                "HatDirection",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'NoneType'>'"#,
            ),
            (
                "HatDirection",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'int'>'"#,
            ),
            (
                "HatDirection",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'float'>'"#,
            ),
            (
                "HatDirection",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "Path",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'int'>'"#,
            ),
            (
                "Path",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'float'>'"#,
            ),
            (
                "Path",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'bool'>'"#,
            ),
            (
                "Path",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'str'>'"#,
            ),
            (
                "Path",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'list'>'"#,
            ),
            (
                "Path",
                "dict",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'dict'>'"#,
            ),
            (
                "Path",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'NoneType'>'"#,
            ),
            (
                "Path",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'int'>'"#,
            ),
            (
                "Path",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'float'>'"#,
            ),
            (
                "Path",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.Path' got '<enum 'HatDirection'>'"#,
            ),
            (
                "Dict",
                "int",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'int'>'"#,
            ),
            (
                "Dict",
                "float",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'float'>'"#,
            ),
            (
                "Dict",
                "bool",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'bool'>'"#,
            ),
            (
                "Dict",
                "str",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'str'>'"#,
            ),
            (
                "Dict",
                "list",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'list'>'"#,
            ),
            (
                "Dict",
                "none",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'NoneType'>'"#,
            ),
            (
                "Dict",
                "bigint",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'int'>'"#,
            ),
            (
                "Dict",
                "nan",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'float'>'"#,
            ),
            (
                "Dict",
                "path",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'pathlib._local.WindowsPath'>'"#,
            ),
            (
                "Dict",
                "hat",
                r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<enum 'HatDirection'>'"#,
            ),
        ];
        let dir = Dir::new();
        let cfg = open(&dir);
        for (member, kind, text) in GOLDEN {
            let name = member.to_lowercase();
            let (data_type, initial, properties) = match member {
                "Bool" => (PropertyType::Bool, Value::Bool(false), Map::new()),
                "Int" => (PropertyType::Int, Value::Int(1), int_range()),
                "Float" => (
                    PropertyType::Float,
                    Value::Float(1.0),
                    props(json!({"min": 0.0, "max": 9.0})),
                ),
                "List" => (PropertyType::List, Value::Json(json!([])), Map::new()),
                "String" => (PropertyType::String, Value::Text(String::new()), Map::new()),
                "Selection" => (
                    PropertyType::Selection,
                    Value::Text("a".to_owned()),
                    props(json!({"valid_options": ["a"]})),
                ),
                "HatDirection" => (
                    PropertyType::HatDirection,
                    Value::Hat(HatDirection::North),
                    Map::new(),
                ),
                "Path" => (
                    PropertyType::Path,
                    Value::path("."),
                    props(json!({"is_folder": false})),
                ),
                _ => (PropertyType::Dict, Value::Json(json!({})), Map::new()),
            };
            if cfg
                .register("t", "g", &name, data_type, initial, "", properties, false)
                .is_err()
            {
                panic!("register {member}");
            }
            let value = match kind {
                "int" => Value::Int(5),
                "float" => Value::Float(1.5),
                "bool" => Value::Bool(true),
                "str" => Value::Text("s".to_owned()),
                "list" => Value::Json(json!([1])),
                "dict" => Value::Json(json!({"a": 1})),
                "none" => Value::Json(Json::Null),
                "path" => Value::path("x"),
                "bigint" => Value::Json(json!("\u{0}py-int:1000000000000000000000000000000")),
                "nan" => Value::Json(json!("\u{0}py-float:NaN")),
                _ => Value::Hat(HatDirection::North),
            };
            let got = cfg.set("t", "g", &name, value).err().map(|e| e.to_string());
            assert_eq!(got.as_deref(), Some(text), "{member} <- {kind}");
        }
    }

    // ---- the wire form, the change hook, the writer ----------------------------------------

    #[test]
    fn the_wire_form_round_trips_every_kind() {
        let values = [
            Value::Text("caf\u{e9}".to_owned()),
            Value::path("C:/a/../b"),
            Value::Int(-7),
            Value::Float(1e-5),
            Value::Float(f64::INFINITY),
            Value::Bool(true),
            Value::Hat(HatDirection::SouthWest),
            Value::Json(json!({"b": [1, 1.5, null], "a": "x"})),
        ];
        for value in values {
            let (kind, text) = value.wire();
            assert_eq!(Value::from_wire(kind, &text), Ok(value.clone()), "{kind}");
        }
        assert!(Value::from_wire("int", "x").is_err());
        assert!(Value::from_wire("bool", "true").is_err());
        assert!(Value::from_wire("other", "").is_err());
    }

    #[test]
    fn the_change_hook_runs_where_python_saves() {
        let dir = Dir::new();
        let cfg = open(&dir);
        let saves = Arc::new(Mutex::new(0_u32));
        let seen = Arc::clone(&saves);
        cfg.use_on_change(Some(Arc::new(move || *lock(&seen) += 1)));
        cfg.register(
            "global",
            "general",
            "n",
            PropertyType::Int,
            Value::Int(1),
            "",
            int_range(),
            true,
        )
        .unwrap_or_default();
        assert_eq!(*lock(&saves), 1);
        // The same value again is no change; a different one is one.
        cfg.set("global", "general", "n", Value::Int(1))
            .unwrap_or_default();
        assert_eq!(*lock(&saves), 1);
        assert_eq!(
            cfg.set_changed("global", "general", "n", Value::Int(4))
                .ok(),
            Some(true)
        );
        assert_eq!(*lock(&saves), 2);
    }

    #[test]
    fn a_writer_takes_the_place_of_the_safe_write_and_its_failure_is_told() {
        let dir = Dir::new();
        let cfg = open(&dir);
        let written = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&written);
        cfg.use_writer(Some(Arc::new(move |_path, text| {
            lock(&sink).push(text.to_owned());
            Err(std::io::Error::other("Permission denied"))
        })));
        reg_int(&cfg, "n", 1);
        let failed = cfg.save_now().err().map(|e| e.to_string());
        assert!(failed.is_some_and(|text| text.contains("Permission denied")));
        assert_eq!(lock(&written).len(), 1);
        assert!(cfg.is_dirty());
        assert_eq!(cfg.take_notices().len(), 1);
    }

    #[test]
    fn load_now_reads_again_whatever_the_clock_says() {
        let dir = Dir::new();
        let cfg = open(&dir);
        reg_int(&cfg, "n", 1);
        cfg.save_now().unwrap_or_default();
        cfg.load();
        assert_eq!(cfg.count(), 1);
        write(&dir, "{}");
        cfg.load();
        assert_eq!(cfg.count(), 1, "skipped: read less than a second ago");
        cfg.load_now();
        assert_eq!(cfg.count(), 0);
    }

    #[test]
    fn a_snapshot_puts_the_settings_back_as_they_were() {
        let dir = Dir::new();
        let cfg = open(&dir);
        reg_int(&cfg, "n", 1);
        let before = cfg.snapshot();
        cfg.set("global", "general", "n", Value::Int(9))
            .unwrap_or_default();
        reg_int(&cfg, "m", 2);
        cfg.restore(before);
        assert_eq!(cfg.count(), 1);
        assert_eq!(
            cfg.value("global", "general", "n").ok(),
            Some(Value::Int(1))
        );
    }

    #[test]
    fn registering_tells_pythons_texts() {
        let dir = Dir::new();
        let cfg = open(&dir);
        let register = |data_type, value, properties| {
            cfg.register("s", "g", "n", data_type, value, "", properties, false)
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default()
        };
        assert_eq!(
            register(PropertyType::Uuid, Value::Text(String::new()), Map::new()),
            "Attempting to register an entry with unsupported data type: PropertyType.UUID in ('s', 'g', 'n')"
        );
        assert_eq!(
            register(PropertyType::Int, Value::Int(1), props(json!({"max": 3}))),
            "Missing property 'min' of type <class 'int'> in entry '('s', 'g', 'n')'"
        );
        assert_eq!(
            register(
                PropertyType::Float,
                Value::Float(1.0),
                props(json!({"min": 1, "max": 3.0}))
            ),
            "Incorrect type for property 'min', expected '<class 'float'>' but got '<class 'int'>' in entry ('s', 'g', 'n')"
        );
    }

    /// 11a: a new option records its default; an option already in the file keeps the file's
    /// value and records the registered default; an entry never registered has none.
    /// Fails on the old code: `Entry` had no default (`default_of` did not exist).
    #[test]
    fn entry_keeps_its_registered_default() {
        let dir = Dir::new();
        write(
            &dir,
            &json!({"global": {"general": {"a": entry("int", json!("7"))}}}).to_string(),
        );
        let cfg = open(&dir);
        cfg.load_now();
        let key = |n: &str| ("global".to_owned(), "general".to_owned(), n.to_owned());
        assert_eq!(cfg.default_of(&key("a")), None);
        reg_int(&cfg, "a", 3);
        reg_int(&cfg, "b", 5);
        assert_eq!(
            cfg.value("global", "general", "a").ok(),
            Some(Value::Int(7))
        );
        assert_eq!(cfg.default_of(&key("a")), Some(Value::Int(3)));
        assert_eq!(cfg.default_of(&key("b")), Some(Value::Int(5)));
        cfg.set("global", "general", "b", Value::Int(9))
            .unwrap_or_default();
        assert_eq!(cfg.default_of(&key("b")), Some(Value::Int(5)));
        assert_eq!(cfg.default_of(&key("zz")), None);
    }
}
