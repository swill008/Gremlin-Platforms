// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Drivers (06 S185-S188): the window's rules. Moved from `gremlin/ui/drivers_model.py`
//! (`DriversModel`). The driver facts, the vJoy checks, the box texts and the job, results,
//! lost-devices and pending files are `gremlin_helper::drivers`, the one owner Gremlin Device
//! Helper shares; this module decides what the window shows and sends: the rows and their
//! ticks, the vJoy device layout, the plan of jobs, the prompts before Apply, and the run
//! (start, poll, finish) with its two-half HidHide update. No Qt.
//!
//! What stays Python's, behind a [`DriversBackend`] that Python installs once
//! (`set_drivers_backend`): starting the elevated helper (`device_disable`'s
//! "runas" launch, its process handle and its `Refused` error), the vJoyConfig reads (the
//! command runner with its test guard), the Windows restart, and the paths (the program's
//! folder, the temp folder, the data folder), because they need Python-only state.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_helper::drivers::{
    self as hd, DriverInfo, DriverStatus, Job, JobFile, JobResult, VJoyDevice,
};
use gremlin_helper::jobs::describe_device;
use serde_json::{json, Map, Value};

pub const HELPER_EXE: &str = "Gremlin Device Helper.exe";
pub const CUSTOM: &str = "Custom";
pub const DEFAULT_PRESET: &str = "1 device, full";
pub const VJOY_WARNING: &str = "Running games will lose the vJoy devices until they restart.";
/// How often the window reads the results file.
pub const POLL_MS: u64 = 500;
pub const GIVE_UP_SECONDS: f64 = 30.0 * 60.0;

pub const GAVE_UP_TEXT: &str = "Gremlin Device Helper didn't finish within 30 minutes. Try again.";
pub const ENDED_TEXT: &str = "Gremlin Device Helper stopped before it finished. Try again.";
pub const REFUSED_TEXT: &str =
    "Windows didn't get administrator permission. Choose Apply again and allow it when Windows asks.";
pub const NO_APP_TEXT: &str = "You can install drivers only from the installed program.";
pub const WAITING_TEXT: &str = "Waiting for Gremlin Device Helper\u{2026}";

pub const MAX_DEVICES: i64 = 16;

/// The started helper (`device_disable`'s elevated process handle).
pub trait Process: Send {
    /// Still running (a handle with no way to ask counts as running).
    fn running(&mut self) -> bool;
    fn close(&mut self);
}

/// Why the helper did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// The administrator prompt was declined (`device_disable.Refused`).
    Refused,
    Failed(String),
    /// A test guard stopped a real elevation (`RealCallBlocked`): the Python model let it
    /// propagate, so a guard here does too.
    Guard(String),
}

/// A backend call that raised: Python's `str(exc)`, and whether it was a test guard
/// (`RealCallBlocked`, `RealRunnerBlocked`), which the Python model never swallowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendError {
    pub text: String,
    pub guard: bool,
}

impl BackendError {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            guard: false,
        }
    }

    pub fn guard(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            guard: true,
        }
    }
}

/// What the window needs from Python.
pub trait DriversBackend: Send + Sync {
    /// `(key, installed version)` of every driver the window lists; the version is empty when
    /// it is not installed.
    fn installed_versions(&self) -> Result<Vec<(String, String)>, BackendError>;
    /// The installed program's folder; `None` when running from source.
    fn app_dir(&self) -> Option<PathBuf>;
    /// Where the job and results files go.
    fn temp_dir(&self) -> PathBuf;
    /// `vjoy_lost.json`.
    fn lost_path(&self) -> PathBuf;
    /// The layout vJoy has now (vJoyConfig); an error when it could not be read. Slow: the
    /// model calls it off the main thread (use [`read_layout`]).
    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, BackendError>;
    /// The vJoy ids another program holds (vJoyConfig). Slow (use [`read_busy`]).
    fn busy_ids(&self) -> Result<Vec<i64>, BackendError>;
    /// Starts the helper elevated with these parameters.
    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError>;
    /// Restarts Windows.
    fn restart(&self) -> Result<(), BackendError>;
}

/// A test guard fired in a vJoy read: loud (a panic) when the reads run inline, as when a
/// test gave the Python model its own `background`; on a worker the Python model's
/// `_real_background` logged it as `<name> failed` and went on with nothing read.
fn guard_fired(name: &str, e: &BackendError) {
    if inline_reads() {
        panic!("{}", e.text);
    }
    log::warn!("{name} failed: {}", e.text);
}

/// Python truthiness of a JSON value (`not entry`).
fn is_falsy(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(t) => t.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
    }
}

/// The vJoy ids another program holds; what was read (nothing when the read failed,
/// logged as Python did); `None` only for a test guard, already reported.
pub fn read_busy(be: &dyn DriversBackend) -> Option<Vec<i64>> {
    match be.busy_ids() {
        Ok(ids) => Some(ids),
        Err(e) if e.guard => {
            guard_fired("vJoy busy read", &e);
            None
        }
        Err(e) => {
            log::warn!("vJoy busy devices could not be read: {}", e.text);
            Some(Vec::new())
        }
    }
}

