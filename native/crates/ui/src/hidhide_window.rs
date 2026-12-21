// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Setup > HidHide (02 S60-S124): the window's rules. Moved from
//! `gremlin/ui/hidhide.py` (`HidHideModel` and its helpers). This module decides what the
//! window shows and when: the reload (driver state, saved choices, the device rows with their
//! module links and pictures, the sort), the setters (cloak, list mode, hidden devices, Gremlin
//! control, programs, pictures), the Input Tester lines and the path checks. No Qt.
//!
//! What stays Python's, behind a [`HidHideBackend`] that Python installs once
//! (`set_hidhide_backend`): the HidHide driver client (`gremlin/hidhide_driver.py`,
//! not ported yet), the saved HidHide setup (`gremlin/hidhide_setup.py`, kept in the Python
//! config), the Input Tester link and its datetimes, the process lists (`process_paths`), the
//! pathlib work on program and picture paths (`resolve`, `stem`, `is_file`), the device list
//! (dill), `HardwareProfile` pictures, the Reset Devices list and `QDesktopServices`. Each
//! backend call keeps the `try/except` and the log line Python had around it, so the log lines
//! are Python's own.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::options_window::Value;

/// The page where HidHide is downloaded (`_DOWNLOAD`).
pub const DOWNLOAD: &str = "https://github.com/nefarius/HidHide/releases";
/// Appended to the Last Status line when the result is older than the last HidHide change.
pub const STALE_RESULT: &str = " (before the last HidHide change: run the Input Tester again)";
/// Python `logging.DEBUG`, `INFO`, `WARNING`.
pub const LOG_DEBUG: i32 = 10;
pub const LOG_INFO: i32 = 20;
pub const LOG_WARNING: i32 = 30;
/// Shown when the Input Tester program is not built (no link).
pub const TESTER_NOT_BUILT: &str =
    "The Input Tester isn't built. From the program folder run: python tools/build_input_tester.py";
/// The name `addInputTesterToList` and `updateTesterPath` give the entry.
pub const TESTER_ENTRY_NAME: &str = "Gremlin Input Tester";
/// The error `setCloak` and friends show when the driver gave no text.
pub const DRIVER_CALL_FAILED: &str = "HidHide's driver couldn't do that. Try again, and check Tools › Drivers if it keeps happening.";

/// One device row (`list_hid_devices` plus what the window adds), keys in Python's order.
pub type Row = Vec<(String, Value)>;

/// One program on the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub name: String,
    pub path: String,
}

/// One device Gremlin knows (`_dill_matches()`), as the window needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DillDevice {
    /// `_module_label(dev)`: "vJoy N" for a virtual device, else its name.
    pub label: String,
    pub is_virtual: bool,
    /// `int(dev.vjoy_id)`; `None` when Python could not read one.
    pub vjoy_id: Option<i64>,
    /// `int(dev.vendor_id)` and `int(dev.product_id)`; `None` when unreadable.
    pub vendor_id: Option<i64>,
    pub product_id: Option<i64>,
    pub name: String,
}

/// What the Input Tester last wrote, read by the backend (`last_result`, `last_hidhide_change`
/// and the datetime work).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TesterRead {
    /// `(verdict, summary stripped)`; `None` when there is no result (or it is empty).
    pub result: Option<(String, String)>,
    /// The result's `HH:MM`, when its time could be read.
    pub clock: Option<String>,
    /// The result is older than the last HidHide change.
    pub stale: bool,
}

