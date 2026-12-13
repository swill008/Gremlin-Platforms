// SPDX-License-Identifier: GPL-3.0-only

//! PyO3 embedding and the script bindings. The only crate that takes the GIL.
//!
//! User scripts stay Python and run in one embedded interpreter on the input thread
//! (claude/plans/rust-port.md, decision 4a). The GIL is taken only inside `ScriptHost`
//! calls: loading a script, calling one of its callbacks and applying saved values.
//!
//! A script's top-level code runs on its own thread, and the load waits for it at most
//! `ScriptServices::top_level_limit` (Python's `TOP_LEVEL_TIME_LIMIT`, 5 s); the load
//! thread holds no GIL while it waits. A script that is still running then fails the load
//! with Python's message, and what its decorators register afterwards is dropped.
//!
//! Saved variable values are given before the load (`ScriptServices::saved_values`) and each
//! variable class reads its own by name when it is constructed, so top-level code sees them
//! and decorators bind to them, as Python's `_initialize_from_registry` does.
//! `apply_values` changes them later; the callbacks list reads the variables when called,
//! so it shows what was applied.
//!
//! Which Python: PyO3 builds against the interpreter named by `PYO3_PYTHON` (or `python`
//! on `PATH`) and links its `python3XY.dll`. For tests that is the Poetry venv's base
//! Python (3.13); `python313.dll` must be on `PATH` when the tests run. The packaged
//! program ships `python313.dll`, the standard library (`python313.zip`, `DLLs\*.pyd`)
//! and a `python313._pth` file beside the DLL. A `._pth` file puts Python in isolated
//! mode on Windows (no `PYTHONPATH`, `PYTHONHOME` or user site-packages, `sys.path`
//! exactly as listed), with no `unsafe` init code here. `isolate_sys_path` below also
//! resets `sys.path` after start-up, so a development build is isolated the same way.

#![deny(unsafe_code)]

mod decorators;
mod io;
mod key;
mod macros;
mod plugins;
mod proxies;
mod services;
mod variables;

use std::collections::{BTreeMap, HashMap};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

use gremlin_core::script_list::Declared;
use gremlin_core::sync::lock;
use gremlin_core::{threads, GremlinError, Result};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyModule};

const TYPES_SRC: &str = include_str!("stubs/types.py");
const ERROR_SRC: &str = include_str!("stubs/error.py");
const OSC_ROWS_SRC: &str = include_str!("stubs/osc_rows.py");
const LOGICAL_DEVICE_SRC: &str = include_str!("stubs/logical_device.py");
const DECORATOR_SRC: &str = include_str!("stubs/decorator.py");

pub use io::{
    Control, ControlValue, LogicalInput, LogicalInputs, LogicalState, NoLogicalInputs, NoOscInputs,
    NullIo, NullOsc, OscArg, OscInput, OscInputs, OscOutput, ScriptIo,
};
pub use macros::{MacroDescription, MacroRepeat, MacroStep, StepValue};
pub use services::{NullApp, NullKeyLayout, ScriptApp, ScriptServices, TOP_LEVEL_TIME_LIMIT};
pub use variables::{InputKind, ScriptValue};

/// Resets `sys.path` to the standard library plus the host's folders. Run once after start-up.
const ISOLATE_SRC: &str = r#"
import os as _os, sys as _sys
_lib = _os.path.normcase(_os.path.dirname(_os.__file__))
_keep = {
    _lib,
    _os.path.normcase(_os.path.join(_sys.base_prefix, "DLLs")),
    _os.path.normcase(_os.path.join(
        _sys.base_prefix, "python%d%d.zip" % _sys.version_info[:2])),
}
_sys.path[:] = [p for p in _sys.path if _os.path.normcase(p) in _keep] + list(host_path)
_sys.path_importer_cache.clear()
"#;

/// Index of a callback in one of the host's callback lists.
pub type CallbackId = usize;

/// Where an input callback is bound: the variable's name, its input and the mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackInfo {
    pub variable: String,
    /// Which kind of variable the callback is bound from.
    pub kind: InputKind,
    /// `gremlin.types.InputType` member name, e.g. `JoystickButton`. For a Logical Device or
    /// OSC variable: its first valid type, until the app resolves `uid`.
    pub input_type: String,
    /// 0 for a Logical Device or OSC variable: the app resolves `uid`.
    pub input_id: i64,
    pub mode: String,
    /// The device the variable names, `None` until a value gave it one.
    pub device_guid: Option<String>,
    /// The permanent id a Logical Device or OSC variable names, `None` when none is chosen
    /// (the callback is then not bound; the app skips it). Always `None` for a physical input.
    pub uid: Option<String>,
}

/// A `@keyboard(key, mode)` callback. The key is resolved when the decorator is applied
/// (`key_from_name`), so `key` is the key's own name and `scan_code` is always set for a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCallbackInfo {
    pub key: String,
    pub mode: String,
    /// The key's scan code when the script gave a key object (a `KeyboardVariable`'s value);
    /// names don't round-trip for Numpad keys and extended keys.
    pub scan_code: Option<i64>,
    pub is_extended: bool,
}

/// A `@periodic(interval)` callback; the app schedules it.
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodicInfo {
    /// The function's name.
    pub name: String,
    /// Seconds between calls, at least `SHORTEST_INTERVAL`.
    pub interval: f64,
}

/// The shortest interval a periodic callback runs at (seconds).
pub const SHORTEST_INTERVAL: f64 = 0.01;

/// The input event handed to a callback as a `gremlin.types.Event`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptEvent {
    /// `gremlin.types.InputType` member name.
    pub input_type: String,
    pub identifier: i64,
    pub mode: String,
    pub value: Option<f64>,
    /// A hat's direction as `(x, y)`: the script's `event.value` is then a
    /// `gremlin.types.HatDirection` (Python's hat events carry one, event_handler.py:285).
    pub hat: Option<(i32, i32)>,
    pub is_pressed: Option<bool>,
}

