// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-50): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-D1: what the facades of `device_forget`, `device_aliases` and `pairing` share
//! (D-RUST-J-HANDOVER): calling a method of the module's hooks object, the failure rules
//! (an exception a hook raises is kept and raised from the facade function that was running,
//! as the Python code let it go up; a failure the owner handled is dropped), and the burst
//! notice's event loop over Qt ([`QtTurns`]). The owners hold no lock while a hook runs.

use std::sync::{Arc, Mutex};

use gremlin_core::burst::{Job, Turns};
use gremlin_core::error::{ErrorText, GremlinError, Result as CoreResult};
use gremlin_core::notices::MainThread;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::py_bridge::{PyHooks, Raised};
use crate::main_thread_qt::{next_turn, QtMainThread};

/// A call on the hooks object whose answer the owner needs: a hook that raised gives an
/// error (the exception itself is kept for the facade function to raise).
pub(crate) fn failed() -> GremlinError {
    // UNLOGGED: stands for the exception the hook raised, which logged itself when made in Python.
    GremlinError::Gremlin(ErrorText::unlogged("a hook raised"))
}

/// Builds a call's arguments: `args!(py; a, b)`.
macro_rules! args {
    ($py:expr; $($a:expr),* $(,)?) => {
        {
            let items: Vec<pyo3::Bound<'_, pyo3::PyAny>> =
                vec![$(pyo3::IntoPyObjectExt::into_bound_py_any($a, $py)?),*];
            pyo3::types::PyTuple::new($py, items)
        }
    };
}
pub(crate) use args;

/// Calls `name` on the hooks; the answer read by `read`.
pub(crate) fn call<T>(
    hooks: &PyHooks,
    name: &str,
    args: impl for<'py> FnOnce(Python<'py>) -> PyResult<Bound<'py, PyTuple>>,
    read: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
) -> CoreResult<T> {
    hooks.call(name, args, read).ok_or_else(failed)
}

/// A call with no arguments.
pub(crate) fn call0<T>(
    hooks: &PyHooks,
    name: &str,
    read: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T>,
) -> CoreResult<T> {
    call(
        hooks,
        name,
        |py| PyTuple::new(py, Vec::<Py<PyAny>>::new()),
        read,
    )
}

/// Drops what the hooks raised (the owner handled the failure, as Python's `except` did).
pub(crate) fn handled(raised: &Raised) {
    raised
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
}

/// Raises what a hook raised during the call that just ended, else the owner's error.
pub(crate) fn finish<T>(raised: &Raised, result: CoreResult<T>) -> PyResult<T> {
    let held = raised
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    match (result, held) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(PyRuntimeError::new_err(e.to_string())),
    }
}

/// Makes the hooks object of a facade class.
pub(crate) fn new_hooks(hooks: Py<PyAny>) -> (Arc<PyHooks>, Raised) {
    let raised: Raised = Arc::new(Mutex::new(None));
    (
        Arc::new(PyHooks {
            hooks,
            raised: Arc::clone(&raised),
        }),
        raised,
    )
}

/// The burst notice's event loop over Qt: `has_app` asks the module's `has_app()` hook (the
/// test seam `_app_instance`), the rest is Qt (`main_thread_qt`).
pub(crate) struct QtTurns {
    pub(crate) hooks: Arc<PyHooks>,
}

impl Turns for QtTurns {
    fn has_app(&self) -> bool {
        self.hooks
            .call(
                "has_app",
                |py| PyTuple::new(py, Vec::<Py<PyAny>>::new()),
                |r| r.is_truthy(),
            )
            .unwrap_or(false)
    }

    fn is_main(&self) -> bool {
        QtMainThread.is_main()
    }

    fn next_turn(&self, job: Job) {
        next_turn(job);
    }

    fn to_main(&self, job: Job) {
        QtMainThread.post(job);
    }
}

/// A panic in an owner is a `RuntimeError`, never an unwind into Python.
pub(crate) fn guarded<T>(what: &str, body: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).unwrap_or_else(|_| {
        Err(PyRuntimeError::new_err(format!(
            "{what}: an internal error (panic)"
        )))
    })
}
