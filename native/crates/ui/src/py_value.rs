// SPDX-License-Identifier: GPL-3.0-only

//! The old program's number rules, as the OSC pages hold them in JSON values: an `int` of any size
//! (the core's wide int, `"\0py-int:<digits>"` once it is past 64 bits, see
//! `gremlin_core::pyjson`), a float that is `inf` or `nan` (`"\0py-float:Infinity"`), and the texts
//! `str()` makes of them. No Qt.

use gremlin_core::py_repr::float_repr;
use gremlin_core::pyjson::{held_literal, json_float, non_finite_of};
use serde_json::{json, Value};

/// The most digits the old program turns into an `int` (`sys.get_int_max_str_digits()`).
const MAX_DIGITS: usize = 4300;

/// An `int` of any size: held as a number up to 64 bits, as its digits (with a `-` when negative)
/// past that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PyInt {
    Small(i64),
    Wide(String),
}

impl PyInt {
    /// The JSON value that holds it.
    pub fn value(&self) -> Value {
        match self {
            PyInt::Small(n) => json!(n),
            // Up to 64 bits unsigned a JSON number holds it; past that the core holds the digits.
            PyInt::Wide(digits) => match digits.parse::<u64>() {
                Ok(n) => json!(n),
                Err(_) => Value::String(format!("\u{0}py-int:{digits}")),
            },
        }
    }

    /// The number when it fits 64 bits.
    pub fn small(&self) -> Option<i64> {
        match self {
            PyInt::Small(n) => Some(*n),
            PyInt::Wide(_) => None,
        }
    }

    /// `self >= n` for a small `n`.
    pub fn at_least(&self, n: i64) -> bool {
        match self {
            PyInt::Small(v) => *v >= n,
            PyInt::Wide(digits) => !digits.starts_with('-'),
        }
    }
}

impl std::fmt::Display for PyInt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PyInt::Small(n) => write!(f, "{n}"),
            PyInt::Wide(digits) => f.write_str(digits),
        }
    }
}

/// The old program's `int(text)` rule for a string: surrounding white space, a sign, decimal digits
/// of any script with single underscores between them, no more than 4300 digits. `None` where that
/// rule raises `ValueError`.
pub fn py_int(text: &str) -> Option<PyInt> {
    let parsed = gremlin_core::pyfloat::PyInt::parse(text)?;
    if parsed.text().trim_start_matches('-').len() > MAX_DIGITS {
        return None;
    }
    Some(match parsed.as_i64() {
        Some(n) => PyInt::Small(n),
        None => PyInt::Wide(parsed.text()),
    })
}

fn from_digits(negative: bool, ascii: &str) -> PyInt {
    let trimmed = ascii.trim_start_matches('0');
    let trimmed = if trimmed.is_empty() { "0" } else { trimmed };
    let signed = if negative && trimmed != "0" {
        format!("-{trimmed}")
    } else {
        trimmed.to_owned()
    };
    match signed.parse::<i64>() {
        Ok(n) => PyInt::Small(n),
        Err(_) => PyInt::Wide(signed),
    }
}

/// `int(n)` for a float that is a whole number: exact, whatever the size.
pub fn int_of_float(n: f64) -> PyInt {
    let text = format!("{n:.0}");
    match text.strip_prefix('-') {
        Some(rest) => from_digits(true, rest),
        None => from_digits(false, &text),
    }
}

/// A float as the JSON value that holds it: a number, or the held `NaN` / `Infinity`.
pub fn float_value(n: f64) -> Value {
    if n.is_nan() {
        Value::String("\u{0}py-float:NaN".to_owned())
    } else if n.is_infinite() {
        let held = if n > 0.0 { "Infinity" } else { "-Infinity" };
        Value::String(format!("\u{0}py-float:{held}"))
    } else {
        json!(n)
    }
}

/// The float a JSON value holds (a float number or a held `NaN` / `Infinity`).
pub fn float_of(v: &Value) -> Option<f64> {
    json_float(v).or_else(|| v.as_f64())
}

/// A JSON value as a float QML can show: a held wide int or non-finite float too.
pub fn plain_number(v: &Value) -> Option<f64> {
    if let Value::String(s) = v {
        if let Some(digits) = s.strip_prefix("\u{0}py-int:") {
            return digits.parse().ok();
        }
    }
    float_of(v)
}

/// The old program's `str(value)` rule for a JSON value.
pub fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => {
            if let Some(constant) = non_finite_of(s) {
                return match constant {
                    "NaN" => "nan".to_owned(),
                    "Infinity" => "inf".to_owned(),
                    _ => "-inf".to_owned(),
                };
            }
            held_literal(s).map_or_else(|| s.clone(), str::to_owned)
        }
        Value::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
        Value::Null => "None".to_owned(),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(u)) => u.to_string(),
            _ => float_repr(n.as_f64().unwrap_or(0.0)),
        },
        other => other.to_string(),
    }
}

/// A number that has no whole number (`int()` of it fails): a NaN or an infinity. Logged as
/// "bad value: <detail>" (replaced the `ValueError`/`OverflowError` class names on 2026-12-21, user,
/// question 13 a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberError {
    /// The number is NaN.
    NotANumber,
    /// The number is an infinity.
    Infinite,
}

impl NumberError {
    /// The error's own text, without "bad value".
    pub fn detail(&self) -> &'static str {
        match self {
            NumberError::NotANumber => "NaN has no whole number",
            NumberError::Infinite => "an infinite number has no whole number",
        }
    }
}

impl std::fmt::Display for NumberError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "bad value: {}", self.detail())
    }
}

/// `int(float)` of an infinity or a `nan`.
pub fn int_of_non_finite(n: f64) -> NumberError {
    if n.is_nan() {
        NumberError::NotANumber
    } else {
        NumberError::Infinite
    }
}

/// A string that holds a wide int, a non-finite float or a lone surrogate (see
/// `gremlin_core::pyjson`).
pub fn is_held(text: &str) -> bool {
    text.starts_with('\u{0}')
}
