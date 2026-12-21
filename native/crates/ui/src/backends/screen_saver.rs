// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Screen Saver Mode window (12 S1-S43), Rust backend (J2-W5):
//! [`RustScreenSaverBackend`] is [`ScreenSaverBackend`] over the settings owner, the Screen
//! Saver Mode core (`core::screen_saver::ScreenSaverMode`), the device disabler and its
//! helper, the tracer and the device scans. Python: `rust_install._ScreenSaverBackend`, which
//! called `gremlin.ui.screen_saver_mode_model` (the settings, the saved Devices and Wake PC
//! lists, applying the settings to the manager, the helper's start state, the state
//! snapshot), `gremlin.screen_saver_mode`, `hid_report_scan` and `power_requests`.
//!
//! The window's rules (what a saved row is, the snapshot text, the helper's messages and
//! log texts, the clamps) are `screen_saver_window.rs` / `screen_saver_state.rs`; this file
//! is the wiring the Python model did: read and write the settings, hand them to the manager,
//! start the helper once, answer the scans.
//!
//! Ports, so every call can be faked: [`SsmManager`] (the core; implemented for
//! `ScreenSaverMode`), [`HelperDisabler`] (implemented for `DeviceDisabler`), [`Scans`] (the
//! device scan and Windows' power requests; the real one is [`RealScans`]) and
//! [`OptionRegistrar`] (registering the twelve settings, implemented for `Config`). The
//! trace line sink is a function the app gives (the tracer's `screen_saver`).
//!
//! The program's calls of the same Python module (`start`, `shutdown`, the device hooks, the
//! arrival retry, the tray's calls, the helper's stop and the recovery at start) are in
//! [`program`] (SSM-REAL): they share this backend's helper state and last apply, as the one
//! Python module did.
//!
//! Differences from Python: a core call that cannot fail here (the manager's `apply`, the
//! disabler's reads, the keyboard and mouse list) has no "raised" path; a failure of the
//! settings owner is logged as `Screen Saver Mode: <call> raised: <what>: <detail>` with no Python
//! traceback (accepted, user 2026-12-12).

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::screen_saver::disabler::{DeviceDisabler, DoneFn};
use gremlin_core::screen_saver::{
    AfterInput, BeforePowerOff, PowerOffWait, ScreenSaverMode, Settings, Status,
};
use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use gremlin_os_win::hid_report_scan::{self, PresentDevice, Win32Hid};
use gremlin_os_win::power_requests::{self, ElevatedRunner, ProgramRequest};
use gremlin_os_win::process_paths;
use serde_json::Value;

use crate::screen_saver_state::error::ScreenSaverError;
use crate::screen_saver_state::ScreenSaverBackend;
use crate::screen_saver_window::{
    self as w, DeviceRow, DevicesResult, InputDevice, LocalTime, ProgramInfo, RequestsResult,
    WakeRow,
};

type Listener2 = Arc<dyn Fn(&str, &str) + Send + Sync>;
type Listener1 = Arc<dyn Fn(&str) + Send + Sync>;

/// The Screen Saver Mode core as the window uses it.
pub trait SsmManager: Send + Sync {
    fn status(&self) -> Status;
    fn test_remaining(&self) -> i64;
    fn start_test(&self, seconds: f64);
    fn cancel_test(&self);
    fn settings(&self) -> Settings;
    fn apply(&self, settings: &Settings);
    fn set_wake_devices(&self, ids: &[String]);
    fn set_controller_ignored(&self, ids: &[String]);
    /// The hold in effect now and its program ("" for none).
    fn hold_now(&self) -> (String, String);
    fn set_press_listener(&self, listener: Option<Listener2>);
    fn set_activity_listener(&self, listener: Option<Listener1>);
    fn start_detection(&self) -> bool;
    fn stop_detection(&self);
    /// The device hooks (S21, S23); `None` clears them.
    fn set_device_hooks(&self, before: Option<BeforePowerOff>, after: Option<AfterInput>);
    /// The tray's Turn displays off now (S40).
    fn turn_off_now(&self);
    /// At quit (S9): the mode's listener and timer end.
    fn shutdown(&self);
}

