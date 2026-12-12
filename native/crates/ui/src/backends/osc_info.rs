// SPDX-License-Identifier: GPL-3.0-only

//! The OSC Add window's Listening text, Rust backend (J2-W2A; 09 S96): [`InfoBackend`] over
//! OSC's file owner. Python: `rust_install._OscInfoBackend.settings` read `read_server()`
//! and `read_targets()` from `gremlin.osc_device_file`.

use std::sync::Arc;

use gremlin_core::owners::{Doc, OscFilesOwner};
use serde_json::Value;

use crate::osc_monitor_window::{InfoBackend, Settings};
use crate::py_value::py_str;

/// OSC's file, as the Add window reads it.
pub struct RustOscInfoBackend {
    files: Arc<dyn OscFilesOwner>,
}

impl RustOscInfoBackend {
    pub fn new(files: Arc<dyn OscFilesOwner>) -> Self {
        Self { files }
    }

    /// The settings, or why they could not be read.
    fn read(&self) -> Result<Settings, String> {
        let server = self.files.read_server().map_err(|e| e.to_string())?;
        let targets = self.files.read_targets().map_err(|e| e.to_string())?;
        let get = |key: &str| server.get(key);
        Ok(Settings {
            // `str(server.get("host") or "")`
            host: get("host")
                .filter(|v| truthy(v))
                .map(py_str)
                .unwrap_or_default(),
            enabled: get("enabled").is_some_and(truthy),
            // `str(server.get("port"))`
            port: get("port").map_or_else(|| "None".to_owned(), py_str),
            output_enabled: get("output_enabled").is_some_and(truthy),
            targets: targets.iter().map(target_text).collect::<Result<_, _>>()?,
        })
    }
}

/// `bool(value)` of a JSON value as Python sees it.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `f"{t['name']} {t['host']}:{t['port']}"`; a missing key is Python's `KeyError`.
fn target_text(target: &Doc) -> Result<String, String> {
    let part = |key: &str| {
        target
            .get(key)
            .map(py_str)
            .ok_or_else(|| format!("KeyError: '{key}'"))
    };
    Ok(format!(
        "{} {}:{}",
        part("name")?,
        part("host")?,
        part("port")?
    ))
}

impl InfoBackend for RustOscInfoBackend {
    fn settings(&self) -> Settings {
        self.read().unwrap_or_else(|why| {
            // RUST-H8-SLOT-RAISE: the slot ends and reads as nothing, as before.
            log::error!("OscSettingsInfo.summary raised: {why}");
            Settings::from_json("{}")
        })
    }
}

/// Installs the backend over `files` (replaces an earlier one).
#[cfg(feature = "qt_base")]
pub fn install(files: Arc<dyn OscFilesOwner>) {
    crate::osc_monitor_window::set_info_backend(Arc::new(RustOscInfoBackend::new(files)));
}

#[cfg(test)]
mod tests;
