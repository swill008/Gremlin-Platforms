// SPDX-License-Identifier: GPL-3.0-only

//! The HidHide watch for control tracing (D-01-TRACE, contract item 7b-d): Python
//! `gremlin/hidhide_watch.py`.
//!
//! While tracing is on and the HidHide row is ticked, every [`INTERVAL`] (and soon after a
//! device change) it reads HidHide's real state (cloak, mode, app list, device list),
//! compares it with the last read and with the program's saved setup, and checks every ticked
//! stick is on the hidden list under its current Windows instance path. A change the program
//! made itself (the driver's marks) is named "by Gremlin-Platforms"; any other is a HIDHIDE
//! warning. HidHide held by another program gives one line and is read again when free.
//! Reading only; never raises.
//!
//! The one owner is [`HidHideWatch`]. What it takes when it is made, each a seam so a test
//! never opens the driver, reads a process list or a device:
//!
//! * [`WatchDriver`]: what the watch reads of the driver ([`ControlHidHide`] and
//!   [`FakeHidHide`] implement it);
//! * [`Trace`]: the trace lines and tick state ([`Tracer`] implements it);
//! * [`Saved`]: the saved HidHide setup (the readers of [`crate::hidhide_setup::Setup`]);
//! * [`Around`]: the program's running processes, the Input Tester link, the plugged sticks
//!   and the device change signal (answered by `os_win` and the device layer in the program);
//! * the program clock, for the five second timer and the half second device change delay (a
//!   `VirtualClock` in tests).
//!
//! The Input Tester link asks for the HidHide rows of one stick:
//! [`HidHideWatch::stick_row_indices`] (Python `_stick_rows`).
//!
//! Differences from Python:
//! * Python's module globals are fields of [`HidHideWatch`]; its debug lines carry no
//!   traceback (user, 2026-12-12: no Python traceback).
//! * A device change that arrives while a check is using the rows read before it cannot
//!   break that check. Python then iterates `None` (`_rows = None` set by `device_changed`
//!   between the read and the use), the check fails with "HidHide watch failed" and its
//!   warnings for that pass are lost. Here a check keeps its own copy of the rows, and rows
//!   read before a device change are never stored again after it, so the next check reads
//!   them anew (race test `a_device_change_during_a_check_is_not_lost`).
//! * The "device change hook connected" flag is guarded by a lock (Python's global is not).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::pytext;
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use gremlin_core::trace::{self, uuid_text, DeviceKey, Tracer};
use serde_json::Value;

use crate::hidhide::{
    app_name, mode_name, open_result_text, vid_pid, Control, ControlHidHide, FakeHidHide,
    HidDevice, HidHide, HidHideState, Mark, ERROR_ACCESS_DENIED,
};

/// How often the watch looks (Python `INTERVAL`).
pub const INTERVAL: Duration = Duration::from_secs(5);
/// How long after a device change the sticks are checked (Python `DEVICE_CHANGE_DELAY`).
pub const DEVICE_CHANGE_DELAY: Duration = Duration::from_millis(500);
/// How the program names itself in the lines.
pub const PROGRAM: &str = "Gremlin-Platforms";
/// The control the lines are written under.
pub const CONTROL: &str = "HidHide";
const WATCH_TIMER: &str = "HidHide watch";
const DEVICE_TIMER: &str = "HidHide watch (device change)";

// --- the seams ---------------------------------------------------------------------------

/// What the watch reads of the HidHide driver.
pub trait WatchDriver: Send + Sync {
    /// `hidhide_driver.read_state()`: `None` when the device could not be opened.
    fn read_state(&self) -> Option<HidHideState>;
    /// `hidhide_driver.last_open_error()`.
    fn last_open_error(&self) -> i32;
    /// `hidhide_driver.in_use_once()`.
    fn in_use_once(&self) -> bool;
    /// `hidhide_driver.open_result()`: why the last open failed, in trace words.
    fn open_result(&self) -> String;
    /// `hidhide_driver.take_program_marks()`: what the program wrote since the last take.
    fn take_program_marks(&self) -> HashMap<&'static str, Mark>;
    /// `hidhide_driver.list_hid_devices(True)`.
    fn hid_rows(&self) -> Vec<HidDevice>;
}