/// What the window needs from Python. Every method is one Python call with its guards.
pub trait HidHideBackend: Send + Sync {
    // The saved setup (gremlin.hidhide_setup)
    fn clear_settings_error(&self);
    fn ensure_options(&self);
    fn settings_error(&self) -> String;
    fn saved_gaming_only(&self) -> bool;
    fn save_gaming_only(&self, on: bool);
    fn saved_cloak(&self) -> Option<bool>;
    fn save_cloak(&self, on: bool);
    fn saved_block_list(&self) -> Option<bool>;
    fn save_list_mode(&self, block: bool);
    fn saved_hidden(&self) -> Option<Vec<String>>;
    fn save_hidden(&self, ids: &[String]);
    fn hidhide_managed(&self) -> bool;
    fn mark_managed(&self);
    fn clear_managed(&self);
    fn start_enabled(&self) -> bool;
    fn save_start(&self, on: bool);
    fn apply_saved_list(&self);
    fn tell_link_hidhide_changed(&self, what: &str);
    fn load_games(&self) -> Vec<Game>;
    fn save_games(&self, games: &[Game]);
    fn load_photos(&self) -> Vec<(String, String)>;
    fn save_photos(&self, photos: &[(String, String)]);
    fn load_links(&self) -> Vec<(String, String)>;
    fn save_links(&self, links: &[(String, String)]);
    /// `hidhide_setup.card_photo(stored)`.
    fn card_photo(&self, stored: &str) -> Option<String>;
    fn forget_unlisted_photos(&self, rows: &[Row]);
    // The driver (gremlin.hidhide_driver)
    fn driver_present(&self) -> bool;
    /// `last_open_error() == ERROR_ACCESS_DENIED`.
    fn access_denied(&self) -> bool;
    fn get_active(&self) -> bool;
    fn driver_version(&self) -> String;
    fn get_blacklist(&self) -> Vec<String>;
    fn set_active(&self, on: bool) -> bool;
    fn set_inverse(&self, on: bool) -> bool;
    fn set_blacklist(&self, ids: &[String]) -> bool;
    fn last_error(&self) -> String;
    /// `list_hid_devices(gaming_only)`; a raising walk is logged and reads as no rows.
    fn list_hid_devices(&self, gaming_only: bool) -> Vec<Row>;
    /// `_vid_pid(instance)`.
    fn vid_pid(&self, instance: &str) -> (Option<i64>, Option<i64>);
    /// `_display_name("", "", row_name, device_name)`.
    fn display_name(&self, row_name: &str, device_name: &str) -> String;
    /// `_hh_log(message, level)`.
    fn hh_log(&self, message: &str, level: i32);
    /// The "set hidden" line, whose lists Python prints with `repr`.
    fn log_set_hidden(&self, hidden: bool, instance_id: &str, group: &[String], kept: &[String]);
    // Devices and pictures
    fn dill_devices(&self) -> Vec<DillDevice>;
    /// Starts one `HardwareProfile` for the `module_photo` calls of one reload.
    fn photo_begin(&self);
    fn module_photo(&self, module: &str) -> String;
    /// A picked picture's path (`file:///` stripped, resolved); `None` when it is no file.
    fn picture_source(&self, path: &str) -> Option<String>;
    /// Reset Devices (`device_reset.list_devices([], hid_groups=rows)` is not empty).
    fn reset_available(&self, rows: &[Row]) -> bool;
    // Programs
    /// The list after Add Program (`Path.resolve`, `stem`, the sort); `None` for no path.
    fn add_game_rows(&self, games: &[Game], name: &str, path: &str) -> Option<Vec<Game>>;
    fn same_path(&self, a: &str, b: &str) -> bool;
    fn old_tester_entry(&self, paths: &[String], current: &str) -> String;
    // The Input Tester
    fn tester_path(&self) -> String;
    fn tester_link_present(&self) -> bool;
    fn tester_result(&self) -> TesterRead;
    /// `(ok, text)`: the launch message, or the exception text when it failed.
    fn launch_tester(&self, fresh: bool) -> (bool, String);
    /// Connects the result watcher (once for the program); `true` when it is connected.
    fn watch_results(&self) -> bool;
    fn game_path_problems(&self, games: &[Game]) -> Vec<String>;
    fn tester_path_problem(&self, game_paths: &[String]) -> String;
    /// Programs on the list running since before the last change: `(games, tester)`.
    fn stale_programs(&self, games: &[Game]) -> (Vec<String>, String);
    // Window layout
    fn window_width(&self) -> i64;
    fn window_height(&self) -> i64;
    fn save_window_size(&self, width: i64, height: i64);
    /// The divider share of the device list (`window_placement.split_ratio`), 0 to 1.
    fn split_share(&self) -> f64;
    fn save_split_share(&self, share: f64);
    // The OS
    fn open_url(&self, url: &str);
    fn open_game_controllers(&self);
}

static BACKEND: Mutex<Option<Arc<dyn HidHideBackend>>> = Mutex::new(None);