/// A registered function and which of `vjoy`, `joy`, `keyboard` it asks for by name.
struct Callback {
    func: Py<PyAny>,
    wants: Wants,
}

impl Callback {
    fn new(py: Python<'_>, func: Py<PyAny>) -> PyResult<Self> {
        let wants = Wants::of(py, &func)?;
        Ok(Self { func, wants })
    }

    fn name(&self, py: Python<'_>) -> String {
        self.func
            .bind(py)
            .getattr("__name__")
            .and_then(|n| n.extract())
            .unwrap_or_default()
    }
}

struct InputEntry {
    callback: Callback,
    /// The `PhysicalInputVariable` and `ModeVariable` the decorator was made from.
    variable: Py<PyAny>,
    mode: Py<PyAny>,
}

struct KeyEntry {
    callback: Callback,
    key: String,
    mode: String,
    scan_code: Option<i64>,
    is_extended: bool,
}

struct PeriodicEntry {
    callback: Callback,
    interval: f64,
}

#[derive(Default)]
struct Entries {
    inputs: Vec<InputEntry>,
    keys: Vec<KeyEntry>,
    periodics: Vec<PeriodicEntry>,
}

#[derive(Debug, Default, Clone, Copy)]
struct Wants {
    vjoy: bool,
    joy: bool,
    keyboard: bool,
    osc: bool,
}

impl Wants {
    fn of(py: Python<'_>, func: &Py<PyAny>) -> PyResult<Self> {
        let params = py
            .import("inspect")?
            .getattr("signature")?
            .call1((func.bind(py),))?
            .getattr("parameters")?;
        let has = |name: &str| params.contains(name).unwrap_or(false);
        Ok(Self {
            vjoy: has("vjoy"),
            joy: has("joy"),
            keyboard: has("keyboard"),
            osc: has("osc"),
        })
    }
}

/// What one load's decorators registered.
#[pyclass(frozen)]
#[derive(Default)]
struct Registry {
    entries: Mutex<Entries>,
}

/// `gremlin.user_script._register`: the decorators hand each callback to the registry of the
/// load running on the calling thread (a script that was given up on keeps its own).
#[pyclass(frozen)]
#[derive(Default)]
struct Dispatch {
    loads: Mutex<HashMap<ThreadId, Py<Registry>>>,
}

impl Dispatch {
    fn enter(&self, registry: Py<Registry>) {
        lock(&self.loads).insert(thread::current().id(), registry);
    }

    fn leave(&self) {
        lock(&self.loads).remove(&thread::current().id());
    }

    fn registry(&self, py: Python<'_>) -> PyResult<Py<Registry>> {
        lock(&self.loads)
            .get(&thread::current().id())
            .map(|r| r.clone_ref(py))
            .ok_or_else(|| PyRuntimeError::new_err("a decorator only works while the script loads"))
    }
}

#[pymethods]
impl Dispatch {
    /// Whether a script is loading on this thread.
    fn active(&self) -> bool {
        lock(&self.loads).contains_key(&thread::current().id())
    }

    /// `@variable.decorator(mode)`.
    fn __call__(
        &self,
        py: Python<'_>,
        callback: Py<PyAny>,
        variable: Py<PyAny>,
        mode: Py<PyAny>,
    ) -> PyResult<()> {
        let registry = self.registry(py)?;
        let callback = Callback::new(py, callback)?;
        lock(&registry.get().entries).inputs.push(InputEntry {
            callback,
            variable,
            mode,
        });
        Ok(())
    }

    fn add_key(
        &self,
        py: Python<'_>,
        callback: Py<PyAny>,
        key: String,
        mode: String,
        scan_code: Option<i64>,
        is_extended: bool,
    ) -> PyResult<()> {
        let registry = self.registry(py)?;
        let callback = Callback::new(py, callback)?;
        lock(&registry.get().entries).keys.push(KeyEntry {
            callback,
            key,
            mode,
            scan_code,
            is_extended,
        });
        Ok(())
    }

    fn add_periodic(&self, py: Python<'_>, callback: Py<PyAny>, interval: f64) -> PyResult<()> {
        let registry = self.registry(py)?;
        let callback = Callback::new(py, callback)?;
        let interval = if interval.is_nan() || interval < SHORTEST_INTERVAL {
            // 0 or less ran the callback without end, and Stop couldn't end it.
            log::warn!(
                target: "system",
                "Periodic callback {}: interval {interval} is too short; {SHORTEST_INTERVAL} s is used.",
                callback.name(py)
            );
            SHORTEST_INTERVAL
        } else {
            interval
        };
        // `PeriodicRegistry.add` keys on (script, function name): a later one with the same
        // name replaces the earlier one, which keeps its place (`user_script.py:195-205`).
        let name = callback.name(py);
        let mut entries = lock(&registry.get().entries);
        let entry = PeriodicEntry { callback, interval };
        match entries
            .periodics
            .iter()
            .position(|e| e.callback.name(py) == name)
        {
            Some(index) => entries.periodics[index] = entry,
            None => entries.periodics.push(entry),
        }
        Ok(())
    }
}

/// What `@keyboard(key, mode)` returns: registers the function it decorates.
#[pyclass(frozen)]
struct KeyDecorator {
    register: Py<PyAny>,
    /// A name, or a key object.
    key: Py<PyAny>,
    mode: String,
}

