// SPDX-License-Identifier: GPL-3.0-only

//! What the host is given besides the script's inputs and outputs (`ScriptIo`): the clock,
//! the app (mode changes and macro runs) and the limit on a script's top-level code.
//!
//! `gremlin.clock` and the mode functions of `gremlin.user_script` are module-level in
//! Python, so they read the services of the host that is loading or calling right now
//! (`set_current`, taken per thread on each `ScriptHost` entry, so two hosts running on
//! different threads never read each other's).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::keys::{KeyLayout, KeyTables};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

use crate::io::{
    Control, ControlValue, LogicalInput, LogicalInputs, NoLogicalInputs, NoOscInputs, NullIo,
    NullOsc, OscArg, OscInputs, OscOutput, ScriptIo,
};
use crate::macros::MacroDescription;
use crate::variables::ScriptValue;

/// Python's limit on a script's top-level code (`TOP_LEVEL_TIME_LIMIT`).
pub const TOP_LEVEL_TIME_LIMIT: Duration = Duration::from_secs(5);

/// What a script asks of the program: a mode change or a macro run. The app maps each to
/// core's requests; they come from the input thread with the GIL held, so they must only
/// queue the work and return (Python hands them to `mode_manager.on_input_thread`).
pub trait ScriptApp: Send + Sync {
    /// `switch_mode(name)`.
    fn switch_mode(&self, _name: &str) {}
    /// `previous_mode()`.
    fn previous_mode(&self) {}
    /// `cycle_modes(names)`.
    fn cycle_modes(&self, _names: &[String]) {}
    /// `MacroManager().run_macro(macro)`; `default_delay` is the manager's.
    fn run_macro(&self, _description: MacroDescription, _default_delay: f64) {}
    /// `MacroManager().toggle_macro(macro)`.
    fn toggle_macro(&self, _description: MacroDescription, _default_delay: f64) {}
    /// `MacroManager().stop_macro(macro)`, by the macro's id.
    fn stop_macro(&self, _id: i64) {}
    /// `MacroManager().start()`: a new Run accepts macros.
    fn start_macros(&self) {}
    /// `MacroManager().stop()`: every macro ends at once.
    fn stop_all_macros(&self) {}
    /// `MacroManager().playing_threads()`: the ids of the macro runs being played now, except
    /// those held behind a preemptive macro (every macro of the program, not only the
    /// script's own).
    fn playing_macros(&self) -> Vec<u64> {
        Vec::new()
    }
}

/// The default `ScriptApp`: every request is ignored.
pub struct NullApp;

impl ScriptApp for NullApp {}

/// The default `KeyLayout`: a keyboard with no keys beyond the built-in table (no layout
/// lookups succeed). The app passes the real one (`gremlin_os_win::key_layout::WinKeyLayout`).
pub struct NullKeyLayout;

impl KeyLayout for NullKeyLayout {
    fn scan_to_virtual(&self, _: u32) -> u32 {
        0xFF
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, _: u32) -> Option<String> {
        None
    }
}

/// The host's outside world besides device reads and writes.
#[derive(Clone)]
pub struct ScriptServices {
    pub io: Arc<dyn ScriptIo>,
    /// Behind the `osc` callback parameter and `gremlin.user_script.osc`.
    pub osc: Arc<dyn OscOutput>,
    /// OSC's inputs, which an `OscInputVariable` resolves its `uid` against.
    pub osc_inputs: Arc<dyn OscInputs>,
    /// The Logical Device's controls, which a `LogicalDeviceVariable` looks its control up in.
    pub logical_inputs: Arc<dyn LogicalInputs>,
    pub app: Arc<dyn ScriptApp>,
    /// Behind `gremlin.keyboard.key_from_code` and `key_from_name`.
    pub key_layout: Arc<dyn KeyLayout + Send + Sync>,
    /// The key tables those two fill as they look keys up (Python's `g_scan_code_to_key`
    /// and `g_name_to_key`), shared by every script of the host.
    pub key_tables: Arc<Mutex<KeyTables>>,
    /// Behind `gremlin.clock` and `MacroManager.sleep`.
    pub clock: Arc<dyn Clock>,
    /// How long a script's top-level code may run (real time) before the load fails.
    pub top_level_limit: Duration,
    /// The profile's saved variable values by variable name. Each variable class reads its
    /// own when it is constructed, so top-level code sees them (Python's
    /// `_initialize_from_registry`); `ScriptHost::apply_values` can still change them later.
    pub saved_values: HashMap<String, ScriptValue>,
}

impl Default for ScriptServices {
    fn default() -> Self {
        Self {
            io: Arc::new(NullIo),
            osc: Arc::new(NullOsc),
            osc_inputs: Arc::new(NoOscInputs),
            logical_inputs: Arc::new(NoLogicalInputs),
            app: Arc::new(NullApp),
            key_layout: Arc::new(NullKeyLayout),
            key_tables: Arc::new(Mutex::new(KeyTables::new())),
            clock: Arc::new(SystemClock),
            top_level_limit: TOP_LEVEL_TIME_LIMIT,
            saved_values: HashMap::new(),
        }
    }
}

thread_local! {
    /// The services of the host running on this thread (one per load or call, so hosts that
    /// run at the same time can't read each other's).
    static CURRENT: RefCell<Option<Arc<ScriptServices>>> = const { RefCell::new(None) };
}

/// Puts the previous current services back when dropped.
pub(crate) struct CurrentGuard(Option<Arc<ScriptServices>>);

