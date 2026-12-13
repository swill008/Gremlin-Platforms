// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-16): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! The hybrid's side of the system tray (01 S63, ...): `rust_install._SystemTrayBackend` as
//! a [`TrayBackend`] and the Python entry points over [`crate::system_tray`]. The Rust
//! program has its own backend (`app/src/tray_host.rs`) and never loads this.
//!
//! Errors go where Python's went: an uncaught one in a Qt callback to `sys.excepthook`; one
//! in the tray window's procedure to pywin32's "Python WNDPROC handler failed" line and
//! `sys.excepthook`.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::system_tray as tray;
use crate::window_plumbing::tray::{self as rules};
use crate::window_plumbing::tray_backend::{BackendError, ErrorContext, Reply, TrayBackend};

fn error_of(py: Python<'_>, e: PyErr) -> BackendError {
    BackendError {
        text: e.value(py).to_string(),
        raw: Some(Box::new(e)),
    }
}

/// The Python error behind `error` (or a RuntimeError of its text).
fn py_err(py: Python<'_>, error: &BackendError) -> PyErr {
    match error
        .raw
        .as_ref()
        .and_then(|raw| raw.downcast_ref::<PyErr>())
    {
        Some(e) => e.clone_ref(py),
        None => pyo3::exceptions::PyRuntimeError::new_err(error.text.clone()),
    }
}

/// `rust_install._SystemTrayBackend` (or a test's fake of it).
struct PyBackend(Py<PyAny>);

impl PyBackend {
    /// Calls `name(*args)`, reading the answer with `read`.
    fn call<R>(
        &self,
        name: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> PyResult<Bound<'py, PyTuple>>,
        read: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<R>,
    ) -> Reply<R> {
        crate::python::with_gil(|py| {
            let result = args(py)
                .and_then(|a| self.0.bind(py).call_method1(name, a))
                .and_then(read);
            result.map_err(|e| error_of(py, e))
        })
    }

    fn none(&self, name: &str) -> Reply {
        self.call(name, |py| Ok(PyTuple::empty(py)), |_| Ok(()))
    }

    fn flag(&self, name: &str) -> Reply<bool> {
        self.call(name, |py| Ok(PyTuple::empty(py)), |v| v.is_truthy())
    }

    fn text(&self, name: &str) -> Reply<String> {
        self.call(name, |py| Ok(PyTuple::empty(py)), |v| v.extract())
    }

    fn with_text(&self, name: &str, text: &str) -> Reply {
        self.call(name, |py| PyTuple::new(py, [text]), |_| Ok(()))
    }

    fn with_address(&self, name: &str, address: u64) -> Reply {
        self.call(name, |py| PyTuple::new(py, [address]), |_| Ok(()))
    }
}

impl TrayBackend for PyBackend {
    fn window_type(&self) -> String {
        self.text("window_type")
            .unwrap_or_else(|_| "PySide6.QtGui.QWindow".to_owned())
    }

    fn icon_paths(&self) -> Reply<(String, String)> {
        self.call("icon_paths", |py| Ok(PyTuple::empty(py)), |v| v.extract())
    }

    fn strerror(&self, code: u32) -> String {
        self.call("strerror", |py| PyTuple::new(py, [code]), |v| v.extract())
            .unwrap_or_default()
    }

    fn win_error(&self, function: &str, code: u32) -> BackendError {
        crate::python::with_gil(|py| {
            match self.0.bind(py).call_method1("win_error", (function, code)) {
                Ok(exc) => BackendError {
                    text: exc.to_string(),
                    raw: Some(Box::new(PyErr::from_value(exc))),
                },
                Err(e) => error_of(py, e),
            }
        })
    }

    fn log(&self, level: &str, text: &str, error: Option<&BackendError>) {
        crate::python::with_gil(|py| {
            let exc = error.map_or_else(
                || py.None().into_bound(py),
                |e| py_err(py, e).value(py).clone().into_any(),
            );
            let _ = self.0.bind(py).call_method1("log", (level, text, exc));
        });
    }

    fn log_raising(&self, level: &str, text: &str) -> Reply {
        self.call(
            "log_raising",
            |py| PyTuple::new(py, [level, text]),
            |_| Ok(()),
        )
    }

