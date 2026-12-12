// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-14): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H25: the Python side of `Tools` (`gremlin_ui.set_tools_backend`). Kept apart from
//! `python.rs`, which holds the other screens' blocks.

use std::sync::Arc;

use pyo3::prelude::*;

use crate::tools_window::{set_backend, ToolsBackend};

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

/// Installs the Python side of `Tools`: one object with the methods `profile_open()`,
/// `run_mapper(mode, sources, dests, overwrite, repeat, claim_outputs, toolbar_mode)`,
/// `emit_changed()`, `remember_overwrite()`, `set_overwrite_used(overwrite)` and
/// `overwrite_used()` (`gremlin.ui.rust_install._ToolsBackend`). Replaces an earlier one.
#[pyfunction]
fn set_tools_backend(backend: Py<PyAny>) {
    set_backend(Arc::new(PyToolsBackend { backend }));
}

struct PyToolsBackend {
    backend: Py<PyAny>,
}

impl PyToolsBackend {
    /// A call; a raising one is logged and reads as `default` (the Python slot let it go to QML).
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        crate::python::with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!(target: "system", "Tools: {name} raised: {}", e.value(py));
                    default
                })
        })
    }
}

impl ToolsBackend for PyToolsBackend {
    fn profile_open(&self) -> bool {
        self.call("profile_open", (), false, |v| v.extract())
    }

    fn run_mapper(
        &self,
        mode: &str,
        sources: &[String],
        dests: &[String],
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: &str,
    ) -> Result<String, String> {
        crate::python::with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(
                    "run_mapper",
                    (
                        mode,
                        sources.to_vec(),
                        dests.to_vec(),
                        overwrite,
                        repeat,
                        claim_outputs,
                        toolbar_mode,
                    ),
                )
                .and_then(|v| v.extract::<String>())
                .map_err(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    let kind = e
                        .get_type(py)
                        .name()
                        .map_or_else(|_| "Exception".to_string(), |n| n.to_string());
                    format!("{kind}: {}", e.value(py))
                })
        })
    }

    fn emit_changed(&self) {
        self.call("emit_changed", (), (), |_| Ok(()));
    }

    fn remember_overwrite(&self) -> bool {
        self.call("remember_overwrite", (), false, |v| v.extract())
    }

    fn set_overwrite_used(&self, overwrite: bool) {
        self.call("set_overwrite_used", (overwrite,), (), |_| Ok(()));
    }

    fn overwrite_used(&self) -> bool {
        self.call("overwrite_used", (), false, |v| v.extract())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_tools_backend, m)?)?;
    Ok(())
}