impl Drop for CurrentGuard {
    fn drop(&mut self) {
        CURRENT.with(|current| *current.borrow_mut() = self.0.take());
    }
}

/// Makes `services` the current ones of this thread until the guard is dropped.
pub(crate) fn set_current(services: &Arc<ScriptServices>) -> CurrentGuard {
    CurrentGuard(CURRENT.with(|current| current.borrow_mut().replace(Arc::clone(services))))
}

/// The host of the Run that is on, for threads that have none of their own (a thread a
/// script starts itself): Python's module globals reach those threads too.
static RUNNING: Mutex<Option<Arc<ScriptServices>>> = Mutex::new(None);

pub(crate) fn set_running(services: Option<Arc<ScriptServices>>) {
    *lock(&RUNNING) = services;
}

pub(crate) fn current() -> PyResult<Arc<ScriptServices>> {
    CURRENT
        .with(|current| current.borrow().clone())
        .or_else(|| lock(&RUNNING).clone())
        .ok_or_else(|| PyRuntimeError::new_err("no script host is running"))
}

/// `gremlin.clock.now`.
#[pyfunction]
pub fn now() -> PyResult<f64> {
    Ok(current()?
        .clock
        .now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64())
}

/// `gremlin.clock.monotonic`.
#[pyfunction]
pub fn monotonic() -> PyResult<f64> {
    Ok(current()?.clock.monotonic().as_secs_f64())
}

/// Sleeps on the host's clock without the GIL, so other script threads keep running.
pub(crate) fn sleep_detached(py: Python<'_>, seconds: f64) -> PyResult<()> {
    if seconds.is_nan() || seconds < 0.0 {
        return Err(PyValueError::new_err("sleep length must be non-negative"));
    }
    let clock = current()?.clock.clone();
    let duration = Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX);
    py.detach(move || clock.sleep(duration));
    Ok(())
}

/// `gremlin.clock.sleep`.
#[pyfunction]
pub fn sleep(py: Python<'_>, seconds: f64) -> PyResult<()> {
    sleep_detached(py, seconds)
}

/// `gremlin.user_script.switch_mode`.
#[pyfunction]
pub fn switch_mode(name: &str) -> PyResult<()> {
    current()?.app.switch_mode(name);
    Ok(())
}

/// `gremlin.user_script.previous_mode`.
#[pyfunction]
pub fn previous_mode() -> PyResult<()> {
    current()?.app.previous_mode();
    Ok(())
}

/// `gremlin.user_script.cycle_modes`.
#[pyfunction]
pub fn cycle_modes(names: Vec<String>) -> PyResult<()> {
    current()?.app.cycle_modes(&names);
    Ok(())
}

/// OSC's inputs of the host running now (none outside a host).
pub(crate) fn osc_inputs() -> Vec<crate::io::OscInput> {
    current().map_or_else(|_| Vec::new(), |services| services.osc_inputs.rows())
}

/// The Logical Device's control with the permanent id `uid` (none outside a host).
pub(crate) fn logical_by_uid(uid: &str) -> Option<LogicalInput> {
    current().ok()?.logical_inputs.by_uid(uid)
}

/// The Logical Device's control of this type and number (none outside a host).
pub(crate) fn logical_by_identifier(input_type: &str, input_id: i64) -> Option<LogicalInput> {
    current()
        .ok()?
        .logical_inputs
        .by_identifier(input_type, input_id)
}

/// The first Logical Device control of one of `types`, one made when there is none (none
/// outside a host).
pub(crate) fn logical_first_or_create(types: &[String]) -> Option<LogicalInput> {
    current().ok()?.logical_inputs.first_or_create(types)
}

/// The saved value of the variable `name` for the load running now, if the profile has one.
pub(crate) fn saved_value(name: &str) -> Option<ScriptValue> {
    current().ok()?.saved_values.get(name).cloned()
}

/// A `ScriptIo` that asks the host running now, so objects made once for the whole process
/// (`JoystickPlugin.joystick`, `VJoyPlugin.vjoy`) still reach the right host's io.
pub(crate) struct CurrentIo;

impl CurrentIo {
    fn io() -> Arc<dyn ScriptIo> {
        current().map_or_else(|_| Arc::new(NullIo) as Arc<dyn ScriptIo>, |s| s.io.clone())
    }
}

impl ScriptIo for CurrentIo {
    fn vjoy_write(
        &self,
        vjoy_id: i64,
        control: Control,
        index: i64,
        value: ControlValue,
    ) -> Result<(), String> {
        Self::io().vjoy_write(vjoy_id, control, index, value)
    }

    fn vjoy_read(&self, vjoy_id: i64, control: Control, index: i64) -> ControlValue {
        Self::io().vjoy_read(vjoy_id, control, index)
    }

    fn vjoy_linear_axis(&self, vjoy_id: i64, linear_index: i64) -> Option<i64> {
        Self::io().vjoy_linear_axis(vjoy_id, linear_index)
    }

    fn joy_read(&self, guid: &str, control: Control, index: i64) -> ControlValue {
        Self::io().joy_read(guid, control, index)
    }

    fn key_pressed(&self, key: &str) -> bool {
        Self::io().key_pressed(key)
    }
}

/// An `OscOutput` that asks the host running now (see `CurrentIo`).
pub(crate) struct CurrentOsc;

impl OscOutput for CurrentOsc {
    fn send(
        &self,
        target_name: &str,
        address: &str,
        values: &[OscArg],
        types: Option<&[String]>,
    ) -> bool {
        current().is_ok_and(|s| s.osc.send(target_name, address, values, types))
    }
}
