// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the HidHide window (Tools > Device Setup > HidHide, 02 S60-S124):
//! [`RustHidHideBackend`] is [`HidHideBackend`] over the owners of the HidHide
//! driver, the saved setup, the process paths, the device reset and the Input
//! Tester link.
//!
//! The owners: the driver client (`gremlin_drivers::hidhide::HidHide`), the saved setup
//! (`gremlin_drivers::hidhide_setup::Setup` over a [`Settings`] seam and a [`SetupEnv`]),
//! the process checks (`gremlin_os_win::process_paths`) and the Reset Devices listing. This
//! file does the work on top of them: the argument and result shapes, the
//! try/except and the log line around each call (a call that raises is logged as
//! `HidHide: <name> failed: <text>` and reads as its default), the programs list work
//! (`add_game_rows`, `same_path`), the picture path, the Input Tester's result and
//! datetimes, the window size and divider settings.
//!
//! Behind ports, because their owner is not Rust yet or is the shell's: the Input Tester link
//! ([`TesterLink`]), the controllers Gremlin knows ([`DillDevices`]), the module pictures
//! ([`ModulePhotos`]), the divider shares ([`SplitShares`], with [`PlacementSplits`] over the
//! window placement store), the browser and the Game Controllers panel ([`Shell`]).
//! Nothing here touches the HidHide driver but through the [`HidHide`] trait.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::fingerprint::windows_lower;
use gremlin_core::history_modules::resolve;
use gremlin_core::py_repr::str_repr;
use gremlin_core::pytext;
use gremlin_core::pytime::{datetime_fromisoformat, DateTime};
use gremlin_drivers::hidhide::{self, HidDevice, HidHide, HidSystem, ERROR_ACCESS_DENIED};
use gremlin_drivers::hidhide_setup::{
    self, Level, SettingValue, Settings, Setup, SetupEnv, CFG_GROUP, CFG_SECTION, CFG_SPLIT,
    CFG_WINDOW_H, CFG_WINDOW_W,
};
use gremlin_os_win::process_paths::{self, LocalTime, ProcessSource};

use crate::hidhide_window::{
    DillDevice, Game, HidHideBackend, Row, TesterRead, LOG_DEBUG, LOG_INFO,
};
use crate::options_window::Value;

/// The fields of a parsed text as the local time the HidHide code shows and compares.
fn local_time(when: &DateTime) -> LocalTime {
    LocalTime {
        year: when.year,
        month: when.month,
        day: when.day,
        hour: when.hour,
        minute: when.minute,
        second: when.second,
        microsecond: when.microsecond,
    }
}

/// What the Input Tester wrote last (`input_tester_link.last_result()`, text fields only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TesterFile {
    pub verdict: String,
    /// When it was written (ISO 8601 text).
    pub written: String,
    pub summary: String,
}

/// The Input Tester link. Every method is one call of the link;
/// `Err` is the exception's text. The link being there at all is [`SetupEnv::tester_link`].
pub trait TesterLink: Send + Sync {
    /// `tester_path()`: the tester exe, `None` when it is not there.
    fn tester_path(&self) -> Result<Option<String>, String>;
    /// `last_result()`: `None` when there is none (or it is an empty object).
    fn last_result(&self) -> Result<Option<TesterFile>, String>;
    /// `last_hidhide_change()`: when Gremlin last changed HidHide, `None` when none is known.
    fn last_hidhide_change(&self) -> Result<Option<LocalTime>, String>;
    /// `launch(fresh=...)`: "" when started, else the message to show.
    fn launch(&self, fresh: bool) -> Result<String, String>;
    /// Connects the result watcher to `hidhide_model::result_changed`, once.
    fn watch(&self) -> Result<(), String>;
}

/// The controllers Gremlin knows (`joystick_devices()` as the dill match reads them).
pub trait DillDevices: Send + Sync {
    fn devices(&self) -> Vec<DillDevice>;
}

/// The module pictures: `begin` starts a pass (one reload) and forgets the last one's; `photo`
/// answers each module once per pass.
pub trait ModulePhotos: Send + Sync {
    fn begin(&self);
    fn photo(&self, module: &str) -> String;
}

