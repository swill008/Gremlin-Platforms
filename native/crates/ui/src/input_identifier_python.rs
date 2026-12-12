// SPDX-License-Identifier: GPL-3.0-only

//! Python's side of `InputIdentifier` (H25 part b): the facts its label and linear index read
//! (`gremlin/ui/input_identifier.py`'s backend object) and the three functions Python calls.

use std::sync::RwLock;

use gremlin_core::event::InputType;
use gremlin_core::references::IdKey;
use pyo3::prelude::*;

use crate::main_window::device::{DeviceFacts, DeviceInfo};
use crate::main_window::PyError;
use crate::python::with_gil;

static BACKEND: RwLock<Option<Py<PyAny>>> = RwLock::new(None);

/// The facts, asked of the installed Python backend.
pub struct Facts;

/// `type(e).__name__` and `str(e)`.
fn error_of(py: Python<'_>, e: &PyErr) -> PyError {
    let class = e
        .get_type(py)
        .name()
        .map_or_else(|_| "Exception".to_owned(), |n| n.to_string());
    let message = e
        .value(py)
        .str()
        .map_or_else(|_| String::new(), |s| s.to_string());
    let mut error = PyError::new(&class, message);
    error.traceback = py.import("traceback").ok().and_then(|module| {
        module
            .call_method1(
                "format_exception",
                (e.get_type(py), e.value(py), e.traceback(py)),
            )
            .and_then(|lines| lines.extract::<Vec<String>>())
            .ok()
            .map(|lines| lines.concat())
    });
    error.source = Some(crate::main_window::Source(std::sync::Arc::new(
        e.clone_ref(py),
    )));
    error
}

/// What PySide did for an exception raised in a Python property getter: `PyErr_Print`, which
/// calls `sys.excepthook` (the program logs it; with none installed it goes to `sys.stderr`).
/// An error that did not come from Python is written to `sys.stderr` as text.
pub fn print_error(error: &PyError) {
    with_gil(|py| {
        let source = error
            .source
            .as_ref()
            .and_then(|s| s.0.downcast_ref::<PyErr>());
        if let Some(e) = source {
            e.clone_ref(py).print(py);
            return;
        }
        let text = error.traceback.clone().unwrap_or_else(|| {
            format!(
                "Traceback (most recent call last):
{}: {}
",
                error.class, error.message
            )
        });
        let written = py
            .import("sys")
            .and_then(|sys| sys.getattr("stderr"))
            .and_then(|stderr| stderr.call_method1("write", (text.as_str(),)));
        if written.is_err() {
            log::error!("{text}");
        }
    });
}

/// Calls `name(args)` on the Python backend object kept in `slot`, turning a raised exception
/// into a [`PyError`].
pub fn call_backend<T>(
    slot: &RwLock<Option<Py<PyAny>>>,
    name: &str,
    args: impl for<'py> pyo3::call::PyCallArgs<'py>,
    extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
) -> Result<T, PyError> {
    with_gil(|py| {
        let guard = slot.read().unwrap_or_else(|e| e.into_inner());
        let Some(backend) = guard.as_ref() else {
            return Err(PyError::new("RuntimeError", "the backend is not installed"));
        };
        backend
            .bind(py)
            .call_method1(name, args)
            .and_then(extract)
            .map_err(|e| error_of(py, &e))
    })
}

impl Facts {
    fn call<T>(
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        extract: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
    ) -> Result<T, PyError> {
        with_gil(|py| {
            let guard = BACKEND.read().unwrap_or_else(|e| e.into_inner());
            let Some(backend) = guard.as_ref() else {
                return Err(PyError::new(
                    "RuntimeError",
                    "the InputIdentifier backend is not installed",
                ));
            };
            backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .map_err(|e| error_of(py, &e))
        })
    }
}

impl DeviceFacts for Facts {
    fn osc_label(&self, input_type: InputType, input_id: i64) -> Result<String, PyError> {
        Self::call("osc_label", (input_type.name(), input_id), |v| v.extract())
    }

    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        Self::call("shown_name", (guid,), |v| v.extract())
    }

    fn input_label(
        &self,
        input_type: InputType,
        input_id: &IdKey,
        guid: &str,
    ) -> Result<String, PyError> {
        let name = input_type.name();
        match input_id {
            IdKey::Key(scan, ext) => {
                Self::call("input_label", (name, (*scan, *ext), guid), |v| v.extract())
            }
            IdKey::Num(n) => Self::call("input_label", (name, *n, guid), |v| v.extract()),
            other => Self::call("input_label", (name, other.to_string(), guid), |v| {
                v.extract()
            }),
        }
    }

    fn device_info(&self, guid: &str) -> Result<DeviceInfo, PyError> {
        Self::call("device_info", (guid,), |v| {
            let (axis_count, button_count, hat_count, axis_indices): (i64, i64, i64, Vec<i64>) =
                v.extract()?;
            Ok(DeviceInfo {
                axis_count,
                button_count,
                hat_count,
                axis_indices,
                ..Default::default()
            })
        })
    }

    fn load_mapping(&self, _guid: &str) -> Result<(), PyError> {
        Ok(())
    }
}

/// Installs the Python backend (`osc_label(type, id)`, `shown_name(guid)`,
/// `input_label(type, id, guid)`, `device_info(guid) -> (axes, buttons, hats, [axis ids])`).
#[pyfunction]
pub fn set_identifier_backend(backend: Py<PyAny>) {
    *BACKEND.write().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// A new `InputIdentifier` as a `QObject*` address, owned by the QObject at `parent` (0:
/// none, and the caller owns it).
#[pyfunction]
pub fn new_identifier(parent: usize) -> usize {
    crate::input_identifier_model::new_address(parent)
}

/// Python's `signal.deviceNamesChanged`: every identifier sends `changed` now.
#[pyfunction]
pub fn identifiers_names_changed() {
    crate::input_identifier_model::names_changed();
}

/// The Python reference to an object Python owns went away: Qt deletes it later. The object
/// must still exist (the wrapper's `destroyed` hook says when it does not).
#[pyfunction]
pub fn delete_later(address: usize) {
    crate::input_identifier_model::delete_object_later(address);
}
