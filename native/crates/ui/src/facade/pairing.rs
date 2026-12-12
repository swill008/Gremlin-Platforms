// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-50): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-D1: `gremlin.pairing` over `core::pairing` (D-RUST-J-HANDOVER). The Python module keeps
//! its public names. The rules are functions over one hooks object per call:
//! `items(guid)` (JSON `[[input type value or null, input id or null], ...]`, the open
//! profile's inputs of the device), `item_refs(index)` (JSON `[[role, own, tag, target,
//! labelled], ...]`), `vjoy_guid(id)`, `init_device_name(uid)`, `internal_name(uid)` (None
//! when not a built-in), `shown_name(uid)`, `vjoy_module_name(id)`, `vjoy_claim(id)` (JSON
//! text) and `gremlin_error(text)`. The "bindings changed" notice is the class
//! `RustPairing(hooks)` (hooks: `has_app()`), which sends through the Rust notice hub, to
//! Python's `signal` by the bridge.

use std::sync::Arc;

use gremlin_core::dest_text::DestFacts;
use gremlin_core::error::Result as CoreResult;
use gremlin_core::notices::NoticeHub;
use gremlin_core::pairing::{self, ItemRow, Pairing, PairingPort, RefRow};
use gremlin_core::pyjson;
use pyo3::prelude::*;
use serde_json::{json, Value as Json};

use super::hooks::{args, call, finish, guarded, handled, new_hooks, QtTurns};
use super::notices::hub;
use super::py_bridge::{json_text, PyHooks, Raised};

struct PyPairing {
    hooks: Arc<PyHooks>,
}

fn parse_json(text: &str) -> PyResult<Json> {
    pyjson::parse(text).map_err(pyo3::exceptions::PyValueError::new_err)
}

fn ref_rows(value: &Json) -> Vec<RefRow> {
    value
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|row| RefRow {
            role: row[0].as_str().unwrap_or_default().to_owned(),
            own: row[1].as_bool().unwrap_or(false),
            action_tag: row[2].as_str().unwrap_or_default().to_owned(),
            target: row[3].as_array().cloned().unwrap_or_default(),
            xbox_labelled: row[4].as_bool().unwrap_or(false),
        })
        .collect()
}

impl DestFacts for PyPairing {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        call(
            &self.hooks,
            "vjoy_module_name",
            |py| args!(py; vjoy_id),
            |r| r.extract(),
        )
        .unwrap_or_default()
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        call(
            &self.hooks,
            "vjoy_claim",
            |py| args!(py; vjoy_id),
            |r| parse_json(&r.extract::<String>()?),
        )
        .unwrap_or_else(|_| json!({}))
    }

    fn gremlin_error(&self, text: &str) {
        let _ = call(
            &self.hooks,
            "gremlin_error",
            |py| args!(py; text),
            |_| Ok(()),
        );
    }
}

impl PairingPort for PyPairing {
    fn items(&self, guid: &str) -> CoreResult<Vec<ItemRow>> {
        call(
            &self.hooks,
            "items",
            |py| args!(py; guid),
            |r| {
                let rows = parse_json(&r.extract::<String>()?)?;
                Ok(rows
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|row| ItemRow {
                        input_type: row[0].as_i64(),
                        input_id: row[1].clone(),
                    })
                    .collect())
            },
        )
    }

    fn item_refs(&self, index: usize) -> CoreResult<Vec<RefRow>> {
        call(
            &self.hooks,
            "item_refs",
            |py| args!(py; index),
            |r| Ok(ref_rows(&parse_json(&r.extract::<String>()?)?)),
        )
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        call(
            &self.hooks,
            "vjoy_guid",
            |py| args!(py; vjoy_id),
            |r| r.extract(),
        )
        .unwrap_or_default()
    }

    fn init_device_name(&self, uid: &str) -> CoreResult<String> {
        call(
            &self.hooks,
            "init_device_name",
            |py| args!(py; uid),
            |r| r.extract(),
        )
    }

    fn internal_name(&self, uid: &str) -> Option<String> {
        call(
            &self.hooks,
            "internal_name",
            |py| args!(py; uid),
            |r| r.extract::<Option<String>>(),
        )
        .ok()
        .flatten()
    }

    fn shown_name(&self, uid: &str) -> CoreResult<String> {
        call(
            &self.hooks,
            "shown_name",
            |py| args!(py; uid),
            |r| r.extract(),
        )
    }

    fn handled(&self) {
        handled(&self.hooks.raised);
    }

    fn failed(&self) -> bool {
        self.hooks
            .raised
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }
}

