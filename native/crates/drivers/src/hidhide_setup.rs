// SPDX-License-Identifier: GPL-3.0-only

//! The saved HidHide setup: program list, device photos and links, list mode, hidden devices,
//! cloak, managed flag, and writing them to the driver. Python `gremlin/hidhide_setup.py`.
//!
//! The driver is the [`HidHide`] trait of [`crate::hidhide`]; the program's settings are the
//! [`Settings`] seam ([`Config`] implements it); the system log and the Input Tester link are
//! the [`SetupEnv`] seam. [`Setup`] holds the three and the last write error
//! ([`Setup::settings_error`], Python's module global).
//!
//! Differences from Python:
//! * The Python module's functions are methods of [`Setup`].
//! * A row of the saved program list whose `name` or `path` is not text is shown as
//!   Python's `str()` of the JSON value only for the kinds `py_repr::value_str` knows; lists
//!   and objects give Python's repr as well. (The program never writes such rows.)
//! * [`to_local_file`] reads a `file:` URL as `QUrl.toLocalFile()` does for the forms the
//!   file dialog gives (checked against Qt over fixed URLs); a URL Qt reads as invalid
//!   answers "" here only for the forms in the golden file.
//! * Python's `tester_link()` (the Input Tester link module, or `None` when it cannot be
//!   imported) is [`SetupEnv::tester_link`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::config::{Config, PropertyType, Value as ConfigValue};
use gremlin_core::py_repr::{str_repr, value_str};
use gremlin_core::pyjson::{self, Style};
use gremlin_core::pytext;
use serde_json::{Map, Value};

use crate::hidhide::{gaming_only_rows, vid_pid, HidDevice, HidHide, HidSystem};

pub const CFG_SECTION: &str = "display";
pub const CFG_GROUP: &str = "hidhide";
pub const CFG_GAMES: &str = "games";
pub const CFG_PHOTOS: &str = "photos";
pub const CFG_LINKS: &str = "module-links";
pub const CFG_LIST_MODE: &str = "list-mode";
pub const CFG_HIDDEN: &str = "hidden-devices";
pub const CFG_CLOAK: &str = "cloak";
pub const CFG_MANAGED: &str = "managed";
pub const CFG_GAMING: &str = "gaming-only";
pub const CFG_WINDOW_W: &str = "window-width";
pub const CFG_WINDOW_H: &str = "window-height";
pub const CFG_SPLIT: &str = "split-ratio";
const ON_START_SECTION: &str = "global";
const ON_START_GROUP: &str = "general";
const ON_START_NAME: &str = "hidhide-on-start";

/// The level of a "system" log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warning,
}

impl Level {
    /// Python's level name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warning => "WARNING",
        }
    }
}

/// A saved setting's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingValue {
    Text(String),
    Int(i64),
    Bool(bool),
}

/// One option to register (Python `cfg.register(...)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionSpec {
    pub section: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub default: SettingValue,
    pub description: &'static str,
    /// The `min` and `max` properties of an `Int` option.
    pub range: Option<(i64, i64)>,
    pub expose: bool,
}

impl OptionSpec {
    /// Python's `PropertyType` name.
    pub fn type_name(&self) -> &'static str {
        match self.default {
            SettingValue::Text(_) => "String",
            SettingValue::Int(_) => "Int",
            SettingValue::Bool(_) => "Bool",
        }
    }
}

/// The program's settings (`gremlin.config.Configuration`). Errors are the exception text.
pub trait Settings {
    fn register(&self, option: &OptionSpec) -> Result<(), String>;
    fn get(&self, section: &str, group: &str, name: &str) -> Result<SettingValue, String>;
    fn set(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: SettingValue,
    ) -> Result<(), String>;
}

impl Settings for Config {
    fn register(&self, option: &OptionSpec) -> Result<(), String> {
        let (data_type, initial) = match &option.default {
            SettingValue::Text(t) => (PropertyType::String, ConfigValue::Text(t.clone())),
            SettingValue::Int(i) => (PropertyType::Int, ConfigValue::Int(*i)),
            SettingValue::Bool(b) => (PropertyType::Bool, ConfigValue::Bool(*b)),
        };
        let mut properties = Map::new();
        if let Some((min, max)) = option.range {
            properties.insert("min".to_owned(), Value::from(min));
            properties.insert("max".to_owned(), Value::from(max));
        }
        Config::register(
            self,
            option.section,
            option.group,
            option.name,
            data_type,
            initial,
            option.description,
            properties,
            option.expose,
        )
        .map_err(|e| e.to_string())
    }

