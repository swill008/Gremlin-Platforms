// SPDX-License-Identifier: GPL-3.0-only

//! Gremlin's side of the Input Tester (D-02-INPUT-TESTER, contract 5, 9).
//!
//!
//! Finds and starts the tester (Tools > Input Tester...), writes what Gremlin expects it to see
//! to `<data folder>\tester\expected.json`, and while a tester it started runs: writes the file
//! again on a device or HidHide change and watches `result.json` (the result hooks). Gremlin's
//! last HidHide change (time and what) is kept here and written to `expected.json`
//! (`hidhide_changed_at`, `hidhide_change`). HidHide is only read here, never written.
//!
//! The one owner is [`TesterLink`]; its callers use its methods only. What it takes when it is
//! made, each a seam so a test never starts a process or reads a device:
//!
//! * [`Host`]: the tester exe's place, the user and data folders, the local time, the
//!   saved-setup fingerprint, the device-change hook and the trace line;
//! * [`Launcher`]: starting the tester ([`Child`]) and raising its window; the real one is
//!   [`real::RealLauncher`], which refuses under any test run;
//! * [`Sources`]: the facts `expected.json` is built from (HidHide, the sticks, vJoy, Xbox);
//! * the program clock, for the one-second watch timer (a `VirtualClock` in tests).
//!
//! Lives in `os_win` (not `core`) because the path keys are `process_paths::key`, the one owner
//! of `ntpath.normcase(normpath(strip))`; it makes no Windows call itself.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::Clock;
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use gremlin_core::{py_repr, pyjson, pytext};
use serde_json::{json, Map, Value};

use crate::process_paths::{self, LocalTime};

use gremlin_core::json_value::truthy;

pub mod real;

pub const TESTER_EXE: &str = "Gremlin Input Tester.exe";
pub const NOT_BUILT: &str = "The Input Tester isn't available.";
/// How often the watch looks.
pub const POLL: Duration = Duration::from_secs(1);
pub const VJOY_VID: i64 = 0x1234;
pub const VJOY_PID: i64 = 0xBEAD;
/// What a HidHide change can be.
pub const CHANGE_WHATS: [&str; 5] = [
    "program list",
    "cloak",
    "hidden devices",
    "mode",
    "settings",
];
const WATCH_TIMER: &str = "Input Tester watch";

// --- the seams ----------------------------------------------------------------------------

/// How loud a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warning,
}

/// A tester this program started.
pub trait Child: Send + Sync {
    fn pid(&self) -> u32;
    /// `proc.poll() is None`.
    fn running(&self) -> bool;
}

/// Starting the tester and raising its window. Both are the real thing only in the program.
pub trait Launcher: Send + Sync {
    /// Starts `exe` with `args` detached, without a console, in the exe's folder. `Ok(None)`:
    /// nothing was started (off-screen). `Err` is the exception's text.
    fn start(&self, exe: &str, args: &[String]) -> Result<Option<Arc<dyn Child>>, String>;
    /// Brings the tester's top-level window to the front (window activation, no input sent).
    fn raise(&self, pid: u32) -> Result<(), String>;
}

/// Where things are and the program's own calls.
pub trait Host: Send + Sync {
    /// `_expected_tester_path()`: where the tester is (or would be once built).
    fn tester_exe(&self) -> String;
    /// The user folder, passed as `--gremlin-dir`: the tester reads `configuration.json` (its
    /// log settings) and `logs\` there.
    fn user_folder(&self) -> String;
    /// The data folder, passed as `--tester-root`: its `tester\` folder holds expected.json,
    /// result.json and tester.log (02 S106, S107, S116).
    fn data_folder(&self) -> String;
    /// `datetime.now()` in the local zone.
    fn local_now(&self) -> LocalTime;
    /// `_setup_fingerprint()`: the saved HidHide setup as text; "" when it can't be read.
    fn setup_fingerprint(&self) -> String;
    /// Hooks (`on`) or unhooks the device change signal. `Err`: it failed (the flag stays).
    fn connect_device_change(&self, on: bool) -> Result<(), String>;
    /// `hidhide_watch.tester_result(last_result())`: the HidHide trace line for a new result.
    fn result_traced(&self, _result: Option<&Value>) {}
    /// A system log line (target `system`).
    fn log(&self, level: Level, text: &str) {
        match level {
            Level::Debug => ::log::debug!(target: "system", "{text}"),
            Level::Info => ::log::info!(target: "system", "{text}"),
            Level::Warning => ::log::warn!(target: "system", "{text}"),
        }
    }
}

