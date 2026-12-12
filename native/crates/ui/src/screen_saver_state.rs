// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Screen Saver Mode, the window's state (12 S1-S43): what `ScreenSaverModeModel`
//! (`screen_saver_model.rs`) holds between calls and what each QML call does to it, over the
//! rules in [`crate::screen_saver_window`]. Moved from the Python model's methods
//! (`gremlin/ui/screen_saver_mode_model.py`, `ScreenSaverModeModel`); no Qt, so the races are
//! tested here with a fake backend.
//!
//! Everything the window reads or changes outside itself goes through [`ScreenSaverBackend`]
//! (Python's `_ScreenSaverBackend` while the app is hybrid): the settings store, the core
//! manager, the device disabler and its helper, the scans and the trace. A call returns what
//! the model must do next: the signals to send ([`Sig`]), the program-thread work to start
//! ([`Job`]) and the "in use now" timer to arm or stop ([`TimerReq`]). Work results come back
//! through the `take_*` methods on the Qt thread, in whatever order the threads finish.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::screen_saver::{LastAway, Status};
use serde_json::Value;

use crate::screen_saver_window::{
    self as w, py_strip, py_truthy, DeviceRow, DevicesResult, InputDevice, Lists, LocalTime,
    RequestsResult, StatusRow, Typed, View, WaitTyped, WakeRow, WakeState, PROGRAMS, SYSTEM,
};

/// What the window needs from the program (one Python call each while the app is hybrid).
/// Methods that can fail log as the Python model did and return the fallback named.
pub trait ScreenSaverBackend: Send + Sync {
    /// `_ensure_options()` and `register_snapshot()` (a new window).
    fn setup(&self);
    /// `_value(name)`: a saved setting (`Null` when it can't be read).
    fn value(&self, name: &str) -> Value;
    /// `_set(name, value)`; `Err("Type: message")` when it raised. A Python slot that raised
    /// let PySide print the traceback and went no further; the Rust slot logs
    /// `<slot> raised: <Type>: <message>` and goes no further (RUST-H8-SLOT-RAISE).
    fn set(&self, name: &str, value: &Value) -> Result<(), String>;
    /// `_set(WAKE_PC, stored)` as `_save_wake` called it: false when it raised, after the
    /// backend logged "the Wake PC list could not be saved" with its traceback.
    fn save_wake(&self, stored: &Value) -> bool;
    /// `_settings_changed()` then `snapshot_changed()` (the model's `_changed`).
    fn changed(&self);
    fn snapshot_changed(&self);
    /// `_ignored[which] = names` then `snapshot_changed()`.
    fn set_ignored_names(&self, which: &str, names: &[String]);
    /// One Screen Saver Mode trace line.
    fn trace(&self, text: &str);
    /// A line in the program's log ("warning", "info", "error"), logger "system".
    fn log(&self, level: &str, text: &str);
    /// An error line with a traceback (`_log.exception(text)`); `error` is the failure's
    /// "Type: message".
    fn log_exception(&self, text: &str, error: &str);
    /// `manager().status()`; `None` when it raised (logged).
    fn status(&self) -> Option<Status>;
    /// `manager().test_remaining()`, 0 when absent or raised.
    fn test_remaining(&self) -> i64;
    /// `_pending_device_names()`.
    fn pending_device_names(&self) -> Vec<String>;
    /// `helper_message()` (module function: the helper's start state lives there).
    fn helper_message(&self) -> String;
    /// `trace.recent_lines()`, `None` when it can't be read.
    fn trace_lines(&self) -> Option<Vec<String>>;
    /// `_second_of_day(t)`: the local second of the day of a time.
    fn second_of_day(&self, t: f64) -> i64;
    /// The local date and time now.
    fn now_local(&self) -> LocalTime;
    /// `clock.monotonic()`.
    fn monotonic(&self) -> f64;
    /// `manager().start_test(5.0)` (logged on failure).
    fn start_test(&self);
    /// `manager().cancel_test()` (logged on failure).
    fn cancel_test(&self);
    /// `_disabler().enable_pending()` (logged on failure).
    fn retry_devices(&self);
    /// `try_again()`.
    fn try_again(&self);
    /// `ensure_helper()`.
    fn ensure_helper(&self);
    /// `save_devices(rows)`; false when it raised (logged).
    fn save_devices(&self, rows: &[Value]) -> bool;
    /// `_core().manager()` as `wakeTabOpen` looks it up before anything else; false when it
    /// can't be found (logged with its traceback).
    fn wake_manager(&self) -> bool;
    /// The Wake PC tab opened or closed: the manager's press and activity listeners and its
    /// detection (logged on failure). Only called when `wake_manager` found the manager.
    fn wake_tab(&self, open: bool);
    /// Program thread: `hid_report_scan.scan(SCAN_SECONDS, stop)`.
    fn scan_devices(&self, stop: Arc<AtomicBool>) -> DevicesResult;
    /// Program thread: `WindowsApi().input_devices()`; `None` when it raised (logged).
    fn input_devices(&self) -> Option<Vec<InputDevice>>;
    /// Program thread: `power_requests.list_requests()` and `which`'s half of `split()`.
    fn list_requests(&self, which: &str) -> RequestsResult;
    /// Program thread: `power_requests.set_ignored(name, ignored, kind=kind)`: (ok, error).
    fn set_ignored(&self, name: &str, ignored: bool, kind: &str) -> (bool, String);
}