#[pymethods]
impl KeyDecorator {
    fn __call__(&self, py: Python<'_>, callback: Py<PyAny>) -> PyResult<Py<PyAny>> {
        // Resolved here, when the decorator is applied, as Python's `wrap` does
        // (`user_script.py:1942-1946`): a name through `key_from_name`, which raises for an
        // unknown one; a key object is taken as it is.
        let key = self.key.bind(py);
        let (name, scan_code, is_extended) = if let Ok(text) = key.extract::<String>() {
            let resolved = key::key_from_name(&text)?;
            (
                resolved.name,
                Some(resolved.scan_code),
                resolved.is_extended,
            )
        } else {
            let (scan_code, is_extended) = key::key_codes(key);
            (macros::key_name(key)?, scan_code, is_extended)
        };
        self.register.call_method1(
            py,
            "add_key",
            (
                callback.clone_ref(py),
                name,
                self.mode.as_str(),
                scan_code,
                is_extended,
            ),
        )?;
        Ok(callback)
    }
}

/// What `@periodic(interval)` returns.
#[pyclass(frozen)]
struct PeriodicDecorator {
    register: Py<PyAny>,
    interval: f64,
}

#[pymethods]
impl PeriodicDecorator {
    fn __call__(&self, py: Python<'_>, callback: Py<PyAny>) -> PyResult<Py<PyAny>> {
        self.register
            .call_method1(py, "add_periodic", (callback.clone_ref(py), self.interval))?;
        Ok(callback)
    }
}

fn active_register(py: Python<'_>) -> PyResult<Py<PyAny>> {
    let register = py.import("gremlin.user_script")?.getattr("_register")?;
    if register.is_none() || !register.call_method0("active")?.is_truthy()? {
        return Err(PyRuntimeError::new_err(
            "a decorator only works while the script loads",
        ));
    }
    Ok(register.unbind())
}

/// `gremlin.user_script.keyboard`.
#[pyfunction]
fn keyboard(py: Python<'_>, key: &Bound<'_, PyAny>, mode: String) -> PyResult<Py<PyAny>> {
    let decorator = KeyDecorator {
        register: active_register(py)?,
        key: key.clone().unbind(),
        mode,
    };
    Ok(Py::new(py, decorator)?.into_any())
}

/// `gremlin.user_script.periodic`.
#[pyfunction]
fn periodic(py: Python<'_>, interval: f64) -> PyResult<Py<PyAny>> {
    let decorator = PeriodicDecorator {
        register: active_register(py)?,
        interval,
    };
    Ok(Py::new(py, decorator)?.into_any())
}

/// The Python name of an I/O error's class (`describe_load_error`'s `type(error).__name__`).
fn io_class(error: &std::io::Error) -> &'static str {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::InvalidData => "UnicodeDecodeError",
        _ => "OSError",
    }
}

fn py_err(context: &str, err: PyErr) -> GremlinError {
    // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
    GremlinError::gremlin(format!("{context}: {err}"))
}

fn c_string(text: &str) -> Result<CString> {
    // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
    CString::new(text).map_err(|e| GremlinError::gremlin(format!("NUL in Python source: {e}")))
}

/// Runs `src` in a new module `name` and enters it in `sys.modules`.
fn stub_module<'py>(py: Python<'py>, name: &str, src: &str) -> Result<Bound<'py, PyModule>> {
    let module = new_module(py, name)?;
    py.run(c_string(src)?.as_c_str(), Some(&module.dict()), None)
        .map_err(|e| py_err(name, e))?;
    Ok(module)
}

/// A new module `name`, entered in `sys.modules`.
fn new_module<'py>(py: Python<'py>, name: &str) -> Result<Bound<'py, PyModule>> {
    let module = PyModule::new(py, name).map_err(|e| py_err(name, e))?;
    py.import("sys")
        .and_then(|sys| sys.getattr("modules"))
        .and_then(|m| m.set_item(name, &module))
        .map_err(|e| py_err(name, e))?;
    Ok(module)
}

/// `gremlin.user_script`: the variable classes (Rust), `clamp_value`, the mode and
/// decorator functions, and the names a script star-imports from `gremlin.types`. The host
/// sets `_vjoy` while a callback runs.
fn build_user_script<'py>(py: Python<'py>) -> Result<Bound<'py, PyModule>> {
    let module = new_module(py, "gremlin.user_script")?;
    let types = py
        .import("gremlin.types")
        .map_err(|e| py_err("user_script", e))?;
    for name in ["Event", "HatDirection", "InputType"] {
        let item = types.getattr(name).map_err(|e| py_err(name, e))?;
        module.setattr(name, item).map_err(|e| py_err(name, e))?;
    }
    (|| -> PyResult<()> {
        variables::add_to(&module)?;
        module.add_function(wrap_pyfunction!(services::switch_mode, &module)?)?;
        module.add_function(wrap_pyfunction!(services::previous_mode, &module)?)?;
        module.add_function(wrap_pyfunction!(services::cycle_modes, &module)?)?;
        module.add_function(wrap_pyfunction!(keyboard, &module)?)?;
        module.add_function(wrap_pyfunction!(periodic, &module)?)?;
        module.add_function(wrap_pyfunction!(decorators::_input_callback, &module)?)?;
        module.add_function(wrap_pyfunction!(decorators::_system_error, &module)?)?;
        module.setattr("OscRow", py.import("gremlin.osc_rows")?.getattr("OscRow")?)?;
        module.add_class::<plugins::VJoyPlugin>()?;
        module.add_class::<plugins::JoystickPlugin>()?;
        module.add_class::<plugins::KeyboardPlugin>()?;
        module.add_class::<plugins::OscPlugin>()?;
        module.add_class::<proxies::ScriptOsc>()?;
        // The object scripts import when they don't take the `osc` parameter.
        module.setattr(
            "osc",
            Bound::new(py, proxies::ScriptOsc::new(Arc::new(services::CurrentOsc)))?,
        )?;
        module.setattr("_register", Bound::new(py, Dispatch::default())?)?;
        module.setattr("_vjoy", py.None())?;
        // `JoystickDecorator` is the Python class of gremlin/user_script.py, run here so it
        // looks like it (`vars()`, `functools.partial` attributes).
        py.run(
            &CString::new(DECORATOR_SRC).map_err(|e| PyRuntimeError::new_err(e.to_string()))?,
            Some(&module.dict()),
            None,
        )
    })()
    .map_err(|e| py_err("user_script", e))?;
    Ok(module)
}