    fn note(&self, text: &str) {
        let _ = self.with_text("note", text);
    }

    fn warn(&self, text: &str) {
        let _ = self.with_text("warn", text);
    }

    fn report(&self, error: &BackendError, context: ErrorContext) {
        crate::python::with_gil(|py| {
            let err = py_err(py, error);
            if let ErrorContext::WndProc = context {
                if let Ok(stderr) = py.import("sys").and_then(|s| s.getattr("stderr")) {
                    let _ = stderr.call_method1("write", ("Python WNDPROC handler failed\n",));
                }
            }
            if let Ok(hook) = py.import("sys").and_then(|s| s.getattr("excepthook")) {
                let tb = err
                    .traceback(py)
                    .map_or_else(|| py.None().into_bound(py), Bound::into_any);
                let _ = hook.call1((err.get_type(py), err.value(py), tb));
            }
        });
    }

    fn minimize_to_tray(&self) -> Reply<bool> {
        self.flag("minimize_to_tray")
    }
    fn notice_due(&self) -> Reply<bool> {
        self.flag("notice_due")
    }
    fn notice_shown(&self) -> Reply {
        self.none("notice_shown")
    }
    fn gremlin_active(&self) -> Reply<bool> {
        self.flag("gremlin_active")
    }
    fn toggle_active_state(&self) -> Reply {
        self.none("toggle_active_state")
    }
    fn quit_requested(&self) -> Reply {
        self.none("quit_requested")
    }
    fn enter_tray(&self) -> Reply<bool> {
        self.flag("enter_tray")
    }
    fn leave_tray(&self) -> Reply<bool> {
        self.flag("leave_tray")
    }
    fn save_window(&self) -> Reply {
        self.none("save_window")
    }
    fn release_graphics(&self) -> Reply {
        self.none("release_graphics")
    }
    fn connect_activity(&self, tray: u64) -> Reply {
        self.with_address("connect_activity", tray)
    }
    fn set_tray_reader(&self, tray: u64) -> Reply {
        self.with_address("set_tray_reader", tray)
    }
    fn startup_module(&self) -> Reply {
        self.none("startup_module")
    }
    fn startup_state(&self) -> Reply<String> {
        self.text("startup_state")
    }
    fn startup_set(&self, on: bool) -> Reply<bool> {
        self.call(
            "startup_set",
            |py| PyTuple::new(py, [on]),
            |v| v.is_truthy(),
        )
    }
    fn startup_open(&self) -> Reply<bool> {
        self.flag("startup_open")
    }
    fn ssm_available(&self) -> Reply<bool> {
        self.flag("ssm_available")
    }
    fn ssm_enabled(&self) -> Reply<bool> {
        self.flag("ssm_enabled")
    }
    fn ssm_set(&self, on: bool) -> Reply {
        self.call("ssm_set", |py| PyTuple::new(py, [on]), |_| Ok(()))
    }
    fn ssm_off_now(&self) -> Reply {
        self.none("ssm_off_now")
    }
    fn ssm_trace(&self, text: &str) {
        let _ = self.with_text("ssm_trace", text);
    }
}

// ---- Python entry points ------------------------------------------------------------------

/// A new tray for the QWindow at `window`; `native` makes the real Windows tray icon,
/// without it every tray call is recorded (tests). Raises what its start-up raised.
#[pyfunction]
fn new_system_tray(window: u64, native: bool, backend: Py<PyAny>) -> PyResult<u64> {
    let backend: Arc<dyn TrayBackend> = Arc::new(PyBackend(backend));
    tray::new_system_tray(window, native, backend)
        .map_err(|e| crate::python::with_gil(|py| py_err(py, &e)))
}

#[pyfunction]
fn system_tray_alive(tray: u64) -> bool {
    tray::system_tray_alive(tray)
}

/// `release_resources()`.
#[pyfunction]
fn system_tray_release(tray: u64) {
    tray::system_tray_release(tray);
}

/// A message to the tray window: its answer, None when not the tray's or the window is gone.
#[pyfunction]
fn system_tray_dispatch(tray: u64, message: u32, wparam: u64, lparam: i64) -> Option<i64> {
    tray::system_tray_dispatch(tray, message, wparam, lparam)
}

