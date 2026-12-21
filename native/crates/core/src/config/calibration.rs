// SPDX-License-Identifier: GPL-3.0-only

//! The axis calibration settings.

use super::*;

impl Config {
    /// Registers an axis's calibration (Python `init_calibration`; the id is upper-cased).
    pub fn init_calibration(&self, device_uuid: &str, axis_id: u32) -> Result<()> {
        let uuid = device_uuid.to_uppercase();
        let axis = axis_id.to_string();
        if self.exists("calibration", &uuid, &axis) {
            return Ok(());
        }
        let default = serde_json::json!([-32768, 0, 0, 32767, true]);
        self.register(
            "calibration",
            &uuid,
            &axis,
            PropertyType::List,
            Value::Json(default),
            "",
            Map::new(),
            false,
        )
    }

    /// `(min, center_low, center_high, max, reversed)`, the default when none is stored.
    pub fn get_calibration(&self, device_uuid: &str, axis_id: u32) -> (i64, i64, i64, i64, bool) {
        const DEFAULT: (i64, i64, i64, i64, bool) = (-32768, 0, 0, 32767, true);
        let uuid = device_uuid.to_uppercase();
        // Python `get_calibration`: `exists` first, so a missing key is not an error line.
        if !self.exists("calibration", &uuid, &axis_id.to_string()) {
            return DEFAULT;
        }
        let Ok(Value::Json(Json::Array(list))) =
            self.value("calibration", &uuid, &axis_id.to_string())
        else {
            return DEFAULT;
        };
        match list.as_slice() {
            [a, b, c, d, e] => {
                match (a.as_i64(), b.as_i64(), c.as_i64(), d.as_i64(), e.as_bool()) {
                    (Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e),
                    _ => DEFAULT,
                }
            }
            _ => DEFAULT,
        }
    }

    pub fn set_calibration(
        &self,
        device_uuid: &str,
        axis_id: u32,
        data: (i64, i64, i64, i64, bool),
    ) -> Result<()> {
        self.set(
            "calibration",
            &device_uuid.to_uppercase(),
            &axis_id.to_string(),
            Value::Json(serde_json::json!([data.0, data.1, data.2, data.3, data.4])),
        )
    }
}