static BACKEND: Mutex<Option<Arc<dyn ScreenSaverBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn ScreenSaverBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn ScreenSaverBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The model's signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sig {
    Settings,
    Status,
    Devices,
    Programs,
    System,
    Busy,
    WakeRows,
}

/// Work for a program thread.
#[derive(Debug, Clone)]
pub enum Job {
    /// Refresh Devices (`Screen Saver Mode devices`).
    Devices(Arc<AtomicBool>),
    /// The keyboards and mice (`Screen Saver Mode input devices`).
    InputDevices,
    /// Refresh Programs / Refresh System (`Screen Saver Mode programs|system`).
    Requests(&'static str),
    /// Ignore on/off (`Screen Saver Mode ignore`).
    Ignore {
        name: String,
        ignored: bool,
        kind: String,
    },
}

impl Job {
    /// The program thread's name, as Python's.
    pub fn thread_name(&self) -> String {
        match self {
            Job::Devices(_) => "Screen Saver Mode devices".into(),
            Job::InputDevices => "Screen Saver Mode input devices".into(),
            Job::Requests(which) => format!("Screen Saver Mode {}", w::list_words(which).what),
            Job::Ignore { .. } => "Screen Saver Mode ignore".into(),
        }
    }
}

/// A job's result, handed back on the Qt thread.
#[derive(Debug, Clone)]
pub enum Done {
    Devices(DevicesResult),
    InputDevices(Option<Vec<InputDevice>>),
    Requests(&'static str, RequestsResult),
    Ignore {
        name: String,
        kind: String,
        ignored: bool,
        ok: bool,
        error: String,
    },
}

impl Job {
    /// Runs the job against the backend (on a program thread).
    pub fn run(&self, be: &dyn ScreenSaverBackend) -> Done {
        match self {
            Job::Devices(stop) => Done::Devices(be.scan_devices(stop.clone())),
            Job::InputDevices => Done::InputDevices(be.input_devices()),
            Job::Requests(which) => Done::Requests(which, be.list_requests(which)),
            Job::Ignore {
                name,
                ignored,
                kind,
            } => {
                let (ok, error) = be.set_ignored(name, *ignored, kind);
                Done::Ignore {
                    name: name.clone(),
                    kind: kind.clone(),
                    ignored: *ignored,
                    ok,
                    error,
                }
            }
        }
    }

    /// What Python's `_start` failure hands to the take step ("couldn't start").
    pub fn no_start(&self) -> Done {
        match self {
            Job::Devices(_) => {
                Done::Devices(DevicesResult::Message(w::DEVICES_NO_START_TEXT.into()))
            }
            Job::InputDevices => Done::InputDevices(None),
            Job::Requests(which) => {
                Done::Requests(which, RequestsResult::Message(w::list_no_start_text(which)))
            }
            Job::Ignore {
                name,
                ignored,
                kind,
            } => Done::Ignore {
                name: name.clone(),
                kind: kind.clone(),
                ignored: *ignored,
                ok: false,
                error: w::IGNORE_NO_START_TEXT.into(),
            },
        }
    }
}

/// The "in use now" timer (one single-shot timer, S33).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerReq {
    /// (Re)start it: fire after `ms`, tagged with `generation`.
    Start {
        ms: i64,
        generation: u64,
    },
    Stop,
}

/// The settings the status words depend on, read live.
struct Live {
    enabled: bool,
    saver_on: bool,
    off_on: bool,
    saver_wait_s: i64,
    off_wait_s: i64,
}

/// The window's state.
#[derive(Default)]
pub struct ScreenSaverState {
    status: Option<Status>,
    test_remaining: i64,
    pending_devices: Vec<String>,
    devices: Vec<DeviceRow>,
    devices_message: String,
    helper_message: String,
    lists: Lists,
    programs_message: String,
    system_message: String,
    scanning_programs: bool,
    scanning_system: bool,
    scanning_devices: bool,
    pending_ignore: String,
    shown_problem: Vec<String>,
    input_devices: Option<Vec<InputDevice>>,
    wake: WakeState,
    reading_inputs: bool,
    read_again: bool,
    /// A devices check still reading stops early (shared with its thread).
    stop: Arc<AtomicBool>,
    /// The status poll runs (the window is open).
    poll_on: bool,
    /// The "in use now" timer is armed, and which arming a tick belongs to.
    in_use_active: bool,
    in_use_gen: u64,
    /// The last arming's interval (ms).
    in_use_ms: i64,
    // What the model does after the call.
    emits: Vec<Sig>,
    jobs: Vec<Job>,
    timer: Vec<TimerReq>,
}

impl ScreenSaverState {
    /// `__init__`: the remembered Devices list and the saved Wake PC list.
    pub fn new(be: &dyn ScreenSaverBackend) -> Self {
        be.setup();
        let mut st = Self {
            devices: w::saved_devices(&be.value(w::DEVICES)),
            ..Self::default()
        };
        st.wake.rows = w::merge_wake_rows(&w::saved_wake_rows(&be.value(w::WAKE_PC)), None);
        st
    }