/// Installs the program's side (at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn HidHideBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before Python installs one.
pub fn backend() -> Option<Arc<dyn HidHideBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// ---- helpers (Python's module functions) ----------------------------------------------------

/// Python `bool` as `str(...)`.
pub fn py_bool(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}

fn row_get<'a>(row: &'a Row, key: &str) -> Option<&'a Value> {
    row.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `str(row.get(key) or "")` for a text value.
fn row_text(row: &Row, key: &str) -> String {
    match row_get(row, key) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

fn row_set(row: &mut Row, key: &str, value: Value) {
    if let Some(slot) = row.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        row.push((key.to_string(), value));
    }
}

/// An ordered text mapping (a Python dict of str to str): assignment keeps a key's place.
fn map_get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a String> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn map_set(map: &mut Vec<(String, String)>, key: &str, value: &str) {
    if let Some(slot) = map.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value.to_string();
    } else {
        map.push((key.to_string(), value.to_string()));
    }
}

/// `_module_label` for a name that is already read.
pub fn looks_vjoy(row: &Row) -> bool {
    let name = row_text(row, "name").to_lowercase();
    let instance = row_text(row, "instanceId").to_uppercase();
    name.contains("vjoy") || instance.contains("HIDCLASS")
}

/// `_collection_index(instance)`: the `&XXXX` hex tail, else `COLn` as n - 1.
pub fn collection_index(instance: &str) -> Option<i64> {
    let text = instance.to_uppercase();
    let bytes: Vec<char> = text.chars().collect();
    if bytes.len() >= 5 {
        let tail = &bytes[bytes.len() - 5..];
        if tail[0] == '&' && tail[1..].iter().all(|c| matches!(c, '0'..='9' | 'A'..='F')) {
            let hex: String = tail[1..].iter().collect();
            return i64::from_str_radix(&hex, 16).ok();
        }
    }
    let mut at = 0;
    while at + 3 < bytes.len() {
        if bytes[at..at + 3] == ['C', 'O', 'L'] && bytes[at + 3].is_ascii_digit() {
            let digits: String = bytes[at + 3..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            let n: i64 = digits.parse().unwrap_or(i64::MAX);
            return Some((n - 1).max(0));
        }
        at += 1;
    }
    None
}

/// `_sorted_devices`: by name like HidHide's device list; the instance id keeps equal names in
/// a fixed order.
pub fn sorted_devices(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| {
        (
            row_text(row, "name").to_lowercase(),
            row_text(row, "instanceId").to_uppercase(),
        )
    });
    rows
}

/// `_result_line`: the Last Status text and whether it is a Fail (02 S112).
pub fn result_line(read: &TesterRead) -> (String, bool) {
    let Some((verdict, summary)) = &read.result else {
        return ("never run".to_string(), false);
    };
    let mut head = match verdict.as_str() {
        "pass" => "\u{2713} Pass",
        "fail" => "\u{2717} Problem",
        _ => "There's nothing to compare yet.",
    }
    .to_string();
    if let Some(clock) = read.clock.as_deref().filter(|c| !c.is_empty()) {
        head.push_str(&format!(", {clock}"));
    }
    let mut text = if summary.is_empty() {
        head
    } else {
        format!("{head} \u{b7} {summary}")
    };
    if read.stale {
        text.push_str(STALE_RESULT);
    }
    (text, verdict == "fail")
}

/// The row's instance ids: `instanceIds`, else the one `instanceId`, upper-cased, empty ones
/// dropped.
fn row_ids(row: &Row) -> Vec<String> {
    let listed: Vec<String> = match row_get(row, "instanceIds") {
        Some(Value::List(items)) => items
            .iter()
            .map(|v| match v {
                Value::Text(t) => t.clone(),
                _ => String::new(),
            })
            .collect(),
        _ => Vec::new(),
    };
    let ids = if listed.is_empty() {
        vec![row_text(row, "instanceId")]
    } else {
        listed
    };
    ids.into_iter()
        .filter(|i| !i.is_empty())
        .map(|i| i.to_uppercase())
        .collect()
}