/// What the driver (or the watch) read of HidHide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HidhideRead {
    pub cloak: Option<bool>,
    pub inverse: Option<bool>,
    pub apps: Option<Vec<String>>,
    pub devices: Option<Vec<String>>,
}

/// One HidHide device row, as `hidhide_driver.list_hid_devices(True)` gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HidRow {
    /// `row["instanceIds"]` (empty when the key is missing or empty).
    pub instance_ids: Vec<String>,
    /// `row["instanceId"]`, read when `instance_ids` is empty.
    pub instance_id: Option<String>,
}

/// A plugged stick, as its attributes read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stick {
    /// `str(dev.name)`: the shown name, "<name> (N)" for a twin.
    pub name: String,
    /// The driver's own name, before Gremlin numbered a twin: what Windows calls it
    /// (`expected.json` `windows_name`, 02 TW-TWIN-NAME).
    pub windows_name: String,
    pub vendor_id: i64,
    pub product_id: i64,
    /// `str(dev.device_guid)`.
    pub guid: String,
    /// `str(dev.device_guid.uuid)`.
    pub uuid: String,
}

/// A vJoy device: its id and `str(dev.device_guid)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vjoy {
    pub id: i64,
    pub guid: String,
}

/// The facts `expected.json` is built from. Each `Err` is the exception's text; the owner
/// answers it (a try that logs and goes on, or a build that fails).
pub trait Sources: Send + Sync {
    /// `hidhide_setup.hidhide_managed()`.
    fn hidhide_managed(&self) -> Result<bool, String>;
    /// `hidhide_driver.read_state()` (`Ok(None)`: none).
    fn driver_state(&self) -> Result<Option<HidhideRead>, String>;
    /// `hidhide_watch.last_state()`.
    fn watch_state(&self) -> Option<HidhideRead>;
    fn saved_cloak(&self) -> Result<Option<bool>, String>;
    fn saved_block_list(&self) -> Result<Option<bool>, String>;
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String>;
    /// The paths of `hidhide_setup.load_games()` (empty: none).
    fn game_paths(&self) -> Result<Vec<String>, String>;
    /// `hidhide_driver.list_hid_devices(True)`.
    fn hid_rows(&self) -> Result<Vec<HidRow>, String>;
    /// `hidhide_watch._stick_rows(dev, rows)`: the rows that are this stick's.
    fn stick_rows(&self, stick: &Stick, rows: &[HidRow]) -> Result<Vec<HidRow>, String>;
    /// `device_initialization.physical_devices()`; `None` for one whose attributes can't be
    /// read (it is skipped).
    fn physical_devices(&self) -> Result<Vec<Option<Stick>>, String>;
    /// `device_initialization.vjoy_devices()`; `None` as above.
    fn vjoy_devices(&self) -> Result<Vec<Option<Vjoy>>, String>;
    /// `input_monitor.device_name(uuid)`.
    fn device_name(&self, uuid: &str) -> Result<String, String>;
    /// The texts of `trace_targets.targets(uuid).values()`.
    fn target_texts(&self, uuid: &str) -> Result<Vec<String>, String>;
    /// The sticks the open profile has inputs for that are not plugged in, by id.
    fn unplugged_profile_sticks(&self) -> Vec<String> {
        Vec::new()
    }
    /// `output.plugged_xbox_pads()`.
    fn plugged_xbox_pads(&self) -> Result<Vec<i64>, String>;
    /// The pads of `output._xbox_modules`.
    fn xbox_module_pads(&self) -> Vec<i64>;
    /// `output.xbox_slot(pad)`.
    fn xbox_slot(&self, pad: i64) -> Result<Option<i64>, String>;
}

// --- the rules ------------------------------------------------------------------------------