    /// The signals to send, in order.
    pub fn take_emits(&mut self) -> Vec<Sig> {
        std::mem::take(&mut self.emits)
    }

    /// The program-thread work to start, in order.
    pub fn take_jobs(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.jobs)
    }

    /// The timer changes, in order.
    pub fn take_timer(&mut self) -> Vec<TimerReq> {
        std::mem::take(&mut self.timer)
    }

    fn emit(&mut self, sig: Sig) {
        self.emits.push(sig);
    }

    // Settings -------------------------------------------------------------------------------

    fn flag(be: &dyn ScreenSaverBackend, name: &str) -> bool {
        py_truthy(&be.value(name))
    }

    fn live(be: &dyn ScreenSaverBackend) -> Live {
        Live {
            enabled: Self::flag(be, w::ENABLED),
            saver_on: Self::flag(be, w::SAVER_ON),
            off_on: Self::flag(be, w::OFF_ON),
            saver_wait_s: w::saved_wait_s(&be.value(w::SAVER_WAIT)),
            off_wait_s: w::saved_wait_s(&be.value(w::OFF_WAIT)),
        }
    }

    pub fn enabled(be: &dyn ScreenSaverBackend) -> bool {
        Self::flag(be, w::ENABLED)
    }
    pub fn saver_on(be: &dyn ScreenSaverBackend) -> bool {
        Self::flag(be, w::SAVER_ON)
    }
    pub fn off_on(be: &dyn ScreenSaverBackend) -> bool {
        Self::flag(be, w::OFF_ON)
    }
    pub fn hold_fullscreen(be: &dyn ScreenSaverBackend) -> bool {
        Self::flag(be, w::HOLD_FULLSCREEN)
    }
    pub fn hold_controller(be: &dyn ScreenSaverBackend) -> bool {
        Self::flag(be, w::HOLD_CONTROLLER)
    }
    pub fn controller_movement_pct(be: &dyn ScreenSaverBackend) -> i64 {
        w::saved_controller_movement_pct(&be.value(w::CONTROLLER_MOVEMENT))
    }
    pub fn controller_hold_min(be: &dyn ScreenSaverBackend) -> i64 {
        w::saved_controller_hold_min(&be.value(w::CONTROLLER_HOLD))
    }
    pub fn devices_wait_s(be: &dyn ScreenSaverBackend) -> i64 {
        w::saved_devices_wait_s(&be.value(w::DEVICES_WAIT))
    }
    pub fn saver_wait_text(be: &dyn ScreenSaverBackend) -> String {
        w::minutes_text(w::saved_wait_s(&be.value(w::SAVER_WAIT)))
    }
    pub fn off_wait_text(be: &dyn ScreenSaverBackend) -> String {
        w::minutes_text(w::saved_wait_s(&be.value(w::OFF_WAIT)))
    }

    /// `_on_config`: History put settings back.
    pub fn on_config(&mut self, be: &dyn ScreenSaverBackend) {
        let saved = w::saved_devices(&be.value(w::DEVICES));
        if saved != self.devices {
            self.devices = saved;
            self.emit(Sig::Devices);
        }
        self.remerge(be);
        self.emit(Sig::Settings);
        self.refresh_status(be);
    }

    /// `_changed`.
    fn changed(&mut self, be: &dyn ScreenSaverBackend) {
        be.changed();
        self.emit(Sig::Settings);
        self.refresh_status(be);
    }

    /// `setEnabled`, `setSaverOn`, `setOffOn`, `setHoldFullscreen`.
    pub fn set_bool(&mut self, be: &dyn ScreenSaverBackend, name: &str, on: bool) {
        if on != Self::flag(be, name) && Self::save(be, slot_of(name), name, &Value::Bool(on)) {
            self.changed(be);
        }
    }

    /// `setHoldController` (S7b).
    pub fn set_hold_controller(&mut self, be: &dyn ScreenSaverBackend, on: bool) {
        if on != Self::hold_controller(be) {
            be.trace(&w::hold_controller_trace(on));
            if Self::save(
                be,
                "setHoldController",
                w::HOLD_CONTROLLER,
                &Value::Bool(on),
            ) {
                self.changed(be);
            }
        }
    }