/// The native filter on a message for `hwnd` (`pos_flags` < 0: no WINDOWPOS); whether it
/// took the message (never).
#[pyfunction]
fn system_tray_filter(tray: u64, hwnd: u64, message: u32, wparam: u64, pos_flags: i64) -> bool {
    tray::system_tray_filter(tray, hwnd, message, wparam, pos_flags)
}

/// Backend.activityChanged.
#[pyfunction]
fn system_tray_activity(tray: u64) {
    tray::system_tray_activity(tray);
}

/// A close of the main window through the tray's event filter: whether it was taken.
#[pyfunction]
fn system_tray_close_event(tray: u64, spontaneous: bool) -> bool {
    tray::system_tray_close_event(tray, spontaneous)
}

#[pyfunction]
fn system_tray_restore(tray: u64, cause: &str) {
    tray::system_tray_restore(tray, cause);
}

#[pyfunction]
fn system_tray_show_balloon(tray: u64, title: &str, text: &str) {
    tray::system_tray_show_balloon(tray, title, text);
}

/// A state value: "trayed", "icon_present", "last_mode", "adopt_queued", "hide_asked",
/// "main_hwnd", "hwnd", "display", "filter_installed"; -1 when unknown or gone.
#[pyfunction]
fn system_tray_get(tray: u64, key: &str) -> i64 {
    tray::system_tray_get(tray, key)
}

/// The recorded tray calls (a tray made without `native`) as JSON.
#[pyfunction]
fn system_tray_calls(tray: u64) -> String {
    tray::system_tray_calls(tray)
}

/// `test.read_tray` (13 S46): the tray's state as JSON.
#[pyfunction]
fn system_tray_read(tray: u64) -> String {
    tray::system_tray_read(tray)
}

/// Tests: a fake knob (see gremlin_ui_st_poke).
#[pyfunction]
fn system_tray_poke(tray: u64, key: &str, value: i64) {
    tray::system_tray_poke(tray, key, value);
}

/// Tests: forget that the display power warning was given.
#[pyfunction]
fn system_tray_reset_display_warned() {
    tray::system_tray_reset_display_warned();
}

/// The tray's numbers and names, for tests and the installer check.
#[pyfunction]
fn system_tray_constants(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("WM_TRAY", rules::WM_TRAY)?;
    d.set_item("QUIT_REQUEST_NAME", rules::QUIT_REQUEST_NAME)?;
    d.set_item("QUIT_REQUEST_HANDLED", rules::QUIT_REQUEST_HANDLED)?;
    d.set_item("ID_SHOW", rules::ID_SHOW)?;
    d.set_item("ID_TOGGLE", rules::ID_TOGGLE)?;
    d.set_item("ID_QUIT", rules::ID_QUIT)?;
    d.set_item("ID_SSM", rules::ID_SSM)?;
    d.set_item("ID_DISPLAYS_OFF", rules::ID_DISPLAYS_OFF)?;
    d.set_item("ID_START_WITH_WINDOWS", rules::ID_START_WITH_WINDOWS)?;
    d.set_item("WM_SHOWWINDOW", rules::WM_SHOWWINDOW)?;
    d.set_item("WM_WINDOWPOSCHANGED", rules::WM_WINDOWPOSCHANGED)?;
    d.set_item("SWP_SHOWWINDOW", rules::SWP_SHOWWINDOW)?;
    d.set_item("WM_POWERBROADCAST", rules::WM_POWERBROADCAST)?;
    d.set_item("PBT_APMSUSPEND", rules::PBT_APMSUSPEND)?;
    d.set_item("PBT_APMRESUMEAUTOMATIC", rules::PBT_APMRESUMEAUTOMATIC)?;
    d.set_item("PBT_POWERSETTINGCHANGE", rules::PBT_POWERSETTINGCHANGE)?;
    d.set_item("ICON_PATHS", (rules::IDLE_ICON, rules::ACTIVE_ICON))?;
    Ok(d)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(new_system_tray, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_alive, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_release, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_dispatch, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_filter, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_activity, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_close_event, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_restore, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_show_balloon, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_get, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_calls, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_read, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_poke, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_reset_display_warned, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_constants, m)?)?;
    Ok(())
}
