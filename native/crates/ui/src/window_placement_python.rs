// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-15): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H25: the Python side of `WindowPlacement` (`gremlin_ui.set_window_placement_backend`). Kept
//! apart from `python.rs`, which holds the other screens' blocks.

use std::sync::Arc;

use pyo3::prelude::*;

use crate::window_placement::{set_backend, PlacementBackend};

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

/// Installs the Python side of `WindowPlacement`: one object with the methods `ensure()`,
/// `value(key)` (the setting as `json.dumps` text), `set(key, json_text)` and
/// `main_window_address()` (`gremlin.ui.rust_install._PlacementBackend`). Replaces an earlier one.
#[pyfunction]
fn set_window_placement_backend(backend: Py<PyAny>) {
    set_backend(Arc::new(PyPlacementBackend { backend }));
}

struct PyPlacementBackend {
    backend: Py<PyAny>,
}

impl PyPlacementBackend {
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
                    log::error!(target: "system", "WindowPlacement: {name} raised: {}", e.value(py));
                    default
                })
        })
    }
}

impl PlacementBackend for PyPlacementBackend {
    fn ensure(&self) {
        self.call("ensure", (), (), |_| Ok(()));
    }

    fn value(&self, key: &str) -> String {
        self.call("value", (key,), "null".to_string(), |v| v.extract())
    }

    fn set(&self, key: &str, json_text: &str) {
        self.call("set", (key, json_text), (), |_| Ok(()));
    }

    fn main_window_address(&self) -> usize {
        self.call("main_window_address", (), 0, |v| v.extract())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_window_placement_backend, m)?)?;
    Ok(())
}