    /// `setControllerMovementPct`, `setControllerHoldMin`, `setDevicesWaitS`.
    pub fn set_clamped(&mut self, be: &dyn ScreenSaverBackend, name: &str, typed: i64) {
        let (low, high, saved, trace) = match name {
            w::CONTROLLER_MOVEMENT => (
                w::CONTROLLER_MOVEMENT_MIN,
                w::CONTROLLER_MOVEMENT_MAX,
                Self::controller_movement_pct(be),
                w::TRACE_MOVEMENT,
            ),
            w::CONTROLLER_HOLD => (
                w::CONTROLLER_HOLD_MIN,
                w::CONTROLLER_HOLD_MAX,
                Self::controller_hold_min(be),
                w::TRACE_HOLD_FOR,
            ),
            _ => (
                w::DEVICES_WAIT_MIN,
                w::DEVICES_WAIT_MAX,
                Self::devices_wait_s(be),
                w::TRACE_DEVICES_WAIT,
            ),
        };
        match w::set_clamped(typed, low, high, saved, trace) {
            Typed::Save { value, trace } => {
                be.trace(&trace);
                if Self::save(be, slot_of(name), name, &Value::from(value)) {
                    self.changed(be);
                }
            }
            Typed::Reshow => self.emit(Sig::Settings),
        }
    }

    /// `_set(name, value)` for the slot `slot`: false (after logging `<slot> raised: ...`)
    /// when it raised.
    fn save(be: &dyn ScreenSaverBackend, slot: &str, name: &str, value: &Value) -> bool {
        match be.set(name, value) {
            Ok(()) => true,
            Err(error) => {
                be.log("error", &format!("{slot} raised: {error}"));
                false
            }
        }
    }

    /// `_set_wait` for the slot `slot`: false for text that isn't a time (or when the save
    /// raised).
    pub fn set_wait(
        &mut self,
        be: &dyn ScreenSaverBackend,
        slot: &str,
        name: &str,
        text: &str,
    ) -> bool {
        match w::set_wait(text, w::saved_wait_s(&be.value(name))) {
            WaitTyped::Invalid => false,
            WaitTyped::Unchanged => true,
            WaitTyped::Save(seconds) => {
                if !Self::save(be, slot, name, &Value::from(seconds)) {
                    return false;
                }
                self.changed(be);
                true
            }
        }
    }

    /// `testNow`.
    pub fn test_now(&mut self, be: &dyn ScreenSaverBackend) {
        be.trace(w::TRACE_TEST_NOW);
        be.start_test();
        self.refresh_status(be);
    }

    /// `cancelTest`.
    pub fn cancel_test(&mut self, be: &dyn ScreenSaverBackend) {
        be.trace(w::TRACE_TEST_CANCELLED);
        be.cancel_test();
        self.refresh_status(be);
    }

    // Status ---------------------------------------------------------------------------------

    /// `setOpen`: polls the status once a second while the window is open.
    pub fn set_open(&mut self, be: &dyn ScreenSaverBackend, open: bool) {
        if open {
            self.refresh_status(be);
            self.poll_on = true;
        } else {
            self.poll_on = false;
            // A devices check still reading stops early.
            self.stop.store(true, Ordering::SeqCst);
            // S30: detection runs only while the Wake PC tab is open.
            self.wake_tab_open(be, false);
        }
    }

    /// The flag a devices check reads to stop early (any program thread's stop sets it, as
    /// Python's `_stop_work` did).
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    /// The status poll runs.
    pub fn polling(&self) -> bool {
        self.poll_on
    }

    /// `refreshStatus`.
    pub fn refresh_status(&mut self, be: &dyn ScreenSaverBackend) {
        self.status = be.status();
        self.helper_message = be.helper_message();
        self.test_remaining = be.test_remaining().max(0);
        self.pending_devices = be.pending_device_names();
        let (traces, shown) = self.with_view(be, |view| {
            view.new_problem_traces(&self.helper_message, &self.shown_problem)
        });
        for text in traces {
            be.trace(&text);
        }
        self.shown_problem = shown;
        self.emit(Sig::Status);
    }