impl SsmManager for ScreenSaverMode {
    fn status(&self) -> Status {
        ScreenSaverMode::status(self)
    }
    fn test_remaining(&self) -> i64 {
        i64::try_from(ScreenSaverMode::test_remaining(self)).unwrap_or(i64::MAX)
    }
    fn start_test(&self, seconds: f64) {
        ScreenSaverMode::start_test(self, seconds);
    }
    fn cancel_test(&self) {
        ScreenSaverMode::cancel_test(self);
    }
    fn settings(&self) -> Settings {
        ScreenSaverMode::settings(self)
    }
    fn apply(&self, settings: &Settings) {
        ScreenSaverMode::apply(self, settings);
    }
    fn set_wake_devices(&self, ids: &[String]) {
        ScreenSaverMode::set_wake_devices(self, ids);
    }
    fn set_controller_ignored(&self, ids: &[String]) {
        ScreenSaverMode::set_controller_ignored(self, ids);
    }
    fn hold_now(&self) -> (String, String) {
        ScreenSaverMode::hold_now(self)
    }
    fn set_press_listener(&self, listener: Option<Listener2>) {
        ScreenSaverMode::set_press_listener(self, listener);
    }
    fn set_activity_listener(&self, listener: Option<Listener1>) {
        ScreenSaverMode::set_activity_listener(self, listener);
    }
    fn start_detection(&self) -> bool {
        ScreenSaverMode::start_detection(self)
    }
    fn stop_detection(&self) {
        ScreenSaverMode::stop_detection(self);
    }
    fn set_device_hooks(&self, before: Option<BeforePowerOff>, after: Option<AfterInput>) {
        ScreenSaverMode::set_device_hooks(self, before, after);
    }
    fn turn_off_now(&self) {
        ScreenSaverMode::turn_off_now(self);
    }
    fn shutdown(&self) {
        ScreenSaverMode::shutdown(self);
    }
}

/// The device disabler and its helper as the window uses them.
pub trait HelperDisabler: Send + Sync {
    fn helper_running(&self) -> bool;
    fn status_text(&self) -> String;
    /// Starts the helper; `done(ok, error)` comes from the start thread.
    fn start_helper(&self, done: DoneFn);
    fn enable_pending(&self);
    /// The devices the journal lists as still to be enabled, by name.
    fn pending_names(&self) -> Vec<String>;
    /// Disables `(name, id)` devices, async (S21); the record counts them.
    fn disable(&self, devices: &[(String, String)]) -> Arc<dyn PowerOffWait>;
    /// A device came back: retry what is still to be enabled (S23).
    fn on_device_arrival(&self);
    /// At quit (S11): running jobs end (bounded), the helper is told to quit.
    fn stop_helper(&self);
    /// At start (S24): the journal's devices not yet enabled are enabled again.
    fn recover_at_start(&self);
}

