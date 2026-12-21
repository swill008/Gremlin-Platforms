// SPDX-License-Identifier: GPL-3.0-only

//! Macro: small shared helpers (the mutex lock, JSON number and type names, value
//! equality, the error makers).

use super::*;

pub(super) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn num(f: f64) -> Value {
    serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
}

pub(super) fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "nothing",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// `GremlinError(text)`: the text is logged at ERROR when the error is made, and this raise stands
/// for it (D-14-ERRORS-LOG-WHEN-MADE), so it is made once here and never logged again.
pub(super) fn gremlin_error(text: &str) -> EditorError {
    let made = gremlin_core::error::GremlinError::gremlin(text);
    EditorError::Refused(made.to_string())
}

/// Equality of two JSON values with numbers and booleans compared by value (`1 == 1.0 == True`).
pub(super) fn py_eq(a: &Value, b: &Value) -> bool {
    let number = |v: &Value| match v {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::Number(n) => n.as_f64(),
        _ => None,
    };
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}
