// SPDX-License-Identifier: GPL-3.0-only

//! The details QML reads for the selected device or saved setup, and a device's Activity.

use serde_json::{json, Value};

use super::Library;
use crate::device_library_window::{
    count_text, date, date_time, get, get_or, image_url, is_autosave, made_by, py_str, s, stamp,
    state_label, str_or_empty, truthy, vjoy_text, Reads, NOTHING_SAVED,
};

/// The longer labels in a saved setup's details (S11): `_HOLDS_LABELS`.
const HOLDS_LABELS: [(&str, &str); 5] = [
    ("setup", "Setup (claims, friendly names)"),
    ("device_map", "Device Map and background image"),
    ("appearance", "Appearance"),
    ("calibration", "Calibration"),
    ("setup_damaged", "Setup (damaged file, kept as is)"),
];
/// The parts shown in a saved setup's details, in order: `[*PARTS, "setup_damaged"]`.
const HOLDS_ORDER: [&str; 6] = [
    "setup",
    "device_map",
    "appearance",
    "calibration",
    "bindings",
    "setup_damaged",
];

impl Library {
    /// `details`: the selected row's details map for QML, `{}` for none.
    pub fn details(&mut self, reads: &mut dyn Reads) -> Value {
        if self.selected.is_empty() {
            return json!({});
        }
        let key = self.selected.clone();
        if let Some(dev) = self.device(&key).cloned() {
            return self.device_details(&dev, reads);
        }
        match self.setup(&key).map(|(d, st)| (d.clone(), st)) {
            Some((dev, setup)) => self.setup_details(&dev, &setup, reads),
            None => json!({}),
        }
    }

    /// `_device_details`.
    pub fn device_details(&mut self, dev: &Value, reads: &mut dyn Reads) -> Value {
        let state = get_or(dev, "state", json!("not_connected"));
        let setups = Self::setups_of(dev);
        let count = setups.iter().filter(|st| !is_autosave(st)).count() as i64;
        let key = Self::key_of(dev);
        let connected = state.as_str() == Some("connected");
        let built_in = truthy(get(dev, "builtIn"));
        let module = truthy(get(dev, "module"));
        let module_folder = if module {
            s(dev, "module", "")
        } else {
            String::new()
        };
        // `_date_time(str(dev.get("seen") or ""))`: the text of any value.
        let seen = Value::String(str_or_empty(dev, "seen"));
        let active_key = str_or_empty(dev, "active");
        let edited = self.edited_of(dev, reads);
        let active = setups
            .iter()
            .find(|st| !active_key.is_empty() && Self::key_of(st) == active_key)
            .map(|st| {
                json!({
                    "key": active_key,
                    "title": str_or_empty(st, "title"),
                    "edited": edited,
                })
            });
        json!({
            "kind": "device",
            "key": key,
            "deviceKey": key,
            "crumb": "Device",
            "name": get_or(dev, "name", json!("")),
            "description": get_or(dev, "description", json!("")),
            "state": state,
            "stateLabel": state_label(&state),
            "guid": get_or(dev, "guid", json!("")),
            "module": get_or(dev, "module", json!("")),
            "inputs": self.inputs_of(&key, reads),
            "lastSeen": if connected { "now".to_owned() } else { date_time(Some(&seen)) },
            "hasCurrent": module || connected,
            "emptyText": if built_in && !module && count == 0 { NOTHING_SAVED } else { "" },
            "countText": count_text(count),
            "count": count,
            "connected": connected,
            "renamed": truthy(get(dev, "renamed")),
            "canDeleteDevice": !connected && !module && !built_in,
            "builtIn": built_in,
            "photo": self.thumb_of(&module_folder, reads),
            "active": active,
            "activity": device_activity(&setups),
        })
    }