impl HelperDisabler for DeviceDisabler {
    fn helper_running(&self) -> bool {
        DeviceDisabler::helper_running(self)
    }
    fn status_text(&self) -> String {
        DeviceDisabler::status_text(self)
    }
    fn start_helper(&self, done: DoneFn) {
        DeviceDisabler::start_helper(self, done);
    }
    fn enable_pending(&self) {
        DeviceDisabler::enable_pending(self);
    }
    fn pending_names(&self) -> Vec<String> {
        let journal = self.journal();
        journal
            .not_enabled()
            .into_iter()
            .map(|id| {
                journal
                    .entry(&id)
                    .map(|e| e.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or(id)
            })
            .collect()
    }
    fn disable(&self, devices: &[(String, String)]) -> Arc<dyn PowerOffWait> {
        DeviceDisabler::disable(self, devices)
    }
    fn on_device_arrival(&self) {
        DeviceDisabler::on_device_arrival(self);
    }
    fn stop_helper(&self) {
        DeviceDisabler::stop_helper(self);
    }
    fn recover_at_start(&self) {
        DeviceDisabler::recover_at_start(self);
    }
}

/// The scans the Devices and Programs / System tabs run on program threads.
pub trait Scans: Send + Sync {
    /// `hid_report_scan.scan(seconds, stop)`: `(name, instance id, reports per second)`;
    /// `Err` is the exception's text.
    fn scan(
        &self,
        seconds: f64,
        stop: &dyn Fn() -> bool,
    ) -> Result<Vec<(String, String, f64)>, String>;
    /// `power_requests.list_requests()`; `Err` is the exception's text.
    fn list_requests(&self) -> Result<power_requests::RequestsResult, String>;
    /// `power_requests.split(programs)`: the Programs half and the System half.
    fn split(&self, programs: &[ProgramRequest]) -> (Vec<ProgramRequest>, Vec<ProgramRequest>) {
        power_requests::split(programs, &|_| {})
    }
    /// `power_requests.set_ignored(name, ignored, kind=kind)`.
    fn set_ignored(&self, name: &str, ignored: bool, kind: &str) -> Result<(bool, String), String>;
    /// `hid_report_scan.present()`: the HID devices connected now (none opened).
    fn present(&self) -> Result<Vec<PresentDevice>, String>;
    /// `hid_report_scan.device_name(device)`: opens the device to read its name.
    fn device_name(&self, device: &PresentDevice) -> String;
}

/// The real scans: Windows' HID reports and `powercfg` through the elevation seam.
pub struct RealScans {
    clock: Arc<dyn Clock>,
}

impl RealScans {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }
}

impl Scans for RealScans {
    fn scan(
        &self,
        seconds: f64,
        stop: &dyn Fn() -> bool,
    ) -> Result<Vec<(String, String, f64)>, String> {
        hid_report_scan::scan_real(seconds, stop, self.clock.as_ref(), &|_| {})
            .map(|rows| {
                rows.into_iter()
                    .map(|d| (d.name, d.instance_id, d.reports_per_s))
                    .collect()
            })
            .map_err(|e| e.message)
    }
    fn list_requests(&self) -> Result<power_requests::RequestsResult, String> {
        Ok(power_requests::list_requests(&ElevatedRunner, &|_| {}))
    }
    fn set_ignored(&self, name: &str, ignored: bool, kind: &str) -> Result<(bool, String), String> {
        Ok(power_requests::set_ignored(
            name,
            ignored,
            kind,
            &ElevatedRunner,
            &|_| {},
        ))
    }
    fn present(&self) -> Result<Vec<PresentDevice>, String> {
        let api = Win32Hid::new().map_err(|e| e.message)?;
        hid_report_scan::present(&api).map_err(|e| e.message)
    }
    fn device_name(&self, device: &PresentDevice) -> String {
        Win32Hid::new()
            .map(|api| hid_report_scan::device_name(device, &api))
            .unwrap_or_default()
    }
}

/// Registers the twelve settings (`register_options`).
pub trait OptionRegistrar: Send + Sync {
    fn register(&self, rows: &[w::OptionRow]);
}

impl OptionRegistrar for Config {
    fn register(&self, rows: &[w::OptionRow]) {
        for row in rows {
            let kind = match row.kind {
                "Bool" => PropertyType::Bool,
                "Int" => PropertyType::Int,
                _ => PropertyType::List,
            };
            let initial = match (&row.default, kind) {
                (Value::Bool(b), _) => Setting::Bool(*b),
                (Value::Number(n), _) => Setting::Int(n.as_i64().unwrap_or(0)),
                (other, _) => Setting::Json(other.clone()),
            };
            let properties = row.extra.as_object().cloned().unwrap_or_default();
            if let Err(error) = Config::register(
                self,
                w::SECTION,
                w::GROUP,
                row.name,
                kind,
                initial,
                row.description,
                properties,
                true,
            ) {
                log::error!("Screen Saver Mode: {} not registered: {error}", row.name);
            }
        }
    }
}