    fn get(&self, section: &str, group: &str, name: &str) -> Result<SettingValue, String> {
        match Config::value(self, section, group, name).map_err(|e| e.to_string())? {
            ConfigValue::Text(t) | ConfigValue::Path(t) => Ok(SettingValue::Text(t)),
            ConfigValue::Int(i) => Ok(SettingValue::Int(i)),
            ConfigValue::Bool(b) => Ok(SettingValue::Bool(b)),
            other => Err(format!("unexpected value {other:?}")),
        }
    }

    fn set(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: SettingValue,
    ) -> Result<(), String> {
        let value = match value {
            SettingValue::Text(t) => ConfigValue::Text(t),
            SettingValue::Int(i) => ConfigValue::Int(i),
            SettingValue::Bool(b) => ConfigValue::Bool(b),
        };
        Config::set(self, section, group, name, value).map_err(|e| e.to_string())
    }
}

/// What the setup writes to and asks outside the driver and the settings.
pub trait SetupEnv {
    /// `_hh_log(text, level)`: the line `HidHide <text>` in the system log.
    fn hh_log(&self, text: &str, level: Level);
    /// A system-log error line with the exception (`logging.exception`).
    fn log_exception(&self, text: &str);
    /// Is there an Input Tester link (Python: `gremlin.input_tester_link` imports)?
    fn tester_link(&self) -> bool;
    /// `input_tester_link.hidhide_changed(what)`; `Err` is the exception.
    fn tester_hidhide_changed(&self, what: &str) -> Result<(), String>;
    /// `input_tester_link.record_hidhide_change(what)`; `Err` is the exception.
    fn tester_record_change(&self, what: &str) -> Result<(), String>;
}

fn text(default: &str) -> SettingValue {
    SettingValue::Text(default.to_owned())
}

/// The options the HidHide setup registers, in Python's order.
pub fn options() -> Vec<OptionSpec> {
    let opt = |name: &'static str, default: SettingValue, description: &'static str| OptionSpec {
        section: CFG_SECTION,
        group: CFG_GROUP,
        name,
        default,
        description,
        range: None,
        expose: false,
    };
    let sized =
        |name: &'static str, default: i64, description: &'static str, min: i64, max: i64| {
            OptionSpec {
                range: Some((min, max)),
                ..opt(name, SettingValue::Int(default), description)
            }
        };
    vec![
        opt(
            CFG_GAMES,
            text("[]"),
            "Hardware Hide game whitelist (name + exe path).",
        ),
        opt(
            CFG_PHOTOS,
            text("{}"),
            "Hardware Hide device photos keyed by instance id.",
        ),
        opt(
            CFG_LINKS,
            text("{}"),
            "Hardware Hide device to input or output module.",
        ),
        opt(
            CFG_LIST_MODE,
            text(""),
            "Hardware Hide program list mode: allow or block.",
        ),
        opt(
            CFG_HIDDEN,
            text(""),
            "Hardware Hide device instance ids that stay hidden.",
        ),
        opt(CFG_CLOAK, text(""), "Hardware Hide enforcement: on or off."),
        opt(
            CFG_MANAGED,
            text(""),
            "Set after the user saves HidHide Enabled. Empty means leave the driver alone.",
        ),
        OptionSpec {
            section: ON_START_SECTION,
            group: ON_START_GROUP,
            name: ON_START_NAME,
            default: SettingValue::Bool(false),
            description: "Turn HidHide on when the program starts.",
            range: None,
            expose: true,
        },
        opt(
            CFG_GAMING,
            text(""),
            "Limit the HidHide device list to game controllers.",
        ),
        sized(CFG_WINDOW_W, 720, "Hardware Hide window width.", 480, 8000),
        sized(CFG_WINDOW_H, 640, "Hardware Hide window height.", 360, 8000),
        sized(
            CFG_SPLIT,
            600,
            "Hardware Hide device list share of the splitter, in thousandths.",
            150,
            850,
        ),
    ]
}

