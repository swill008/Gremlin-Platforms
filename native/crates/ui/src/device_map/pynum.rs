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
        Value::String(s) => match gremlin_core::pyjson::held_literal(s) {
            Some("NaN") => Some(f64::NAN),
            Some("Infinity") => Some(f64::INFINITY),
            Some("-Infinity") => Some(f64::NEG_INFINITY),
            // A held big integer: `float(int)`, an OverflowError (None) beyond the range.
            Some(digits) => digits.parse::<f64>().ok().filter(|f| f.is_finite()),
            None => float_of_str(s),
        },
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

/// The exact decimal digits of a whole-valued finite float (Python `int(x)` keeps them all).
pub fn exact_int_digits(x: f64) -> String {
    let bits = x.abs().to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64;
    let frac = bits & ((1_u64 << 52) - 1);
    let (mant, shift) = if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1_u64 << 52), exp - 1075)
    };
    // Base 1e9 limbs, least significant first.
    let mut limbs: Vec<u64> = vec![
        mant % 1_000_000_000,
        (mant / 1_000_000_000) % 1_000_000_000,
        mant / 1_000_000_000_000_000_000,
    ];
    while limbs.len() > 1 && limbs.last() == Some(&0) {
        limbs.pop();
    }
    if shift >= 0 {
        for _ in 0..shift {
            let mut carry = 0;
            for l in &mut limbs {
                let v = *l * 2 + carry;
                *l = v % 1_000_000_000;
                carry = v / 1_000_000_000;
            }
            if carry > 0 {
                limbs.push(carry);
            }
        }
    }
    let mut out = limbs
        .last()
        .map_or_else(|| "0".to_owned(), ToString::to_string);
    for l in limbs.iter().rev().skip(1) {
        out.push_str(&format!("{l:09}"));
    }
    if x < 0.0 {
        out.insert(0, '-');
    }
    out
}

/// Python `round(x)` as a JSON integer: beyond 64 bits it is held as Python reads a big
/// integer (`pyjson::parse`). None for NaN and infinity.
pub fn round_to_json(x: f64) -> Option<Value> {
    let r = round_half_even_f64(x)?;
    if r.abs() < 9.0e18 {
        return Some(Value::from(r as i64));
    }
    gremlin_core::pyjson::parse(&exact_int_digits(r)).ok()
}

fn round_half_even_f64(x: f64) -> Option<f64> {
    x.is_finite().then(|| x.round_ties_even())
}

/// Whether a JSON integer (held or not) is above zero.
pub fn json_positive(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64().is_some_and(|f| f > 0.0),
        Value::String(s) => gremlin_core::pyjson::held_literal(s)
            .is_some_and(|d| !d.starts_with('-') && d != "NaN" && d != "-Infinity"),
        _ => false,
    }
}