/// `_enrich_devices`: names, module links and pictures; saves the links when they changed.
pub fn enrich_devices(be: &dyn HidHideBackend, mut rows: Vec<Row>) -> Vec<Row> {
    let photos = be.load_photos();
    let mut links = be.load_links();
    let dill = be.dill_devices();
    be.photo_begin();
    let physical: Vec<&DillDevice> = dill.iter().filter(|d| !d.is_virtual).collect();
    let mut by_vjoy: BTreeMap<i64, &DillDevice> = BTreeMap::new();
    for dev in dill.iter().filter(|d| d.is_virtual) {
        if let Some(id) = dev.vjoy_id {
            by_vjoy.insert(id, dev);
        }
    }
    let known: HashSet<&str> = dill
        .iter()
        .map(|d| d.label.as_str())
        .filter(|l| !l.is_empty())
        .collect();
    let present: HashSet<String> = rows
        .iter()
        .map(|r| row_text(r, "instanceId").to_uppercase())
        .collect();
    let mut used: HashSet<String> = links
        .iter()
        .filter(|(key, name)| {
            present.contains(&key.to_uppercase()) && known.contains(name.as_str())
        })
        .map(|(_, name)| name.clone())
        .collect();
    let mut changed = false;
    for row in &mut rows {
        let instance = row_text(row, "instanceId");
        let (vid, pid) = be.vid_pid(&instance);
        let mut matched: Option<&DillDevice> = None;
        if let (Some(vid), Some(pid)) = (vid, pid) {
            let hits: Vec<&&DillDevice> = physical
                .iter()
                .filter(|d| d.vendor_id == Some(vid) && d.product_id == Some(pid))
                .collect();
            if hits.len() == 1 {
                matched = Some(hits[0]);
            }
        }
        let row_name = row_text(row, "name");
        let device_name = match matched {
            Some(m) if !m.name.is_empty() => m.name.as_str(),
            _ => "",
        };
        let shown_name = be.display_name(&row_name, device_name);
        row_set(row, "name", Value::Text(shown_name));
        let mut module = map_get(&links, &instance)
            .filter(|m| !m.is_empty())
            .or_else(|| map_get(&links, &instance.to_uppercase()))
            .cloned()
            .unwrap_or_default();
        if !known.contains(module.as_str()) {
            module = String::new();
            if let Some(m) = matched {
                module = m.label.clone();
            } else if looks_vjoy(row) {
                let index = collection_index(&instance);
                let wanted = index.map_or(-1, |i| i + 1);
                let dev = by_vjoy.get(&wanted);
                if let Some(dev) = dev.filter(|d| !used.contains(&d.label)) {
                    module = dev.label.clone();
                } else {
                    for dev in by_vjoy.values() {
                        if !dev.label.is_empty() && !used.contains(&dev.label) {
                            module = dev.label.clone();
                            break;
                        }
                    }
                }
            }
            if !module.is_empty() {
                map_set(&mut links, &instance, &module);
                used.insert(module.clone());
                changed = true;
                be.hh_log(&format!("module link {instance} -> {module}"), LOG_DEBUG);
            }
        } else if map_get(&links, &instance).is_none() {
            map_set(&mut links, &instance, &module);
            changed = true;
        }
        let stored = map_get(&photos, &instance)
            .filter(|p| !p.is_empty())
            .or_else(|| map_get(&photos, &instance.to_uppercase()))
            .cloned()
            .unwrap_or_default();
        match be.card_photo(&stored) {
            None => {
                let photo = be.module_photo(&module);
                let source = if photo.is_empty() { "" } else { "module" };
                row_set(row, "photo", Value::Text(photo));
                row_set(row, "photoSource", Value::Text(source.to_string()));
            }
            Some(shown) => {
                let source = if shown.is_empty() {
                    "missing"
                } else {
                    "override"
                };
                row_set(row, "photo", Value::Text(shown));
                row_set(row, "photoSource", Value::Text(source.to_string()));
            }
        }
    }
    if changed {
        be.save_links(&links);
    }
    rows
}