/// The worker's whole read: the layout vJoy has and the busy ids; `None` when the layout
/// read failed (`vJoy layout read failed: ...`, as Python logged it).
pub fn read_layout(be: &dyn DriversBackend) -> Option<(Vec<VJoyDevice>, Vec<i64>)> {
    match be.vjoy_devices() {
        Ok(devices) => match be.busy_ids() {
            Ok(ids) => Some((devices, ids)),
            Err(e) if e.guard => {
                guard_fired("vJoy layout read", &e);
                None
            }
            Err(e) => {
                log::warn!("vJoy busy devices could not be read: {}", e.text);
                Some((devices, Vec::new()))
            }
        },
        Err(e) => {
            log::warn!("vJoy layout read failed: {}", e.text);
            None
        }
    }
}

/// The busy-only read after Run stops (`refreshInUse`): nothing when it failed.
pub fn read_busy_refresh(be: &dyn DriversBackend) -> Vec<i64> {
    read_busy(be).unwrap_or_default()
}

/// Restarts Windows; a failure is logged as Python did (a guard is not swallowed).
pub fn restart_now(be: &dyn DriversBackend) {
    match be.restart() {
        Ok(()) => {}
        Err(e) if e.guard => panic!("{}", e.text),
        Err(e) => log::warn!("Windows restart failed: {}", e.text),
    }
}

static BACKEND: Mutex<Option<Arc<dyn DriversBackend>>> = Mutex::new(None);

// The seam tests use (the Python model had `poll_ms` and `background` arguments for it):
// a shorter poll, and the vJoyConfig reads on the Qt thread so a test needs no waiting.
static POLL_MS_NOW: AtomicU64 = AtomicU64::new(POLL_MS);
static INLINE_READS: AtomicBool = AtomicBool::new(false);

/// Test hook: the poll interval and whether the vJoy reads run inline.
#[cfg(test)]
pub fn set_test_hooks(poll_ms: u64, inline_reads: bool) {
    POLL_MS_NOW.store(poll_ms.max(1), Ordering::SeqCst);
    INLINE_READS.store(inline_reads, Ordering::SeqCst);
}

/// The time between looks at the results file.
pub fn poll_interval() -> std::time::Duration {
    std::time::Duration::from_millis(POLL_MS_NOW.load(Ordering::SeqCst))
}

/// The vJoy reads run on the Qt thread (a test hook).
pub fn inline_reads() -> bool {
    INLINE_READS.load(Ordering::SeqCst)
}

/// Installs the program's side (at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn DriversBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before Python installs one.
pub fn backend() -> Option<Arc<dyn DriversBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What the model has to do after a step (it takes them with [`DriversWindow::take_effects`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Effects {
    /// Read the vJoy layout and busy ids on a worker, then call `got_current`.
    pub read_vjoy: bool,
    /// Read the busy ids on a worker, then call `got_in_use`.
    pub read_busy: bool,
    /// A run started: poll every [`POLL_MS`] while `polling()`.
    pub poll: bool,
    /// The run ended (the `finished` signal).
    pub finished: bool,
    /// The busy ids were read (the `inUseRead` signal).
    pub in_use_read: bool,
}

/// One result row as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultRow {
    pub driver: String,
    pub state: String,
    pub message: String,
}

/// One driver row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverRow {
    pub status: DriverStatus,
    pub label: String,
    pub ticked: bool,
    pub tickable: bool,
}

/// One device of the list, with what the rows show besides the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub device: VJoyDevice,
    pub in_use: bool,
    /// Axes that cannot be unticked.
    pub locked: Vec<String>,
}

/// A remembered lost device with its summary line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostRow {
    pub device: VJoyDevice,
    pub summary: String,
}

type Layout = (Vec<String>, i64, i64);

fn layout_of(d: &VJoyDevice) -> Layout {
    (d.axes.clone(), d.buttons, d.hats)
}

fn layouts(devices: &[VJoyDevice]) -> Vec<Layout> {
    devices.iter().map(layout_of).collect()
}

fn info(key: &str) -> Option<&'static DriverInfo> {
    hd::driver(key)
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// The window's state.
pub struct DriversWindow {
    clock: Arc<dyn Clock>,
    statuses: Vec<DriverStatus>,
    /// Ticked per driver that can be ticked, in the driver order.
    ticked: Vec<(String, bool)>,
    preset: String,
    devices: Vec<VJoyDevice>,
    current: Vec<VJoyDevice>,
    in_use: Vec<i64>,
    lost: Vec<VJoyDevice>,
    lost_now: Vec<VJoyDevice>,
    run_active: bool,
    user_edited: bool,
    busy: bool,
    progress: String,
    results: Vec<ResultRow>,
    restart_needed: bool,
    pending: Option<Map<String, Value>>,
    jobs: Vec<Job>,
    results_path: Option<PathBuf>,
    process: Option<Box<dyn Process>>,
    started_at: f64,
    /// "remove" (step 1), "install" (step 2) or "".
    hidhide_step: &'static str,
    hidhide_new: Option<Map<String, Value>>,
    runs: u32,
    fx: Effects,
}

impl Default for DriversWindow {
    fn default() -> Self {
        Self::new(Arc::new(SystemClock))
    }
}

