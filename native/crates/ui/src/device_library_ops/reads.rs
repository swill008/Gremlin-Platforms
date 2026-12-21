// SPDX-License-Identifier: GPL-3.0-only

//! The reads the Library's list rules make, answered by the owners ([`Backend`]).

use serde_json::{json, Value};

use super::backend::Backend;
use crate::device_library_window::{py_str, truthy, Reads};

/// The reads the list rules make ([`Reads`]), through the backend.
pub struct BackendReads<'a>(pub &'a dyn Backend);

impl Reads for BackendReads<'_> {
    fn search(&mut self, text: &str) -> Option<Vec<String>> {
        match self.0.call("search", vec![json!(text)]) {
            Ok(Value::Array(keys)) => Some(keys.iter().map(py_str).collect()),
            Ok(Value::Object(keys)) => Some(keys.keys().cloned().collect()),
            Ok(Value::String(t)) => Some(t.chars().map(String::from).collect()),
            Ok(_) => {
                log::error!(target: "system", "Device Library: search failed");
                None
            }
            Err(f) => {
                f.log("Device Library: search failed");
                None
            }
        }
    }

    fn inputs(&mut self, key: &str) -> Option<Value> {
        match self.0.call("inputs", vec![json!(key)]) {
            Ok(v) => Some(v),
            Err(f) => {
                f.log("Device Library: inputs not read");
                None
            }
        }
    }

    fn photo(&mut self, key: &str) -> Option<String> {
        match self.0.call("photo", vec![json!(key)]) {
            Ok(v) => Some(if truthy(Some(&v)) {
                py_str(&v)
            } else {
                String::new()
            }),
            Err(f) => {
                f.log("Device Library: photo not read");
                None
            }
        }
    }

    fn device_photo(&mut self, folder: &str) -> Option<String> {
        match self.0.call("device_photo", vec![json!(folder)]) {
            Ok(v) => Some(if truthy(Some(&v)) {
                py_str(&v)
            } else {
                String::new()
            }),
            Err(f) => {
                f.log("Device Library: device picture not read");
                None
            }
        }
    }

    fn note_seen(&mut self, changed: &[String]) {
        if let Err(f) = self.0.call("note_seen", vec![json!(changed)]) {
            f.log("Device Library: seen not kept");
        }
    }

    fn edited(&mut self, device_key: &str) -> Option<Value> {
        match self.0.call("edited", vec![json!(device_key)]) {
            Ok(v) => Some(v),
            Err(f) => {
                f.log("Device Library: edits not read");
                None
            }
        }
    }
}