/// The window's state; every method that changes it counts the `changed` signals Python sent
/// (the model takes them with [`HidHideWindow::take_emits`]).
#[derive(Debug)]
pub struct HidHideWindow {
    present: bool,
    in_use: bool,
    active: bool,
    driver_active: bool,
    devices: Vec<Row>,
    games: Vec<Game>,
    gaming_only: bool,
    generation: i32,
    last_error: String,
    inverse: bool,
    version: String,
    reset_available: bool,
    tester_message: String,
    game_problems: Vec<String>,
    tester_problem: String,
    stale_games: Vec<String>,
    stale_tester: String,
    result_text: String,
    result_failed: bool,
    watching: bool,
    emits: u32,
}

impl Default for HidHideWindow {
    fn default() -> Self {
        let (result_text, result_failed) = result_line(&TesterRead::default());
        Self {
            present: false,
            in_use: false,
            active: false,
            driver_active: false,
            devices: Vec::new(),
            games: Vec::new(),
            gaming_only: false,
            generation: 0,
            last_error: String::new(),
            inverse: false,
            version: String::new(),
            reset_available: false,
            tester_message: String::new(),
            game_problems: Vec::new(),
            tester_problem: String::new(),
            stale_games: Vec::new(),
            stale_tester: String::new(),
            result_text,
            result_failed,
            watching: false,
            emits: 0,
        }
    }
}

impl HidHideWindow {
    /// `HidHideModel.__init__`.
    pub fn start(&mut self, be: &dyn HidHideBackend) {
        self.gaming_only = be.saved_gaming_only();
        // A new window starts clean; a failed setting write shows until then.
        be.clear_settings_error();
        be.ensure_options();
        self.reload(be);
        self.emits = 0;
        self.read_result(be);
        self.watching = be.watch_results();
        self.emits = 0;
    }

    /// The model follows the Input Tester's result changes.
    pub fn watching(&self) -> bool {
        self.watching
    }

    /// How many `changed` signals to send now.
    pub fn take_emits(&mut self) -> u32 {
        std::mem::take(&mut self.emits)
    }

    fn emit(&mut self) {
        self.emits += 1;
    }