/// Where the Wake PC tab's detection reports go (the model's `press` and `activity`).
pub struct WakeSink {
    pub press: Listener2,
    pub activity: Listener1,
}

/// A Screen Saver Mode trace line (`trace.screen_saver(text)`).
pub type TraceLine = Arc<dyn Fn(&str) + Send + Sync>;

struct Inner {
    config: Arc<dyn ConfigOwner>,
    registrar: Arc<dyn OptionRegistrar>,
    manager: Arc<dyn SsmManager>,
    disabler: Arc<dyn HelperDisabler>,
    windows: Arc<dyn gremlin_core::screen_saver::WindowsApi>,
    scans: Arc<dyn Scans>,
    tracer: Tracer,
    trace_line: TraceLine,
    wake: WakeSink,
    clock: Arc<dyn Clock>,
    offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>,
    helper: Mutex<(bool, bool)>, // (refused, starting)
    ignored: Mutex<HashMap<String, Vec<String>>>,
    off_timer_on: Mutex<Option<bool>>,
    /// The program's follows (`start` / `shutdown`).
    program: Mutex<program::Follows>,
}

/// The Screen Saver Mode window over the program's owners.
pub struct RustScreenSaverBackend {
    inner: Arc<Inner>,
}

/// What the app gives the backend.
pub struct SsmParts {
    pub config: Arc<dyn ConfigOwner>,
    pub registrar: Arc<dyn OptionRegistrar>,
    pub manager: Arc<dyn SsmManager>,
    pub disabler: Arc<dyn HelperDisabler>,
    pub windows: Arc<dyn gremlin_core::screen_saver::WindowsApi>,
    pub scans: Arc<dyn Scans>,
    pub tracer: Tracer,
    pub trace_line: TraceLine,
    pub wake: WakeSink,
    pub clock: Arc<dyn Clock>,
}

impl RustScreenSaverBackend {
    pub fn new(parts: SsmParts) -> Self {
        Self {
            inner: Arc::new(Inner {
                config: parts.config,
                registrar: parts.registrar,
                manager: parts.manager,
                disabler: parts.disabler,
                windows: parts.windows,
                scans: parts.scans,
                tracer: parts.tracer,
                trace_line: parts.trace_line,
                wake: parts.wake,
                clock: parts.clock,
                offset: Arc::new(process_paths::local_offset),
                helper: Mutex::new((false, false)),
                ignored: Mutex::new(HashMap::new()),
                off_timer_on: Mutex::new(None),
                program: Mutex::new(program::Follows::default()),
            }),
        }
    }

    /// The same backend reading the local zone from `offset` (tests).
    pub fn with_offset(mut self, offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>) -> Self {
        if let Some(inner) = Arc::get_mut(&mut self.inner) {
            inner.offset = offset;
        }
        self
    }
}

/// A setting as JSON, as `json.dumps(value, default=str)` shows it.
fn json_of(value: &Setting) -> Value {
    match value {
        Setting::Text(t) | Setting::Path(t) => Value::String(t.clone()),
        Setting::Int(i) => Value::from(*i),
        Setting::Float(f) => serde_json::Number::from_f64(*f).map_or(Value::Null, Value::Number),
        Setting::Bool(b) => Value::Bool(*b),
        Setting::Hat(_) => Value::Null,
        Setting::Json(j) => j.clone(),
    }
}