impl<C: Control> WatchDriver for ControlHidHide<C> {
    fn read_state(&self) -> Option<HidHideState> {
        HidHide::read_state(self)
    }
    fn last_open_error(&self) -> i32 {
        HidHide::last_open_error(self)
    }
    fn in_use_once(&self) -> bool {
        HidHide::in_use_once(self)
    }
    fn open_result(&self) -> String {
        ControlHidHide::open_result(self)
    }
    fn take_program_marks(&self) -> HashMap<&'static str, Mark> {
        ControlHidHide::take_program_marks(self)
    }
    fn hid_rows(&self) -> Vec<HidDevice> {
        HidHide::list_hid_devices(self, true)
    }
}

impl WatchDriver for FakeHidHide {
    fn read_state(&self) -> Option<HidHideState> {
        HidHide::read_state(self)
    }
    fn last_open_error(&self) -> i32 {
        HidHide::last_open_error(self)
    }
    fn in_use_once(&self) -> bool {
        HidHide::in_use_once(self)
    }
    fn open_result(&self) -> String {
        open_result_text(HidHide::last_open_error(self))
    }
    fn take_program_marks(&self) -> HashMap<&'static str, Mark> {
        FakeHidHide::take_program_marks(self)
    }
    fn hid_rows(&self) -> Vec<HidDevice> {
        HidHide::list_hid_devices(self, true)
    }
}

/// The trace the watch writes to and reads the ticks of.
pub trait Trace: Send + Sync {
    /// `trace.enabled()`.
    fn enabled(&self) -> bool;
    /// `trace.hidhide_ticked()`.
    fn hidhide_ticked(&self) -> bool;
    /// `trace.ticked_devices()`.
    fn ticked_devices(&self) -> Vec<DeviceKey>;
    /// `trace.warn(HIDHIDE, "HidHide", text)`.
    fn warn(&self, text: &str);
    /// `trace.hidhide(text, warning)`.
    fn hidhide(&self, text: &str, warning: bool);
    /// `trace.on_change(callback)`: runs after tracing turns on or off.
    fn on_change(&self, callback: Box<dyn Fn() + Send + Sync>);
}

impl Trace for Tracer {
    fn enabled(&self) -> bool {
        Tracer::enabled(self)
    }
    fn hidhide_ticked(&self) -> bool {
        Tracer::hidhide_ticked(self)
    }
    fn ticked_devices(&self) -> Vec<DeviceKey> {
        Tracer::ticked_devices(self)
    }
    fn warn(&self, text: &str) {
        Tracer::warn(self, trace::HIDHIDE, CONTROL, text);
    }
    fn hidhide(&self, text: &str, warning: bool) {
        Tracer::hidhide(self, text, warning);
    }
    fn on_change(&self, callback: Box<dyn Fn() + Send + Sync>) {
        Tracer::on_change(self, callback);
    }
}

/// The saved HidHide setup (`hidhide_setup`); each `Err` is the exception's text.
pub trait Saved: Send + Sync {
    /// The paths of `hidhide_setup.load_games()`, in its order.
    fn games(&self) -> Result<Vec<String>, String>;
    /// `hidhide_setup.hidhide_managed()`.
    fn hidhide_managed(&self) -> Result<bool, String>;
    /// `hidhide_setup.saved_cloak()`.
    fn saved_cloak(&self) -> Result<Option<bool>, String>;
    /// `hidhide_setup.saved_block_list()`.
    fn saved_block_list(&self) -> Result<Option<bool>, String>;
    /// `hidhide_setup.saved_hidden()`.
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String>;
}

