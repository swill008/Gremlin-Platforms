// SPDX-License-Identifier: GPL-3.0-only

//! Python's number conversions on JSON values, as the Device Mapping Editor's slots use them
//! (`float(x)`, `round(x)`, `bool(x)`), so a value QML hands in is read the way Python read it.

use serde_json::Value;

/// Python `float(text)`: surrounding whitespace, a sign, `nan` / `inf` / `infinity` in any
/// case, digits with single underscores between them, a point and an exponent.
pub fn float_of_str(text: &str) -> Option<f64> {
    let t = gremlin_core::pytext::strip(text);
    let (sign, rest) = match t.as_bytes().first() {
        Some(b'-') => (-1.0, &t[1..]),
        Some(b'+') => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    let lower = rest.to_ascii_lowercase();
    match lower.as_str() {
        "nan" => return Some(f64::NAN),
        "inf" | "infinity" => return Some(sign * f64::INFINITY),
        _ => {}
    }
    if rest.is_empty() || !rest.is_ascii() {
        return None;
    }
    // Underscores only between two digits.
    let bytes = rest.as_bytes();
    let mut clean = String::with_capacity(rest.len());
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'_' {
            let before = i > 0 && bytes[i - 1].is_ascii_digit();
            let after = i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
            if !(before && after) {
                return None;
            }
        } else {
            clean.push(b as char);
        }
    }
    let ok = clean
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
    if !ok || clean.starts_with(['e', 'E']) || clean.starts_with(['+', '-']) {
        return None;
    }
    clean.parse::<f64>().ok().map(|v| sign * v)
}

/// Python `float(value)` of a JSON value: numbers, booleans and text convert; `None`, lists
/// and dicts are a `TypeError` (None here).
pub fn float_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::String(s) => float_of_str(s),
        _ => None,
    }
}

/// Python `round(x)` of a float: halves go to the even whole number. `None` for NaN and
/// infinity (`ValueError` / `OverflowError`).
pub fn round_half_even(x: f64) -> Option<i64> {
    if !x.is_finite() {
        return None;
    }
    let r = x.round_ties_even();
    // Beyond i64 Python still has a (huge) int; the callers clamp or test > 0, so saturate.
    Some(r as i64)
}

/// Python `bool(value)` of a JSON value.
pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::Bool(true)) => true,
    }
}