/// One program in the saved list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub name: String,
    pub path: String,
}

/// The saved HidHide setup over a driver, the settings and the program's log.
pub struct Setup<'a> {
    pub settings: &'a dyn Settings,
    pub driver: &'a dyn HidHide,
    pub env: &'a dyn SetupEnv,
    settings_error: Arc<Mutex<String>>,
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `Path(path).stem`.
fn stem(path: &str) -> String {
    let name = crate::hidhide::app_name(path);
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[..i].to_owned(),
        _ => name,
    }
}

impl<'a> Setup<'a> {
    pub fn new(settings: &'a dyn Settings, driver: &'a dyn HidHide, env: &'a dyn SetupEnv) -> Self {
        Self {
            settings,
            driver,
            env,
            settings_error: Arc::default(),
        }
    }

    /// A setup that shares `error` (Python's module global) with other `Setup`s over the same
    /// settings, so a caller that makes one per call keeps the last write failure.
    pub fn sharing(
        settings: &'a dyn Settings,
        driver: &'a dyn HidHide,
        env: &'a dyn SetupEnv,
        error: Arc<Mutex<String>>,
    ) -> Self {
        Self {
            settings,
            driver,
            env,
            settings_error: error,
        }
    }

    fn hh(&self, text: &str) {
        self.env.hh_log(text, Level::Debug);
    }

    fn hh_at(&self, text: &str, level: Level) {
        self.env.hh_log(text, level);
    }

    /// Registers the options; a failure is logged (Python logs it on every call that fails).
    pub fn ensure_options(&self) {
        for option in options() {
            if self.settings.register(&option).is_err() {
                self.env.log_exception("HidHide settings not registered");
                return;
            }
        }
    }

    fn raw(&self, section: &str, group: &str, name: &str) -> Result<SettingValue, String> {
        self.ensure_options();
        self.settings.get(section, group, name)
    }

    /// `str(value or default)`.
    fn raw_text(&self, name: &str, default: &str) -> Result<String, String> {
        let value = self.raw(CFG_SECTION, CFG_GROUP, name)?;
        Ok(match value {
            SettingValue::Text(t) if !t.is_empty() => t,
            SettingValue::Int(i) if i != 0 => i.to_string(),
            SettingValue::Bool(true) => "True".to_owned(),
            _ => default.to_owned(),
        })
    }

