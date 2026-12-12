// SPDX-License-Identifier: GPL-3.0-only

//! H24 part b: the Python side of the action editor models: `gremlin_ui.
//! set_action_editor_backend(backend)` (`rust_action_editors.Backend`: `call(handle, name,
//! *args)`) and `gremlin_ui.new_action_editor(tag, handle, parent) -> address`. Kept apart
//! from `python.rs`, which holds the other screens' blocks.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::IntoPyObjectExt;
use serde_json::Value;

use crate::action_editor_host::{self as host, EditorBackend, Handle, PyError};
use crate::python::{json_of_py, py_of_json, with_gil};

/// [`EditorBackend`] over one Python object. Every call takes the GIL through the shared
/// `with_gil` (a call can arrive from Qt with pyo3 attached and no GIL) and holds no Rust
/// lock while Python runs.
struct PyEditorBackend {
    backend: Py<PyAny>,
}

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

impl EditorBackend for PyEditorBackend {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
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

fn err(py: Python<'_>) -> impl Fn(PyErr) -> PyError + '_ {
    move |e: PyErr| PyError {
        class: e
            .get_type(py)
            .name()
            .map_or_else(|_| "Exception".to_owned(), |n| n.to_string()),
        text: e.value(py).to_string(),
    }
}

/// Installs the editors' Python backend (replaces an earlier one).
#[pyfunction]
fn set_action_editor_backend(backend: Py<PyAny>) {
    host::install(Arc::new(PyEditorBackend { backend }));
}

/// A new Rust editor model for the action `tag` with backend record `handle`, a child of the
/// `QObject` at `parent`; its address (0: the tag has no Rust editor).
#[pyfunction]
fn new_action_editor(tag: &str, handle: u64, parent: usize) -> usize {
    crate::action_editor_models::new_editor(tag, handle, parent)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_action_editor_backend, m)?)?;
    m.add_function(wrap_pyfunction!(new_action_editor, m)?)?;
    Ok(())
}
