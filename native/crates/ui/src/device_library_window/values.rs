// SPDX-License-Identifier: GPL-3.0-only

//! Value helpers over JSON that copy Python's rules (`dict.get`, `int(x)`, `str.strip()`), the way the Library's
//! dicts are read.

use serde_json::Value;

use crate::device_library_window::{py_str, truthy};

/// `dict.get(key)`.
pub fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|m| m.get(key))
}

/// `dict.get(key, default)`: the value when the key is there, even a null.
pub fn get_or(v: &Value, key: &str, default: Value) -> Value {
    get(v, key).cloned().unwrap_or(default)
}

/// `str(d.get(key) or "")`.
pub(super) fn str_or_empty(v: &Value, key: &str) -> String {
    match get(v, key) {
        Some(x) if truthy(Some(x)) => py_str(x),
        _ => String::new(),
    }
}

/// `int(x)`; `None` where the value is not a number (`ValueError`, `TypeError`).
pub fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => {
            let t = s.trim();
            let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
            if digits.is_empty()
                || digits.starts_with('_')
                || digits.ends_with('_')
                || digits.contains("__")
                || !digits.chars().all(|c| c.is_ascii_digit() || c == '_')
            {
                return None;
            }
            t.replace('_', "").parse().ok()
        }
        _ => None,
    }
}

/// `int(d.get(key) or 0)`.
pub(super) fn int_or_zero(v: &Value, key: &str) -> Option<i64> {
    match get(v, key) {
        Some(x) if truthy(Some(x)) => py_int(x),
        _ => Some(0),
    }
}

pub(super) fn s(v: &Value, key: &str, default: &str) -> String {
    get(v, key).map_or_else(|| default.to_owned(), py_str)
}

/// `str.strip()`: Python's whitespace (Unicode `White_Space` plus the separators 0x1c-0x1f).
pub fn python_strip(text: &str) -> String {
    text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .to_owned()
}