/// A JSON value the window sends, as a setting of the type the name has.
fn setting_of(name: &str, value: &Value) -> Setting {
    match (name, value) {
        (_, Value::Bool(b)) => Setting::Bool(*b),
        (_, Value::Number(n)) if n.is_i64() => Setting::Int(n.as_i64().unwrap_or(0)),
        (_, Value::String(s)) => Setting::Text(s.clone()),
        (_, other) => Setting::Json(other.clone()),
    }
}

impl Inner {
    fn log_raised(&self, call: &str, error: &str) {
        log::error!("Screen Saver Mode: {call} raised: {error}");
    }

    fn ensure_options(&self) {
        let missing = w::NAMES
            .iter()
            .any(|n| !self.config.exists(w::SECTION, w::GROUP, n));
        if missing {
            self.registrar.register(&w::option_rows());
        }
    }

    /// `_value(name)`.
    fn value(&self, name: &str) -> Result<Value, String> {
        self.ensure_options();
        self.config
            .value(w::SECTION, w::GROUP, name)
            .map(|v| json_of(&v))
            .map_err(|e| ScreenSaverError::from(&e).to_string())
    }

    /// `bool()` of a saved setting; the rule is `json_value::truthy`'s.
    fn truthy(&self, name: &str) -> Result<bool, String> {
        Ok(w::py_truthy(&self.value(name)?))
    }

    fn saved_devices(&self) -> Result<Vec<DeviceRow>, String> {
        Ok(w::saved_devices(&self.value(w::DEVICES)?))
    }

    fn saved_wake_rows(&self) -> Result<Vec<WakeRow>, String> {
        Ok(w::saved_wake_rows(&self.value(w::WAKE_PC)?))
    }

    fn trace(&self, text: &str) {
        (self.trace_line)(text);
    }

    fn saved_settings(&self) -> Result<Settings, String> {
        Ok(Settings {
            enabled: self.truthy(w::ENABLED)?,
            screen_saver_on: self.truthy(w::SAVER_ON)?,
            screen_saver_wait_s: w::saved_wait_s(&self.value(w::SAVER_WAIT)?),
            power_off_on: self.truthy(w::OFF_ON)?,
            power_off_wait_s: w::saved_wait_s(&self.value(w::OFF_WAIT)?),
            hold_fullscreen: self.truthy(w::HOLD_FULLSCREEN)?,
            hold_controller: self.truthy(w::HOLD_CONTROLLER)?,
            controller_movement_pct: w::saved_controller_movement_pct(
                &self.value(w::CONTROLLER_MOVEMENT)?,
            ),
            controller_hold_s: w::saved_controller_hold_min(&self.value(w::CONTROLLER_HOLD)?) * 60,
            devices_wait_s: w::saved_devices_wait_s(&self.value(w::DEVICES_WAIT)?),
        })
    }

    /// `_send_controller_ignored`: controllers on the Devices tab never hold.
    fn send_controller_ignored(&self) -> Result<(), String> {
        let ids: Vec<String> = self
            .saved_devices()?
            .into_iter()
            .flat_map(|r| r.instance_ids)
            .collect();
        self.manager.set_controller_ignored(&ids);
        Ok(())
    }

    /// `apply_saved`: the saved settings go to the manager.
    fn apply_saved(&self) {
        let done = (|| -> Result<(), String> {
            let wanted = self.saved_settings()?;
            let ticked = w::ticked_wake_ids(&self.saved_wake_rows()?);
            self.manager.set_wake_devices(&ticked);
            self.send_controller_ignored()?;
            if self.manager.settings() != wanted {
                self.manager.apply(&wanted);
            }
            let on = wanted.enabled && wanted.power_off_on;
            let was = lock(&self.off_timer_on).replace(on);
            if was == Some(true) && !on {
                self.trace(w::TRACE_SWITCHED_OFF_REENABLE);
                self.disabler.enable_pending();
            }
            Ok(())
        })();
        if done.is_err() {
            log::error!("Screen Saver Mode: could not apply the settings");
        }
    }