/// The pane dividers' saved shares (`window_placement.split_ratio` / `save_split`).
pub trait SplitShares: Send + Sync {
    fn ratio(&self, name: &str, default: f64) -> f64;
    fn save(&self, name: &str, share: f64);
}

/// The browser and the Game Controllers panel.
pub trait Shell: Send + Sync {
    /// `QDesktopServices.openUrl(QUrl(url))`.
    fn open_url(&self, url: &str);
    /// `rundll32.exe shell32.dll,Control_RunDLL joy.cpl`; `Err` is the `OSError` text.
    fn open_game_controllers(&self) -> Result<(), String>;
}

/// [`SplitShares`] over the window placement store (`global/internal/pane-splits`, a JSON
/// object of name to share).
pub struct PlacementSplits(pub Arc<dyn crate::window_placement::Store + Send + Sync>);

const KEY_SPLITS: &str = "pane-splits";

impl PlacementSplits {
    fn map(&self) -> serde_json::Map<String, serde_json::Value> {
        self.0.ensure();
        let text = match self.0.get(KEY_SPLITS) {
            serde_json::Value::String(t) if !t.is_empty() => t,
            _ => "{}".to_owned(),
        };
        match gremlin_core::pyjson::parse(&text) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => serde_json::Map::new(),
        }
    }
}

impl SplitShares for PlacementSplits {
    fn ratio(&self, name: &str, default: f64) -> f64 {
        match self.map().get(name) {
            None => default,
            Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(default),
            Some(serde_json::Value::Bool(b)) => f64::from(u8::from(*b)),
            Some(serde_json::Value::String(t)) => py_float(t).unwrap_or(default),
            Some(_) => default,
        }
    }

    fn save(&self, name: &str, share: f64) {
        let mut map = self.map();
        // The shortest decimal of the exactly rounded double.
        let rounded = format!("{share:.4}").parse::<f64>().unwrap_or(share);
        map.insert(name.to_owned(), serde_json::Value::from(rounded));
        let text = gremlin_core::pyjson::dumps(
            &serde_json::Value::Object(map),
            &gremlin_core::pyjson::Style {
                sort_keys: true,
                ..gremlin_core::pyjson::Style::DEFAULT
            },
        );
        self.0.set(KEY_SPLITS, serde_json::Value::String(text));
    }
}

/// `float(text)` for the plain decimal forms.
fn py_float(text: &str) -> Option<f64> {
    pytext::strip(text).replace('_', "").parse().ok()
}

/// `int(value)` of a setting; `None` where the value is not a number.
fn py_int(value: &SettingValue) -> Option<i64> {
    match value {
        SettingValue::Int(i) => Some(*i),
        SettingValue::Bool(b) => Some(i64::from(*b)),
        SettingValue::Text(t) => pytext::strip(t).replace('_', "").parse().ok(),
    }
}

/// The program's side of HidHide: the saved setup, the driver, the process list and the
/// ports.
pub struct RustHidHideBackend {
    settings: Arc<dyn Settings + Send + Sync>,
    driver: Arc<dyn HidHide>,
    env: Arc<dyn SetupEnv + Send + Sync>,
    system: Arc<dyn HidSystem>,
    processes: Arc<dyn ProcessSource + Send + Sync>,
    tester: Arc<dyn TesterLink>,
    devices: Arc<dyn DillDevices>,
    photos: Arc<dyn ModulePhotos>,
    splits: Arc<dyn SplitShares>,
    shell: Arc<dyn Shell>,
    local_file: Arc<dyn Fn(&str) -> String + Send + Sync>,
    installed_version: Arc<dyn Fn() -> String + Send + Sync>,
    /// The last setting that could not be saved (shared by the whole backend).
    error: Arc<Mutex<String>>,
    watching: AtomicBool,
}

