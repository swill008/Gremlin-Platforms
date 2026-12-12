// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-13): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H21 part b: the Python side of the Sensitivity window (`gremlin_ui.set_sensitivity_backend`
//! with `gremlin.ui.rust_install._SensitivityBackend`: `call(handle, name, *args)`). Kept apart
//! from `python.rs`, which holds the other screens' blocks. The model's own calls into
//! Python hold no Rust borrow (the backend is cloned out of its lock first).

use std::sync::{Arc, Mutex};

use pyo3::prelude::*;
use pyo3::IntoPyObjectExt;
use serde_json::Value;

use crate::action_editor_host::PyError;
use crate::python::{json_of_py, py_of_json, with_gil};

/// The Python side of the window: one function by name for a model's `handle`; JSON-like
/// values in and out (NaN and infinities as the texts "nan", "inf", "-inf").
pub trait SensitivityBackend: Send + Sync {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, PyError>;
}

static BACKEND: Mutex<Option<Arc<dyn SensitivityBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn install(backend: Arc<dyn SensitivityBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend; the lock is released before the caller uses it.
pub fn backend() -> Option<Arc<dyn SensitivityBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

struct PySensitivityBackend {
    backend: Py<PyAny>,
}

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

fn err(py: Python<'_>) -> impl Fn(PyErr) -> PyError + '_ {
    move |e: PyErr| PyError {
        class: e
            .get_type(py)
            .name()
            .map_or_else(|_| "Exception".to_owned(), |n| n.to_string()),
        text: e.value(py).to_string(),
    }
}

impl SensitivityBackend for PySensitivityBackend {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        with_gil(|py| {
            let mut items: Vec<Py<PyAny>> = Vec::with_capacity(args.len() + 2);
            items.push(handle.into_py_any(py).map_err(err(py))?);
            items.push(name.into_py_any(py).map_err(err(py))?);
            for arg in &args {
                items.push(py_of_json(py, arg).map_err(err(py))?);
            }
            let tuple = pyo3::types::PyTuple::new(py, items).map_err(err(py))?;
            match self.backend.bind(py).call_method1("call", tuple) {
                Ok(v) => Ok(json_of_py(&v)),
                Err(e) => {
                    if is_guard(py, &e) {
                        panic!("{e}");
                    }
                    Err(err(py)(e))
                }
            }
        })
    }
}

/// Installs the Sensitivity window's Python backend (replaces an earlier one).
#[pyfunction]
fn set_sensitivity_backend(backend: Py<PyAny>) {
    install(Arc::new(PySensitivityBackend { backend }));
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_sensitivity_backend, m)?)?;
    Ok(())
}