/// `gremlin.clock`: `now`, `monotonic` and `sleep` on the host's clock.
fn build_clock<'py>(py: Python<'py>) -> Result<Bound<'py, PyModule>> {
    let module = new_module(py, "gremlin.clock")?;
    (|| -> PyResult<()> {
        module.add_function(wrap_pyfunction!(services::now, &module)?)?;
        module.add_function(wrap_pyfunction!(services::monotonic, &module)?)?;
        module.add_function(wrap_pyfunction!(services::sleep, &module)?)
    })()
    .map_err(|e| py_err("clock", e))?;
    Ok(module)
}

/// `gremlin.keyboard`: `Key`, the value of a `KeyboardVariable`, and `key_from_code` /
/// `key_from_name`.
fn build_keyboard<'py>(py: Python<'py>) -> Result<Bound<'py, PyModule>> {
    let module = new_module(py, "gremlin.keyboard")?;
    module
        .add_class::<key::Key>()
        .and_then(|()| module.add_function(wrap_pyfunction!(key::key_from_code, &module)?))
        .and_then(|()| module.add_function(wrap_pyfunction!(key::key_from_name, &module)?))
        .map_err(|e| py_err("keyboard", e))?;
    Ok(module)
}

/// `gremlin.macro`: `Macro`, its steps, the repeat modes and `MacroManager`.
fn build_macro<'py>(py: Python<'py>) -> Result<Bound<'py, PyModule>> {
    let module = new_module(py, "gremlin.macro")?;
    macros::add_to(&module).map_err(|e| py_err("macro", e))?;
    Ok(module)
}

/// Where the one Python start-up is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StartState {
    NotStarted,
    Starting(ThreadId),
    Started,
}

static START: Mutex<StartState> = Mutex::new(StartState::NotStarted);
static START_DONE: Condvar = Condvar::new();

/// How long a caller waits for another thread's start-up before failing.
const START_WAIT: Duration = Duration::from_secs(30);

/// Puts the state back to not started (and wakes the waiters) if start-up fails or panics,
/// so the next caller tries again.
struct StartClaim;

impl Drop for StartClaim {
    fn drop(&mut self) {
        let mut state = lock(&START);
        if matches!(*state, StartState::Starting(_)) {
            *state = StartState::NotStarted;
        }
        START_DONE.notify_all();
    }
}

/// Starts Python (once per process), isolates `sys.path` and installs the `gremlin` package.
///
/// Two loads can arrive at once (two hosts load on their own threads); one does start-up and
/// the others wait for it, up to `START_WAIT`, then go on. No Rust lock is held while start-up
/// runs Python, and a waiter holds no GIL: only the starting thread can hold it before
/// start-up is done, since every path to the GIL in this crate comes through here first.
fn start_python(search_path: &[PathBuf]) -> Result<()> {
    let me = thread::current().id();
    {
        let state = lock(&START);
        let (mut state, timeout) = START_DONE
            .wait_timeout_while(
                state,
                START_WAIT,
                |s| matches!(*s, StartState::Starting(id) if id != me),
            )
            .unwrap_or_else(PoisonError::into_inner);
        match *state {
            StartState::Started => return Ok(()),
            StartState::Starting(id) if id == me => {
                return Err(GremlinError::gremlin(
                    "Python start-up called again from inside start-up",
                ))
            }
            StartState::Starting(_) => {
                debug_assert!(timeout.timed_out());
                return Err(GremlinError::gremlin(format!(
                    "Python start-up on another thread did not finish within {} s",
                    START_WAIT.as_secs()
                )));
            }
            StartState::NotStarted => *state = StartState::Starting(me),
        }
    }
    let claim = StartClaim;
    #[cfg(test)]
    start_tests::pause_in_start_up();
    start_interpreter(search_path)?;
    *lock(&START) = StartState::Started;
    drop(claim);
    Ok(())
}