/// A plugged stick, as the watch needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stick {
    /// `dev.device_guid.uuid`.
    pub uuid: DeviceKey,
    /// `dev.name`.
    pub name: String,
    /// (`int(dev.vendor_id)`, `int(dev.product_id)`); `None` when either can't be read.
    pub vid_pid: Option<(i64, i64)>,
}

/// A program that started before the last HidHide change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    /// The program's path.
    pub path: String,
    /// Its start time, `datetime.isoformat()` text (the key of the said-once set).
    pub start: String,
    /// `process_paths.stale_text(path, start, change)`.
    pub text: String,
}

/// The program's own surroundings. Each `Err` is the exception's text; the watch answers it
/// as Python does (a debug line, the rest of the check goes on or stops).
pub trait Around: Send + Sync {
    /// `process_paths.game_path_problems(games, running_images())`.
    fn game_path_problems(&self, games: &[String]) -> Result<Vec<String>, String>;
    /// `input_tester_link.last_hidhide_change() is not None`.
    fn change_known(&self) -> bool;
    /// `process_paths.started_before(running_programs(listed), listed, change[0])`, each with
    /// its text; only asked when [`change_known`](Self::change_known).
    fn stale_programs(&self, listed: &[String]) -> Result<Vec<Stale>, String>;
    /// `input_tester_link.hidhide_changed(what)`.
    fn tester_changed(&self, what: &str) -> Result<(), String>;
    /// `input_tester_link.result_text(result)`: (text, fail).
    fn result_text(&self, result: &Value) -> (String, bool);
    /// `device_initialization.physical_devices()`.
    fn physical_sticks(&self) -> Result<Vec<Stick>, String>;
    /// `device_paths.hid_instance(uuid)`: the stick's HID instance path ("" when none).
    fn hid_path(&self, uuid: DeviceKey) -> Result<String, String>;
    /// Hooks (`on`) or unhooks the device change signal to [`HidHideWatch::device_changed`].
    fn connect_device_change(&self, on: bool) -> Result<(), String>;
    /// A system log line at debug level (target `system`).
    fn debug(&self, text: &str) {
        ::log::debug!(target: "system", "{text}");
    }
}

// --- the owner ---------------------------------------------------------------------------

/// Start, stop and run state (Python's `_lock`).
#[derive(Default)]
struct Run {
    running: bool,
    /// Bumped at every start and stop: a timer from an earlier run does nothing.
    run: u64,
    timer: Option<TimerHandle>,
    installed: bool,
}

/// What a watch run has seen.
#[derive(Default)]
struct Data {
    /// The state read last (`None` before the first read of a watch run).
    last: Option<HidHideState>,
    /// Warnings standing now: said once, again only after cleared.
    standing: HashSet<String>,
    /// HidHide device rows, read again after a device change.
    rows: Option<Vec<HidDevice>>,
    /// Bumped by every device change and reset: rows read before it are not kept.
    rows_gen: u64,
    /// Game paths already warned about this watch run.
    said_paths: HashSet<String>,
    /// Programs (path, start) already warned as started before the last HidHide change.
    said_stale: HashSet<(String, String)>,
}

/// Serialises checks (timer, device change, tests); the wait is bounded.
#[derive(Default)]
struct CheckLock {
    busy: Mutex<bool>,
    freed: Condvar,
}

struct CheckGuard<'a>(&'a CheckLock);

impl CheckLock {
    fn acquire(&self, timeout: Duration) -> Option<CheckGuard<'_>> {
        let busy = lock(&self.busy);
        let (mut busy, wait) = self
            .freed
            .wait_timeout_while(busy, timeout, |busy| *busy)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if wait.timed_out() && *busy {
            return None;
        }
        *busy = true;
        Some(CheckGuard(self))
    }
}