    fn helper_wanted(&self) -> bool {
        let read = (|| -> Result<bool, String> {
            Ok(self.truthy(w::ENABLED)? && self.truthy(w::OFF_ON)? && {
                let rows = self.saved_devices()?;
                !w::automatic_rows(&rows).is_empty()
            })
        })();
        read.unwrap_or_else(|_| {
            log::error!("Screen Saver Mode: the helper's settings could not be read");
            false
        })
    }

    fn ensure_helper(self: &Arc<Self>) {
        // "Starting" is taken first, in the same step as the check, so two threads asking at
        // once start the helper once (Python asked from the main thread only).
        {
            let mut state = lock(&self.helper);
            if state.0 || state.1 {
                return;
            }
            state.1 = true;
        }
        if !self.helper_wanted() || self.disabler.helper_running() {
            lock(&self.helper).1 = false;
            return;
        }
        self.trace(w::TRACE_HELPER_STARTING);
        let me = Arc::clone(self);
        self.disabler.start_helper(Box::new(move |ok, error| {
            lock(&me.helper).1 = false;
            let (level, text, trace) = w::helper_done_texts(ok, error);
            if !ok {
                lock(&me.helper).0 = true;
            }
            if level == "info" {
                log::info!("{text}");
            } else {
                log::warn!("{text}");
            }
            me.trace(&trace);
        }));
    }

    fn snapshot_text(&self) -> Vec<String> {
        let read = (|| -> Result<Vec<String>, String> {
            let devices = self.saved_devices()?;
            let wake = self.saved_wake_rows()?;
            let (hold, program) = self.manager.hold_now();
            let ignored = lock(&self.ignored);
            let programs = ignored.get(w::PROGRAMS).cloned().unwrap_or_default();
            let system = ignored.get(w::SYSTEM).cloned().unwrap_or_default();
            Ok(w::snapshot_lines(&w::Snapshot {
                enabled: self.truthy(w::ENABLED)?,
                saver_on: self.truthy(w::SAVER_ON)?,
                saver_wait_s: w::saved_wait_s(&self.value(w::SAVER_WAIT)?),
                off_on: self.truthy(w::OFF_ON)?,
                off_wait_s: w::saved_wait_s(&self.value(w::OFF_WAIT)?),
                hold_fullscreen: self.truthy(w::HOLD_FULLSCREEN)?,
                hold_now: (&hold, &program),
                hold_controller: self.truthy(w::HOLD_CONTROLLER)?,
                movement_pct: w::saved_controller_movement_pct(
                    &self.value(w::CONTROLLER_MOVEMENT)?,
                ),
                hold_min: w::saved_controller_hold_min(&self.value(w::CONTROLLER_HOLD)?),
                devices_wait_s: w::saved_devices_wait_s(&self.value(w::DEVICES_WAIT)?),
                devices: &devices,
                wake_rows: &wake,
                ignored_programs: &programs,
                ignored_system: &system,
            }))
        })();
        read.unwrap_or_else(|_| {
            log::error!("Screen Saver Mode: the state snapshot could not be built");
            Vec::new()
        })
    }
}

impl RustScreenSaverBackend {
    /// The state snapshot's lines (what the trace's section shows; the Python model's
    /// `snapshot_lines`).
    pub fn snapshot_lines(&self) -> Vec<String> {
        self.inner.snapshot_text()
    }
}

impl ScreenSaverBackend for RustScreenSaverBackend {
    fn setup(&self) {
        let inner = Arc::clone(&self.inner);
        inner.ensure_options();
        let provider = Arc::clone(&self.inner);
        self.inner
            .tracer
            .register_snapshot(w::SNAPSHOT_SECTION, move || provider.snapshot_text());
    }

    fn value(&self, name: &str) -> Value {
        self.inner.value(name).unwrap_or_else(|e| {
            self.inner.log_raised("value", &e);
            Value::Null
        })
    }

