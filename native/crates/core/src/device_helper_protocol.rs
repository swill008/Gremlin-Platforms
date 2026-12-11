// SPDX-License-Identifier: GPL-3.0-only

//! The messages between Gremlin and Gremlin Device Helper (spec 12 S25), the Rust twin of
//! `gremlin/device_helper_protocol.py`. The one owner for both sides: the helper crate
//! re-exports it and Screen Saver Mode's device flows use it.
//!
//! Gremlin listens on `PIPE_PREFIX` + a random name (link "helper"); the helper answers
//! each request, a JSON object `{"op", "ids"}`, with `{"ok", "results": {id: "done" |
//! "refused: ..." | "error: ..."}}`, plus `"error": "bad request" | "unknown operation"`
//! when the request is malformed. The helper only acts on ids the journal lists in the
//! matching state.

use serde_json::{Map, Value};

pub const PIPE_PREFIX: &str = r"\\.\pipe\gremlin-device-helper-";
/// The journal's six states.
pub const STATES: [&str; 6] = [
    "to be disabled",
    "disabled",
    "disable failed",
    "to be enabled",
    "enabled",
    "enable failed",
];
pub const OPS: [&str; 4] = ["ping", "disable", "enable", "quit"];
pub const MAX_ID_LENGTH: usize = 260;

/// The journal state an id must be in for `op`; None for ping, quit and unknown ops.
fn needed_state(op: &str) -> Option<&'static str> {
    match op {
        "disable" => Some("to be disabled"),
        "enable" => Some("to be enabled"),
        _ => None,
    }
}

/// A Windows HID device instance id that is safe to hand to pnputil.
pub fn valid_device_id(text: &str) -> bool {
    const HID: &str = "HID\\";
    if !text.starts_with(HID) || text.len() <= HID.len() {
        return false;
    }
    if text.chars().count() > MAX_ID_LENGTH || text.contains('"') {
        return false;
    }
    !text.chars().any(|c| (c as u32) < 0x20 || c as u32 == 0x7F)
}

/// An id the helper may enable: a HID id, or a physical USB device id an older journal
/// still lists. Only "enable" takes USB ids; nothing disables one (S21).
pub fn valid_enable_id(text: &str) -> bool {
    match text.strip_prefix("USB\\") {
        Some(rest) => valid_device_id(&format!("HID\\{rest}")),
        None => valid_device_id(text),
    }
}

/// A request; ids are only used by "disable" and "enable". None for an unknown op.
pub fn make_request(op: &str, ids: &[&str]) -> Option<Map<String, Value>> {
    if !OPS.contains(&op) {
        return None;
    }
    let mut map = Map::new();
    map.insert("op".into(), Value::String(op.into()));
    map.insert(
        "ids".into(),
        Value::Array(ids.iter().map(|i| Value::String((*i).into())).collect()),
    );
    Some(map)
}

/// Python's `repr` of a JSON value, the key a refused non-text id is reported under.
pub fn py_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() => format!("{f:?}"),
            _ => n.to_string(),
        },
        Value::String(s) => py_str_repr(s),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(py_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", py_str_repr(k), py_repr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn py_str_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7F => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// The answer to a disable or enable request: the ids allowed and, in order, the ids
/// refused with their "refused: <why>" text.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub allowed: Vec<String>,
    pub refused: Vec<(String, String)>,
}

/// (ids allowed, {id: "refused: <why>"}) for a request. `journal` is the journal's
/// entries, `{id: {"name", "state", ...}}`. Disable only ids the journal has as "to be
/// disabled", enable only ids it has as "to be enabled". "ping" and "quit" allow nothing
/// and refuse nothing (an id given to them is refused as "takes no devices").
pub fn check_request(req: &Map<String, Value>, journal: &Map<String, Value>) -> Checked {
    let mut out = Checked::default();
    let op = req.get("op").and_then(Value::as_str);
    let empty = Vec::new();
    let ids = match req.get("ids") {
        Some(Value::Array(items)) => items,
        _ => &empty,
    };
    for id in ids {
        let key = match id {
            Value::String(s) => s.clone(),
            other => py_repr(other),
        };
        if out.allowed.contains(&key) || out.refused.iter().any(|(k, _)| *k == key) {
            continue;
        }
        let Some(needed) = op.and_then(needed_state) else {
            let why = match op {
                Some(op) if OPS.contains(&op) => format!("refused: {op} takes no devices"),
                _ => "refused: unknown operation".to_owned(),
            };
            out.refused.push((key, why));
            continue;
        };
        let valid = match id.as_str() {
            Some(text) if op == Some("enable") => valid_enable_id(text),
            Some(text) => valid_device_id(text),
            None => false,
        };
        if !valid {
            out.refused
                .push((key, "refused: not a game-input (HID) device id".to_owned()));
            continue;
        }
        let Some(entry) = journal.get(&key).and_then(Value::as_object) else {
            out.refused
                .push((key, "refused: not in the journal".to_owned()));
            continue;
        };
        let state = entry.get("state");
        if state.and_then(Value::as_str) != Some(needed) {
            let shown = state.map_or("None".to_owned(), py_repr);
            out.refused
                .push((key, format!("refused: the journal has it as {shown}")));
            continue;
        }
        out.allowed.push(key);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn id_checks() {
        assert!(valid_device_id(r"HID\VID_1&PID_2\7&1"));
        assert!(!valid_device_id("HID\\"));
        assert!(!valid_device_id(r"USB\VID_1"));
        assert!(!valid_device_id("HID\\a\"b"));
        assert!(!valid_device_id("HID\\a\u{7f}"));
        assert!(!valid_device_id(&format!(
            "HID\\{}",
            "a".repeat(MAX_ID_LENGTH)
        )));
        assert!(valid_device_id(&format!(
            "HID\\{}",
            "a".repeat(MAX_ID_LENGTH - 4)
        )));
        assert!(valid_enable_id(r"USB\VID_1&PID_2\5"));
        assert!(!valid_enable_id(r"USB\"));
        assert!(!valid_enable_id("USB\\x\"y"));
    }

    #[test]
    fn ping_quit_and_unknown_take_no_devices() {
        let journal = Map::new();
        let ping = map(json!({"op": "ping", "ids": ["HID\\a"]}));
        assert_eq!(
            check_request(&ping, &journal).refused[0].1,
            "refused: ping takes no devices"
        );
        let odd = map(json!({"op": "format", "ids": ["HID\\a"]}));
        assert_eq!(
            check_request(&odd, &journal).refused[0].1,
            "refused: unknown operation"
        );
        assert_eq!(STATES.len(), 6);
    }

    #[test]
    fn make_request_shape() {
        let req = make_request("disable", &["HID\\a"]).unwrap();
        assert_eq!(
            Value::Object(req),
            json!({"op": "disable", "ids": ["HID\\a"]})
        );
        assert!(make_request("format", &[]).is_none());
    }

    #[test]
    fn the_journal_decides() {
        let journal = map(json!({
            "HID\\a": {"state": "to be disabled"},
            "HID\\b": {"state": "disabled"},
            "HID\\c": "not a dict",
        }));
        let req = map(
            json!({"op": "disable", "ids": ["HID\\a", "HID\\b", "HID\\c", "HID\\d", 5, null, "HID\\a"]}),
        );
        let checked = check_request(&req, &journal);
        assert_eq!(checked.allowed, vec!["HID\\a"]);
        assert_eq!(
            checked.refused[0].1,
            "refused: the journal has it as 'disabled'"
        );
        assert_eq!(checked.refused[1].1, "refused: not in the journal");
        assert_eq!(checked.refused[3].0, "5");
    }
}