    fn view_of<'a>(
        &'a self,
        live: &Live,
        trace_lines: &'a dyn Fn() -> Option<Vec<String>>,
        second_of_day: &'a dyn Fn(f64) -> i64,
    ) -> View<'a> {
        View {
            enabled: live.enabled,
            saver_on: live.saver_on,
            off_on: live.off_on,
            saver_wait_s: live.saver_wait_s,
            off_wait_s: live.off_wait_s,
            status: self.status.as_ref(),
            pending_devices: &self.pending_devices,
            trace_lines,
            second_of_day,
        }
    }

    /// Runs `read` over the status words with the live settings.
    pub fn with_view<T>(
        &self,
        be: &dyn ScreenSaverBackend,
        read: impl FnOnce(&View<'_>) -> T,
    ) -> T {
        let live = Self::live(be);
        // Last time away reads the trace's lines and the local time each time its row is
        // built (Python read them then), so the view holds the reads, not their results.
        let lines = || be.trace_lines();
        let seconds = |t| be.second_of_day(t);
        let view = self.view_of(&live, &lines, &seconds);
        read(&view)
    }

    pub fn status_rows(&self, be: &dyn ScreenSaverBackend) -> Vec<StatusRow> {
        self.with_view(be, |v| v.status_rows())
    }

    pub fn test_countdown(&self) -> i64 {
        self.test_remaining
    }

    pub fn helper_message(&self) -> &str {
        &self.helper_message
    }

    /// `retryDevices` (S23).
    pub fn retry_devices(&mut self, be: &dyn ScreenSaverBackend) {
        be.trace(w::TRACE_RETRY_DEVICES);
        be.retry_devices();
        self.refresh_status(be);
    }

    /// `tryAgain` (S26).
    pub fn try_again(&mut self, be: &dyn ScreenSaverBackend) {
        be.try_again();
        self.refresh_status(be);
    }

    // Devices (S12, S27, S35) ----------------------------------------------------------------

    pub fn scanning_devices(&self) -> bool {
        self.scanning_devices
    }
    pub fn scanning_programs(&self) -> bool {
        self.scanning_programs
    }
    pub fn scanning_system(&self) -> bool {
        self.scanning_system
    }
    pub fn pending_ignore(&self) -> &str {
        &self.pending_ignore
    }

    /// `devices`: the remembered devices as shown.
    pub fn device_views(&self, be: &dyn ScreenSaverBackend) -> Vec<Value> {
        let now = be.now_local();
        self.devices
            .iter()
            .map(|r| w::device_view(r, &now))
            .collect()
    }

    pub fn devices_summary(&self) -> String {
        w::devices_summary(&self.devices)
    }

    pub fn devices_message(&self) -> &str {
        &self.devices_message
    }

    /// `_store_devices`: saves the list at once and shows it.
    fn store_devices(&mut self, be: &dyn ScreenSaverBackend, rows: Vec<DeviceRow>) {
        let mut rows = rows;
        if be.save_devices(&w::stored_devices(&rows)) {
            rows = w::saved_devices(&be.value(w::DEVICES));
        }
        self.devices = rows;
        be.ensure_helper();
        be.snapshot_changed();
    }

    /// `setDeviceChoice` (S35).
    pub fn set_device_choice(&mut self, be: &dyn ScreenSaverBackend, key: &str, choice: &str) {
        let mut rows = w::saved_devices(&be.value(w::DEVICES));
        let Some(trace) = w::set_device_choice(&mut rows, key, choice) else {
            return;
        };
        be.trace(&trace);
        self.store_devices(be, rows);
        self.emit(Sig::Devices);
    }

    /// `removeDevice` (S27).
    pub fn remove_device(&mut self, be: &dyn ScreenSaverBackend, key: &str) {
        let rows = w::saved_devices(&be.value(w::DEVICES));
        let Some((trace, left)) = w::remove_device(&rows, key) else {
            return;
        };
        be.trace(&trace);
        self.store_devices(be, left);
        self.emit(Sig::Devices);
    }

    /// `refreshDevices` (S12).
    pub fn refresh_devices(&mut self, be: &dyn ScreenSaverBackend) {
        if self.scanning_devices {
            be.trace(w::TRACE_REFRESH_DEVICES_RUNNING);
            return;
        }
        be.trace(w::TRACE_REFRESH_DEVICES);
        self.stop.store(false, Ordering::SeqCst);
        self.scanning_devices = true;
        self.emit(Sig::Busy);
        self.jobs.push(Job::Devices(self.stop.clone()));
    }

    /// `_take_devices`.
    pub fn take_devices(&mut self, be: &dyn ScreenSaverBackend, result: DevicesResult) {
        self.scanning_devices = false;
        match result {
            DevicesResult::Message(text) => {
                // A failed check never loses the list (S27).
                be.log("warning", &format!("Screen Saver Mode: {text}"));
                self.devices_message = text;
            }
            DevicesResult::Found(found) => {
                let saved = w::saved_devices(&be.value(w::DEVICES));
                let merged = w::merge_devices(&saved, &found, &be.now_local());
                self.store_devices(be, merged);
                self.devices_message = w::checked_text(&self.devices, &clock_text(&be.now_local()));
            }
            DevicesResult::Stopped => {}
        }
        be.trace(&w::message_shown(&self.devices_message));
        self.emit(Sig::Busy);
        self.emit(Sig::Devices);
    }

    // Wake PC (S28-S33) ----------------------------------------------------------------------

    pub fn wake_views(&self) -> Vec<Value> {
        self.wake.views()
    }

    pub fn wake_open(&self) -> bool {
        self.wake.open
    }

    pub fn reading_inputs(&self) -> bool {
        self.reading_inputs
    }

    pub fn in_use_active(&self) -> bool {
        self.in_use_active
    }

    fn remerge(&mut self, be: &dyn ScreenSaverBackend) {
        let saved = w::saved_wake_rows(&be.value(w::WAKE_PC));
        if self.wake.remerge(&saved, self.input_devices.as_deref()) {
            self.emit(Sig::WakeRows);
        }
    }

    /// `_save_wake`: saves the list; the core gets the ticked set (S28).
    fn save_wake(&mut self, be: &dyn ScreenSaverBackend) {
        let stored = Value::Array(w::stored_wake_rows(&self.wake.rows));
        let changed = stored != be.value(w::WAKE_PC);
        // The backend logs a failed save with its traceback, as `_save_wake` did.
        if changed && !be.save_wake(&stored) {
            return;
        }
        self.emit(Sig::WakeRows);
        if changed {
            self.changed(be);
        }
    }

    /// `setWakeTicked` (S30).
    pub fn set_wake_ticked(
        &mut self,
        be: &dyn ScreenSaverBackend,
        physical_id: &str,
        ticked: bool,
    ) {
        let Some(step) = self.wake.set_ticked(physical_id, ticked) else {
            return;
        };
        if let Some(trace) = step.trace {
            be.trace(&trace);
        }
        self.save_wake(be);
    }

    /// `_on_activity` (S33; the core's activity listener). `now` is `clock.monotonic()` when
    /// the listener was called (the call reaches the window queued).
    pub fn on_activity(&mut self, be: &dyn ScreenSaverBackend, physical_id: &str, now: f64) {
        if !self.wake.open {
            return;
        }
        let step = self.wake.on_activity(physical_id, now, self.in_use_active);
        if step.changed {
            self.emit(Sig::WakeRows);
        }
        if step.arm {
            self.arm_in_use(be);
        }
    }

    /// `_arm_in_use`.
    fn arm_in_use(&mut self, be: &dyn ScreenSaverBackend) {
        self.in_use_gen += 1;
        match self.wake.arm_ms(be.monotonic()) {
            None => {
                self.in_use_active = false;
                self.timer.push(TimerReq::Stop);
            }
            Some(ms) => {
                self.in_use_active = true;
                self.in_use_ms = ms;
                self.timer.push(TimerReq::Start {
                    ms,
                    generation: self.in_use_gen,
                });
            }
        }
    }

    /// `_expire_in_use`: the timer fired (`generation` is the arming it belongs to; an older
    /// one was stopped or restarted meanwhile and does nothing).
    pub fn expire_in_use(&mut self, be: &dyn ScreenSaverBackend, generation: u64) {
        if !self.in_use_active || generation != self.in_use_gen {
            return;
        }
        self.in_use_active = false;
        if self.wake.expire(be.monotonic()) {
            self.emit(Sig::WakeRows);
        }
        self.arm_in_use(be);
    }

    /// The last arming's interval in milliseconds (`QTimer.interval()`).
    pub fn in_use_interval(&self) -> i64 {
        self.in_use_ms
    }

    /// The current arming (tests fire it).
    pub fn in_use_generation(&self) -> u64 {
        self.in_use_gen
    }

    /// `_clear_in_use`.
    fn clear_in_use(&mut self) {
        self.in_use_gen += 1;
        self.in_use_active = false;
        self.timer.push(TimerReq::Stop);
        if self.wake.clear_in_use() {
            self.emit(Sig::WakeRows);
        }
    }

    /// `_on_press` (S30; the core's press listener); `now` as for [`Self::on_activity`].
    pub fn on_press(
        &mut self,
        be: &dyn ScreenSaverBackend,
        physical_id: &str,
        kind: &str,
        now: f64,
    ) {
        if !self.wake.open {
            return;
        }
        let (step, activity) = self
            .wake
            .on_press(physical_id, kind, now, self.in_use_active);
        if activity.changed {
            self.emit(Sig::WakeRows);
        }
        if activity.arm {
            self.arm_in_use(be);
        }
        if step.read_devices {
            self.read_input_devices();
        }
        if let Some(trace) = step.trace {
            be.trace(&trace);
        }
        if step.save {
            self.save_wake(be);
        }
    }

    /// `wakeTabOpen` (S30).
    pub fn wake_tab_open(&mut self, be: &dyn ScreenSaverBackend, open: bool) {
        if open == self.wake.open {
            return;
        }
        self.wake.open = open;
        // The manager is looked up (and a failure logged) before the trace line.
        let manager = be.wake_manager();
        if open {
            be.trace(w::WAKE_TAB_OPENED);
            if manager {
                be.wake_tab(true);
            }
            self.read_input_devices();
        } else {
            be.trace(w::WAKE_TAB_CLOSED);
            if manager {
                be.wake_tab(false);
            }
            self.clear_in_use();
        }
    }

    /// `device_change_event` while the Wake PC tab is open: read the list again.
    pub fn devices_changed(&mut self) {
        if self.wake.open {
            self.read_input_devices();
        }
    }

    /// `_read_input_devices`: one read at a time, one more if asked meanwhile.
    pub fn read_input_devices(&mut self) {
        if self.reading_inputs {
            self.read_again = true;
            return;
        }
        self.reading_inputs = true;
        self.read_again = false;
        self.jobs.push(Job::InputDevices);
    }

    /// `_take_input_devices`.
    pub fn take_input_devices(
        &mut self,
        be: &dyn ScreenSaverBackend,
        result: Option<Vec<InputDevice>>,
    ) {
        self.reading_inputs = false;
        if let Some(list) = result {
            be.trace(&w::wake_found_trace(list.len()));
            self.input_devices = Some(list);
            self.remerge(be);
        }
        if self.read_again && self.wake.open {
            self.read_input_devices();
        }
    }

    // Programs (S13), System (S17), Ignore (S14) ---------------------------------------------

    pub fn rows_json(&self, which: &str) -> Vec<Value> {
        self.lists.rows(which).iter().map(|r| r.to_json()).collect()
    }

    pub fn message(&self, which: &str) -> &str {
        if which == SYSTEM {
            &self.system_message
        } else {
            &self.programs_message
        }
    }

    fn set_message(&mut self, which: &str, text: String) {
        if which == SYSTEM {
            self.system_message = text;
        } else {
            self.programs_message = text;
        }
    }

    fn scanning(&mut self, which: &str) -> &mut bool {
        if which == SYSTEM {
            &mut self.scanning_system
        } else {
            &mut self.scanning_programs
        }
    }

    /// `_changed_list`.
    fn changed_list(&mut self, be: &dyn ScreenSaverBackend, which: &str) {
        be.set_ignored_names(which, &self.lists.ignored_names(which));
        self.emit(if which == SYSTEM {
            Sig::System
        } else {
            Sig::Programs
        });
    }

    /// `isIgnored` (kind "" matches any kind).
    pub fn is_ignored(&self, name: &str, kind: &str) -> bool {
        self.lists.is_ignored(name, kind)
    }

    /// `refreshPrograms` / `refreshSystem`.
    pub fn refresh(&mut self, be: &dyn ScreenSaverBackend, which: &'static str) {
        if *self.scanning(which) {
            be.trace(&w::refresh_running_trace(which));
            return;
        }
        be.trace(&w::refresh_pressed_trace(which));
        *self.scanning(which) = true;
        self.emit(Sig::Busy);
        self.jobs.push(Job::Requests(which));
    }

    /// `_take_requests`.
    pub fn take_requests(
        &mut self,
        be: &dyn ScreenSaverBackend,
        which: &str,
        result: RequestsResult,
    ) {
        *self.scanning(which) = false;
        if let RequestsResult::Raised(error) = &result {
            // Python built the rows here, after the thread, and the slot raised: nothing
            // else was shown or sent (RUST-H8-SLOT-RAISE).
            be.log("error", &format!("_take_requests raised: {error}"));
            return;
        }
        let step = w::take_requests(which, &result, &clock_text(&be.now_local()));
        if let Some(rows) = step.rows {
            *self.lists.rows_mut(which) = rows;
        }
        if let Some(warn) = &step.log_warning {
            be.log("warning", warn);
        }
        self.set_message(which, step.message);
        be.trace(&step.trace);
        self.emit(Sig::Busy);
        self.changed_list(be, which);
    }

    /// `setIgnored` (S14): `kind` "" is a program.
    pub fn set_ignored(
        &mut self,
        be: &dyn ScreenSaverBackend,
        name: &str,
        ignored: bool,
        kind: &str,
    ) {
        let kind = if kind.is_empty() {
            w::KIND_PROCESS
        } else {
            kind
        };
        be.trace(&w::ignore_pressed_trace(name, ignored, kind));
        if !self.pending_ignore.is_empty() {
            // One change at a time: the switch goes back.
            be.trace(&w::ignore_busy_trace(name, kind));
            let which = self.lists.list_of(name, kind);
            self.changed_list(be, which);
            return;
        }
        self.pending_ignore = name.to_owned();
        self.emit(Sig::Busy);
        self.jobs.push(Job::Ignore {
            name: name.to_owned(),
            ignored,
            kind: kind.to_owned(),
        });
    }

    /// `_take_ignore`.
    pub fn take_ignore(
        &mut self,
        be: &dyn ScreenSaverBackend,
        name: &str,
        kind: &str,
        ignored: bool,
        ok: bool,
        error: &str,
    ) {
        self.pending_ignore.clear();
        let (which, message, warn) = self.lists.take_ignore(name, kind, ignored, ok, error);
        if let Some(warn) = warn {
            be.log("warning", &warn);
        }
        be.trace(&w::message_shown(&message));
        self.set_message(which, message);
        self.emit(Sig::Busy);
        self.changed_list(be, which);
    }

    /// Hands a finished job's result to its take step.
    pub fn take(&mut self, be: &dyn ScreenSaverBackend, done: Done) {
        match done {
            Done::Devices(result) => self.take_devices(be, result),
            Done::InputDevices(result) => self.take_input_devices(be, result),
            Done::Requests(which, result) => self.take_requests(be, which, result),
            Done::Ignore {
                name,
                kind,
                ignored,
                ok,
                error,
            } => self.take_ignore(be, &name, &kind, ignored, ok, &error),
        }
    }
}