    fn set(&self, name: &str, value: &Value) -> Result<(), String> {
        self.inner.ensure_options();
        self.inner
            .config
            .set(w::SECTION, w::GROUP, name, setting_of(name, value))
            .map_err(|e| ScreenSaverError::from(&e).to_string())
    }

    fn save_wake(&self, stored: &Value) -> bool {
        self.inner.ensure_options();
        match self.inner.config.set(
            w::SECTION,
            w::GROUP,
            w::WAKE_PC,
            setting_of(w::WAKE_PC, stored),
        ) {
            Ok(()) => true,
            Err(_) => {
                log::error!("Screen Saver Mode: the Wake PC list could not be saved");
                false
            }
        }
    }

    fn changed(&self) {
        // `_settings_changed()`: apply, then the helper when it is now wanted.
        self.inner.apply_saved();
        self.inner.ensure_helper();
        self.snapshot_changed();
    }

    fn snapshot_changed(&self) {
        self.inner.tracer.snapshot_changed(w::SNAPSHOT_SECTION);
    }

    fn set_ignored_names(&self, which: &str, names: &[String]) {
        lock(&self.inner.ignored).insert(which.to_owned(), names.to_vec());
        self.snapshot_changed();
    }

    fn trace(&self, text: &str) {
        self.inner.trace(text);
    }

    fn log(&self, level: &str, text: &str) {
        match level {
            "info" => log::info!("{text}"),
            "error" => log::error!("{text}"),
            _ => log::warn!("{text}"),
        }
    }

    fn log_exception(&self, text: &str, _error: &str) {
        log::error!("{text}");
    }

    fn status(&self) -> Option<Status> {
        Some(self.inner.manager.status())
    }

    fn test_remaining(&self) -> i64 {
        self.inner.manager.test_remaining().max(0)
    }

    fn pending_device_names(&self) -> Vec<String> {
        self.inner.disabler.pending_names()
    }

    fn helper_message(&self) -> String {
        let (_, starting) = *lock(&self.inner.helper);
        let wanted = self.inner.helper_wanted();
        if starting || !wanted {
            return String::new();
        }
        let status = self.inner.disabler.status_text();
        let running = self.inner.disabler.helper_running();
        w::helper_message(starting, wanted, Ok((&status, running)))
    }

    fn trace_lines(&self) -> Option<Vec<String>> {
        Some(self.inner.tracer.recent_lines())
    }

    fn second_of_day(&self, t: f64) -> i64 {
        let whole = t.floor() as i64;
        process_paths::unix_to_local(whole, 0, &*self.inner.offset).map_or(0, |l| {
            i64::from(l.hour) * 3600 + i64::from(l.minute) * 60 + i64::from(l.second)
        })
    }