/// The embedded interpreter's version as Python's `sys.version.split()[0]` ("3.13.1"), read
/// without starting it (Save Diagnostics, D-J3-DIAG-VERSIONS).
#[allow(
    unsafe_code,
    reason = "Py_GetVersion: a static text, documented as safe before Py_Initialize"
)]
pub fn python_version() -> String {
    // SAFETY: `Py_GetVersion` takes nothing and returns a pointer to a static NUL-terminated
    // text that lives for the whole process; it may be called before the interpreter starts.
    let text = unsafe { std::ffi::CStr::from_ptr(pyo3::ffi::Py_GetVersion()) };
    text.to_string_lossy()
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The start-up itself; runs on one thread at a time (`start_python`).
fn start_interpreter(search_path: &[PathBuf]) -> Result<()> {
    Python::initialize();
    Python::attach(|py| -> Result<()> {
        let host_path: Vec<String> = search_path
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let globals = PyDict::new(py);
        globals
            .set_item("host_path", host_path)
            .map_err(|e| py_err("host_path", e))?;
        py.run(c_string(ISOLATE_SRC)?.as_c_str(), Some(&globals), None)
            .map_err(|e| py_err("sys.path", e))?;

        let package = PyModule::new(py, "gremlin").map_err(|e| py_err("gremlin", e))?;
        package
            .setattr("__path__", PyList::empty(py))
            .map_err(|e| py_err("gremlin", e))?;
        py.import("sys")
            .and_then(|sys| sys.getattr("modules"))
            .and_then(|m| m.set_item("gremlin", &package))
            .map_err(|e| py_err("gremlin", e))?;
        let types = stub_module(py, "gremlin.types", TYPES_SRC)?;
        package
            .setattr("types", types)
            .map_err(|e| py_err("gremlin", e))?;
        let error = stub_module(py, "gremlin.error", ERROR_SRC)?;
        package
            .setattr("error", error)
            .map_err(|e| py_err("gremlin", e))?;
        let logical_device = stub_module(py, "gremlin.logical_device", LOGICAL_DEVICE_SRC)?;
        wrap_pyfunction!(variables::_host_row, &logical_device)
            .and_then(|function| logical_device.add_function(function))
            .map_err(|e| py_err("gremlin", e))?;
        package
            .setattr("logical_device", logical_device)
            .map_err(|e| py_err("gremlin", e))?;
        let osc_rows = stub_module(py, "gremlin.osc_rows", OSC_ROWS_SRC)?;
        package
            .setattr("osc_rows", osc_rows)
            .map_err(|e| py_err("gremlin", e))?;
        let user_script = build_user_script(py)?;
        package
            .setattr("user_script", user_script)
            .map_err(|e| py_err("gremlin", e))?;
        let clock = build_clock(py)?;
        let macro_module = build_macro(py)?;
        let keyboard_module = build_keyboard(py)?;
        package
            .setattr("keyboard", keyboard_module)
            .map_err(|e| py_err("gremlin", e))?;
        package
            .setattr("clock", clock)
            .and_then(|()| package.setattr("macro", macro_module))
            .map_err(|e| py_err("gremlin", e))?;
        Ok(())
    })
}

/// Why a script could not be loaded: the error, and the words the Scripts page shows
/// (Python's `describe_load_error`).
#[derive(Debug)]
pub struct LoadFailure {
    pub error: GremlinError,
    pub described: String,
}

impl LoadFailure {
    fn plain(error: GremlinError) -> Self {
        let described = error.to_string();
        Self { error, described }
    }
}

impl From<GremlinError> for LoadFailure {
    fn from(error: GremlinError) -> Self {
        Self::plain(error)
    }
}

/// `gremlin.user_script.describe_load_error` for what the script's top-level code raised.
fn describe_load_error(py: Python<'_>, error: &PyErr) -> String {
    if error.is_instance_of::<pyo3::exceptions::PyFileNotFoundError>(py) {
        return "File not found".to_owned();
    }
    let value = error.value(py);
    if error.is_instance_of::<pyo3::exceptions::PySyntaxError>(py) {
        let lineno = value
            .getattr("lineno")
            .and_then(|l| l.str().map(|s| s.to_string()))
            .unwrap_or_else(|_| "None".to_owned());
        let msg = value
            .getattr("msg")
            .and_then(|m| m.str().map(|s| s.to_string()))
            .unwrap_or_default();
        return format!("Syntax error, line {lineno}: {msg}");
    }
    let class = error.get_type(py);
    let is_gremlin = class
        .getattr("__mro__")
        .and_then(|mro| mro.extract::<Vec<Bound<'_, PyAny>>>())
        .map(|mro| {
            mro.iter().any(|c| {
                c.getattr("__name__")
                    .and_then(|n| n.extract::<String>())
                    .is_ok_and(|n| n == "GremlinError")
            })
        })
        .unwrap_or(false);
    if is_gremlin {
        let text = value
            .getattr("value")
            .and_then(|v| v.str().map(|s| s.to_string()))
            .unwrap_or_default();
        return text.strip_prefix("Script: ").unwrap_or(&text).to_owned();
    }
    let name = class
        .name()
        .map(|n| n.to_string())
        .unwrap_or_else(|_| "Exception".to_owned());
    let text = value.str().map(|s| s.to_string()).unwrap_or_default();
    format!("{name}: {text}")
}

/// One loaded user script and the callbacks it registered.
pub struct ScriptHost {
    module: Py<PyModule>,
    entries: Entries,
    services: Arc<ScriptServices>,
}

/// Runs the script's top-level code on the calling thread (the load's own thread).
fn exec_script(
    source: &str,
    file_name: &str,
    module_name: &str,
    services: &Arc<ScriptServices>,
) -> std::result::Result<(Py<PyModule>, Entries), LoadFailure> {
    let context = file_name;
    Python::attach(|py| {
        let _current = services::set_current(services);
        let dispatch = py
            .import("gremlin.user_script")
            .and_then(|m| m.getattr("_register"))
            .map_err(|e| LoadFailure::plain(py_err(context, e)))?;
        let dispatch = dispatch
            .cast::<Dispatch>()
            // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
            .map_err(|e| LoadFailure::plain(GremlinError::gremlin(format!("{context}: {e}"))))?;
        let registry = Bound::new(py, Registry::default())
            .map_err(|e| LoadFailure::plain(py_err(context, e)))?;
        dispatch.get().enter(registry.clone().unbind());
        let loaded = PyModule::from_code(
            py,
            c_string(source)?.as_c_str(),
            c_string(file_name)?.as_c_str(),
            c_string(module_name)?.as_c_str(),
        );
        dispatch.get().leave();
        // Like the Python loader: each load is a fresh module, kept out of sys.modules.
        let _ = py
            .import("sys")
            .and_then(|sys| sys.getattr("modules"))
            .and_then(|m| m.del_item(module_name));
        let module = loaded.map_err(|e| LoadFailure {
            error: py_err(context, e.clone_ref(py)),
            described: describe_load_error(py, &e),
        })?;
        let entries = std::mem::take(&mut *lock(&registry.get().entries));
        Ok((module.unbind(), entries))
    })
}

impl ScriptHost {
    /// Loads and runs the script at `path`. Python starts on the first load with
    /// `search_path` after the standard library on `sys.path`; later calls ignore it.
    pub fn load(path: &Path, search_path: &[PathBuf]) -> Result<Self> {
        Self::load_services(path, search_path, ScriptServices::default())
    }

    /// Like `load`, with the `ScriptIo` behind the callback parameters `vjoy`, `joy` and
    /// `keyboard`.
    pub fn load_with(path: &Path, search_path: &[PathBuf], io: Arc<dyn ScriptIo>) -> Result<Self> {
        Self::load_services(
            path,
            search_path,
            ScriptServices {
                io,
                ..ScriptServices::default()
            },
        )
    }

    /// Like `load`, with all of the host's services (clock, app, io, time limit).
    pub fn load_services(
        path: &Path,
        search_path: &[PathBuf],
        services: ScriptServices,
    ) -> Result<Self> {
        Self::load_described(path, search_path, services).map_err(|failure| failure.error)
    }

    /// [`ScriptHost::load_services`] that also says why a load failed in the words the
    /// Scripts page shows (`describe_load_error`).
    pub fn load_described(
        path: &Path,
        search_path: &[PathBuf],
        services: ScriptServices,
    ) -> std::result::Result<Self, LoadFailure> {
        start_python(search_path).map_err(LoadFailure::plain)?;
        let source = std::fs::read_to_string(path).map_err(|e| LoadFailure {
            // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
            error: GremlinError::gremlin(format!("{}: {e}", path.display())),
            described: if path.is_file() {
                format!("{}: {e}", io_class(&e))
            } else {
                "File not found".to_owned()
            },
        })?;
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let module_name = format!("gremlin_script_{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let file_name = path.to_string_lossy().into_owned();
        let services = Arc::new(services);
        let limit = services.top_level_limit;

        // The top-level code runs on its own thread and this one holds no GIL while it
        // waits, so a script that loops or waits can't freeze the caller. After the limit
        // the load fails; that thread ends whenever the code does, and what it registers
        // goes to its own, dropped, registry.
        let (done, result) = mpsc::channel();
        let worker = {
            let services = Arc::clone(&services);
            let file_name = file_name.clone();
            let module_name = module_name.clone();
            move || {
                let _ = done.send(exec_script(&source, &file_name, &module_name, &services));
            }
        };
        let label = path
            .file_name()
            .map_or_else(|| "script".into(), |n| n.to_string_lossy().into_owned());
        threads::start(&format!("script {label}"), worker, None).map_err(LoadFailure::plain)?;
        match result.recv_timeout(limit) {
            Ok(loaded) => {
                let (module, entries) = loaded?;
                log::info!(
                    target: "system",
                    "Script {file_name}: {} callback(s)",
                    entries.inputs.len() + entries.keys.len() + entries.periodics.len()
                );
                Ok(Self {
                    module,
                    entries,
                    services,
                })
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let described = format!(
                    "Its top-level code did not finish within {limit} s (it may loop or wait)",
                    limit = limit.as_secs_f64()
                );
                Err(LoadFailure {
                    // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
                    error: GremlinError::gremlin(format!("Script: {described}")),
                    described,
                })
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
                Err(LoadFailure::plain(GremlinError::gremlin(format!(
                    "{file_name}: the script's thread ended without a result"
                ))))
            }
        }
    }

    /// The variables the script's top-level code defined, in the order it defined them, with
    /// the defaults they were built with (the program's Scripts page reads them and keeps
    /// their values itself).
    pub fn declared_variables(&self) -> Vec<Declared> {
        Python::attach(|py| {
            self.module
                .bind(py)
                .dict()
                .iter()
                .filter_map(|(_, var)| variables::declare(&var))
                .collect()
        })
    }

    /// Gives the script's variables the saved `values` by name, as Python does when it
    /// reads a profile (`Script._apply_saved`): a name the script no longer has is skipped
    /// with a warning; a value of the wrong type for its variable is an error (the values
    /// before it stay applied). Call before the callbacks run.
    pub fn apply_values(&self, values: &HashMap<String, ScriptValue>) -> Result<()> {
        Python::attach(|py| -> Result<()> {
            let _current = services::set_current(&self.services);
            let mut by_name: HashMap<String, Vec<Bound<'_, PyAny>>> = HashMap::new();
            for (_, var) in self.module.bind(py).dict().iter() {
                if let Some(name) = variables::variable_name(&var) {
                    by_name.entry(name).or_default().push(var);
                }
            }
            let sorted: BTreeMap<&String, &ScriptValue> = values.iter().collect();
            for (name, value) in sorted {
                let Some(vars) = by_name.get(name) else {
                    log::warn!(target: "system", "Script: Unknown variable '{name}' ignored");
                    continue;
                };
                for var in vars {
                    variables::apply(var, value)
                        // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
                        .map_err(|e| GremlinError::gremlin(format!("Script: {}", e.value(py))))?;
                }
            }
            Ok(())
        })
    }

    /// The input callbacks (`@variable.decorator(mode)`); the index is the `CallbackId`.
    /// Read when called, so it shows values applied after the load.
    pub fn callbacks(&self) -> Vec<CallbackInfo> {
        Python::attach(|py| {
            self.entries
                .inputs
                .iter()
                .map(|entry| {
                    input_info(py, entry).unwrap_or_else(|e| {
                        log::error!(target: "system", "script callback: {e}");
                        CallbackInfo {
                            variable: String::new(),
                            kind: InputKind::Physical,
                            input_type: String::new(),
                            input_id: 0,
                            mode: String::new(),
                            device_guid: None,
                            uid: None,
                        }
                    })
                })
                .collect()
        })
    }

    /// The `@keyboard(key, mode)` callbacks.
    pub fn key_callbacks(&self) -> Vec<KeyCallbackInfo> {
        self.entries
            .keys
            .iter()
            .map(|e| KeyCallbackInfo {
                key: e.key.clone(),
                mode: e.mode.clone(),
                scan_code: e.scan_code,
                is_extended: e.is_extended,
            })
            .collect()
    }

    /// The `@periodic(interval)` callbacks, for the app to schedule.
    pub fn periodic_callbacks(&self) -> Vec<PeriodicInfo> {
        Python::attach(|py| {
            self.entries
                .periodics
                .iter()
                .map(|e| PeriodicInfo {
                    name: e.callback.name(py),
                    interval: e.interval,
                })
                .collect()
        })
    }

    /// Calls one input callback with `event`, holding the GIL only for this call.
    pub fn call(&self, id: CallbackId, event: &ScriptEvent) -> Result<()> {
        let entry = self
            .entries
            .inputs
            .get(id)
            // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
            .ok_or_else(|| GremlinError::gremlin(format!("no script callback {id}")))?;
        self.invoke(&entry.callback, Some(event))
    }

    /// Calls one `@keyboard` callback with `event` (an `InputType::Keyboard` event).
    pub fn call_key(&self, id: CallbackId, event: &ScriptEvent) -> Result<()> {
        let entry = self
            .entries
            .keys
            .get(id)
            // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
            .ok_or_else(|| GremlinError::gremlin(format!("no key callback {id}")))?;
        self.invoke(&entry.callback, Some(event))
    }

    /// Calls one `@periodic` callback (no arguments but the plugin parameters).
    pub fn call_periodic(&self, id: CallbackId) -> Result<()> {
        let entry = self
            .entries
            .periodics
            .get(id)
            // TEMP (TMP-985): removed at the G1-G5 sweep. ERR-SWEEP (G4): check the Python counterpart; keep `made` or use `ErrorText::unlogged`.
            .ok_or_else(|| GremlinError::gremlin(format!("no periodic callback {id}")))?;
        self.invoke(&entry.callback, None)
    }

    fn invoke(&self, callback: &Callback, event: Option<&ScriptEvent>) -> Result<()> {
        let io = &self.services.io;
        Python::attach(|py| -> PyResult<()> {
            let _current = services::set_current(&self.services);
            let kwargs = PyDict::new(py);
            if callback.wants.vjoy {
                let vjoy = Bound::new(py, proxies::ScriptVJoy::new(io.clone()))?;
                kwargs.set_item("vjoy", vjoy)?;
            }
            if callback.wants.joy {
                let joy = Bound::new(py, proxies::ScriptJoystick::new(io.clone()))?;
                kwargs.set_item("joy", joy)?;
            }
            if callback.wants.keyboard {
                let keyboard = Bound::new(py, proxies::ScriptKeyboard::new(io.clone()))?;
                kwargs.set_item("keyboard", keyboard)?;
            }
            if callback.wants.osc {
                let osc = Bound::new(py, proxies::ScriptOsc::new(self.services.osc.clone()))?;
                kwargs.set_item("osc", osc)?;
            }
            // `VirtualInputVariable.remap` writes through this.
            py.import("gremlin.user_script")?.setattr(
                "_vjoy",
                Bound::new(py, proxies::ScriptVJoy::new(io.clone()))?,
            )?;
            match event {
                Some(event) => {
                    let types = py.import("gremlin.types")?;
                    let input_type = types
                        .getattr("InputType")?
                        .getattr(event.input_type.as_str())?;
                    let event_kwargs = PyDict::new(py);
                    match event.hat {
                        Some(xy) => {
                            // An `Enum` looks its member up by value.
                            let direction = types.getattr("HatDirection")?.call1((xy,))?;
                            event_kwargs.set_item("value", direction)?;
                        }
                        None => event_kwargs.set_item("value", event.value)?,
                    }
                    event_kwargs.set_item("is_pressed", event.is_pressed)?;
                    let py_event = types.getattr("Event")?.call(
                        (input_type, event.identifier, py.None(), event.mode.as_str()),
                        Some(&event_kwargs),
                    )?;
                    callback.func.call(py, (py_event,), Some(&kwargs))?;
                }
                None => {
                    callback.func.call(py, (), Some(&kwargs))?;
                }
            }
            Ok(())
        })
        .map_err(|e| py_err(&Python::attach(|py| callback.name(py)), e))
    }

    /// Makes this host the running one while a Run is on: threads a script starts itself
    /// (which have no current host of their own) use its services, as Python's globals do.
    pub fn set_running(&self) {
        services::set_running(Some(Arc::clone(&self.services)));
    }

    /// The Run ended: no host is running.
    pub fn clear_running() {
        services::set_running(None);
    }

    /// `repr()` of a global of the script, for tests and diagnostics.
    pub fn global_repr(&self, name: &str) -> Result<String> {
        Python::attach(|py| -> PyResult<String> {
            Ok(self.module.bind(py).getattr(name)?.repr()?.to_string())
        })
        .map_err(|e| py_err(name, e))
    }

    /// Public names of a module of the host's `gremlin` package (`types`, `user_script`,
    /// `clock`, `macro`).
    pub fn gremlin_names(module: &str) -> Result<Vec<String>> {
        start_python(&[])?;
        Python::attach(|py| -> PyResult<Vec<String>> {
            let module = py.import(format!("gremlin.{module}"))?;
            let mut names: Vec<String> = module
                .dict()
                .keys()
                .iter()
                .map(|k| k.to_string())
                .filter(|k| !k.starts_with('_'))
                .collect();
            names.sort();
            Ok(names)
        })
        .map_err(|e| py_err(module, e))
    }

    /// Public member names of a class of the host's `gremlin.<module>`, for tests.
    pub fn gremlin_members(module: &str, class: &str) -> Result<Vec<String>> {
        start_python(&[])?;
        Python::attach(|py| -> PyResult<Vec<String>> {
            let class = py.import(format!("gremlin.{module}"))?.getattr(class)?;
            let mut names: Vec<String> = class
                .dir()?
                .iter()
                .map(|k| k.to_string())
                .filter(|k| !k.starts_with('_'))
                .collect();
            names.sort();
            Ok(names)
        })
        .map_err(|e| py_err(class, e))
    }

    /// The interpreter's `sys.path`, for tests.
    pub fn sys_path() -> Result<Vec<String>> {
        start_python(&[])?;
        Python::attach(|py| -> PyResult<Vec<String>> {
            py.import("sys")?.getattr("path")?.extract()
        })
        .map_err(|e| py_err("sys.path", e))
    }
}

/// The Scripts page's loader (`gremlin_core::script_list::ScriptLoader`): each script file is
/// loaded through [`ScriptHost::load_described`] (the one loader, time limit and all) and the
/// variables it declared are handed over; nothing of the load is kept.
pub struct ScriptDeclarer {
    key_layout: Arc<dyn gremlin_core::keys::KeyLayout + Send + Sync>,
    key_tables: Arc<Mutex<gremlin_core::keys::KeyTables>>,
}

impl ScriptDeclarer {
    /// A loader whose scripts look keys up on `key_layout` through the program's `key_tables`.
    pub fn new(
        key_layout: Arc<dyn gremlin_core::keys::KeyLayout + Send + Sync>,
        key_tables: Arc<Mutex<gremlin_core::keys::KeyTables>>,
    ) -> Self {
        Self {
            key_layout,
            key_tables,
        }
    }
}

impl gremlin_core::script_list::ScriptLoader for ScriptDeclarer {
    fn declare(&self, path: &Path) -> std::result::Result<Vec<Declared>, String> {
        let services = ScriptServices {
            key_layout: Arc::clone(&self.key_layout),
            key_tables: Arc::clone(&self.key_tables),
            ..ScriptServices::default()
        };
        ScriptHost::load_described(path, &[], services)
            .map(|host| host.declared_variables())
            .map_err(|failure| failure.described)
    }
}

/// `sys.path` as it was before the Run put the script folders on it.
static RUN_SAVED_PATH: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// `CodeRunner._setup_user_scripts`' path part (`code_runner.py:814-835`): keeps the
/// `sys.path` from before the Run, then makes it every entry as `normcase(abspath(..))` plus
/// each script folder not already in it. Call once all the scripts are loaded.
pub fn begin_run_paths(folders: &[PathBuf]) -> Result<()> {
    start_python(&[])?;
    let mut saved = lock(&RUN_SAVED_PATH);
    Python::attach(|py| -> PyResult<()> {
        let sys = py.import("sys")?;
        let current: Vec<String> = sys.getattr("path")?.extract()?;
        if saved.is_none() {
            *saved = Some(current.clone());
        }
        let os_path = py.import("os")?.getattr("path")?;
        let norm = |path: &str| -> PyResult<String> {
            let absolute = os_path.getattr("abspath")?.call1((path,))?;
            os_path.getattr("normcase")?.call1((absolute,))?.extract()
        };
        let mut paths = current
            .iter()
            .map(|p| norm(p))
            .collect::<PyResult<Vec<String>>>()?;
        for folder in folders {
            let folder = norm(&folder.to_string_lossy())?;
            if !paths.contains(&folder) {
                paths.push(folder);
            }
        }
        sys.setattr("path", paths)
    })
    .map_err(|e| py_err("sys.path", e))
}

/// `CodeRunner._end_scripts`' path part (`code_runner.py:722-724`): puts `sys.path` back as
/// it was before `begin_run_paths`. Does nothing when no Run set it.
pub fn end_run_paths() -> Result<()> {
    let Some(saved) = lock(&RUN_SAVED_PATH).take() else {
        return Ok(());
    };
    Python::attach(|py| py.import("sys")?.setattr("path", saved)).map_err(|e| py_err("sys.path", e))
}

fn input_info(py: Python<'_>, entry: &InputEntry) -> PyResult<CallbackInfo> {
    let variable = entry.variable.bind(py);
    let source = variables::input_source(variable)?;
    Ok(CallbackInfo {
        variable: variable.getattr("name")?.extract()?,
        kind: source.kind,
        input_type: source.input_type,
        input_id: source.input_id,
        mode: entry.mode.bind(py).getattr("value")?.extract()?,
        device_guid: source.device_guid,
        uid: source.uid,
    })
}

#[cfg(test)]
mod start_tests {
    //! Two callers reaching start-up together. This binary has no other test, so Python is
    //! not started before this one runs.

    use super::*;
    use gremlin_core::sync::Event;

    /// Held by the thread doing start-up: it says it is in, then waits to be let go.
    static GATE: Mutex<Option<Arc<(Event, Event)>>> = Mutex::new(None);

    pub(super) fn pause_in_start_up() {
        let gate = lock(&GATE).clone();
        if let Some(gate) = gate {
            gate.0.set();
            assert!(gate.1.wait_timeout(Duration::from_secs(10)));
        }
    }

    #[test]
    fn a_second_caller_waits_for_start_up_and_then_proceeds() {
        let gate = Arc::new((Event::new(), Event::new()));
        *lock(&GATE) = Some(gate.clone());
        thread::scope(|scope| {
            let first = scope.spawn(|| start_python(&[]));
            assert!(gate.0.wait_timeout(Duration::from_secs(10)));
            // The first caller is inside start-up; the second arrives now.
            let (done, second) = mpsc::channel();
            scope.spawn(move || done.send(start_python(&[])).unwrap());
            assert!(
                second.recv_timeout(Duration::from_millis(300)).is_err(),
                "the second caller must wait for start-up, not return"
            );
            gate.1.set();
            first.join().unwrap().unwrap();
            second
                .recv_timeout(Duration::from_secs(10))
                .expect("the second caller returns once start-up is done")
                .unwrap();
        });
        *lock(&GATE) = None;
        // Start-up ran once and finished: the package is there for both.
        assert!(ScriptHost::gremlin_names("types").is_ok());
    }
}

#[cfg(test)]
mod version_tests {
    #[test]
    fn the_embedded_version_reads_as_python_shows_it() {
        let v = super::python_version();
        let parts: Vec<&str> = v.split('.').collect();
        assert!(parts.len() >= 2 && parts[0] == "3", "{v}");
        assert!(
            parts
                .iter()
                .all(|p| p.chars().next().is_some_and(|c| c.is_ascii_digit())),
            "{v}"
        );
    }
}