impl Drop for CheckGuard<'_> {
    fn drop(&mut self) {
        *lock(&self.0.busy) = false;
        self.0.freed.notify_one();
    }
}

struct Inner {
    driver: Arc<dyn WatchDriver>,
    trace: Arc<dyn Trace>,
    saved: Arc<dyn Saved>,
    around: Arc<dyn Around>,
    clock: Arc<dyn Clock>,
    run: Mutex<Run>,
    data: Mutex<Data>,
    connected: Mutex<bool>,
    check_lock: CheckLock,
}

/// The HidHide watch. Cheap to clone; every clone is the same watch.
#[derive(Clone)]
pub struct HidHideWatch {
    inner: Arc<Inner>,
}

type Ordered = Vec<(String, String)>;

fn put(map: &mut Ordered, key: String, text: String) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = text,
        None => map.push((key, text)),
    }
}

fn upper_set(items: &[String]) -> HashSet<String> {
    items.iter().map(|i| pytext::upper(i)).collect()
}

fn on_off(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

fn said_by(program: bool) -> String {
    if program {
        format!(" by {PROGRAM}")
    } else {
        format!(" (not by {PROGRAM})")
    }
}

/// `row.get("instanceIds") or [row.get("instanceId")]`, without the empty ones.
fn row_ids(row: &HidDevice) -> Vec<String> {
    let ids: Vec<&String> = if row.instance_ids.is_empty() {
        vec![&row.instance_id]
    } else {
        row.instance_ids.iter().collect()
    };
    ids.into_iter().filter(|i| !i.is_empty()).cloned().collect()
}

fn flag(value: Option<bool>, yes: &str, no: &str) -> String {
    match value {
        None => "?".to_owned(),
        Some(true) => yes.to_owned(),
        Some(false) => no.to_owned(),
    }
}

fn count(items: &Option<Vec<String>>) -> String {
    items
        .as_ref()
        .map_or_else(|| "?".to_owned(), |i| i.len().to_string())
}

/// `_summary(state)`: the first line of a watch run.
fn summary(state: &HidHideState) -> String {
    format!(
        "HidHide now: cloak {}, {}, {} apps, {} hidden devices",
        flag(state.cloak, "on", "off"),
        flag(state.inverse, "Block list", "Allow list"),
        count(&state.apps),
        count(&state.devices),
    )
}

/// `_what_changed(old, new)`: "program list", "cloak", "hidden devices", "mode", or
/// "settings" when more than one changed.
fn what_changed(old: &HidHideState, new: &HidHideState) -> &'static str {
    fn lists(old: &Option<Vec<String>>, new: &Option<Vec<String>>) -> bool {
        matches!((old, new), (Some(o), Some(n)) if upper_set(o) != upper_set(n))
    }
    fn flags(old: Option<bool>, new: Option<bool>) -> bool {
        matches!((old, new), (Some(o), Some(n)) if o != n)
    }
    let changed: Vec<&'static str> = [
        (lists(&old.apps, &new.apps), "program list"),
        (flags(old.cloak, new.cloak), "cloak"),
        (lists(&old.devices, &new.devices), "hidden devices"),
        (flags(old.inverse, new.inverse), "mode"),
    ]
    .into_iter()
    .filter_map(|(yes, name)| yes.then_some(name))
    .collect();
    if changed.len() == 1 {
        changed[0]
    } else {
        "settings"
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

impl HidHideWatch {
    pub fn new(
        driver: Arc<dyn WatchDriver>,
        trace: Arc<dyn Trace>,
        saved: Arc<dyn Saved>,
        around: Arc<dyn Around>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                driver,
                trace,
                saved,
                around,
                clock,
                run: Mutex::new(Run::default()),
                data: Mutex::new(Data::default()),
                connected: Mutex::new(false),
                check_lock: CheckLock::default(),
            }),
        }
    }

    // --- start / stop

    /// `running()`.
    pub fn running(&self) -> bool {
        lock(&self.inner.run).running
    }

    /// Runs `f` while no check of the watch is under way. The driver allows one opener at a
    /// time, so any other read of the program's own driver (the control API's `hidhide.state`)
    /// takes the watch's check lock first; `None` when a check kept it past `timeout`. `f` must
    /// not call [`check`](Self::check).
    pub fn while_idle<T>(&self, timeout: Duration, f: impl FnOnce() -> T) -> Option<T> {
        let _guard = self.inner.check_lock.acquire(timeout)?;
        Some(f())
    }

    /// `last_state()`: the state the watch read last (`None` before its first read).
    pub fn last_state(&self) -> Option<HidHideState> {
        lock(&self.inner.data).last.clone()
    }

    fn reset(&self) {
        let mut data = lock(&self.inner.data);
        data.last = None;
        data.rows = None;
        data.rows_gen += 1;
        data.standing.clear();
        data.said_paths.clear();
        data.said_stale.clear();
    }

    /// `start()`: the first look is at once, then every [`INTERVAL`].
    pub fn start(&self) {
        {
            let mut run = lock(&self.inner.run);
            if run.running {
                return;
            }
            run.running = true;
            run.run += 1;
            self.reset();
            let id = run.run;
            run.timer = Some(self.schedule(Duration::ZERO, id));
        }
        self.connect(true);
    }

    /// `stop()`.
    pub fn stop(&self) {
        let timer = {
            let mut run = lock(&self.inner.run);
            run.running = false;
            run.run += 1;
            run.timer.take()
        };
        if let Some(timer) = timer {
            timer.cancel();
        }
        self.connect(false);
    }

    fn schedule(&self, delay: Duration, id: u64) -> TimerHandle {
        let me = self.clone();
        self.inner
            .clock
            .call_after(WATCH_TIMER, delay, Box::new(move || me.tick(id)))
    }

    fn tick(&self, id: u64) {
        if lock(&self.inner.run).run != id {
            return;
        }
        self.check();
        let mut run = lock(&self.inner.run);
        if run.running && run.run == id {
            run.timer = Some(self.schedule(INTERVAL, id));
        }
    }

    fn on_change(&self) {
        if self.inner.trace.enabled() {
            self.start();
        } else {
            self.stop();
        }
    }

    /// `install()`: follows tracing on and off from now on (the watch runs while it is on).
    /// Safe to call again. HidHide is only read while tracing is on with the HidHide row
    /// ticked.
    pub fn install(&self) {
        let first = !std::mem::replace(&mut lock(&self.inner.run).installed, true);
        if first {
            let me = self.clone();
            self.inner.trace.on_change(Box::new(move || me.on_change()));
        }
        self.on_change();
    }

    fn connect(&self, on: bool) {
        let mut connected = lock(&self.inner.connected);
        if on != *connected {
            match self.inner.around.connect_device_change(on) {
                Ok(()) => *connected = on,
                Err(_) => self
                    .inner
                    .around
                    .debug("HidHide watch: device change hook failed"),
            }
        }
    }

    /// `device_changed()`: a device came or went: the instance paths are read again and the
    /// sticks checked soon.
    pub fn device_changed(&self) {
        {
            let mut data = lock(&self.inner.data);
            data.rows = None;
            data.rows_gen += 1;
        }
        if self.running() {
            let me = self.clone();
            self.inner.clock.call_after(
                DEVICE_TIMER,
                DEVICE_CHANGE_DELAY,
                Box::new(move || me.check()),
            );
        }
    }

    // --- Input Tester

    /// `tester_result(result)`: a new Input Tester result: one HIDHIDE line while tracing with
    /// the HidHide row (a warning on Fail).
    pub fn tester_result(&self, result: Option<&Value>) {
        let Some(result) = result.filter(|r| truthy(r)) else {
            return;
        };
        if !self.inner.trace.enabled() || !self.inner.trace.hidhide_ticked() {
            return;
        }
        let (text, fail) = self.inner.around.result_text(result);
        if !text.is_empty() {
            self.inner.trace.hidhide(&text, fail);
        }
    }

    /// `_stick_rows(dev, rows)`: which of HidHide's device rows (each given as its instance
    /// ids) are this stick's, found by its own HID instance path (DirectInput's answer for its
    /// GUID), never by its name: twins share the name, VID and PID. Without a path, VID/PID
    /// only, and only when no other plugged stick has the same VID/PID.
    pub fn stick_row_indices(&self, stick: &Stick, rows: &[Vec<String>]) -> Vec<usize> {
        let Some((vid, pid)) = stick.vid_pid else {
            return Vec::new();
        };
        let path = pytext::upper(&self.inner.around.hid_path(stick.uuid).unwrap_or_default());
        if !path.is_empty() {
            return rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.iter().any(|i| pytext::upper(i) == path))
                .map(|(n, _)| n)
                .collect();
        }
        if self.twins(vid, pid) > 1 {
            return Vec::new();
        }
        rows.iter()
            .enumerate()
            .filter(|(_, row)| {
                row.iter().any(|i| {
                    let (v, p) = vid_pid(i);
                    (v.map(i64::from), p.map(i64::from)) == (Some(vid), Some(pid))
                })
            })
            .map(|(n, _)| n)
            .collect()
    }

    /// How many plugged sticks have this VID/PID; 1 when that can't be told.
    fn twins(&self, vid: i64, pid: i64) -> usize {
        let Ok(sticks) = self.inner.around.physical_sticks() else {
            return 1;
        };
        let mut twins = 0;
        for other in &sticks {
            match other.vid_pid {
                Some(ids) if ids == (vid, pid) => twins += 1,
                Some(_) => {}
                None => return 1,
            }
        }
        twins
    }

    // --- the check

    /// `_safe_check()`: one look at HidHide (the watch runs it every [`INTERVAL`]). Never
    /// raises; a failure is one debug line.
    pub fn check(&self) {
        if self.check_inner().is_err() {
            self.inner.around.debug("HidHide watch failed");
        }
    }

    fn warn(&self, text: &str) {
        self.inner.trace.warn(text);
    }

    fn tell(&self, text: &str, program: bool) {
        if program {
            self.inner.trace.hidhide(text, false);
        } else {
            self.warn(text);
        }
    }

    fn check_inner(&self) -> Result<(), String> {
        if !self.inner.trace.enabled() || !self.inner.trace.hidhide_ticked() {
            self.reset();
            return Ok(());
        }
        let Some(_guard) = self.inner.check_lock.acquire(INTERVAL) else {
            return Ok(());
        };
        if self.check_game_paths().is_err() {
            self.inner
                .around
                .debug("HidHide watch: game path check failed");
        }
        let driver = &self.inner.driver;
        let Some(state) = driver.read_state() else {
            if driver.last_open_error() == ERROR_ACCESS_DENIED {
                if driver.in_use_once() {
                    self.inner
                        .trace
                        .hidhide("HidHide in use by another program", true);
                }
            } else if lock(&self.inner.data).standing.insert("missing".to_owned()) {
                self.inner
                    .trace
                    .hidhide(&format!("HidHide {}", driver.open_result()), false);
            }
            return Ok(());
        };
        lock(&self.inner.data).standing.remove("missing");
        let marks = driver.take_program_marks();
        let old = lock(&self.inner.data).last.clone();
        match &old {
            None => self.inner.trace.hidhide(&summary(&state), false),
            Some(old) => self.compare_changes(old, &state, &marks),
        }
        let changed = old.as_ref().is_some_and(|old| *old != state);
        let what = match &old {
            Some(old) if changed => what_changed(old, &state),
            _ => "",
        };
        lock(&self.inner.data).last = Some(state.clone());
        if changed && self.inner.around.tester_changed(what).is_err() {
            self.inner
                .around
                .debug("HidHide watch: Input Tester not told");
        }
        if self.check_stale_programs().is_err() {
            self.inner
                .around
                .debug("HidHide watch: start time check failed");
        }
        let mut standing = self.saved_differences(&state)?;
        for (key, text) in self.not_hidden(state.devices.as_deref())? {
            put(&mut standing, key, text);
        }
        self.stand(standing);
        Ok(())
    }

    /// A listed game's exe running from another folder: one warning per path.
    fn check_game_paths(&self) -> Result<(), String> {
        let games = self.inner.saved.games()?;
        if games.is_empty() {
            return Ok(());
        }
        for text in self.inner.around.game_path_problems(&games)? {
            let key = pytext::casefold(&text);
            if lock(&self.inner.data).said_paths.insert(key) {
                self.warn(&text);
            }
        }
        Ok(())
    }

    /// A program on the list (a game, the Input Tester) started before Gremlin's last HidHide
    /// change: one warning per process.
    fn check_stale_programs(&self) -> Result<(), String> {
        if !self.inner.around.change_known() {
            return Ok(());
        }
        let listed = self.inner.saved.games()?;
        if listed.is_empty() {
            return Ok(());
        }
        for stale in self.inner.around.stale_programs(&listed)? {
            let key = (pytext::casefold(&stale.path), stale.start.clone());
            if lock(&self.inner.data).said_stale.insert(key) {
                self.warn(&stale.text);
            }
        }
        Ok(())
    }

    fn compare_changes(
        &self,
        old: &HidHideState,
        new: &HidHideState,
        marks: &HashMap<&'static str, Mark>,
    ) {
        if let (Some(before), Some(after)) = (old.cloak, new.cloak) {
            if before != after {
                let by_us = marks.get("cloak") == Some(&Mark::Flag(after));
                self.tell(
                    &format!("Cloak turned {}{}", on_off(after), said_by(by_us)),
                    by_us,
                );
            }
        }
        if let (Some(before), Some(after)) = (old.inverse, new.inverse) {
            if before != after {
                let by_us = marks.get("inverse") == Some(&Mark::Flag(after));
                self.tell(
                    &format!("mode changed to {}{}", mode_name(after), said_by(by_us)),
                    by_us,
                );
            }
        }
        self.compare_list(
            ("apps", "the list", app_name),
            (&old.apps, &new.apps),
            marks,
        );
        self.compare_list(
            ("devices", "the hidden list", str::to_owned),
            (&old.devices, &new.devices),
            marks,
        );
    }

    /// The program list or the hidden list: each entry gone or added, one line each.
    fn compare_list(
        &self,
        (key, list_name, name): (&str, &str, fn(&str) -> String),
        (before, after): (&Option<Vec<String>>, &Option<Vec<String>>),
        marks: &HashMap<&'static str, Mark>,
    ) {
        let (Some(before), Some(after)) = (before, after) else {
            return;
        };
        let (before_up, after_up) = (upper_set(before), upper_set(after));
        if before_up == after_up {
            return;
        }
        let by_us = matches!(marks.get(key), Some(Mark::List(m)) if upper_set(m) == after_up);
        for item in before {
            if !after_up.contains(&pytext::upper(item)) {
                self.tell(
                    &format!("{} no longer on {list_name}{}", name(item), said_by(by_us)),
                    by_us,
                );
            }
        }
        for item in after {
            if !before_up.contains(&pytext::upper(item)) {
                self.tell(
                    &format!("{} added to {list_name}{}", name(item), said_by(by_us)),
                    by_us,
                );
            }
        }
    }

    /// Where HidHide differs from the setup the program saved (only while Gremlin control is
    /// on: otherwise the saved setup isn't applied).
    fn saved_differences(&self, state: &HidHideState) -> Result<Ordered, String> {
        let saved = &self.inner.saved;
        let mut out = Ordered::new();
        if !saved.hidhide_managed()? {
            return Ok(out);
        }
        if let (Some(want), Some(have)) = (saved.saved_cloak()?, state.cloak) {
            if want != have {
                put(
                    &mut out,
                    "saved-cloak".to_owned(),
                    format!(
                        "HidHide's cloak is {}, but {PROGRAM} has it saved as {}.",
                        on_off(have),
                        on_off(want)
                    ),
                );
            }
        }
        if let (Some(want), Some(have)) = (saved.saved_block_list()?, state.inverse) {
            if want != have {
                put(
                    &mut out,
                    "saved-mode".to_owned(),
                    format!(
                        "HidHide is in {} mode, but {PROGRAM} has {} saved",
                        mode_name(have),
                        mode_name(want)
                    ),
                );
            }
        }
        if let Some(apps) = &state.apps {
            let on_list: HashSet<String> =
                apps.iter().map(|a| pytext::upper(&app_name(a))).collect();
            for game in saved.games()? {
                let exe = app_name(&game);
                let up = pytext::upper(&exe);
                if !on_list.contains(&up) {
                    put(
                        &mut out,
                        format!("saved-app:{up}"),
                        format!("{exe} is not on HidHide's app list (saved in {PROGRAM})"),
                    );
                }
            }
        }
        if let Some(devices) = &state.devices {
            let hidden = upper_set(devices);
            for item in saved.saved_hidden()?.unwrap_or_default() {
                let up = pytext::upper(&item);
                if !hidden.contains(&up) {
                    put(
                        &mut out,
                        format!("saved-device:{up}"),
                        format!(
                            "{item} is saved as hidden in {PROGRAM}, but isn't on HidHide's list"
                        ),
                    );
                }
            }
        }
        Ok(out)
    }

    /// HidHide's device rows, read again after a device change. A copy: a device change
    /// during the check cannot take them from under it.
    fn rows(&self) -> Vec<HidDevice> {
        let generation = {
            let data = lock(&self.inner.data);
            if let Some(rows) = &data.rows {
                return rows.clone();
            }
            data.rows_gen
        };
        let rows = self.inner.driver.hid_rows();
        let mut data = lock(&self.inner.data);
        if data.rows_gen == generation {
            data.rows = Some(rows.clone());
        }
        rows
    }

    /// Each ticked stick that isn't on the hidden list under its current instance path.
    fn not_hidden(&self, devices: Option<&[String]>) -> Result<Ordered, String> {
        let mut out = Ordered::new();
        let Some(devices) = devices else {
            return Ok(out);
        };
        let rows = self.rows();
        let ids: Vec<Vec<String>> = rows.iter().map(row_ids).collect();
        let hidden = upper_set(devices);
        for key in self.inner.trace.ticked_devices() {
            let sticks = self.inner.around.physical_sticks()?;
            let Some(stick) = sticks.iter().find(|s| s.uuid == key) else {
                continue;
            };
            for n in self.stick_row_indices(stick, &ids) {
                let missing = ids[n].iter().find(|i| !hidden.contains(&pytext::upper(i)));
                if let Some(first) = missing {
                    put(
                        &mut out,
                        format!("stick:{}:{}", uuid_text(key), pytext::upper(first)),
                        format!(
                            "{} is NOT hidden: it is {first}, which isn't on the list",
                            stick.name
                        ),
                    );
                    break;
                }
            }
        }
        Ok(out)
    }

    /// Says each standing warning once; a cleared one may be said again.
    fn stand(&self, now: Ordered) {
        for (key, text) in &now {
            if !lock(&self.inner.data).standing.contains(key) {
                self.warn(text);
            }
        }
        lock(&self.inner.data).standing = now.into_iter().map(|(key, _)| key).collect();
    }
}

#[cfg(test)]
mod tests;