impl DriversWindow {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            statuses: Vec::new(),
            ticked: Vec::new(),
            preset: DEFAULT_PRESET.to_owned(),
            devices: hd::preset(DEFAULT_PRESET).unwrap_or_default(),
            current: Vec::new(),
            in_use: Vec::new(),
            lost: Vec::new(),
            lost_now: Vec::new(),
            run_active: false,
            user_edited: false,
            busy: false,
            progress: String::new(),
            results: Vec::new(),
            restart_needed: false,
            pending: None,
            jobs: Vec::new(),
            results_path: None,
            process: None,
            started_at: 0.0,
            hidhide_step: "",
            hidhide_new: None,
            runs: 0,
            fx: Effects::default(),
        }
    }

    /// What the model has to do now; resets it.
    pub fn take_effects(&mut self) -> Effects {
        std::mem::take(&mut self.fx)
    }

    /// The run is going: the model polls again after [`POLL_MS`].
    pub fn polling(&self) -> bool {
        self.busy && self.results_path.is_some()
    }

    fn now(&self) -> f64 {
        self.clock.monotonic().as_secs_f64()
    }

    // -- reading what is there ------------------------------------------------

    pub fn reload(&mut self, be: &dyn DriversBackend) {
        let installed = be.installed_versions().unwrap_or_else(|e| {
            log::warn!("Driver status could not be read: {}", e.text);
            Vec::new()
        });
        self.statuses = installed
            .iter()
            .filter_map(|(key, installed)| info(key).map(|i| hd::status_of(i, installed)))
            .collect();
        let mut ticked = Vec::new();
        for status in &self.statuses {
            if status.state == "missing" || status.state == "older" {
                // Missing ticked, older unticked (01 S187); a reload keeps what the user chose.
                let kept = self
                    .ticked
                    .iter()
                    .find(|(k, _)| *k == status.key)
                    .map(|(_, on)| *on);
                ticked.push((
                    status.key.clone(),
                    kept.unwrap_or(status.state == "missing"),
                ));
            }
        }
        self.ticked = ticked;
        self.read_pending(be);
        self.read_lost(be);
        let vjoy_there = self.status("vjoy").is_some_and(|s| s.state != "missing");
        if vjoy_there {
            self.fx.read_vjoy = true;
        } else {
            self.got_current(be, None);
        }
    }

    /// The worker's answer for `read_vjoy`: the layout and the busy ids; `None` when the
    /// read failed.
    pub fn got_current(
        &mut self,
        be: &dyn DriversBackend,
        result: Option<(Vec<VJoyDevice>, Vec<i64>)>,
    ) {
        let (devices, busy) = result.unwrap_or_default();
        self.current = devices;
        self.in_use = busy
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        // Remembered lost devices vJoy has again leave the file before the lost rows are
        // decided (06 S185).
        if let Err(e) = hd::prune_lost(&be.lost_path(), &self.current) {
            log::warn!("vjoy_lost.json could not be pruned: {e}");
        }
        self.read_lost(be);
        // What exists is shown as it is and changed only when edited (S185).
        if !self.current.is_empty() && !self.user_edited {
            self.devices = self.current.clone();
            self.preset = self.matching_preset();
        }
    }

    /// The worker's answer for `read_busy`.
    pub fn got_in_use(&mut self, busy: Vec<i64>) {
        self.in_use = busy
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        self.fx.in_use_read = true;
    }

    /// Reads the busy ids again (after Run stops).
    pub fn refresh_in_use(&mut self) {
        self.fx.read_busy = true;
    }

    /// Busy ids that count: none while our own Run holds devices.
    fn busy_now(&self) -> Vec<i64> {
        if self.run_active {
            Vec::new()
        } else {
            self.in_use.clone()
        }
    }

    fn read_lost(&mut self, be: &dyn DriversBackend) {
        self.lost = hd::read_lost(&be.lost_path());
    }

    fn read_pending(&mut self, be: &dyn DriversBackend) {
        self.pending = be.app_dir().and_then(|app| hd::read_pending(&app));
    }

    fn status(&self, key: &str) -> Option<&DriverStatus> {
        self.statuses.iter().find(|s| s.key == key)
    }

    // -- the vJoy layout ------------------------------------------------------

    fn matching_preset(&self) -> String {
        let mine = layouts(&self.devices);
        for name in hd::PRESET_NAMES {
            if hd::preset(name).is_some_and(|d| layouts(&d) == mine) {
                return name.to_owned();
            }
        }
        CUSTOM.to_owned()
    }

    fn edited(&mut self) {
        self.user_edited = true;
        if self.preset != CUSTOM {
            self.preset = self.matching_preset();
        }
    }

    pub fn set_preset(&mut self, name: &str) {
        if name == CUSTOM {
            self.preset = CUSTOM.to_owned();
            return;
        }
        let Some(devices) = hd::preset(name) else {
            return;
        };
        self.devices = devices;
        self.preset = name.to_owned();
        self.edited();
    }

    pub fn set_device_count(&mut self, n: i64) {
        let n = n.clamp(1, MAX_DEVICES) as usize;
        // Lowering the count removes the highest-numbered devices (S185).
        let mut devices = self.devices.clone();
        devices.sort_by_key(|d| d.id);
        devices.truncate(n);
        while devices.len() < n {
            // The lowest free id: vJoy can have gaps (devices 1 and 3). The countdown rule
            // (D-01-VJOY-COUNTDOWN): each new device gets its own button count.
            let free = (1..=MAX_DEVICES)
                .find(|i| !devices.iter().any(|d| d.id == *i))
                .unwrap_or(MAX_DEVICES);
            devices.push(hd::new_device(free));
        }
        devices.sort_by_key(|d| d.id);
        self.devices = devices;
        self.preset = CUSTOM.to_owned();
        self.edited();
    }

    /// The lowest free vJoy id, 0 when all 16 are in the list.
    fn next_free_id(&self) -> i64 {
        (1..=MAX_DEVICES)
            .find(|i| !self.devices.iter().any(|d| d.id == *i))
            .unwrap_or(0)
    }

    /// The list's "+ Add device" row: the lowest free id.
    pub fn add_device(&mut self) {
        if (self.devices.len() as i64) < MAX_DEVICES {
            self.set_device_count(self.devices.len() as i64 + 1);
        }
    }

    /// The row's x; the last device stays (Devices is 1-16).
    pub fn remove_device(&mut self, index: i64) {
        if index < 0 || index as usize >= self.devices.len() || self.devices.len() <= 1 {
            return;
        }
        self.devices.remove(index as usize);
        self.preset = CUSTOM.to_owned();
        self.edited();
    }

    /// `axes` are axis names; unknown names are dropped. No known axis keeps the device's
    /// axes (at least one stays ticked, S185).
    pub fn set_device(&mut self, index: i64, axes: &[String], buttons: i64, hats: i64) {
        if index < 0 || index as usize >= self.devices.len() {
            return;
        }
        let at = index as usize;
        let known: Vec<String> = axes
            .iter()
            .map(|a| a.to_lowercase())
            .filter(|a| hd::VJOY_AXES.contains(&a.as_str()))
            .collect();
        let kept = if known.is_empty() {
            self.devices[at].axes.clone()
        } else {
            known
        };
        self.devices[at] = VJoyDevice::new(
            self.devices[at].id,
            &kept,
            buttons.clamp(0, 128),
            hats.clamp(0, 4),
        );
        self.preset = CUSTOM.to_owned();
        self.edited();
    }

    /// Ticks or unticks one axis of one device; unknown names are ignored. `true`: it
    /// changed something (the view re-reads the tick either way).
    pub fn set_axis(&mut self, index: i64, name: &str, on: bool) {
        let name = name.to_lowercase();
        if index < 0
            || index as usize >= self.devices.len()
            || !hd::VJOY_AXES.contains(&name.as_str())
        {
            return;
        }
        let device = self.devices[index as usize].clone();
        if !on && !hd::can_untick_axis(&device, &name) {
            // The last ticked axis stays (S185).
            return;
        }
        let mut names: Vec<String> = device
            .axes
            .iter()
            .filter(|a| **a != name)
            .cloned()
            .collect();
        if on {
            names.push(name);
        }
        self.devices[index as usize] =
            VJoyDevice::new(device.id, &names, device.buttons, device.hats);
        self.preset = CUSTOM.to_owned();
        self.edited();
    }

    /// "3 axes (X, Y, S1), 8 buttons, 0 hats".
    pub fn device_summary(axes: &[String], buttons: i64, hats: i64) -> String {
        describe_device(&VJoyDevice::new(1, axes, buttons, hats))
    }

    fn vjoy_edited(&self) -> bool {
        if !self.user_edited {
            return false;
        }
        if !self.current.is_empty() {
            return layouts(&self.current) != layouts(&self.devices);
        }
        true
    }

    /// vJoy devices that exist now and are not in the chosen layout; the helper deletes
    /// them (12 S25b).
    fn deleted_ids(&self) -> Vec<i64> {
        if !self.vjoy_edited() {
            return Vec::new();
        }
        self.current
            .iter()
            .filter(|d| !self.devices.iter().any(|w| w.id == d.id))
            .map(|d| d.id)
            .collect()
    }

    pub fn set_ticked(&mut self, key: &str, on: bool) {
        if let Some(entry) = self.ticked.iter_mut().find(|(k, _)| k == key) {
            entry.1 = on;
        }
    }

    fn is_ticked(&self, key: &str) -> bool {
        self.ticked.iter().any(|(k, on)| k == key && *on)
    }

    // -- the jobs -------------------------------------------------------------

    fn bundled(app: &Path, key: &str) -> Vec<JobFile> {
        let file = info(key).map_or("", |i| i.bundled_file);
        vec![JobFile {
            path: bundled_path(app, file),
            kind: "bundled".to_owned(),
        }]
    }

    fn setup_job(&self) -> Job {
        Job {
            op: "vjoy_setup".to_owned(),
            driver: "vjoy".to_owned(),
            files: Vec::new(),
            devices: self.devices.clone(),
        }
    }

    /// The jobs Apply sends, in order: each ticked driver, the vJoy device setup right after
    /// vJoy.
    fn plan(&self, app: &Path) -> Vec<Job> {
        let mut jobs: Vec<Job> = Vec::new();
        let vjoy = self.status("vjoy");
        let mut vjoy_new = false;
        for status in &self.statuses {
            if !self.is_ticked(&status.key) {
                continue;
            }
            let job = |op: &str, files: Vec<JobFile>, devices: Vec<VJoyDevice>| Job {
                op: op.to_owned(),
                driver: status.key.clone(),
                files,
                devices,
            };
            if status.state == "missing" {
                jobs.push(job("install", Self::bundled(app, &status.key), Vec::new()));
                vjoy_new = vjoy_new || status.key == "vjoy";
            } else if status.key == "hidhide" {
                jobs.push(job("remove", Vec::new(), Vec::new()));
            } else {
                // A vJoy update carries the devices there now, so the helper can check them
                // afterwards (06 S185); empty: not read.
                let before = if status.key == "vjoy" {
                    self.current.clone()
                } else {
                    Vec::new()
                };
                jobs.push(job("update", Self::bundled(app, &status.key), before));
            }
            if status.key == "vjoy" && (self.vjoy_edited() || (vjoy_new && self.current.is_empty()))
            {
                jobs.push(self.setup_job());
            }
        }
        let vjoy_ticked = jobs.iter().any(|j| j.driver == "vjoy");
        if !vjoy_ticked && self.vjoy_edited() && vjoy.is_some_and(|v| v.state != "missing") {
            jobs.insert(0, self.setup_job());
        }
        jobs
    }

    fn step_text(&self, job: &Job) -> String {
        let status = self.status(&job.driver);
        let driver = info(&job.driver);
        let name = driver.map_or("", |i| i.name);
        let bundled = driver.map_or("", |i| i.bundled_version);
        let old = status.map_or("", |s| s.installed.as_str());
        match job.op.as_str() {
            "install" => {
                if job.driver == "hidhide" {
                    if let Some(new) = &self.hidhide_new {
                        return format!("Install HidHide {}", text_of(new.get("version")));
                    }
                }
                format!("Install {name} {bundled}")
            }
            "update" => format!("Update {name} {old} to {bundled}"),
            "remove" => format!("Remove HidHide {old}"),
            "vjoy_restore" => {
                let n = job.devices.len();
                format!("Put back {n} vJoy device{}", plural(n))
            }
            _ => {
                let n = job.devices.len();
                format!("Set up {n} vJoy device{}", plural(n))
            }
        }
    }

    fn progress_text(&self, job: &Job) -> String {
        let status = self.status(&job.driver);
        let driver = info(&job.driver);
        let name = driver.map_or("", |i| i.name);
        let bundled = driver.map_or("", |i| i.bundled_version);
        match job.op.as_str() {
            "install" => {
                let mut version = bundled.to_owned();
                if job.driver == "hidhide" {
                    if let Some(new) = &self.hidhide_new {
                        version = text_of(new.get("version"));
                    }
                }
                format!("Installing {name} {version}\u{2026}")
            }
            "update" => format!("Updating {name} to {bundled}\u{2026}"),
            "remove" => format!(
                "Removing HidHide {}\u{2026}",
                status.map_or("", |s| s.installed.as_str())
            ),
            "vjoy_restore" => "Putting back the vJoy devices\u{2026}".to_owned(),
            _ => "Setting up the vJoy devices\u{2026}".to_owned(),
        }
    }

    fn result_name(job: &Job) -> String {
        if job.op == "vjoy_setup" || job.op == "vjoy_restore" {
            return "vJoy devices".to_owned();
        }
        info(&job.driver).map_or(String::new(), |i| i.name.to_owned())
    }

    fn app_or_dot(be: &dyn DriversBackend) -> PathBuf {
        be.app_dir().unwrap_or_else(|| PathBuf::from("."))
    }

    /// The prompt before Apply (06 S187): what will happen, in what order, the one
    /// administrator prompt and any restart.
    pub fn describe(&self, be: &dyn DriversBackend) -> String {
        let jobs = self.plan(&Self::app_or_dot(be));
        if jobs.is_empty() {
            return String::new();
        }
        let mut lines = vec!["The program will do these steps, in this order:".to_owned()];
        for (number, job) in jobs.iter().enumerate() {
            lines.push(format!("{}. {}.", number + 1, self.step_text(job)));
        }
        lines.push(String::new());
        lines.push("Windows asks for administrator permission once, before the first step.".into());
        if jobs.iter().any(|j| j.op == "vjoy_setup") {
            for id in self.deleted_ids() {
                lines.push(format!("vJoy device {id} will be deleted."));
            }
        }
        if jobs.iter().any(|j| j.op == "remove") {
            let new = info("hidhide").map_or("", |i| i.bundled_version);
            lines.push(format!(
                "HidHide update, step 1 of 2: Windows needs a restart. After it, the program installs \
                 HidHide {new} and asks for one more restart. Your devices aren't hidden until then."
            ));
        } else {
            lines.push(
                "If a driver needs a restart, you'll see a message when the steps end.".into(),
            );
        }
        if self.vjoy_edited() && !self.current.is_empty() {
            lines.push(VJOY_WARNING.to_owned());
        }
        lines.join("\n")
    }

    /// The information box before a vJoy update (06 S185, OK only); "" when Apply doesn't
    /// update vJoy.
    pub fn update_info(&self, be: &dyn DriversBackend) -> String {
        let jobs = self.plan(&Self::app_or_dot(be));
        match jobs.iter().find(|j| j.op == "update" && j.driver == "vjoy") {
            Some(job) => hd::update_info_text(&job.devices),
            None => String::new(),
        }
    }

    /// The "The vJoy update lost a device" box's text after the results.
    pub fn lost_text(&self) -> String {
        if self.lost_now.is_empty() {
            String::new()
        } else {
            hd::lost_text(&self.lost_now)
        }
    }

    /// Repair Now: a second run with one vjoy_restore job putting back exactly the devices
    /// the update lost.
    pub fn repair_now(&mut self, be: &dyn DriversBackend) -> bool {
        let devices = std::mem::take(&mut self.lost_now);
        self.restore(be, devices)
    }

    /// Repair Later: the helper has remembered them (vjoy_lost.json).
    pub fn repair_later(&mut self) {
        self.lost_now.clear();
        log::info!("Repair of the vJoy devices lost in the update put off");
    }

    /// A lost row's Repair: vjoy_restore for that one device.
    pub fn repair_device(&mut self, be: &dyn DriversBackend, vjoy_id: i64) -> bool {
        match self.lost.iter().find(|d| d.id == vjoy_id).cloned() {
            Some(device) => self.restore(be, vec![device]),
            None => false,
        }
    }

    fn restore(&mut self, be: &dyn DriversBackend, devices: Vec<VJoyDevice>) -> bool {
        if self.busy || devices.is_empty() {
            return false;
        }
        let Some(app) = be.app_dir() else {
            self.progress = NO_APP_TEXT.to_owned();
            return false;
        };
        self.hidhide_step = "";
        self.hidhide_new = None;
        let job = Job {
            op: "vjoy_restore".to_owned(),
            driver: "vjoy".to_owned(),
            files: Vec::new(),
            devices,
        };
        self.start(be, &app, vec![job])
    }

    /// The Yes/No question before Apply when the devices to be set can't be told apart.
    pub fn alike_warning(&self, be: &dyn DriversBackend) -> String {
        let jobs = self.plan(&Self::app_or_dot(be));
        let Some(setup) = jobs.iter().find(|j| j.op == "vjoy_setup") else {
            return String::new();
        };
        let text = hd::alike_warning(&hd::alike_devices(&setup.devices));
        if text.is_empty() {
            String::new()
        } else {
            format!("{text} Continue anyway?")
        }
    }

    /// The Yes/No question before Apply when the vJoy setup changes or removes a device
    /// another program holds (S185).
    pub fn in_use_warning(&self, be: &dyn DriversBackend) -> String {
        let busy_ids = self.busy_now();
        if busy_ids.is_empty() {
            return String::new();
        }
        let jobs = self.plan(&Self::app_or_dot(be));
        let Some(setup) = jobs.iter().find(|j| j.op == "vjoy_setup") else {
            return String::new();
        };
        let layout_in =
            |devices: &[VJoyDevice], id: i64| devices.iter().find(|d| d.id == id).map(layout_of);
        let changed: Vec<i64> = busy_ids
            .into_iter()
            .filter(|i| layout_in(&setup.devices, *i) != layout_in(&self.current, *i))
            .collect();
        hd::in_use_warning(&changed)
    }

    /// Apply would install, update or set up vJoy (our own Run must stop first, S185).
    pub fn changes_vjoy(&self, be: &dyn DriversBackend) -> bool {
        self.plan(&Self::app_or_dot(be))
            .iter()
            .any(|j| j.driver == "vjoy")
    }

    /// The line under the device list: rows first..first+count-1 (0-based) are in view.
    pub fn showing_text(&self, first: i64, count: i64) -> String {
        let total = self.devices.len() as i64;
        if total == 1 {
            return "Showing 1 device".to_owned();
        }
        let first = first.clamp(0, (total - 1).max(0));
        if count >= total || count <= 0 {
            return format!("Showing all {total} devices");
        }
        let last = total.min(first + count);
        format!("Showing {}-{last} of {total} devices", first + 1)
    }

    pub fn apply(&mut self, be: &dyn DriversBackend) -> bool {
        if self.busy {
            return false;
        }
        let Some(app) = be.app_dir() else {
            self.progress = NO_APP_TEXT.to_owned();
            return false;
        };
        let jobs = self.plan(&app);
        if jobs.is_empty() {
            return false;
        }
        self.hidhide_step = if jobs.iter().any(|j| j.op == "remove") {
            "remove"
        } else {
            ""
        };
        self.hidhide_new = None;
        self.start(be, &app, jobs)
    }

    /// Step 2 of the HidHide update (06 S186): install from pending.json.
    pub fn finish_hidhide(&mut self, be: &dyn DriversBackend) -> bool {
        if self.busy {
            return false;
        }
        let app = be.app_dir();
        self.read_pending(be);
        // Python: `entry = (self._pending or {}).get("hidhide")`; `not entry` leaves.
        let entry = self
            .pending
            .as_ref()
            .and_then(|p| p.get("hidhide"))
            .filter(|e| !is_falsy(e))
            .cloned();
        let (Some(app), Some(entry)) = (app, entry) else {
            return false;
        };
        // Python set the step before it used the entry, so a bad entry leaves it set.
        self.hidhide_step = "install";
        let Some(object) = entry.as_object() else {
            // `dict(entry)` raised in Python and the slot returned false.
            log::error!("finishHidHide raised: the HidHide entry is not a dict");
            return false;
        };
        self.hidhide_new = Some(object.clone());
        let Some(file) = object.get("file").and_then(Value::as_str) else {
            // `entry["file"]` raised KeyError in Python and the slot returned false.
            log::error!("finishHidHide raised: KeyError: 'file'");
            return false;
        };
        let kind = object
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("bundled")
            .to_owned();
        let job = Job {
            op: "install".to_owned(),
            driver: "hidhide".to_owned(),
            files: vec![JobFile {
                path: file.to_owned(),
                kind,
            }],
            devices: Vec::new(),
        };
        self.start(be, &app, vec![job])
    }

    /// Step 2 put off: pending.json stays, Home keeps its line.
    pub fn later_hidhide(&self) {
        log::info!("HidHide update step 2 put off");
    }

    fn start(&mut self, be: &dyn DriversBackend, app: &Path, jobs: Vec<Job>) -> bool {
        self.runs += 1;
        let folder = be.temp_dir();
        let stem = format!("gremlin-driver-jobs-{}-{}", std::process::id(), self.runs);
        let jobs_path = folder.join(format!("{stem}.json"));
        let results_path = folder.join(format!("{stem}-results.json"));
        // The window shows the plain reason and the file's name (question 22 a); Python's
        // OSError text goes to the log: `results_path.unlink()` is a Windows call, then the
        // writer's own steps.
        let written = match std::fs::remove_file(&results_path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                use gremlin_core::os_errors::{os_error_text, plain_reason, OsStyle};
                log::info!(
                    target: "system",
                    "The old results file couldn't be removed: {}",
                    os_error_text(&e, &results_path.to_string_lossy(), OsStyle::WinError)
                );
                Err(format!(
                    "{} ({})",
                    plain_reason(&e),
                    results_path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ))
            }
            _ => hd::write_jobs(&jobs_path, &jobs),
        };
        if let Err(why) = written {
            self.progress = format!("The program couldn't prepare the steps for Gremlin Device Helper: {why}. Try again.");
            return false;
        }
        let helper = app.join(HELPER_EXE).to_string_lossy().into_owned();
        let params = format!(
            "--jobs \"{}\" --results \"{}\" --parent {}",
            jobs_path.display(),
            results_path.display(),
            std::process::id()
        );
        match be.launch(&helper, &params) {
            Ok(process) => self.process = Some(process),
            Err(LaunchError::Refused) => {
                self.progress = REFUSED_TEXT.to_owned();
                return false;
            }
            Err(LaunchError::Guard(why)) => panic!("{why}"),
            Err(LaunchError::Failed(why)) => {
                self.progress = format!("Gremlin Device Helper didn't start: {why}. Try again.");
                return false;
            }
        }
        self.jobs = jobs;
        self.results_path = Some(results_path);
        self.results = Vec::new();
        self.restart_needed = false;
        self.busy = true;
        self.progress = WAITING_TEXT.to_owned();
        self.started_at = self.now();
        self.fx.poll = true;
        true
    }

    /// One look at the results file (every [`POLL_MS`] while `polling()`).
    pub fn poll(&mut self, be: &dyn DriversBackend) {
        let Some(path) = self.results_path.clone().filter(|_| self.busy) else {
            return;
        };
        let (results, done) = hd::read_results(&path);
        if done {
            self.finish(be, &results, "");
            return;
        }
        let running = results.iter().position(|r| r.state == "running");
        let text = match running.and_then(|i| self.jobs.get(i)) {
            Some(job) => self.progress_text(job),
            None => WAITING_TEXT.to_owned(),
        };
        if text != self.progress {
            self.progress = text;
        }
        if self.process.as_mut().is_some_and(|p| !p.running()) {
            // Ended: one last read, it may have finished just now.
            let (results, done) = hd::read_results(&path);
            self.finish(be, &results, if done { "" } else { ENDED_TEXT });
            return;
        }
        if self.now() - self.started_at > GIVE_UP_SECONDS {
            self.finish(be, &results, GAVE_UP_TEXT);
        }
    }

    fn finish(&mut self, be: &dyn DriversBackend, results: &[JobResult], problem: &str) {
        if let Some(mut process) = self.process.take() {
            process.close();
        }
        let jobs = std::mem::take(&mut self.jobs);
        let mut rows = Vec::new();
        let mut restart = false;
        let mut lost_now: Vec<VJoyDevice> = Vec::new();
        for (index, job) in jobs.iter().enumerate() {
            let result = results.get(index);
            let mut state = result.map_or("failed", |r| r.state.as_str()).to_owned();
            if state != "done" && state != "failed" {
                state = "failed".to_owned();
            }
            let mut message = result.map_or("", |r| r.message.as_str()).to_owned();
            if message.is_empty() {
                message = problem.to_owned();
            }
            if message.is_empty() {
                message = if state == "done" { "Done." } else { "Failed." }.to_owned();
            }
            if let Some(result) = result {
                if (job.op == "update" || job.op == "vjoy_setup") && job.driver == "vjoy" {
                    // The last vJoy job of the run carries lost/added (06 S185).
                    lost_now = result.lost.clone();
                    if !result.added.is_empty() {
                        // A device only the update made is named, left alone.
                        message = format!("{message} {}.", hd::added_text(&result.added));
                    }
                }
            }
            rows.push(ResultRow {
                driver: Self::result_name(job),
                state: state.clone(),
                message,
            });
            restart = restart || result.is_some_and(|r| r.restart);
            if job.driver == "hidhide" && state == "done" {
                restart = self.hidhide_done(be, job) || restart;
            }
        }
        self.results = rows;
        self.lost_now = lost_now;
        self.restart_needed = restart;
        self.busy = false;
        self.progress = problem.to_owned();
        self.results_path = None;
        self.hidhide_step = "";
        self.reload(be);
        self.fx.finished = true;
    }

    /// The two halves of the HidHide update; true: a restart is needed.
    fn hidhide_done(&self, be: &dyn DriversBackend, job: &Job) -> bool {
        let Some(app) = be.app_dir() else {
            return false;
        };
        if job.op == "remove" {
            let version = info("hidhide").map_or("", |i| i.bundled_version);
            let file = Self::bundled(&app, "hidhide")
                .first()
                .map(|f| f.path.clone())
                .unwrap_or_default();
            let data = json!({"hidhide": {"version": version, "file": file, "kind": "bundled"}});
            return match hd::write_pending(&app, &data) {
                Ok(()) => true,
                Err(e) => {
                    log::warn!("pending.json could not be written: {e}");
                    false
                }
            };
        }
        if job.op == "install" && self.hidhide_step == "install" {
            return match hd::clear_pending(&app) {
                Ok(()) => true,
                Err(e) => {
                    log::warn!("pending.json could not be written: {e}");
                    false
                }
            };
        }
        false
    }

    // -- what the window reads ------------------------------------------------

    pub fn rows(&self) -> Vec<DriverRow> {
        self.statuses
            .iter()
            .map(|s| DriverRow {
                label: hd::label_for(s),
                ticked: self.is_ticked(&s.key),
                tickable: self.ticked.iter().any(|(k, _)| *k == s.key),
                status: s.clone(),
            })
            .collect()
    }

    pub fn presets(&self) -> Vec<String> {
        let mut names: Vec<String> = hd::PRESET_NAMES.iter().map(|n| (*n).to_owned()).collect();
        names.push(CUSTOM.to_owned());
        names
    }

    pub fn preset(&self) -> &str {
        &self.preset
    }

    pub fn device_rows(&self) -> Vec<DeviceRow> {
        let busy = self.busy_now();
        self.devices
            .iter()
            .map(|d| DeviceRow {
                device: d.clone(),
                in_use: busy.contains(&d.id),
                locked: d
                    .axes
                    .iter()
                    .filter(|a| !hd::can_untick_axis(d, a))
                    .cloned()
                    .collect(),
            })
            .collect()
    }

    /// Remembered lost devices vJoy doesn't have now (as they were).
    pub fn lost_rows(&self) -> Vec<LostRow> {
        self.lost
            .iter()
            .filter(|d| {
                !self
                    .current
                    .iter()
                    .any(|c| c.id == d.id && layout_of(c) == layout_of(d))
            })
            .map(|d| LostRow {
                device: d.clone(),
                summary: Self::device_summary(&d.axes, d.buttons, d.hats),
            })
            .collect()
    }

    /// Grey text of the "+ Add device" row, e.g. "vJoy 3 \u{b7} 126 buttons"; empty at 16.
    pub fn add_preview(&self) -> String {
        let free = self.next_free_id();
        if free == 0 {
            return String::new();
        }
        format!("vJoy {free} \u{b7} {} buttons", hd::default_buttons(free))
    }

    /// `(name, short label)` of the axes, in vJoyConfig order.
    pub fn axis_names() -> Vec<(&'static str, &'static str)> {
        hd::VJOY_AXES
            .iter()
            .copied()
            .zip(hd::VJOY_AXIS_LABELS.iter().copied())
            .collect()
    }

    pub fn in_use(&self) -> Vec<i64> {
        self.busy_now()
    }

    pub fn run_active(&self) -> bool {
        self.run_active
    }

    /// Gremlin-Platforms' own Run: while it runs vJoyConfig's busy ids include our own
    /// devices, so none are shown or warned about; they are read again after Stop. `true`:
    /// the value changed.
    pub fn set_run_active(&mut self, on: bool) -> bool {
        if on == self.run_active {
            return false;
        }
        self.run_active = on;
        if !on {
            // Our own devices are let go: what is busy now is someone else.
            self.refresh_in_use();
        }
        true
    }

    pub fn current(&self) -> &[VJoyDevice] {
        &self.current
    }

    pub fn edited_now(&self) -> bool {
        self.vjoy_edited()
    }

    pub fn warning(&self) -> &'static str {
        if self.vjoy_edited() && !self.current.is_empty() {
            VJOY_WARNING
        } else {
            ""
        }
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    pub fn progress(&self) -> &str {
        &self.progress
    }

    pub fn results(&self) -> &[ResultRow] {
        &self.results
    }

    pub fn restart_needed(&self) -> bool {
        self.restart_needed
    }

    fn hidhide_pending(&self) -> Option<&Map<String, Value>> {
        self.pending
            .as_ref()
            .and_then(|p| p.get("hidhide"))
            .and_then(Value::as_object)
            .filter(|e| !e.is_empty())
    }

    pub fn pending_hidhide(&self) -> bool {
        self.hidhide_pending().is_some()
    }

    pub fn pending_version(&self) -> String {
        self.hidhide_pending()
            .map_or(String::new(), |e| text_of(e.get("version")))
    }
}

/// A JSON value as Python's `str()` would show it ("" for a missing one).
fn text_of(value: Option<&Value>) -> String {
    match value {
        None => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// `str(app / "drivers" / file)`: no leading ".\" for a bare ".".
fn bundled_path(app: &Path, file: &str) -> String {
    let base = if app == Path::new(".") {
        PathBuf::new()
    } else {
        app.to_path_buf()
    };
    base.join("drivers")
        .join(file)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests;