/// `time.strftime("%H:%M")`.
pub fn clock_text(now: &LocalTime) -> String {
    format!("{:02}:{:02}", now.hour, now.minute)
}

/// The status as the Python backend hands it (`dataclasses.asdict` of the core's `Status`,
/// read field by field with Python's defaults; `last_away` only when it is a dict).
pub fn status_from_json(v: &Value) -> Option<Status> {
    let o = v.as_object()?;
    let f = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let i = |k: &str| o.get(k).and_then(Value::as_f64).map_or(0, |x| x as i64);
    let u = |k: &str| {
        o.get(k)
            .and_then(Value::as_f64)
            .map_or(0, |x| x.max(0.0) as u64)
    };
    let b = |k: &str| o.get(k).is_some_and(py_truthy);
    let t = |k: &str| match o.get(k) {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    let last_away = match o.get("last_away") {
        Some(Value::Object(a)) => {
            let af = |k: &str| a.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            Some(LastAway {
                off_s: af("off_s"),
                wakes: af("wakes").max(0.0) as u64,
                start: af("start"),
                end: af("end"),
                devices_off: af("devices_off").max(0.0) as usize,
                devices_back: af("devices_back").max(0.0) as usize,
            })
        }
        _ => None,
    };
    Some(Status {
        enabled: b("enabled"),
        listening: b("listening"),
        idle_s: f("idle_s"),
        windows_idle_s: f("windows_idle_s"),
        saver_wait_s: i("saver_wait_s"),
        saver_windows_wait_s: i("saver_windows_wait_s"),
        saver_from_windows: b("saver_from_windows"),
        saver_fired: b("saver_fired"),
        saver_remaining_s: f("saver_remaining_s"),
        saver_problem: t("saver_problem"),
        off_wait_s: i("off_wait_s"),
        off_windows_wait_s: i("off_windows_wait_s"),
        off_from_windows: b("off_from_windows"),
        off_fired: b("off_fired"),
        off_remaining_s: f("off_remaining_s"),
        off_problem: t("off_problem"),
        keeping_off: b("keeping_off"),
        wakes: u("wakes"),
        wake_count: u("wake_count"),
        waiting_for_devices: b("waiting_for_devices"),
        last_away,
        hold: t("hold"),
        hold_program: t("hold_program"),
        hold_device: t("hold_device"),
        problem: t("problem"),
        last_reset_by: t("last_reset_by"),
        last_reset_kind: t("last_reset_kind"),
        last_reset_age_s: f("last_reset_age_s"),
        program_input_per_min: u("program_input_per_min"),
    })
}

/// `str(name)` of a QML argument, stripped where Python stripped it.
pub fn stripped(text: &str) -> &str {
    py_strip(text)
}

/// `PROGRAMS` or `SYSTEM` as a `'static` name.
pub fn which_of(name: &str) -> &'static str {
    if name == SYSTEM {
        SYSTEM
    } else {
        PROGRAMS
    }
}

/// The saved Wake PC rows (for tests and the snapshot).
pub fn saved_wake(be: &dyn ScreenSaverBackend) -> Vec<WakeRow> {
    w::saved_wake_rows(&be.value(w::WAKE_PC))
}

/// The Python slot that saved the setting `name` (the name in a "<slot> raised" log line).
fn slot_of(name: &str) -> &'static str {
    match name {
        w::ENABLED => "setEnabled",
        w::SAVER_ON => "setSaverOn",
        w::OFF_ON => "setOffOn",
        w::HOLD_FULLSCREEN => "setHoldFullscreen",
        w::HOLD_CONTROLLER => "setHoldController",
        w::CONTROLLER_MOVEMENT => "setControllerMovementPct",
        w::CONTROLLER_HOLD => "setControllerHoldMin",
        _ => "setDevicesWaitS",
    }
}

#[cfg(test)]
mod tests;