fn port_of(hooks: Py<PyAny>) -> (PyPairing, Raised) {
    let (hooks, raised) = new_hooks(hooks);
    (PyPairing { hooks }, raised)
}

/// `_mapped_rows(guid, input type)` as JSON text (a list of the row dicts).
#[pyfunction]
fn pairing_mapped_rows(hooks: Py<PyAny>, guid: &str, input_type: i64) -> PyResult<String> {
    guarded("pairing", || {
        let (port, raised) = port_of(hooks);
        let rows = pairing::mapped_rows(&port, guid, input_type).map(|rows| {
            Json::Array(
                rows.into_iter()
                    .map(|r| {
                        json!({
                            "identifier": r.identifier,
                            "label": r.label,
                            "vjoyId": r.vjoy_id,
                            "vjoyInput": r.vjoy_input,
                            "vjoyLabel": r.vjoy_label,
                            "vjoyGuid": r.vjoy_guid,
                        })
                    })
                    .collect(),
            )
        });
        finish(&raised, rows.map(|v| json_text(&v)))
    })
}

#[pyfunction]
fn pairing_device_label(hooks: Py<PyAny>, guid: &str) -> PyResult<String> {
    guarded("pairing", || {
        let (port, raised) = port_of(hooks);
        finish(&raised, Ok(pairing::device_label(&port, guid)))
    })
}

#[pyfunction]
fn pairing_device_name(hooks: Py<PyAny>, guid: &str) -> PyResult<String> {
    guarded("pairing", || {
        let (port, raised) = port_of(hooks);
        finish(&raised, Ok(pairing::device_name(&port, guid)))
    })
}

/// `_labels_of(refs)`: `refs` is JSON `[[role, own, tag, target, labelled], ...]`.
#[pyfunction]
fn pairing_labels_of(hooks: Py<PyAny>, refs: &str) -> PyResult<Vec<String>> {
    guarded("pairing", || {
        let (port, raised) = port_of(hooks);
        let rows = ref_rows(&parse_json(refs)?);
        finish(&raised, pairing::labels_of(&port, &rows))
    })
}

/// `_maps_of(refs)` as JSON text `[[id, input type or null, control], ...]`; a bad input type
/// raises `ValueError`.
#[pyfunction]
fn pairing_maps_of(refs: &str) -> PyResult<String> {
    guarded("pairing", || {
        let rows = ref_rows(&parse_json(refs)?);
        match pairing::maps_of(&rows) {
            Ok(maps) => Ok(json_text(&Json::Array(
                maps.into_iter()
                    .map(|(id, t, c)| json!([id, t, c]))
                    .collect(),
            ))),
            Err(raise) => Err(pyo3::exceptions::PyValueError::new_err(raise.text)),
        }
    })
}

/// `map_refs(refs)`: the indices of the sends of Map actions themselves.
#[pyfunction]
fn pairing_map_refs(refs: &str) -> PyResult<Vec<usize>> {
    guarded("pairing", || {
        Ok(pairing::map_refs(&ref_rows(&parse_json(refs)?)))
    })
}

/// The "bindings changed" notice.
#[pyclass(name = "RustPairing", module = "gremlin_ui")]
pub struct RustPairing {
    owner: Pairing,
    raised: Raised,
}

#[pymethods]
impl RustPairing {
    /// The notice over the module's hooks (`has_app()`).
    #[new]
    fn new(hooks: Py<PyAny>) -> Self {
        let (hooks, raised) = new_hooks(hooks);
        let hub: Arc<dyn NoticeHub> = hub();
        Self {
            owner: Pairing::new(hub, Arc::new(QtTurns { hooks })),
            raised,
        }
    }

    /// `watch_bindings()`: true when the notice has started.
    fn watch(&self) -> PyResult<bool> {
        guarded("pairing", || {
            finish(&self.raised, self.owner.watch_bindings())
        })
    }

    fn notify(&self) -> PyResult<()> {
        guarded("pairing", || {
            finish(&self.raised, self.owner.notify_bindings())
        })
    }
}

/// The facade's names in the `gremlin_ui` module (one line in `python.rs`).
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustPairing>()?;
    m.add_function(wrap_pyfunction!(pairing_mapped_rows, m)?)?;
    m.add_function(wrap_pyfunction!(pairing_device_label, m)?)?;
    m.add_function(wrap_pyfunction!(pairing_device_name, m)?)?;
    m.add_function(wrap_pyfunction!(pairing_labels_of, m)?)?;
    m.add_function(wrap_pyfunction!(pairing_maps_of, m)?)?;
    m.add_function(wrap_pyfunction!(pairing_map_refs, m)?)?;
    Ok(())
}