/// The owners and ports of [`RustHidHideBackend`].
pub struct HidHideParts {
    pub settings: Arc<dyn Settings + Send + Sync>,
    pub driver: Arc<dyn HidHide>,
    pub env: Arc<dyn SetupEnv + Send + Sync>,
    pub system: Arc<dyn HidSystem>,
    pub processes: Arc<dyn ProcessSource + Send + Sync>,
    pub tester: Arc<dyn TesterLink>,
    pub devices: Arc<dyn DillDevices>,
    pub photos: Arc<dyn ModulePhotos>,
    pub splits: Arc<dyn SplitShares>,
    pub shell: Arc<dyn Shell>,
    /// `QUrl(url).toLocalFile()` (use [`qt_local_file`] in the program).
    pub local_file: Arc<dyn Fn(&str) -> String + Send + Sync>,
    /// HidHide's installer version, the number Drivers shows (`helper::drivers::installed_version`);
    /// empty when there is none, then the driver file's version is shown (20).
    pub installed_version: Arc<dyn Fn() -> String + Send + Sync>,
}

/// Qt's own `QUrl(url).toLocalFile()`: what a `file:` URL means is Qt's rule, not a copy of it.
#[cfg(feature = "qt_base")]
pub fn qt_local_file(url: &str) -> String {
    cxx_qt_lib::QUrl::from(&cxx_qt_lib::QString::from(url))
        .to_local_file()
        .map(|f| f.to_string())
        .unwrap_or_default()
}

impl RustHidHideBackend {
    pub fn new(parts: HidHideParts) -> Self {
        Self {
            settings: parts.settings,
            driver: parts.driver,
            env: parts.env,
            system: parts.system,
            processes: parts.processes,
            tester: parts.tester,
            devices: parts.devices,
            photos: parts.photos,
            splits: parts.splits,
            shell: parts.shell,
            local_file: parts.local_file,
            installed_version: parts.installed_version,
            error: Arc::default(),
            watching: AtomicBool::new(false),
        }
    }

    fn setup(&self) -> Setup<'_> {
        Setup::sharing(
            self.settings.as_ref(),
            self.driver.as_ref(),
            self.env.as_ref(),
            Arc::clone(&self.error),
        )
    }

    /// A call that failed: logged as the model logs it, reads as its default.
    fn done<T>(&self, name: &str, result: Result<T, String>, default: T) -> T {
        result.unwrap_or_else(|e| {
            log::warn!("HidHide: {name} failed: {e}");
            default
        })
    }

    fn tester(&self) -> Option<&dyn TesterLink> {
        self.env.tester_link().then_some(self.tester.as_ref())
    }

    /// `_HidHideBackend.tester_path()`.
    fn tester_exe(&self) -> String {
        let Some(link) = self.tester() else {
            return String::new();
        };
        match link.tester_path() {
            Ok(path) => path.unwrap_or_default(),
            Err(_) => {
                self.env.log_exception("Input Tester path failed");
                String::new()
            }
        }
    }

    /// An integer setting after `ensure_options()`; `Err` is a read that raised.
    fn int_setting(&self, name: &str) -> Result<Option<i64>, String> {
        self.setup().ensure_options();
        let value = self.settings.get(CFG_SECTION, CFG_GROUP, name)?;
        Ok(py_int(&value))
    }
}

fn level_of(level: i32) -> Level {
    if level <= LOG_DEBUG {
        Level::Debug
    } else if level <= LOG_INFO {
        Level::Info
    } else {
        Level::Warning
    }
}

fn text_row(v: &str) -> Value {
    Value::Text(v.to_owned())
}

fn list_of(items: &[String]) -> Value {
    Value::List(items.iter().map(|i| text_row(i)).collect())
}

/// One HID list entry as the window's row (the dict `list_hid_devices` made, in its order).
pub fn row_of(d: &HidDevice) -> Row {
    let mut row: Row = vec![
        ("instanceId".to_owned(), text_row(&d.instance_id)),
        ("instanceIds".to_owned(), list_of(&d.instance_ids)),
    ];
    if let Some(ids) = &d.gaming_ids {
        row.push(("gamingIds".to_owned(), list_of(ids)));
    }
    row.push(("name".to_owned(), text_row(&d.name)));
    row.push(("canHide".to_owned(), Value::Bool(d.can_hide)));
    row.push(("photo".to_owned(), text_row(&d.photo)));
    row.push(("gaming".to_owned(), Value::Bool(d.gaming)));
    row.push(("openDenied".to_owned(), Value::Bool(d.open_denied)));
    row
}