    fn now_local(&self) -> LocalTime {
        let secs = self
            .inner
            .clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        process_paths::unix_to_local(secs, 0, &*self.inner.offset).map_or(
            LocalTime {
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
            |l| LocalTime {
                year: l.year,
                month: l.month,
                day: l.day,
                hour: l.hour,
                minute: l.minute,
                second: l.second,
            },
        )
    }

    fn monotonic(&self) -> f64 {
        self.inner.clock.monotonic().as_secs_f64()
    }

    fn start_test(&self) {
        self.inner.manager.start_test(5.0);
    }

    fn cancel_test(&self) {
        self.inner.manager.cancel_test();
    }

    fn retry_devices(&self) {
        self.inner.disabler.enable_pending();
    }

    fn try_again(&self) {
        self.inner.trace(w::TRACE_TRY_AGAIN);
        lock(&self.inner.helper).0 = false;
        self.inner.ensure_helper();
    }

    fn ensure_helper(&self) {
        self.inner.ensure_helper();
    }

    fn save_devices(&self, rows: &[Value]) -> bool {
        let done = (|| -> Result<(), String> {
            let stored =
                w::stored_devices(&rows.iter().filter_map(w::device_row).collect::<Vec<_>>());
            if Value::Array(stored.clone()) != self.inner.value(w::DEVICES)? {
                self.inner.ensure_options();
                self.inner
                    .config
                    .set(
                        w::SECTION,
                        w::GROUP,
                        w::DEVICES,
                        Setting::Json(Value::Array(stored)),
                    )
                    .map_err(|e| e.to_string())?;
                if self.inner.send_controller_ignored().is_err() {
                    log::error!("Screen Saver Mode: the controller ignore list failed");
                }
            }
            Ok(())
        })();
        if done.is_err() {
            log::error!("Screen Saver Mode: the Devices list could not be saved");
            return false;
        }
        true
    }

    fn wake_manager(&self) -> bool {
        true
    }

    fn wake_tab(&self, open: bool) {
        let manager = &self.inner.manager;
        if open {
            manager.set_press_listener(Some(Arc::clone(&self.inner.wake.press)));
            manager.set_activity_listener(Some(Arc::clone(&self.inner.wake.activity)));
            if !manager.start_detection() {
                log::warn!(
                    "Screen Saver Mode: key and button presses can't be detected for Wake PC"
                );
            }
        } else {
            manager.set_press_listener(None);
            manager.set_activity_listener(None);
            manager.stop_detection();
        }
    }

    fn scan_devices(&self, stop: Arc<AtomicBool>) -> DevicesResult {
        let flag = Arc::clone(&stop);
        let stopped = move || flag.load(Ordering::SeqCst);
        match self.inner.scans.scan(w::SCAN_SECONDS, &stopped) {
            Ok(found) => {
                if stop.load(Ordering::SeqCst) {
                    DevicesResult::Stopped
                } else {
                    DevicesResult::Found(found)
                }
            }
            Err(error) => {
                log::error!("Screen Saver Mode: Refresh Devices failed");
                DevicesResult::Message(w::devices_failed_text(&error))
            }
        }
    }

    fn input_devices(&self) -> Option<Vec<InputDevice>> {
        Some(
            self.inner
                .windows
                .input_devices()
                .into_iter()
                .map(|d| InputDevice {
                    physical_id: d.physical_id,
                    name: d.name,
                    kinds: d.kinds,
                })
                .collect(),
        )
    }

    fn list_requests(&self, which: &str) -> RequestsResult {
        let words = w::list_words(which);
        let listed = match self.inner.scans.list_requests() {
            Ok(result) => result,
            Err(error) => {
                log::error!("Screen Saver Mode: {} failed", words.button);
                return RequestsResult::Message(format!(
                    "The {} couldn't be listed: {error}",
                    words.what
                ));
            }
        };
        if !listed.ok {
            // Refused: the window says so and nothing else happens (S13).
            return RequestsResult::Refused(listed.error);
        }
        let (display, system) = self.inner.scans.split(&listed.programs);
        let kept = if which == w::PROGRAMS {
            display
        } else {
            system
        };
        RequestsResult::Rows(
            kept.into_iter()
                .map(|p| ProgramInfo {
                    name: p.name,
                    path: p.path,
                    kinds: p.kinds,
                    ignored: p.ignored,
                    kind: p.kind,
                    detail: p.detail,
                    also_awake: p.also_awake,
                })
                .collect(),
        )
    }

    fn set_ignored(&self, name: &str, ignored: bool, kind: &str) -> (bool, String) {
        match self.inner.scans.set_ignored(name, ignored, kind) {
            Ok(done) => done,
            Err(error) => {
                log::error!("Screen Saver Mode: Ignore failed");
                (false, error)
            }
        }
    }
}

/// The program's wiring: the Screen Saver Mode window uses this backend from now on.
#[cfg(feature = "qt_base")]
pub fn install(backend: Arc<RustScreenSaverBackend>) {
    crate::screen_saver_state::set_backend(backend);
}

pub mod program;
#[cfg(test)]
mod tests;
