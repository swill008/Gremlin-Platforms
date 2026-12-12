// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-10): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H11: the Python side of the Health window (`gremlin_ui.set_health_backend` and the two
//! entry points the program calls: `health_changed` and `health_notice`). Kept apart from
//! `python.rs`, which holds the other screens' blocks.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use pyo3::prelude::*;
use serde_json::Value;

use crate::health_window::{self as win, HealthBackend, HealthFinding};
use crate::search_window::{EditFailure, UndoOutcome, WindowRow};

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

/// [`HealthBackend`] over one Python object (`rust_install._HealthBackend`).
struct PyHealthBackend {
    backend: Py<PyAny>,
    /// The rows of the snapshot last read: (its number, the rows).
    cache: Mutex<(i64, Vec<Arc<WindowRow>>)>,
}

impl PyHealthBackend {
    /// Calls a method of the Python backend. A raising call is logged and reads as `default`
    /// (the Python model let the exception go to QML, which shows the same: no value).
    fn call<T>(
        &self,
        name: &str,
        default: T,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        crate::python::with_gil(|py| {
            run(self.backend.bind(py))
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!(target: "system", "Health: {name} raised: {}", e.value(py));
                    default
                })
        })
    }

    fn handles(rows: &[Arc<WindowRow>]) -> Vec<i64> {
        rows.iter().map(|r| r.handle).collect()
    }

    /// The reason text of an edit that raised (`None` when it worked).
    fn edit_result(reason: Option<String>) -> Result<(), EditFailure> {
        match reason {
            None => Ok(()),
            Some(text) => Err(Some(text)),
        }
    }
}

impl HealthBackend for PyHealthBackend {
    fn rows(&self) -> Vec<Arc<WindowRow>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let known = cache.0;
        let (number, json): (i64, Option<String>) = self.call(
            "rows",
            (known, None),
            |b| b.call_method1("rows_json", (known,)),
            |v| v.extract(),
        );
        if number == cache.0 {
            return cache.1.clone();
        }
        let rows: Vec<Arc<WindowRow>> = json
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| {
                value.as_array().map(|items| {
                    items
                        .iter()
                        .filter_map(WindowRow::from_json)
                        .map(Arc::new)
                        .collect()
                })
            })
            .unwrap_or_default();
        *cache = (number, rows.clone());
        rows
    }

    fn findings(&self, rows: &[Arc<WindowRow>]) -> Vec<Vec<HealthFinding>> {
        let handles = Self::handles(rows);
        let text: String = self.call(
            "findings",
            "[]".into(),
            |b| b.call_method1("findings_json", (handles,)),
            |v| v.extract(),
        );
        let found: Vec<Vec<HealthFinding>> = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|per_row| {
                per_row
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .map(|f| HealthFinding {
                                check: f["check"].as_str().unwrap_or_default().to_owned(),
                                why: f["why"].as_str().unwrap_or_default().to_owned(),
                                fix: f["fix"].as_str().unwrap_or_default().to_owned(),
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect();
        // One list per row, even when the call came back short.
        let mut out = found;
        out.resize(rows.len(), Vec::new());
        out
    }

    fn counts(&self, rows: &[Arc<WindowRow>]) -> Option<BTreeMap<String, i64>> {
        let handles = Self::handles(rows);
        let text: Option<String> = self.call(
            "counts",
            None,
            |b| b.call_method1("counts_json", (handles,)),
            |v| v.extract(),
        );
        let value: Value = serde_json::from_str(&text?).ok()?;
        Some(
            value
                .as_object()?
                .iter()
                .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                .collect(),
        )
    }

    fn set_clipboard(&self, text: &str) {
        self.call(
            "set_clipboard",
            (),
            |b| b.call_method1("set_clipboard", (text,)),
            |_| Ok(()),
        );
    }

    fn device_name(&self, guid: &str) -> Option<String> {
        self.call(
            "device_name",
            None,
            |b| b.call_method1("device_name", (guid,)),
            |v| v.extract(),
        )
    }

    fn describe(&self, row: &WindowRow) -> String {
        let handle = row.handle;
        self.call(
            "describe",
            String::new(),
            |b| b.call_method1("describe", (handle,)),
            |v| v.extract(),
        )
    }

    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure> {
        let handle = row.handle;
        Self::edit_result(self.call(
            "remove_binding",
            Some(String::new()),
            |b| b.call_method1("remove_binding", (handle,)),
            |v| v.extract(),
        ))
    }

    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure> {
        let handle = row.handle;
        Self::edit_result(self.call(
            "change_vjoy_target",
            Some(String::new()),
            |b| b.call_method1("change_vjoy_target", (handle, vjoy_id, kind, control)),
            |v| v.extract(),
        ))
    }

    fn finish_edits(&self) {
        self.call(
            "finish_edits",
            (),
            |b| b.call_method0("finish_edits"),
            |_| Ok(()),
        );
    }

    fn can_undo(&self) -> bool {
        self.call(
            "can_undo",
            false,
            |b| b.call_method0("can_undo"),
            |v| v.extract(),
        )
    }

    fn undo(&self) -> UndoOutcome {
        let (kind, text): (String, String) = self.call(
            "undo",
            ("refused".into(), String::new()),
            |b| b.call_method0("undo"),
            |v| v.extract(),
        );
        match kind.as_str() {
            "done" => UndoOutcome::Done,
            "nothing" => UndoOutcome::Nothing { ended: false },
            "ended" => UndoOutcome::Nothing { ended: true },
            _ => UndoOutcome::Refused(Some(text)),
        }
    }

    fn rebuild_open(&self) {
        self.call(
            "rebuild_open",
            (),
            |b| b.call_method0("rebuild_open"),
            |_| Ok(()),
        );
    }

    fn follow(&self) {
        self.call("follow", (), |b| b.call_method0("follow"), |_| Ok(()));
    }

    fn unfollow(&self) {
        self.call("unfollow", (), |b| b.call_method0("unfollow"), |_| Ok(()));
    }
}

/// Installs the Python side of the Health window (01 S197): one object with the methods
/// `rows_json(known) -> (snapshot number, json | None)` (None when the number is `known`),
/// `findings_json(handles) -> json` (a list of `{check, why, fix}` per row),
/// `counts_json(handles) -> json | None`, `set_clipboard(text)`,
/// `device_name(guid) -> str | None`, `describe(handle) -> str`,
/// `remove_binding(handle) -> str | None` and
/// `change_vjoy_target(handle, vjoy, kind, control) -> str | None` (None: done, else the
/// reason, "" for none), `finish_edits()`, `can_undo() -> bool`,
/// `undo() -> (done | nothing | ended | refused, reason)`, `rebuild_open()`, `follow()` and
/// `unfollow()`. Replaces an earlier one.
#[pyfunction]
fn set_health_backend(backend: Py<PyAny>) {
    win::set_backend(Arc::new(PyHealthBackend {
        backend,
        cache: Mutex::new((-1, Vec::new())),
    }));
}

/// Health's results changed (`gremlin.health` listener; any thread).
#[pyfunction]
fn health_changed() {
    crate::health_model::health_changed();
}

/// A profile, binding, action or mode notice (`signal.profileChanged`, ...).
#[pyfunction]
fn health_notice() {
    crate::health_model::notice();
}

/// Adds the Health functions to the `gremlin_ui` module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_health_backend, m)?)?;
    m.add_function(wrap_pyfunction!(health_changed, m)?)?;
    m.add_function(wrap_pyfunction!(health_notice, m)?)?;
    Ok(())
}