    /// The last HidHide setting that could not be saved ("" when none).
    pub fn settings_error(&self) -> String {
        self.settings_error
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    pub fn clear_settings_error(&self) {
        if let Ok(mut error) = self.settings_error.lock() {
            error.clear();
        }
    }

    fn write_failed(&self, why: &str) {
        let message = format!("Could not save the HidHide settings: {why}");
        if let Ok(mut error) = self.settings_error.lock() {
            error.clone_from(&message);
        }
        self.hh_at(&message, Level::Warning);
    }

    /// A write to a saved setting; a failure is remembered and logged, never raised.
    fn put(&self, section: &str, group: &str, name: &str, value: SettingValue) -> bool {
        self.ensure_options();
        match self.settings.set(section, group, name, value) {
            Ok(()) => true,
            Err(why) => {
                self.write_failed(&why);
                false
            }
        }
    }

    fn put_text(&self, name: &str, value: &str) -> bool {
        self.put(
            CFG_SECTION,
            CFG_GROUP,
            name,
            SettingValue::Text(value.to_owned()),
        )
    }

    // ------------------------------------------------------------ games

    pub fn load_games(&self) -> Result<Vec<Game>, String> {
        let raw = self.raw_text(CFG_GAMES, "[]")?;
        let Ok(Value::Array(rows)) = pyjson::parse(&raw) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for row in &rows {
            let Value::Object(row) = row else { continue };
            let path = if truthy(row.get("path")) {
                pytext::strip(&value_str(&row["path"])).to_owned()
            } else {
                String::new()
            };
            if path.is_empty() {
                continue;
            }
            let name = if truthy(row.get("name")) {
                value_str(&row["name"])
            } else {
                stem(&path)
            };
            out.push(Game { name, path });
        }
        out.sort_by_cached_key(|g| pytext::lower(&g.name));
        Ok(out)
    }

    pub fn save_games(&self, rows: &[Game]) {
        let list: Vec<Value> = rows
            .iter()
            .map(|r| {
                let mut o = Map::new();
                o.insert("name".to_owned(), Value::from(r.name.as_str()));
                o.insert("path".to_owned(), Value::from(r.path.as_str()));
                Value::Object(o)
            })
            .collect();
        let packed = pyjson::dumps(&Value::Array(list), &Style::DEFAULT);
        if self.put_text(CFG_GAMES, &packed) {
            self.hh(&format!("saved games count={}", rows.len()));
        }
    }

    // ------------------------------------------------------------ photos and links

    fn load_dict(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        let raw = self.raw_text(name, "{}")?;
        let Ok(Value::Object(map)) = pyjson::parse(&raw) else {
            return Ok(Vec::new());
        };
        Ok(map
            .iter()
            .filter(|(k, v)| !k.is_empty() && truthy(Some(v)))
            .map(|(k, v)| (k.clone(), value_str(v)))
            .collect())
    }

    fn save_dict(&self, name: &str, rows: &[(String, String)]) {
        let map: Map<String, Value> = rows
            .iter()
            .map(|(k, v)| (k.clone(), Value::from(v.as_str())))
            .collect();
        self.put_text(name, &pyjson::dumps(&Value::Object(map), &Style::DEFAULT));
    }

    pub fn load_photos(&self) -> Result<Vec<(String, String)>, String> {
        self.load_dict(CFG_PHOTOS)
    }

    pub fn save_photos(&self, rows: &[(String, String)]) {
        self.save_dict(CFG_PHOTOS, rows);
    }

    pub fn load_links(&self) -> Result<Vec<(String, String)>, String> {
        self.load_dict(CFG_LINKS)
    }

    pub fn save_links(&self, rows: &[(String, String)]) {
        self.save_dict(CFG_LINKS, rows);
    }

    /// At a device scan: forgets the photo and link of every HidHide entry whose linked device
    /// `label_gone(name)` says is forgotten (no module file, not plugged in: D-02-GL243-FORGET).
    /// Only the program's own settings; the HidHide driver is not touched.
    pub fn forget_devices(&self, label_gone: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let mut links = self.load_links()?;
        let mut instances: Vec<String> = Vec::new();
        for (key, label) in &links {
            let upper = pytext::upper(key);
            if label_gone(label) && !instances.contains(&upper) {
                instances.push(upper);
            }
        }
        if instances.is_empty() {
            return Ok(());
        }
        instances.sort();
        self.hh(&format!(
            "forgot photo and link of {}",
            list_repr(&instances)
        ));
        let mut photos = self.load_photos()?;
        drop_instances(&mut links, &instances);
        self.save_links(&links);
        if drop_instances(&mut photos, &instances) {
            self.save_photos(&photos);
        }
        Ok(())
    }

    /// A photo of a device that isn't in the full HID list and has no link to a device (so no
    /// module file) is forgotten (D-02-GL243-FORGET). `rows` are the lists of instance ids of
    /// the devices the full list holds.
    pub fn forget_unlisted_photos(&self, rows: &[Vec<String>]) -> Result<(), String> {
        let present: Vec<String> = rows
            .iter()
            .flatten()
            .filter(|i| !i.is_empty())
            .map(|i| pytext::upper(i))
            .collect();
        let linked: Vec<String> = self
            .load_links()?
            .iter()
            .map(|(k, _)| pytext::upper(k))
            .collect();
        let mut photos = self.load_photos()?;
        let mut gone: Vec<String> = Vec::new();
        for (key, _) in &photos {
            let upper = pytext::upper(key);
            if !present.contains(&upper) && !linked.contains(&upper) && !gone.contains(&upper) {
                gone.push(upper);
            }
        }
        if !gone.is_empty() && drop_instances(&mut photos, &gone) {
            gone.sort();
            self.hh(&format!("forgot photo of {}", list_repr(&gone)));
            self.save_photos(&photos);
        }
        Ok(())
    }

    // ------------------------------------------------------------ the small settings

    /// True is Block list, False is Allow list, None if the user has not chosen.
    pub fn saved_block_list(&self) -> Result<Option<bool>, String> {
        let raw = pytext::lower(pytext::strip(&self.raw_text(CFG_LIST_MODE, "")?));
        Ok(match raw.as_str() {
            "block" => Some(true),
            "allow" => Some(false),
            _ => None,
        })
    }

    pub fn save_list_mode(&self, block: bool) {
        self.put_text(CFG_LIST_MODE, if block { "block" } else { "allow" });
    }

    /// None means this install has not stored a device list yet.
    pub fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        let raw = self.raw_text(CFG_HIDDEN, "")?;
        if pytext::strip(&raw).is_empty() {
            return Ok(None);
        }
        let Ok(Value::Array(items)) = pyjson::parse(&raw) else {
            return Ok(None);
        };
        Ok(Some(
            items
                .iter()
                .map(value_str)
                .filter(|t| !pytext::strip(t).is_empty())
                .collect(),
        ))
    }