/// `datetime.isoformat(timespec="seconds")`.
pub fn iso_seconds(t: LocalTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// A HidHide app entry (DOS or volume path) is this file.
pub fn app_is(app: &str, path: &str) -> bool {
    if app.is_empty() || path.is_empty() {
        return false;
    }
    let (a, p) = (process_paths::key(app), process_paths::key(path));
    if a == p {
        return true;
    }
    // HidHide keeps \Device\HarddiskVolumeN\...: compare past the drive.
    let rest = process_paths::nt_splitdrive(&p).1;
    !rest.is_empty() && a.starts_with("\\device\\") && a.ends_with(&rest)
}

/// Contract 5: a stick is hidden from the tester.
pub fn expect_hidden(
    on_hidden_list: bool,
    cloak: bool,
    block_mode: bool,
    tester_on_list: bool,
) -> bool {
    if !(on_hidden_list && cloak) {
        return false;
    }
    if block_mode {
        tester_on_list
    } else {
        !tester_on_list
    }
}

/// `{"vJoy N": ...}` labels in a target text: the numbers `vJoy\s+(\d+)` finds, as digits
/// without leading zeros (so `007` and `7` are one vJoy), in the order of `sorted(set(int))`.
fn vjoy_numbers(text: &str, into: &mut Vec<String>) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i..].starts_with(&['v', 'J', 'o', 'y']) {
            let mut j = i + 4;
            let spaces = j;
            while j < chars.len() && pytext::is_space(chars[j]) {
                j += 1;
            }
            let digits = j;
            while j < chars.len() && pytext::decimal_digit(chars[j]).is_some() {
                j += 1;
            }
            if j > spaces && j > digits && digits > spaces {
                let number: String = chars[digits..j]
                    .iter()
                    .filter_map(|c| pytext::decimal_digit(*c))
                    .map(|d| char::from(b'0' + d as u8))
                    .collect();
                let number = number.trim_start_matches('0');
                let number = if number.is_empty() { "0" } else { number };
                if !into.iter().any(|n| n == number) {
                    into.push(number.to_owned());
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
}

fn order_numbers(numbers: &mut [String]) {
    numbers.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
}

/// `result_text`: ("Input Tester: Fail - 1 stick visible...", is_fail).
pub fn result_text(result: Option<&Value>) -> (String, bool) {
    let Some(map) = result.and_then(Value::as_object).filter(|m| !m.is_empty()) else {
        return (String::new(), false);
    };
    let verdict = match map.get("verdict") {
        Some(v) if truthy(v) => py_repr::value_str(v),
        _ => "none".to_owned(),
    };
    let word = match verdict.as_str() {
        "pass" => "Pass",
        "fail" => "Fail",
        _ => "No verdict",
    };
    let summary = match map.get("summary") {
        Some(v) if truthy(v) => pytext::strip(&py_repr::value_str(v)).to_owned(),
        _ => String::new(),
    };
    let mut text = format!("Input Tester: {word}");
    if !summary.is_empty() {
        text.push_str(" \u{b7} ");
        text.push_str(&summary);
    }
    (text, verdict == "fail")
}

/// `json.dumps(data, indent=2, ensure_ascii=False)`, written to a text file on Windows (every
/// line ends `\r\n`, as `Path.write_text` makes it).
pub fn expected_text(data: &Value) -> String {
    let style = pyjson::Style {
        ensure_ascii: false,
        ..pyjson::Style::indent(2)
    };
    pyjson::dumps(data, &style).replace('\n', "\r\n")
}

// --- the link ---------------------------------------------------------------------------------

pub type Hook = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct State {
    process: Option<Arc<dyn Child>>,
    run: u64,
    timer: Option<TimerHandle>,
    result_stamp: Option<SystemTime>,
    setup_stamp: Option<String>,
    last_change: Option<(LocalTime, String)>,
    /// The program's start flags the tester gets after its two folders (02 S155).
    pass_on: Vec<String>,
}

struct Inner {
    host: Arc<dyn Host>,
    launcher: Arc<dyn Launcher>,
    sources: Arc<dyn Sources>,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    hooks: Mutex<Vec<Hook>>,
    /// Guards the connected flag: a start (main thread) and the watch timer's stop (timer thread)
    /// may hook or unhook at the same moment; the flag's check and set are one step.
    connected: Mutex<bool>,
}

/// The program's side of the Input Tester. Clone it to share it.
#[derive(Clone)]
pub struct TesterLink {
    inner: Arc<Inner>,
}

fn is_file(path: &str) -> bool {
    Path::new(path).is_file()
}

impl TesterLink {
    pub fn new(
        host: Arc<dyn Host>,
        launcher: Arc<dyn Launcher>,
        sources: Arc<dyn Sources>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                host,
                launcher,
                sources,
                clock,
                state: Mutex::new(State::default()),
                hooks: Mutex::new(Vec::new()),
                connected: Mutex::new(false),
            }),
        }
    }

    // --- where things are
    /// `tester_path()`: the tester exe; `None` when it isn't there.
    pub fn tester_path(&self) -> Option<String> {
        let path = self.inner.host.tester_exe();
        is_file(&path).then_some(path)
    }

    /// The QML object's `built`.
    pub fn built(&self) -> bool {
        self.tester_path().is_some()
    }

    /// `<data folder>\tester`: the tester finds it under its `--tester-root`.
    pub fn tester_dir(&self) -> PathBuf {
        PathBuf::from(self.inner.host.data_folder()).join("tester")
    }

    pub fn expected_file(&self) -> PathBuf {
        self.tester_dir().join("expected.json")
    }

    pub fn result_file(&self) -> PathBuf {
        self.tester_dir().join("result.json")
    }

    // --- expected.json
    fn hidhide_state(&self) -> HhState {
        let src = &self.inner.sources;
        let host = &self.inner.host;
        let mut state = HhState::default();
        let mut managed = false;
        match src.hidhide_managed() {
            Ok(m) => managed = m,
            Err(_) => host.log(Level::Debug, "Input Tester: HidHide setup not read"),
        }
        let mut read = None;
        if managed {
            read = src.driver_state().unwrap_or(None);
        }
        if read.is_none() {
            read = src.watch_state();
        }
        if let Some(r) = read {
            state.cloak = r.cloak;
            state.inverse = r.inverse;
            state.apps = r.apps;
            state.devices = r.devices;
            state.read = true;
        }
        let saved = (|| -> Result<(), String> {
            if state.cloak.is_none() {
                state.cloak = src.saved_cloak()?;
            }
            if state.inverse.is_none() {
                state.inverse = src.saved_block_list()?;
            }
            if state.devices.is_none() {
                state.devices = src.saved_hidden()?;
            }
            if state.apps.is_none() {
                let games = src.game_paths()?;
                state.apps = (!games.is_empty()).then_some(games);
            }
            Ok(())
        })();
        if saved.is_err() {
            host.log(Level::Debug, "Input Tester: saved HidHide setup not read");
        }
        state
    }

    /// "vJoy N" for each vJoy device this stick's Map to vJoy actions reach.
    fn feeds(&self, uuid: &str) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        match self.inner.sources.target_texts(uuid) {
            Ok(texts) => {
                for text in texts {
                    vjoy_numbers(&text, &mut ids);
                }
            }
            Err(_) => self
                .inner
                .host
                .log(Level::Debug, "Input Tester: profile targets not read"),
        }
        order_numbers(&mut ids);
        ids.into_iter().map(|n| format!("vJoy {n}")).collect()
    }

    /// The instance ids of the stick on the given rows.
    fn instance_ids(&self, stick: &Stick, rows: &[HidRow]) -> Result<Vec<String>, String> {
        let mut out: Vec<String> = Vec::new();
        for row in self.inner.sources.stick_rows(stick, rows)? {
            let ids: Vec<&String> = if row.instance_ids.is_empty() {
                row.instance_id.iter().collect()
            } else {
                row.instance_ids.iter().collect()
            };
            for id in ids {
                if !id.is_empty() && !out.contains(id) {
                    out.push(id.clone());
                }
            }
        }
        Ok(out)
    }

    /// `build_expected()`: the contents of expected.json now. `Err`: a call that raised in
    /// An error here.
    pub fn build_expected(&self) -> Result<Value, String> {
        let src = &self.inner.sources;
        let host = &self.inner.host;
        let hh = self.hidhide_state();
        let current = host.tester_exe();
        let apps: Vec<String> = hh.apps.clone().unwrap_or_default();
        let tester_on = apps.iter().any(|a| app_is(a, &current));
        let cloak = hh.cloak.unwrap_or(false);
        let block = hh.inverse.unwrap_or(false);
        let hidden: Vec<String> = hh
            .devices
            .iter()
            .flatten()
            .map(|d| pytext::upper(d))
            .collect();
        let present = hh.read || hh.cloak.is_some() || hh.inverse.is_some() || hh.devices.is_some();
        let rows = src.hid_rows().unwrap_or_default();

        let mut sticks: Vec<Value> = Vec::new();
        let mut stick_feeds: Vec<(String, Vec<String>)> = Vec::new();
        for dev in src.physical_devices().unwrap_or_default() {
            let Some(dev) = dev else { continue };
            if (dev.vendor_id, dev.product_id) == (VJOY_VID, VJOY_PID) {
                continue;
            }
            let ids = self.instance_ids(&dev, &rows)?;
            let on_list = ids.iter().any(|i| hidden.contains(&pytext::upper(i)));
            let name = src
                .device_name(&dev.uuid)
                .unwrap_or_else(|_| dev.name.clone());
            let feeds = self.feeds(&dev.uuid);
            let expect = if expect_hidden(on_list, cloak, block, tester_on) {
                "hidden"
            } else {
                "visible"
            };
            sticks.push(json!({
                "name": name,
                "windows_name": dev.windows_name,
                "vid": dev.vendor_id,
                "pid": dev.product_id,
                "guid": guid_text(&dev.guid),
                "instance_ids": ids,
                "feeds": feeds,
                "expect": expect,
            }));
            stick_feeds.push((name, feeds));
        }

        let away: Vec<String> = src
            .unplugged_profile_sticks()
            .iter()
            .flat_map(|uuid| self.feeds(uuid))
            .collect();
        let mut vjoy: Vec<Value> = Vec::new();
        for dev in src.vjoy_devices().unwrap_or_default() {
            let Some(dev) = dev else { continue };
            let label = format!("vJoy {}", dev.id);
            let fed_by: Vec<String> = stick_feeds
                .iter()
                .filter(|(_, feeds)| feeds.contains(&label))
                .map(|(name, _)| name.clone())
                .collect();
            // The profile sends to it, from a stick that isn't plugged in (gripe 91).
            let unplugged = fed_by.is_empty() && away.contains(&label);
            let mut row = json!({
                "id": dev.id,
                "guid": guid_text(&dev.guid),
                "fed_by": fed_by,
                "used": !fed_by.is_empty() || unplugged,
                "expect": "visible",
            });
            if unplugged {
                row["unplugged"] = json!(true);
            }
            vjoy.push(row);
        }

        let plugged: Vec<i64> = src.plugged_xbox_pads().unwrap_or_default();
        let mut pads = plugged.clone();
        for pad in src.xbox_module_pads() {
            if !pads.contains(&pad) {
                pads.push(pad);
            }
        }
        pads.sort_unstable();
        pads.dedup();
        let mut xbox: Vec<Value> = Vec::new();
        for pad in pads {
            let on = plugged.contains(&pad);
            let xinput = if on {
                src.xbox_slot(pad)?.map_or(Value::Null, Value::from)
            } else {
                Value::Null
            };
            xbox.push(json!({
                "pad": pad,
                "on": on,
                "expect": if on { "visible" } else { "" },
                "xinput": xinput,
            }));
        }

        let mut data = Map::new();
        data.insert("version".into(), json!(1));
        data.insert("written".into(), json!(iso_seconds(host.local_now())));
        data.insert("tester_path".into(), json!(current));
        data.insert(
            "hidhide".into(),
            json!({
                "present": present,
                "cloak": cloak,
                "mode": if block { "block" } else { "allow" },
                "tester_on_list": tester_on,
                "apps": apps,
            }),
        );
        data.insert("sticks".into(), Value::Array(sticks));
        data.insert("vjoy".into(), Value::Array(vjoy));
        data.insert("xbox".into(), Value::Array(xbox));
        if let Some((when, what)) = lock(&self.inner.state).last_change.clone() {
            data.insert("hidhide_changed_at".into(), json!(iso_seconds(when)));
            data.insert("hidhide_change".into(), json!(what));
        }
        Ok(Value::Object(data))
    }

    /// `write_expected()`: temp file, then swapped in. False on failure.
    pub fn write_expected(&self) -> bool {
        let written = self
            .build_expected()
            .and_then(|data| write_atomic(&self.expected_file(), &expected_text(&data)));
        match written {
            Ok(()) => true,
            Err(_) => {
                self.inner
                    .host
                    .log(Level::Warning, "Input Tester: expected.json not written");
                false
            }
        }
    }

    // --- the last HidHide change
    /// `record_hidhide_change(what, when)`: notes a HidHide change the program made or saw.
    /// `what` outside [`CHANGE_WHATS`] is "settings"; `when` defaults to now.
    pub fn record_hidhide_change(&self, what: &str, when: Option<LocalTime>) {
        let what = if CHANGE_WHATS.contains(&what) {
            what
        } else {
            "settings"
        };
        let mut when = when.unwrap_or_else(|| self.inner.host.local_now());
        when.microsecond = 0;
        lock(&self.inner.state).last_change = Some((when, what.to_owned()));
    }

    /// `last_hidhide_change()`: (time, what); `None` when none is known.
    pub fn last_hidhide_change(&self) -> Option<(LocalTime, String)> {
        lock(&self.inner.state).last_change.clone()
    }

    /// `hidhide_changed(what)`: noted, and expected.json written again when a tester runs or
    /// has run.
    pub fn hidhide_changed(&self, what: &str) {
        self.record_hidhide_change(what, None);
        if self.running() || self.expected_file().is_file() {
            self.write_expected();
        }
    }

    // --- result.json
    /// `last_result()`: the tester's last result.json; `None` when there is none (or it can't
    /// be read, or isn't an object).
    pub fn last_result(&self) -> Option<Value> {
        let bytes = std::fs::read(self.result_file()).ok()?;
        if pyjson::utf8_error_text(&bytes).is_some() {
            return None;
        }
        let text = String::from_utf8(bytes).ok()?;
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        match pyjson::parse(&text) {
            Ok(value @ Value::Object(_)) => Some(value),
            _ => None,
        }
    }

    /// Call `hook` whenever result.json changed (the QML object registers one). The same hook
    /// (the same `Arc`) is kept once.
    pub fn on_result_changed(&self, hook: Hook) {
        let mut hooks = lock(&self.inner.hooks);
        if !hooks.iter().any(|h| Arc::ptr_eq(h, &hook)) {
            hooks.push(hook);
        }
    }

    // --- launching and watching
    /// True while a tester this program started is still running.
    pub fn running(&self) -> bool {
        // The process is asked with the state let go.
        let process = lock(&self.inner.state).process.clone();
        process.is_some_and(|p| p.running())
    }

    /// The program's start flags to pass on to every tester it starts (02 S155: `--qml-debug*`,
    /// `--qml-census`, `--test-home <folder>`); set once when the link is built.
    pub fn set_pass_on(&self, args: Vec<String>) {
        lock(&self.inner.state).pass_on = args;
    }

    /// What a started tester gets: `--gremlin-dir <user folder>`, `--tester-root <data folder>`,
    /// then the flags passed on.
    pub fn launch_args(&self) -> Vec<String> {
        let host = &self.inner.host;
        let mut args = vec![
            "--gremlin-dir".to_owned(),
            host.user_folder(),
            "--tester-root".to_owned(),
            host.data_folder(),
        ];
        args.extend(lock(&self.inner.state).pass_on.iter().cloned());
        args
    }

    /// Writes expected.json and starts the tester; "" when started (or raised), else the
    /// message to show. While a tester this program started is open it is brought to the
    /// front instead (02 S110, D-02-TESTER-ONE-OPEN); `fresh` (Restart Input Tester, S118)
    /// always starts a new one.
    pub fn launch(&self, fresh: bool) -> String {
        let Some(exe) = self.tester_path() else {
            return NOT_BUILT.to_owned();
        };
        self.write_expected();
        if !fresh && self.running() {
            let process = lock(&self.inner.state).process.clone();
            if let Some(p) = process {
                if self.inner.launcher.raise(p.pid()).is_err() {
                    self.inner
                        .host
                        .log(Level::Debug, "Input Tester: window not raised");
                }
            }
            return String::new();
        }
        let args = self.launch_args();
        let started = match self.inner.launcher.start(&exe, &args) {
            Ok(proc) => proc,
            Err(error) => {
                self.inner
                    .host
                    .log(Level::Warning, "Input Tester could not start");
                return format!("The Input Tester couldn't start: {error}");
            }
        };
        lock(&self.inner.state).process = started.clone();
        if started.is_some() {
            self.start_watch();
        }
        String::new()
    }

    fn result_stamp_now(&self) -> Option<SystemTime> {
        std::fs::metadata(self.result_file())
            .and_then(|m| m.modified())
            .ok()
    }

    fn start_watch(&self) {
        let run;
        let old;
        {
            let mut s = lock(&self.inner.state);
            s.run += 1;
            run = s.run;
            old = s.timer.take();
        }
        if let Some(old) = old {
            old.cancel();
        }
        let stamp = self.result_stamp_now();
        let setup = self.inner.host.setup_fingerprint();
        {
            let mut s = lock(&self.inner.state);
            s.result_stamp = stamp;
            s.setup_stamp = Some(setup);
        }
        self.connect(true);
        if stamp.is_some() {
            self.emit();
        }
        self.arm(run);
    }

    /// Arms the next look, when `run` is still the current watch.
    fn arm(&self, run: u64) {
        let mut s = lock(&self.inner.state);
        if run == s.run {
            let me = self.clone();
            s.timer = Some(self.inner.clock.call_after(
                WATCH_TIMER,
                POLL,
                Box::new(move || me.tick(run)),
            ));
        }
    }

    /// `stop_watch()`.
    pub fn stop_watch(&self) {
        self.stop_run(None);
    }

    /// Ends the watch; with `Some(run)`, only while `run` is still the current watch (a
    /// newer start owns it otherwise, 02 AUD-THREADS-09).
    fn stop_run(&self, only: Option<u64>) {
        let old = {
            let mut s = lock(&self.inner.state);
            if only.is_some_and(|run| run != s.run) {
                return;
            }
            s.run += 1;
            s.timer.take()
        };
        if let Some(old) = old {
            old.cancel();
        }
        self.connect(false);
    }

    fn emit(&self) {
        let hooks: Vec<Hook> = lock(&self.inner.hooks).clone();
        for hook in hooks {
            hook();
        }
        self.inner.host.result_traced(self.last_result().as_ref());
    }

    /// `poll_once()`: one look: result.json changed, the saved HidHide setup changed.
    pub fn poll_once(&self) {
        let stamp = self.result_stamp_now();
        let changed = {
            let mut s = lock(&self.inner.state);
            let changed = stamp.is_some() && stamp != s.result_stamp;
            s.result_stamp = stamp;
            changed
        };
        if changed {
            self.emit();
        }
        let setup = self.inner.host.setup_fingerprint();
        let differs = {
            let mut s = lock(&self.inner.state);
            let differs = s.setup_stamp.as_deref() != Some(setup.as_str());
            if differs {
                s.setup_stamp = Some(setup);
            }
            differs
        };
        if differs {
            self.write_expected();
        }
    }

    fn tick(&self, run: u64) {
        if run != lock(&self.inner.state).run {
            return;
        }
        self.poll_once();
        if !self.running() {
            // A last look already done above; the tester has closed. A tester started since
            // keeps its own watch.
            self.stop_run(Some(run));
            return;
        }
        self.arm(run);
    }

    /// The device change signal's slot: expected.json again while a tester runs.
    pub fn device_changed(&self) {
        if self.running() {
            self.write_expected();
        }
    }

    fn connect(&self, on: bool) {
        let mut connected = lock(&self.inner.connected);
        if on == *connected {
            // Nothing to do; unhooking never makes the listener (it would be made on the
            // timer thread).
            return;
        }
        match self.inner.host.connect_device_change(on) {
            Ok(()) => *connected = on,
            Err(_) => self
                .inner
                .host
                .log(Level::Debug, "Input Tester: device change hook failed"),
        }
    }
}

#[derive(Default)]
struct HhState {
    cloak: Option<bool>,
    inverse: Option<bool>,
    apps: Option<Vec<String>>,
    devices: Option<Vec<String>>,
    read: bool,
}

/// `"{" + str(guid).strip("{}") + "}"`.
fn guid_text(guid: &str) -> String {
    format!("{{{}}}", guid.trim_matches(['{', '}']))
}

/// The folder is made, the text goes to `<name>.tmp`, then it replaces the
/// file.
fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let folder = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
