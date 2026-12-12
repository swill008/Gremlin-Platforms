// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-12): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H10: the Python side of the Search window (`gremlin_ui.set_search_backend` and the four
//! entry points the program calls: `search_index_changed`, `search_notice`, `search_listened`,
//! `search_osc`). Kept apart from `python.rs`, which holds the other screens' blocks.

use std::sync::{Arc, Mutex};

use gremlin_core::search_query::Labels;
use pyo3::prelude::*;
use serde_json::Value;

use crate::search_window::{
    self as win, EditFailure, Heard, IndexStatus, SearchBackend, UndoOutcome, WindowRow,
};

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

/// Calls a method of the Python backend. A raising call is logged and reads as `default`
/// (the Python model let the exception go to QML, which shows the same: no value).
fn call<T>(
    backend: &Py<PyAny>,
    name: &str,
    default: T,
    run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
    extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
) -> T {
    crate::python::with_gil(|py| {
        run(backend.bind(py)).and_then(extract).unwrap_or_else(|e| {
            if is_guard(py, &e) {
                panic!("{}", e.value(py));
            }
            log::error!(target: "system", "Search: {name} raised: {}", e.value(py));
            default
        })
    })
}

/// The program's names for controls and devices, from the Python object.
struct PyLabels {
    backend: Py<PyAny>,
}

impl Labels for PyLabels {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        let id = input_id.to_string();
        call(
            &self.backend,
            "input_label",
            None,
            |b| b.call_method1("input_label", (input_type, id)),
            |v| v.extract(),
        )
    }

    fn device_name(&self, guid: &Value) -> Option<String> {
        let guid = match guid {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        call(
            &self.backend,
            "device_label",
            None,
            |b| b.call_method1("device_label", (guid,)),
            |v| v.extract(),
        )
    }
}

/// [`SearchBackend`] over one Python object (`rust_install._SearchBackend`).
struct PySearchBackend {
    backend: Py<PyAny>,
    labels: PyLabels,
    /// The rows of the snapshot last read: (its number, the rows).
    cache: Mutex<(i64, Vec<Arc<WindowRow>>)>,
}

impl PySearchBackend {
    fn call<T>(
        &self,
        name: &str,
        default: T,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        call(&self.backend, name, default, run, extract)
    }

    /// The reason text of an edit that raised (`None` when it worked).
    fn edit_result(reason: Option<String>) -> Result<(), EditFailure> {
        match reason {
            None => Ok(()),
            Some(text) => Err(Some(text)),
        }
    }
}

impl SearchBackend for PySearchBackend {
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

    fn status(&self) -> Option<IndexStatus> {
        let text: Option<String> = self.call(
            "status",
            None,
            |b| b.call_method0("status_json"),
            |v| v.extract(),
        );
        let value: Value = serde_json::from_str(&text?).ok()?;
        Some(IndexStatus {
            state: value["state"].as_str()?.to_owned(),
            done: value["done"].as_i64().unwrap_or(0),
            total: value["total"].as_i64().unwrap_or(0),
            unreadable: value["unreadable"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|p| {
                            (
                                p[0].as_str().unwrap_or_default().to_owned(),
                                p[1].as_str().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    fn labels(&self) -> &dyn Labels {
        &self.labels
    }

    fn load_state(&self) -> Value {
        let text: String = self.call(
            "load_state",
            "{}".into(),
            |b| b.call_method0("load_state"),
            |v| v.extract(),
        );
        serde_json::from_str(&text).unwrap_or_else(|_| Value::Object(Default::default()))
    }

    fn save_state(&self, state: &Value) {
        let text = state.to_string();
        self.call(
            "save_state",
            (),
            |b| b.call_method1("save_state", (text,)),
            |_| Ok(()),
        );
    }

    fn set_clipboard(&self, text: &str) {
        self.call(
            "set_clipboard",
            (),
            |b| b.call_method1("set_clipboard", (text,)),
            |_| Ok(()),
        );
    }

    fn plugged(&self, row: &WindowRow) -> bool {
        let (guid, name) = (row.device_guid.clone(), row.device_name.clone());
        self.call(
            "plugged",
            false,
            |b| b.call_method1("plugged", (guid, name)),
            |v| v.extract(),
        )
    }

    fn device_name(&self, guid: &str) -> Option<String> {
        self.call(
            "device_name",
            None,
            |b| b.call_method1("device_name", (guid,)),
            |v| v.extract(),
        )
    }

    fn parent_modes(&self, mode: &str) -> Vec<String> {
        self.call(
            "parent_modes",
            Vec::new(),
            |b| b.call_method1("parent_modes", (mode,)),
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

    fn listen_start(&self) -> bool {
        self.call(
            "listen_start",
            false,
            |b| b.call_method0("listen_start"),
            |v| v.extract(),
        )
    }

    fn listen_stop(&self, unhook_osc: bool) {
        self.call(
            "listen_stop",
            (),
            |b| b.call_method1("listen_stop", (unhook_osc,)),
            |_| Ok(()),
        );
    }
}

/// Installs the Python side of the Search window (01 S157-S170, S195): one object with the
/// methods `rows_json(known) -> (snapshot number, json | None)` (None when the number is `known`), `status_json() -> json | None`,
/// `input_label(type, id json) -> str`, `device_label(guid) -> str`, `load_state() -> json`,
/// `save_state(json)`, `set_clipboard(text)`, `plugged(guid, name) -> bool`,
/// `device_name(guid) -> str | None`, `parent_modes(mode) -> list[str]`,
/// `describe(handle) -> str`, `remove_binding(handle) -> str | None` and
/// `change_vjoy_target(handle, vjoy, kind, control) -> str | None` (None: done, else the
/// reason, "" for none), `can_undo() -> bool`, `undo() -> (done | nothing | ended | refused,
/// reason)`, `rebuild_open()`, `follow()`, `listen_start() -> bool` and
/// `listen_stop(unhook_osc)`. Replaces an earlier one.
#[pyfunction]
fn set_search_backend(py: Python<'_>, backend: Py<PyAny>) {
    let labels = PyLabels {
        backend: backend.clone_ref(py),
    };
    win::set_backend(Arc::new(PySearchBackend {
        backend,
        labels,
        cache: Mutex::new((-1, Vec::new())),
    }));
}

/// The index changed (`SearchIndex` listener; any thread).
#[pyfunction]
fn search_index_changed() {
    crate::search_model::index_changed();
}

/// A profile, binding, action or mode notice (`signal.profileChanged`, ...).
#[pyfunction]
fn search_notice() {
    crate::search_model::notice();
}

/// The input listener ended: `(is key, shown input, device label)` of each input heard
/// (empty: cancelled).
#[pyfunction]
fn search_listened(inputs: Vec<(bool, String, String)>) {
    crate::search_model::listened(
        inputs
            .into_iter()
            .map(|(is_key, label, device)| Heard {
                is_key,
                label,
                device,
            })
            .collect(),
    );
}

/// An OSC message came in while Listen waited.
#[pyfunction]
fn search_osc(address: String) {
    crate::search_model::osc(address);
}

/// Adds the Search functions to the `gremlin_ui` module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_search_backend, m)?)?;
    m.add_function(wrap_pyfunction!(search_index_changed, m)?)?;
    m.add_function(wrap_pyfunction!(search_notice, m)?)?;
    m.add_function(wrap_pyfunction!(search_listened, m)?)?;
    m.add_function(wrap_pyfunction!(search_osc, m)?)?;
    Ok(())
}
