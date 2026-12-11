// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin.keyboard`: `Key` (the value of a `KeyboardVariable`) and the lookups
//! `key_from_code` and `key_from_name`. The tables and lookups are `gremlin_core::keys`;
//! the keyboard layout comes from the host's `ScriptServices`.

use gremlin_core::keys::Key as CoreKey;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use gremlin_core::sync::lock;

use crate::services::current;

/// A key as a script sees it.
#[pyclass(module = "gremlin.keyboard", name = "Key")]
pub struct Key {
    #[pyo3(get)]
    name: String,
    #[pyo3(get)]
    scan_code: i64,
    #[pyo3(get)]
    is_extended: bool,
    #[pyo3(get)]
    virtual_code: i64,
    #[pyo3(get, set)]
    lookup_name: Option<String>,
}

#[pymethods]
impl Key {
    #[new]
    pub(crate) fn new(name: String, scan_code: i64, is_extended: bool, virtual_code: i64) -> Self {
        Self {
            name,
            scan_code,
            is_extended,
            virtual_code,
            lookup_name: None,
        }
    }

    fn __str__(&self) -> String {
        self.name.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "Key({:?}, {}, {})",
            self.name, self.scan_code, self.is_extended
        )
    }
}

/// The scan code and extended flag of a key object, when it has them (a name has neither).
pub(crate) fn key_codes(key: &Bound<'_, PyAny>) -> (Option<i64>, bool) {
    let scan = key.getattr("scan_code").and_then(|c| c.extract()).ok();
    let extended = key
        .getattr("is_extended")
        .and_then(|c| c.extract())
        .unwrap_or(false);
    (scan, extended)
}

impl From<&CoreKey> for Key {
    fn from(key: &CoreKey) -> Self {
        Self {
            name: key.name().to_string(),
            scan_code: i64::from(key.scan_code()),
            is_extended: key.is_extended(),
            virtual_code: i64::from(key.virtual_code()),
            lookup_name: Some(key.lookup_name().to_string()),
        }
    }
}

/// `gremlin.keyboard.key_from_code`. Python raises `KeyboardError`; there is no such class
/// in the script's `gremlin` package yet, so a `RuntimeError` with the same message.
#[pyfunction]
pub(crate) fn key_from_code(scan_code: i64, is_extended: bool) -> PyResult<Key> {
    let services = current()?;
    let scan = u32::try_from(scan_code).map_err(|_| {
        PyRuntimeError::new_err(format!(
            "Invalid scan code specified: ({scan_code}, {})",
            if is_extended { "True" } else { "False" }
        ))
    })?;
    let key = lock(&services.key_tables)
        .key_from_code(services.key_layout.as_ref(), scan, is_extended)
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    Ok(Key::from(&key))
}

/// `gremlin.keyboard.key_from_name`.
#[pyfunction]
pub(crate) fn key_from_name(name: &str) -> PyResult<Key> {
    let services = current()?;
    let key = lock(&services.key_tables)
        .key_from_name(services.key_layout.as_ref(), name)
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    Ok(Key::from(&key))
}