fn row_value<'a>(row: &'a Row, key: &str) -> Option<&'a Value> {
    row.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn texts_of(value: Option<&Value>) -> Option<Vec<String>> {
    match value {
        Some(Value::List(items)) => Some(
            items
                .iter()
                .map(|i| match i {
                    Value::Text(t) => t.clone(),
                    other => other.display(),
                })
                .collect(),
        ),
        _ => None,
    }
}

fn flag_of(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Bool(true)))
}

/// A window row as the HID list entry it came from.
pub fn hid_device_of(row: &Row) -> HidDevice {
    let text = |key: &str| match row_value(row, key) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    HidDevice {
        instance_id: text("instanceId"),
        instance_ids: texts_of(row_value(row, "instanceIds")).unwrap_or_default(),
        gaming_ids: texts_of(row_value(row, "gamingIds")),
        name: text("name"),
        can_hide: flag_of(row_value(row, "canHide")),
        photo: text("photo"),
        gaming: flag_of(row_value(row, "gaming")),
        open_denied: flag_of(row_value(row, "openDenied")),
    }
}

/// `str(Path(text).stem)`.
fn stem(path: &str) -> String {
    let name = hidhide::app_name(path);
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[..i].to_owned(),
        _ => name,
    }
}

/// `str(Path(path).resolve())`, in the long-established spelling (backslashes, no `\?\` prefix, the dots
/// and spaces Windows would strip from the end of a name kept).
fn resolved(path: &str) -> String {
    let lexical = process_paths::nt_normpath(path);
    let mut real = process_paths::nt_normpath(&resolve(Path::new(path)).to_string_lossy());
    let tail: String = lexical
        .chars()
        .rev()
        .take_while(|c| matches!(c, '.' | ' '))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if !tail.is_empty() && !real.ends_with(&tail) {
        real.push_str(&tail);
    }
    real
}

fn games_of(rows: Vec<hidhide_setup::Game>) -> Vec<Game> {
    rows.into_iter()
        .map(|g| Game {
            name: g.name,
            path: g.path,
        })
        .collect()
}

fn setup_games(games: &[Game]) -> Vec<hidhide_setup::Game> {
    games
        .iter()
        .map(|g| hidhide_setup::Game {
            name: g.name.clone(),
            path: g.path.clone(),
        })
        .collect()
}

fn paths_of(games: &[Game]) -> Vec<&str> {
    games.iter().map(|g| g.path.as_str()).collect()
}