    pub fn save_hidden(&self, ids: &[String]) {
        let mut kept: Vec<String> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for item in ids {
            let text = pytext::strip(item);
            let key = pytext::upper(text);
            if text.is_empty() || seen.contains(&key) {
                continue;
            }
            seen.push(key);
            kept.push(text.to_owned());
        }
        let list = Value::Array(kept.iter().map(|s| Value::from(s.as_str())).collect());
        self.put_text(CFG_HIDDEN, &pyjson::dumps(&list, &Style::DEFAULT));
    }

    pub fn saved_cloak(&self) -> Result<Option<bool>, String> {
        let raw = pytext::lower(pytext::strip(&self.raw_text(CFG_CLOAK, "")?));
        Ok(match raw.as_str() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    }

    pub fn save_cloak(&self, on: bool) {
        self.put_text(CFG_CLOAK, if on { "on" } else { "off" });
    }

    pub fn start_enabled(&self) -> Result<bool, String> {
        Ok(
            match self.raw(ON_START_SECTION, ON_START_GROUP, ON_START_NAME)? {
                SettingValue::Bool(b) => b,
                SettingValue::Int(i) => i != 0,
                SettingValue::Text(t) => !t.is_empty(),
            },
        )
    }

    pub fn save_start(&self, on: bool) {
        self.put(
            ON_START_SECTION,
            ON_START_GROUP,
            ON_START_NAME,
            SettingValue::Bool(on),
        );
    }

    pub fn saved_gaming_only(&self) -> Result<bool, String> {
        Ok(pytext::lower(pytext::strip(&self.raw_text(CFG_GAMING, "")?)) == "on")
    }

    pub fn save_gaming_only(&self, on: bool) {
        self.put_text(CFG_GAMING, if on { "on" } else { "off" });
    }

    pub fn hidhide_managed(&self) -> Result<bool, String> {
        Ok(pytext::lower(pytext::strip(&self.raw_text(CFG_MANAGED, "")?)) == "yes")
    }

    pub fn mark_managed(&self) {
        self.put_text(CFG_MANAGED, "yes");
    }

    pub fn clear_managed(&self) {
        self.put_text(CFG_MANAGED, "");
    }

    // ------------------------------------------------------------ the Input Tester link

    /// Notes the change (what: program list, cloak, hidden devices, mode, settings); a running
    /// Input Tester gets a new expected.json.
    pub fn tell_link_hidhide_changed(&self, what: &str) {
        if !self.env.tester_link() {
            return;
        }
        if self.env.tester_hidhide_changed(what).is_err() {
            self.env
                .log_exception("Input Tester expected list not updated");
        }
    }

    // ------------------------------------------------------------ applying to the driver

    /// Write Allow list until the user picks Block list.
    fn apply_saved_list_mode(&self) -> Result<bool, String> {
        let choice = match self.saved_block_list()? {
            Some(choice) => choice,
            None => {
                self.save_list_mode(false);
                false
            }
        };
        if self.driver.inverse() != choice && !self.driver.set_inverse(choice) {
            return Ok(self.driver.inverse());
        }
        Ok(choice)
    }

    /// Write the saved device list. A new install hides nothing.
    fn apply_saved_hidden(&self) -> Result<(), String> {
        let saved = match self.saved_hidden()? {
            Some(saved) => saved,
            None => {
                self.save_hidden(&[]);
                Vec::new()
            }
        };
        self.driver.set_blacklist(&saved);
        Ok(())
    }

    /// Write HidHide Enabled. The unset value is off, and it is not taken from the driver.
    fn apply_saved_cloak(&self) -> Result<bool, String> {
        let choice = match self.saved_cloak()? {
            Some(choice) => choice,
            None => {
                self.save_cloak(false);
                false
            }
        };
        if self.driver.active() != choice {
            self.driver.set_active(choice);
        }
        Ok(choice)
    }

    /// If Automatically Start is on, turn on Gremlin control and HidHide Enabled.
    pub fn apply_on_start(&self) -> Result<(), String> {
        self.ensure_options();
        if !self.start_enabled()? {
            self.hh_at("start skipped, Automatically Start is off", Level::Info);
            return Ok(());
        }
        if !self.driver.driver_present() {
            self.hh_at("start skipped, driver not present", Level::Warning);
            return Ok(());
        }
        self.hh_at("Automatically Start", Level::Info);
        self.mark_managed();
        self.save_cloak(true);
        self.apply_saved_list()?;
        self.tell_link_hidhide_changed("settings");
        Ok(())
    }

    /// Write Gremlin's saved HidHide settings after the user has saved HidHide Enabled.
    pub fn apply_saved_list(&self) -> Result<(), String> {
        if !self.driver.driver_present() {
            self.hh_at("apply skipped, driver not present", Level::Warning);
            return Ok(());
        }
        if !self.hidhide_managed()? {
            self.hh_at("apply skipped, Gremlin control is off", Level::Info);
            return Ok(());
        }
        self.hh_at("apply saved list", Level::Info);
        let inverse = self.apply_saved_list_mode()?;
        self.hh_at(
            &format!("list mode block={}", py_bool(inverse)),
            Level::Info,
        );
        let gremlin = self.driver.gremlin_exe();
        let gremlin_image = self.driver.full_image_name(&gremlin);
        let mut drop: Vec<String> = Vec::new();
        if inverse {
            if !gremlin.is_empty() {
                drop.push(pytext::lower(&gremlin));
            }
            if !gremlin_image.is_empty() {
                drop.push(pytext::lower(&gremlin_image));
            }
        }
        let mut wanted: Vec<String> = Vec::new();
        for row in self.load_games()? {
            let image = self.driver.full_image_name(&row.path);
            if image.is_empty() {
                self.hh_at(
                    &format!("game path not converted {}", row.path),
                    Level::Warning,
                );
            } else {
                wanted.push(image);
            }
        }
        if !inverse && !gremlin_image.is_empty() {
            wanted.push(gremlin_image);
        } else if !inverse && gremlin_image.is_empty() {
            self.hh_at(
                &format!("gremlin path not converted {gremlin}"),
                Level::Warning,
            );
        }
        let mut merged: Vec<String> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for item in wanted {
            let key = pytext::lower(&item);
            if seen.contains(&key) || item.is_empty() || drop.contains(&key) {
                continue;
            }
            seen.push(key);
            merged.push(item);
        }
        self.hh_at(
            &format!(
                "whitelist count={} inverse={}",
                merged.len(),
                py_bool(inverse)
            ),
            Level::Info,
        );
        self.driver.set_whitelist(&merged);
        self.apply_saved_hidden()?;
        let cloak = self.apply_saved_cloak()?;
        self.hh_at(&format!("cloak={}", py_bool(cloak)), Level::Info);
        // Programs started before this need a restart (D-02 addendum item 4).
        if self.env.tester_link() && self.env.tester_record_change("settings").is_err() {
            self.env.log_exception("HidHide change not noted");
        }
        Ok(())
    }
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

/// `repr(list_of_str)`.
fn list_repr(items: &[String]) -> String {
    let parts: Vec<String> = items.iter().map(|i| str_repr(i)).collect();
    format!("[{}]", parts.join(", "))
}

/// Removes the rows whose key (upper-cased) is in `instances`; true when any went.
fn drop_instances(rows: &mut Vec<(String, String)>, instances: &[String]) -> bool {
    let before = rows.len();
    rows.retain(|(key, _)| !instances.contains(&pytext::upper(key)));
    rows.len() != before
}

// ---------------------------------------------------------------- Reset Devices rows

/// One HID collection of a USB device, as Reset Devices reads it (the same fields as
/// `gremlin_os_win::device_reset::Row`; the crates do not share a type, so the app copies it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetRow {
    pub hid_id: String,
    pub usb_id: String,
    /// The USB device's parent and grandparent ids, and their descriptions (the ViGEm bus
    /// shows there).
    pub bus_id: String,
    pub bus_desc: String,
    pub name: String,
    pub windows_name: String,
    pub vid: i64,
    pub pid: i64,
}

/// Python `device_reset._rows_from_groups`: the raw rows (one per HID collection) from the
/// rows of the Hardware Hide device list, each collection with its USB parent; a collection
/// without a USB parent is skipped.
pub fn reset_rows(groups: &[HidDevice], sys: &dyn HidSystem) -> Vec<ResetRow> {
    let describe = |instance: &str| {
        if instance.is_empty() {
            String::new()
        } else {
            sys.description(instance)
        }
    };
    let mut rows = Vec::new();
    for group in gaming_only_rows(groups) {
        for hid in &group.instance_ids {
            let usb = sys.parent_instance(hid);
            if usb.is_empty() {
                continue;
            }
            // A composite device's HID parent is an interface (MI_xx); look two levels up for
            // the ViGEm bus.
            let up1 = sys.parent_instance(&usb);
            let up2 = if up1.is_empty() {
                String::new()
            } else {
                sys.parent_instance(&up1)
            };
            let (vid, pid) = vid_pid(&usb);
            rows.push(ResetRow {
                hid_id: hid.clone(),
                usb_id: usb.clone(),
                bus_id: format!("{up1} {up2}"),
                bus_desc: format!("{} {}", describe(&up1), describe(&up2)),
                name: group.name.clone(),
                windows_name: describe(&usb),
                vid: i64::from(vid.unwrap_or(0)),
                pid: i64::from(pid.unwrap_or(0)),
            });
        }
    }
    rows
}

// ---------------------------------------------------------------- photo URLs

/// `QUrl(text).toLocalFile()`: the path of a `file:` URL ("" for any other URL).
pub fn to_local_file(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once(':') else {
        return String::new();
    };
    if !scheme.eq_ignore_ascii_case("file") {
        return String::new();
    }
    let rest = rest.split('#').next().unwrap_or("");
    let rest = rest.split('?').next().unwrap_or("");
    let (host, path) = match rest.strip_prefix("//") {
        Some(after) => match after.find('/') {
            Some(i) => (&after[..i], &after[i..]),
            None => (after, ""),
        },
        None => ("", rest),
    };
    let path = percent_decode(path);
    let host = percent_decode(host).to_lowercase();
    if !host.is_empty() {
        return format!("//{host}{path}");
    }
    // "/C:/x" is "C:/x" on Windows.
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        return path[1..].to_owned();
    }
    path
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `PureWindowsPath(path).as_uri()` for an absolute path: `file:///C:/a%20b.png`, or
/// `file://server/share/a.png`. "" for a path that is not absolute (Python raises).
pub fn as_uri(path: &str) -> String {
    let text = path.replace('\\', "/");
    let quote = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
                out.push(char::from(b));
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    };
    let bytes = text.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/' {
        format!("file:///{}:{}", &text[..1], quote(&text[2..]))
    } else if text.starts_with("//") {
        format!("file:{}", quote(&text))
    } else {
        String::new()
    }
}

/// `file_url(path)`: the file's `file:` URL; "" when it isn't a file. (Python: `resolve()`.)
pub fn file_url(path: &Path) -> String {
    if !path.is_file() {
        return String::new();
    }
    let resolved: PathBuf = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.display().to_string();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned(),
    };
    as_uri(&text)
}

/// The picture for a device card: the picked file (a URL); "" when one was picked but is no
/// longer there (no picture until another is picked); `None` when none was picked (the
/// module's photo is shown).
pub fn card_photo(stored: &str) -> Option<String> {
    if stored.is_empty() {
        return None;
    }
    let path = if stored.starts_with("file:") {
        to_local_file(stored)
    } else {
        stored.to_owned()
    };
    Some(file_url(Path::new(&path)))
}

#[cfg(test)]
mod tests;