    /// `_setup_details`.
    pub fn setup_details(&mut self, dev: &Value, setup: &Value, reads: &mut dyn Reads) -> Value {
        let holds: Vec<Value> = get(setup, "holds")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let holds_has = |part: &str| holds.iter().any(|h| h.as_str() == Some(part));
        let origin = get_or(setup, "origin", json!("user"));
        let own = truthy(get(setup, "own"));
        let autosave = is_autosave(setup);
        let name = str_or_empty(setup, "name");
        let by = made_by(setup);
        let dates_text = if origin.as_str() == Some("pack") {
            format!(
                "Created {} \u{b7} Imported {}",
                date(stamp(setup)),
                date(get(setup, "created"))
            )
        } else if autosave {
            format!("Kept by the program {}", date_time(stamp(setup)))
        } else {
            format!("Saved {}", date_time(stamp(setup)))
        };
        let profiles: Vec<Value> = get(setup, "profiles")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut modes: Vec<Value> = Vec::new();
        for prof in &profiles {
            if let Some(list) = get(prof, "modes").and_then(Value::as_array) {
                for mode in list {
                    if !modes.contains(mode) {
                        modes.push(mode.clone());
                    }
                }
            }
        }
        let state = get_or(dev, "state", json!("not_connected"));
        let connected = state.as_str() == Some("connected");
        let mut history: Vec<(String, String)> = get(setup, "history")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|h| (str_or_empty(h, "at"), s(h, "text", "")))
                    .collect()
            })
            .unwrap_or_default();
        history.sort_by(|a, b| b.0.cmp(&a.0));
        let activity: Vec<Value> = history
            .iter()
            .map(|(at, text)| json!({"text": text, "at": date_time(Some(&json!(at)))}))
            .collect();
        let labels: Vec<&str> = HOLDS_ORDER
            .iter()
            .filter(|p| holds_has(p))
            .filter_map(|p| HOLDS_LABELS.iter().find(|(k, _)| k == p).map(|(_, l)| *l))
            .collect();
        let vjoys = match get(setup, "vjoys") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => json!({}),
        };
        let setup_key = Self::key_of(setup);
        let active_key = str_or_empty(dev, "active");
        let active = !active_key.is_empty() && active_key == setup_key;
        let edited = active && self.edited_of(dev, reads);
        let module_folder = if truthy(get(dev, "module")) {
            s(dev, "module", "")
        } else {
            String::new()
        };
        // Its own picture, else its stick's.
        let own_photo = self.photo_of(&setup_key, reads);
        let photo = if own_photo.is_empty() {
            self.thumb_of(&module_folder, reads)
        } else {
            image_url(&own_photo)
        };
        let dev_name = get_or(dev, "name", json!(""));
        json!({
            "kind": "setup",
            "key": setup_key,
            "deviceKey": Self::key_of(dev),
            "deviceName": dev_name,
            "crumb": format!(
                "{} \u{203a} {}",
                py_str(&dev_name),
                if autosave { "autosaved configuration" } else { "configuration" }
            ),
            "name": name,
            "title": str_or_empty(setup, "title"),
            "unnamed": name.is_empty(),
            "description": get_or(setup, "description", json!("")),
            "active": active,
            "edited": edited,
            "autosave": autosave,
            "madeBy": by,
            "madeText": if by.is_empty() { String::new() } else { format!("Made by {by}") },
            "datesText": dates_text,
            "own": own,
            "origin": origin,
            "holds": holds,
            "holdsLabels": labels,
            "modes": modes,
            "sends": vjoy_text(&vjoys),
            "activity": activity,
            "photo": photo,
            "state": state,
            "guid": get_or(dev, "guid", json!("")),
            "connected": connected,
            "module": get_or(dev, "module", json!("")),
            "hasCurrent": truthy(get(dev, "module")) || connected,
            "builtIn": truthy(get(dev, "builtIn")),
        })
    }
}

/// A device's Activity (10 S78): one line for each configuration it has, newest first.
fn device_activity(setups: &[Value]) -> Value {
    let mut lines: Vec<(String, String)> = setups
        .iter()
        .filter(|st| !is_autosave(st))
        .map(|st| {
            let name = str_or_empty(st, "name");
            let text = if get(st, "origin").and_then(Value::as_str) == Some("pack") {
                let by = made_by(st);
                let from = if by.is_empty() {
                    String::new()
                } else {
                    format!(" from {by}")
                };
                format!(
                    "Imported \u{201c}{}\u{201d}{from}",
                    str_or_empty(st, "title")
                )
            } else if name.is_empty() {
                "Saved a configuration with no name".to_owned()
            } else {
                format!("Saved \u{201c}{name}\u{201d}")
            };
            let at = match get(st, "origin").and_then(Value::as_str) {
                Some("pack") => str_or_empty(st, "created"),
                _ => stamp(st).map_or_else(String::new, py_str),
            };
            (at, text)
        })
        .collect();
    lines.sort_by(|a, b| b.0.cmp(&a.0));
    Value::Array(
        lines
            .iter()
            .map(|(at, text)| json!({"text": text, "at": date_time(Some(&json!(at)))}))
            .collect(),
    )
}
