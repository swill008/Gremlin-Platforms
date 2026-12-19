// SPDX-License-Identifier: GPL-3.0-only

//! `device_library.history_text(side)`: a Device Library entry's side as the History window
//! shows it: each device with its configurations, then the packs.

use gremlin_core::history::Entry;
use gremlin_core::py_repr::value_str;
use gremlin_core::pyjson;
use serde_json::Value;

/// `_clean(value)`: `" ".join(str(value or "").split())`.
fn clean(value: Option<&Value>) -> String {
    let text = match value {
        Some(v) if super::truthy(v) => value_str(v),
        _ => String::new(),
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `clean(a or b or "?")`.
fn name_of(row: &serde_json::Map<String, Value>, keys: &[&str]) -> String {
    for key in keys {
        if row.get(*key).is_some_and(super::truthy) {
            return clean(row.get(*key));
        }
    }
    "?".to_owned()
}

/// A configuration's line: its name, else the date it was saved (or came in), as the list
/// shows it (10 S73).
fn setup_label(setup: &serde_json::Map<String, Value>) -> String {
    if setup.get("name").is_some_and(super::truthy) {
        return clean(setup.get("name"));
    }
    for key in ["made", "created"] {
        let date: String = clean(setup.get(key)).chars().take(10).collect();
        if !date.is_empty() {
            return date;
        }
    }
    "?".to_owned()
}

pub(super) fn history_text(side: Option<&Entry>) -> String {
    let Some(side) = side.filter(|s| !s.is_empty()) else {
        return "Not there.".to_owned();
    };
    let mut lines: Vec<String> = Vec::new();
    if let Some(text) = side.get("text") {
        let doc = if text.is_null() {
            None
        } else {
            pyjson::parse(&value_str(text)).ok()
        };
        if text.is_null() {
            lines.push("No Device Library list.".to_owned());
        } else if let Some(Value::Object(doc)) = doc {
            let devices = doc.get("devices").and_then(Value::as_array);
            for rec in devices.into_iter().flatten() {
                let Some(rec) = rec.as_object() else { continue };
                lines.push(name_of(rec, &["name", "ownName"]));
                let setups = rec.get("setups").and_then(Value::as_array);
                for setup in setups.into_iter().flatten() {
                    if let Some(setup) = setup.as_object() {
                        lines.push(format!("    {}", setup_label(setup)));
                    }
                }
            }
            if lines.is_empty() {
                lines.push("No devices.".to_owned());
            }
        } else {
            lines.push("The Device Library list can't be read.".to_owned());
        }
    }
    let files = side.get("files").and_then(Value::as_array);
    for item in files.into_iter().flatten() {
        let Some(item) = item.as_object() else {
            continue;
        };
        let state = if item.get("exists").is_some_and(super::truthy) {
            ""
        } else {
            " (not there)"
        };
        lines.push(format!(
            "File {}{state}",
            value_str(item.get("file").unwrap_or(&Value::Null))
        ));
    }
    lines.join("\n")
}