impl HidHideBackend for RustHidHideBackend {
    fn clear_settings_error(&self) {
        self.setup().clear_settings_error();
    }
    fn ensure_options(&self) {
        self.setup().ensure_options();
    }
    fn settings_error(&self) -> String {
        self.setup().settings_error()
    }
    fn saved_gaming_only(&self) -> bool {
        self.done("saved_gaming_only", self.setup().saved_gaming_only(), false)
    }
    fn save_gaming_only(&self, on: bool) {
        self.setup().save_gaming_only(on);
    }
    fn saved_cloak(&self) -> Option<bool> {
        self.done("saved_cloak", self.setup().saved_cloak(), None)
    }
    fn save_cloak(&self, on: bool) {
        self.setup().save_cloak(on);
    }
    fn saved_block_list(&self) -> Option<bool> {
        self.done("saved_block_list", self.setup().saved_block_list(), None)
    }
    fn save_list_mode(&self, block: bool) {
        self.setup().save_list_mode(block);
    }
    fn saved_hidden(&self) -> Option<Vec<String>> {
        self.done("saved_hidden", self.setup().saved_hidden(), None)
    }
    fn save_hidden(&self, ids: &[String]) {
        self.setup().save_hidden(ids);
    }
    fn hidhide_managed(&self) -> bool {
        self.done("hidhide_managed", self.setup().hidhide_managed(), false)
    }
    fn mark_managed(&self) {
        self.setup().mark_managed();
    }
    fn clear_managed(&self) {
        self.setup().clear_managed();
    }
    fn start_enabled(&self) -> bool {
        self.done("start_enabled", self.setup().start_enabled(), false)
    }
    fn save_start(&self, on: bool) {
        self.setup().save_start(on);
    }
    fn apply_saved_list(&self) {
        self.done("apply_saved_list", self.setup().apply_saved_list(), ());
    }
    fn tell_link_hidhide_changed(&self, what: &str) {
        self.setup().tell_link_hidhide_changed(what);
    }
    fn load_games(&self) -> Vec<Game> {
        let loaded = self.setup().load_games().map(games_of);
        self.done("load_games", loaded, Vec::new())
    }
    fn save_games(&self, games: &[Game]) {
        self.setup().save_games(&setup_games(games));
    }
    fn load_photos(&self) -> Vec<(String, String)> {
        self.done("load_photos", self.setup().load_photos(), Vec::new())
    }
    fn save_photos(&self, photos: &[(String, String)]) {
        self.setup().save_photos(photos);
    }
    fn load_links(&self) -> Vec<(String, String)> {
        self.done("load_links", self.setup().load_links(), Vec::new())
    }
    fn save_links(&self, links: &[(String, String)]) {
        self.setup().save_links(links);
    }
    fn card_photo(&self, stored: &str) -> Option<String> {
        hidhide_setup::card_photo(stored, self.local_file.as_ref())
    }
    fn forget_unlisted_photos(&self, rows: &[Row]) {
        // `row.get("instanceIds") or [row.get("instanceId")]`, each as `str(i)`.
        let ids: Vec<Vec<String>> = rows
            .iter()
            .map(|row| match texts_of(row_value(row, "instanceIds")) {
                Some(list) if !list.is_empty() => list,
                _ => match row_value(row, "instanceId") {
                    None | Some(Value::None) => Vec::new(),
                    Some(v) => vec![v.display()],
                },
            })
            .collect();
        self.done(
            "forget_unlisted_photos",
            self.setup().forget_unlisted_photos(&ids),
            (),
        );
    }
    fn driver_present(&self) -> bool {
        self.driver.driver_present()
    }
    fn access_denied(&self) -> bool {
        // 02 S67 (D-02-HIDHIDE-BUSY): access denied is HidHide's window open.
        self.driver.last_open_error() == ERROR_ACCESS_DENIED
    }
    fn get_active(&self) -> bool {
        self.driver.active()
    }
    fn driver_version(&self) -> String {
        let installer = (self.installed_version)();
        if installer.is_empty() {
            self.driver.driver_version()
        } else {
            installer
        }
    }
    fn get_blacklist(&self) -> Vec<String> {
        self.driver.blacklist()
    }
    fn set_active(&self, on: bool) -> bool {
        self.driver.set_active(on)
    }
    fn set_inverse(&self, on: bool) -> bool {
        self.driver.set_inverse(on)
    }
    fn set_blacklist(&self, ids: &[String]) -> bool {
        self.driver.set_blacklist(ids)
    }
    fn last_error(&self) -> String {
        self.driver.last_error()
    }
    fn list_hid_devices(&self, gaming_only: bool) -> Vec<Row> {
        self.driver
            .list_hid_devices(gaming_only)
            .iter()
            .map(row_of)
            .collect()
    }
    fn vid_pid(&self, instance: &str) -> (Option<i64>, Option<i64>) {
        let (vid, pid) = hidhide::vid_pid(instance);
        (vid.map(i64::from), pid.map(i64::from))
    }
    fn display_name(&self, row_name: &str, device_name: &str) -> String {
        hidhide::display_name("", "", row_name, device_name)
    }
    fn hh_log(&self, message: &str, level: i32) {
        self.env.hh_log(message, level_of(level));
    }
    fn log_set_hidden(&self, hidden: bool, instance_id: &str, group: &[String], kept: &[String]) {
        let list = |items: &[String]| {
            let parts: Vec<String> = items.iter().map(|i| str_repr(i)).collect();
            format!("[{}]", parts.join(", "))
        };
        self.env.hh_log(
            &format!(
                "set hidden={} id={instance_id} group={} blacklist={}",
                gremlin_core::profile_xml::py_bool(hidden),
                list(group),
                list(kept)
            ),
            Level::Debug,
        );
    }
    fn dill_devices(&self) -> Vec<DillDevice> {
        self.devices.devices()
    }
    fn photo_begin(&self) {
        self.photos.begin();
    }
    fn module_photo(&self, module: &str) -> String {
        self.photos.photo(module)
    }
    fn picture_source(&self, path: &str) -> Option<String> {
        let mut source = Path::new(path).to_path_buf();
        if !source.is_file() {
            // A QML file url.
            let text = path.strip_prefix("file:///").unwrap_or(path);
            source = Path::new(text).to_path_buf();
        }
        source
            .is_file()
            .then(|| resolve(&source).to_string_lossy().into_owned())
    }
    fn reset_available(&self, rows: &[Row]) -> bool {
        let groups: Vec<HidDevice> = rows.iter().map(hid_device_of).collect();
        let found = hidhide_setup::reset_rows(&groups, self.system.as_ref());
        let raw = super::reset_devices::reset_rows_of(found);
        !gremlin_os_win::device_reset::list_devices(&raw, &[], &[], &Default::default()).is_empty()
    }
    fn add_game_rows(&self, games: &[Game], name: &str, path: &str) -> Option<Vec<Game>> {
        if path.is_empty() {
            return None;
        }
        let path = resolved(path);
        let label = match pytext::strip(name) {
            "" => stem(&path),
            shown => shown.to_owned(),
        };
        let wanted = pytext::lower(&path.replace('\\', "/"));
        let mut rows: Vec<Game> = games
            .iter()
            .filter(|g| pytext::lower(&resolved(&g.path).replace('\\', "/")) != wanted)
            .cloned()
            .collect();
        rows.push(Game { name: label, path });
        rows.sort_by_cached_key(|g| pytext::lower(&g.name));
        Some(rows)
    }
    fn same_path(&self, a: &str, b: &str) -> bool {
        let norm = |p: &str| windows_lower(&process_paths::nt_normpath(p).replace('/', "\\"));
        norm(a) == norm(b)
    }
    fn old_tester_entry(&self, paths: &[String], current: &str) -> String {
        let apps: Vec<&str> = paths.iter().map(String::as_str).collect();
        process_paths::old_tester_entry(&apps, current)
    }
    fn tester_path(&self) -> String {
        self.tester_exe()
    }
    fn tester_link_present(&self) -> bool {
        self.env.tester_link()
    }
    fn tester_result(&self) -> TesterRead {
        let mut result = None;
        let mut change = None;
        if let Some(link) = self.tester() {
            match link.last_result() {
                Ok(found) => {
                    result = found;
                    match link.last_hidhide_change() {
                        Ok(found) => change = found,
                        Err(_) => self.env.log_exception("Input Tester result not read"),
                    }
                }
                Err(_) => self.env.log_exception("Input Tester result not read"),
            }
        }
        let Some(result) = result else {
            return TesterRead::default();
        };
        let summary = pytext::strip(&result.summary).to_owned();
        let mut clock = String::new();
        let mut stale = false;
        if let Some(when) = datetime_fromisoformat(&result.written) {
            let local = local_time(&when);
            clock = local.hhmm();
            // An aware time cannot be compared with a naive one: that failed
            // there, after the clock text was made.
            if when.tz_offset_us.is_none() {
                stale = change.is_some_and(|changed| local < changed);
            }
        }
        TesterRead {
            result: Some((result.verdict, summary)),
            clock: Some(clock),
            stale,
        }
    }
    fn launch_tester(&self, fresh: bool) -> (bool, String) {
        let Some(link) = self.tester() else {
            self.env.log_exception("Input Tester launch failed");
            return (
                false,
                gremlin_os_win::input_tester_link::NOT_BUILT.to_owned(),
            );
        };
        match link.launch(fresh) {
            Ok(started) => (true, started),
            Err(text) => {
                self.env.log_exception("Input Tester launch failed");
                (false, text)
            }
        }
    }
    fn watch_results(&self) -> bool {
        let Some(link) = self.tester() else {
            return false;
        };
        if self.watching.load(Ordering::SeqCst) {
            return true;
        }
        match link.watch() {
            Ok(()) => {
                self.watching.store(true, Ordering::SeqCst);
                true
            }
            Err(_) => {
                self.env.log_exception("Input Tester watcher not connected");
                false
            }
        }
    }
    fn game_path_problems(&self, games: &[Game]) -> Vec<String> {
        let images = gremlin_core::trace_response::timed("dev.process_list", || {
            process_paths::running_images(self.processes.as_ref())
        });
        let images: Vec<&str> = images.iter().map(String::as_str).collect();
        process_paths::game_path_problems(&paths_of(games), &images)
    }
    fn tester_path_problem(&self, game_paths: &[String]) -> String {
        let apps: Vec<&str> = game_paths.iter().map(String::as_str).collect();
        process_paths::tester_path_problem(&apps, &self.tester_exe())
    }
    fn stale_programs(&self, games: &[Game]) -> (Vec<String>, String) {
        let mut change = None;
        if let Some(link) = self.tester() {
            match link.last_hidhide_change() {
                Ok(found) => change = found,
                Err(_) => self.env.log_exception("HidHide change not read"),
            }
        }
        let Some(change) = change else {
            return (Vec::new(), String::new());
        };
        let tester = self.tester_exe();
        let listed: Vec<&str> = games
            .iter()
            .map(|g| g.path.as_str())
            .filter(|p| !p.is_empty())
            .collect();
        if listed.is_empty() {
            return (Vec::new(), String::new());
        }
        let programs = gremlin_core::trace_response::timed("dev.process_list", || {
            process_paths::running_programs(self.processes.as_ref(), Some(&listed))
        });
        let mut out_games = Vec::new();
        let mut tester_text = String::new();
        for (path, start) in process_paths::started_before(&programs, &listed, Some(change)) {
            let text = process_paths::stale_text(&path, start, change);
            if !tester.is_empty() && self.same_path(&path, &tester) {
                if tester_text.is_empty() {
                    tester_text = text;
                }
            } else {
                out_games.push(text);
            }
        }
        (out_games, tester_text)
    }
    fn window_width(&self) -> i64 {
        match self.int_setting(CFG_WINDOW_W) {
            Ok(Some(width)) => width.max(480),
            Ok(None) => 720,
            Err(e) => self.done("window_width", Err(e), 720),
        }
    }
    fn window_height(&self) -> i64 {
        match self.int_setting(CFG_WINDOW_H) {
            Ok(Some(height)) => height.max(360),
            Ok(None) => 640,
            Err(e) => self.done("window_height", Err(e), 640),
        }
    }
    fn save_window_size(&self, width: i64, height: i64) {
        for (name, value) in [(CFG_WINDOW_W, width), (CFG_WINDOW_H, height)] {
            if let Err(e) =
                self.settings
                    .set(CFG_SECTION, CFG_GROUP, name, SettingValue::Int(value))
            {
                log::warn!("HidHide: save_window_size failed: {e}");
                return;
            }
        }
    }
    fn split_share(&self) -> f64 {
        let old = match self.int_setting(CFG_SPLIT) {
            Ok(old) => old.unwrap_or(600),
            Err(e) => return self.done("split_share", Err(e), 0.6),
        };
        self.splits.ratio("hardwareHide", old as f64 / 1000.0)
    }
    fn save_split_share(&self, share: f64) {
        self.splits.save("hardwareHide", share);
    }
    fn open_url(&self, url: &str) {
        self.shell.open_url(url);
    }
    fn open_game_controllers(&self) {
        if let Err(e) = self.shell.open_game_controllers() {
            self.env
                .hh_log(&format!("joy.cpl failed: {e}"), Level::Warning);
        }
    }
}

/// The program's wiring: installs `backend` as the HidHide window's backend. The app calls
/// `hidhide_model::devices_changed()` when its device watch sees a plug or unplug.
#[cfg(feature = "qt_base")]
pub fn install(backend: &Arc<RustHidHideBackend>) {
    crate::hidhide_window::set_backend(backend.clone());
}

#[cfg(test)]
mod tests;
