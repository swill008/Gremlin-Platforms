// SPDX-License-Identifier: GPL-3.0-only

//! Small reads: the settings, Tidy's preview and the vJoy devices.

use serde_json::{json, Value};

use super::Ops;
use crate::device_library_ops::backend::{has, Backend};
use crate::device_library_window::py_int;

impl Ops {
    /// `settings()`: the Library's settings, or the last read when it fails.
    pub fn settings(&self, be: &dyn Backend) -> Value {
        match be.call("settings", vec![]) {
            Ok(Value::Object(map)) => Value::Object(map),
            _ => Value::Object(self.lib.settings.clone()),
        }
    }

    /// `tidyPreview`: what Tidy would remove (nothing is removed here).
    pub fn tidy_preview(&self, be: &dyn Backend, months: i64) -> Value {
        match be.call("tidy_preview", vec![json!(months)]) {
            Ok(Value::Array(list)) => Value::Array(list),
            Ok(_) => {
                log::error!(target: "system", "Device Library: tidy preview failed");
                json!([])
            }
            Err(f) => {
                f.log("Device Library: tidy preview failed");
                json!([])
            }
        }
    }

    /// `vjoyNumbers`: the vJoy devices that exist, sorted, each once.
    pub fn vjoy_numbers(&self, be: &dyn Backend) -> Vec<i64> {
        if !has(be, "vjoy_ids") {
            return Vec::new();
        }
        let ids = match be.call("vjoy_ids", vec![]) {
            Ok(Value::Array(list)) => list.iter().map(py_int).collect::<Option<Vec<i64>>>(),
            Ok(_) => None,
            Err(f) => {
                f.log("Device Library: vJoy list");
                return Vec::new();
            }
        };
        match ids {
            Some(mut ids) => {
                ids.sort_unstable();
                ids.dedup();
                ids
            }
            None => {
                log::error!(target: "system", "Device Library: vJoy list");
                Vec::new()
            }
        }
    }
}