    pub fn installed(&self) -> bool {
        self.present
    }
    pub fn in_use(&self) -> bool {
        self.in_use
    }
    pub fn driver_version(&self) -> &str {
        &self.version
    }
    pub fn cloak_on(&self) -> bool {
        self.active
    }
    pub fn inverse_on(&self) -> bool {
        self.inverse
    }
    pub fn gaming_only(&self) -> bool {
        self.gaming_only
    }
    pub fn generation(&self) -> i32 {
        self.generation
    }
    /// `self._last_error or hidhide_setup.settings_error()`.
    pub fn last_error(&self, be: &dyn HidHideBackend) -> String {
        if self.last_error.is_empty() {
            be.settings_error()
        } else {
            self.last_error.clone()
        }
    }
    pub fn device_count(&self) -> i32 {
        self.devices.len() as i32
    }
    pub fn game_count(&self) -> i32 {
        self.games.len() as i32
    }
    pub fn device_at(&self, index: i32) -> Option<&Row> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.devices.get(i))
    }
    pub fn game_at(&self, index: i32) -> Option<&Game> {
        usize::try_from(index).ok().and_then(|i| self.games.get(i))
    }
    pub fn games(&self) -> &[Game] {
        &self.games
    }
    pub fn tester_message(&self) -> &str {
        &self.tester_message
    }
    pub fn game_problems(&self) -> &[String] {
        &self.game_problems
    }
    pub fn tester_problem(&self) -> &str {
        &self.tester_problem
    }
    pub fn stale_games(&self) -> &[String] {
        &self.stale_games
    }
    pub fn stale_tester(&self) -> &str {
        &self.stale_tester
    }
    pub fn result_text(&self) -> &str {
        &self.result_text
    }
    pub fn result_failed(&self) -> bool {
        self.result_failed
    }
    pub fn reset_available(&self) -> bool {
        self.reset_available
    }

    /// `testerOnList`.
    pub fn tester_on_list(&self, be: &dyn HidHideBackend) -> bool {
        let current = be.tester_path();
        !current.is_empty() && self.games.iter().any(|g| be.same_path(&g.path, &current))
    }

    pub fn reload(&mut self, be: &dyn HidHideBackend) {
        self.present = be.driver_present();
        // 02 S67 (D-02-HIDHIDE-BUSY): access denied is HidHide's window open.
        self.in_use = !self.present && be.access_denied();
        self.driver_active = if self.present { be.get_active() } else { false };
        self.active = be.saved_cloak().unwrap_or(false);
        self.inverse = be.saved_block_list().unwrap_or(false);
        self.version = if self.present {
            be.driver_version()
        } else {
            String::new()
        };
        let saved_ids: HashSet<String> = be
            .saved_hidden()
            .unwrap_or_default()
            .iter()
            .map(|i| i.to_uppercase())
            .collect();
        let driver_ids: HashSet<String> = if self.present {
            be.get_blacklist()
                .iter()
                .map(|i| i.to_uppercase())
                .collect()
        } else {
            HashSet::new()
        };
        self.devices = Vec::new();
        let rows = be.list_hid_devices(self.gaming_only);
        // Before enrich changes names: Reset Devices reads them raw.
        self.reset_available = be.reset_available(&rows);
        // Only from the full list: Gaming only leaves plugged-in devices out.
        if !rows.is_empty() && !self.gaming_only {
            be.forget_unlisted_photos(&rows);
        }
        let mut built = Vec::new();
        for mut item in enrich_devices(be, rows) {
            let ids = row_ids(&item);
            let session = ids.iter().any(|i| saved_ids.contains(i));
            let blocked = ids.iter().any(|i| driver_ids.contains(i));
            row_set(&mut item, "session", Value::Bool(session));
            row_set(&mut item, "clientBlocked", Value::Bool(blocked));
            row_set(&mut item, "hidden", Value::Bool(blocked));
            row_set(
                &mut item,
                "confirmed",
                Value::Bool(self.driver_active && blocked),
            );
            built.push(item);
        }
        self.devices = sorted_devices(built);
        self.games = be.load_games();
        self.generation += 1;
        be.hh_log(
            &format!(
                "reload present={} in_use={} version={} cloak={} driver={} inverse={} client={} rows={}",
                py_bool(self.present),
                py_bool(self.in_use),
                self.version,
                py_bool(self.active),
                py_bool(self.driver_active),
                py_bool(self.inverse),
                driver_ids.len(),
                self.devices.len()
            ),
            LOG_DEBUG,
        );
        self.emit();
    }

    pub fn set_inverse(&mut self, be: &dyn HidHideBackend, on: bool) -> bool {
        if !self.present || !be.hidhide_managed() {
            return false;
        }
        if !be.set_inverse(on) {
            self.last_error = driver_error(be);
            self.reload(be);
            return false;
        }
        be.save_list_mode(on);
        self.inverse = on;
        self.last_error = String::new();
        self.sync_whitelist(be);
        self.reload(be);
        be.tell_link_hidhide_changed("mode");
        true
    }

    pub fn set_gaming_only(&mut self, be: &dyn HidHideBackend, on: bool) {
        self.gaming_only = on;
        be.save_gaming_only(on);
        self.reload(be);
    }

    pub fn set_gremlin_control(&mut self, be: &dyn HidHideBackend, on: bool) -> bool {
        if !self.present {
            return false;
        }
        if on {
            be.mark_managed();
            be.apply_saved_list();
        } else {
            be.clear_managed();
        }
        self.reload(be);
        be.tell_link_hidhide_changed("settings");
        true
    }

    pub fn set_start_on(&mut self, be: &dyn HidHideBackend, on: bool) -> bool {
        be.save_start(on);
        self.emit();
        true
    }

    pub fn set_cloak(&mut self, be: &dyn HidHideBackend, on: bool) -> bool {
        if !self.present || !be.hidhide_managed() {
            return false;
        }
        if !be.set_active(on) {
            // Same as the per-device switches: say why and show the real state.
            self.last_error = driver_error(be);
            be.hh_log(
                &format!("set active failed: {}", self.last_error),
                LOG_WARNING,
            );
            self.reload(be);
            return false;
        }
        self.last_error = String::new();
        be.save_cloak(on);
        self.reload(be);
        be.tell_link_hidhide_changed("cloak");
        true
    }

    pub fn set_device_hidden(
        &mut self,
        be: &dyn HidHideBackend,
        instance_id: &str,
        hidden: bool,
    ) -> bool {
        if !self.present || instance_id.is_empty() || !be.hidhide_managed() {
            return false;
        }
        let mut group_ids = vec![instance_id.to_string()];
        let wanted = instance_id.to_uppercase();
        for row in &self.devices {
            // `row.get("instanceIds") or [row.get("instanceId")]`, each as `str(x)`.
            let ids: Vec<String> = match row_get(row, "instanceIds") {
                Some(Value::List(items)) if !items.is_empty() => items.iter().map(py_str).collect(),
                _ => vec![row_get(row, "instanceId").map_or_else(|| "None".to_string(), py_str)],
            };
            if ids.iter().any(|t| t.to_uppercase() == wanted) {
                group_ids = ids.into_iter().filter(|t| !t.is_empty()).collect();
                break;
            }
        }
        let drop: HashSet<String> = group_ids.iter().map(|i| i.to_uppercase()).collect();
        let mut kept: Vec<String> = be
            .saved_hidden()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| !drop.contains(&i.to_uppercase()))
            .collect();
        if hidden {
            let mut have: HashSet<String> = kept.iter().map(|i| i.to_uppercase()).collect();
            for id in &group_ids {
                if !have.contains(&id.to_uppercase()) {
                    kept.push(id.clone());
                    have.insert(id.to_uppercase());
                }
            }
        }
        be.log_set_hidden(hidden, instance_id, &group_ids, &kept);
        // Saved only after the driver accepts it (02 Q14), as HidHide Enabled: a refused tick
        // left the saved list and the driver apart.
        if !be.set_blacklist(&kept) {
            self.last_error = driver_error(be);
            be.hh_log(
                &format!("set blacklist failed: {}", self.last_error),
                LOG_WARNING,
            );
            self.reload(be);
            return false;
        }
        be.save_hidden(&kept);
        self.last_error = String::new();
        self.reload(be);
        be.tell_link_hidhide_changed("hidden devices");
        true
    }

    pub fn add_game(&mut self, be: &dyn HidHideBackend, name: &str, path: &str) -> bool {
        let Some(rows) = be.add_game_rows(&self.games, name, path) else {
            return false;
        };
        be.save_games(&rows);
        self.games = rows;
        self.sync_whitelist(be);
        self.emit();
        be.tell_link_hidhide_changed("program list");
        true
    }

    pub fn remove_game(&mut self, be: &dyn HidHideBackend, path: &str) -> bool {
        let rows: Vec<Game> = self
            .games
            .iter()
            .filter(|g| g.path != path)
            .cloned()
            .collect();
        be.save_games(&rows);
        self.games = rows;
        self.sync_whitelist(be);
        self.emit();
        be.tell_link_hidhide_changed("program list");
        true
    }

    pub fn set_device_photo(
        &mut self,
        be: &dyn HidHideBackend,
        instance_id: &str,
        path: &str,
    ) -> bool {
        if instance_id.is_empty() || path.is_empty() {
            return false;
        }
        let Some(source) = be.picture_source(path) else {
            return false;
        };
        // The picture is used where it is: nothing is copied or deleted.
        let mut photos = be.load_photos();
        map_set(&mut photos, instance_id, &source);
        be.save_photos(&photos);
        self.reload(be);
        true
    }

    fn sync_whitelist(&self, be: &dyn HidHideBackend) {
        if self.present {
            be.apply_saved_list();
        }
    }

    // ---- Input Tester ----

    pub fn read_result(&mut self, be: &dyn HidHideBackend) {
        let line = result_line(&be.tester_result());
        if line != (self.result_text.clone(), self.result_failed) {
            (self.result_text, self.result_failed) = line;
            self.emit();
        }
    }

    /// The path checks: wrong game copies running, an old tester entry, programs started before
    /// the last change; and the result again in case its watch was missed.
    pub fn check_paths(&mut self, be: &dyn HidHideBackend) {
        let games = be.game_path_problems(&self.games);
        let paths: Vec<String> = self.games.iter().map(|g| g.path.clone()).collect();
        let tester = be.tester_path_problem(&paths);
        let (stale_games, stale_tester) = be.stale_programs(&self.games);
        if games != self.game_problems
            || tester != self.tester_problem
            || stale_games != self.stale_games
            || stale_tester != self.stale_tester
        {
            for line in &games {
                if !self.game_problems.contains(line) {
                    be.hh_log(&format!("game path: {line}"), LOG_WARNING);
                }
            }
            let before: Vec<&String> = self
                .stale_games
                .iter()
                .chain(std::iter::once(&self.stale_tester))
                .collect();
            for line in stale_games.iter().chain(std::iter::once(&stale_tester)) {
                if !line.is_empty() && !before.contains(&line) {
                    be.hh_log(&format!("started before change: {line}"), LOG_WARNING);
                }
            }
            self.game_problems = games;
            self.tester_problem = tester;
            self.stale_games = stale_games;
            self.stale_tester = stale_tester;
            self.emit();
        }
        self.read_result(be);
    }

    /// `_launch_tester`.
    pub fn launch_tester(&mut self, be: &dyn HidHideBackend, fresh: bool) -> String {
        let message = if !be.tester_link_present() {
            TESTER_NOT_BUILT.to_string()
        } else {
            match be.launch_tester(fresh) {
                (true, text) => text,
                (false, error) => format!("The Input Tester didn't start: {error}"),
            }
        };
        self.tester_message = message.clone();
        self.emit();
        message
    }

    pub fn add_input_tester_to_list(&mut self, be: &dyn HidHideBackend) -> bool {
        let current = be.tester_path();
        if !self.present || !be.hidhide_managed() || current.is_empty() {
            return false;
        }
        if !self.add_game(be, TESTER_ENTRY_NAME, &current) {
            return false;
        }
        self.check_paths(be);
        true
    }

    pub fn update_tester_path(&mut self, be: &dyn HidHideBackend) -> bool {
        let current = be.tester_path();
        if !self.present || !be.hidhide_managed() || current.is_empty() {
            return false;
        }
        let paths: Vec<String> = self.games.iter().map(|g| g.path.clone()).collect();
        let old = be.old_tester_entry(&paths, &current);
        if old.is_empty() {
            return false;
        }
        let name = self
            .games
            .iter()
            .find(|g| g.path == old)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        self.games.retain(|g| g.path != old);
        let name = if name.is_empty() {
            TESTER_ENTRY_NAME.to_string()
        } else {
            name
        };
        if !self.add_game(be, &name, &current) {
            return false;
        }
        be.hh_log(&format!("tester path updated {old} -> {current}"), LOG_INFO);
        self.check_paths(be);
        true
    }

    /// `resetContext`: `(hidden ids, program paths, names by instance id)`.
    pub fn reset_context(
        &self,
        be: &dyn HidHideBackend,
    ) -> (Vec<String>, Vec<String>, Vec<(String, String)>) {
        let hidden = if self.present {
            be.get_blacklist()
        } else {
            Vec::new()
        };
        let saved = be.saved_hidden().unwrap_or_default();
        let names = be
            .load_links()
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .collect();
        (
            // HidHide's hidden list; without the driver, the saved one.
            if self.present { hidden } else { saved },
            self.games.iter().map(|g| g.path.clone()).collect(),
            names,
        )
    }

    // ---- window layout ----

    /// `splitRatio`: thousandths, 150 to 850.
    pub fn split_ratio(be: &dyn HidHideBackend) -> i32 {
        let share = be.split_share();
        ((share * 1000.0).round_ties_even() as i64).clamp(150, 850) as i32
    }

    pub fn save_split_ratio(be: &dyn HidHideBackend, ratio: i32) {
        be.save_split_share(f64::from(ratio.clamp(150, 850)) / 1000.0);
    }

    pub fn save_window_size(be: &dyn HidHideBackend, width: i32, height: i32) {
        be.ensure_options();
        be.save_window_size(
            i64::from(width).clamp(480, 8000),
            i64::from(height).clamp(360, 8000),
        );
    }
}

/// `str(x)` for a row value (text as it is).
fn py_str(value: &Value) -> String {
    match value {
        Value::Text(t) => t.clone(),
        Value::None => "None".to_string(),
        other => other.display(),
    }
}

/// `hidhide_driver.last_error() or "HidHide's driver couldn't do that. Try again, and check Tools › Drivers if it keeps happening."`.
fn driver_error(be: &dyn HidHideBackend) -> String {
    let text = be.last_error();
    if text.is_empty() {
        DRIVER_CALL_FAILED.to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests;
