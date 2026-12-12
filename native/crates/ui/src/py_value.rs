// SPDX-License-Identifier: GPL-3.0-only

//! Python's numbers as the OSC pages hold them in JSON values: an `int` of any size (the core's
//! wide int, `"\0py-int:<digits>"` once it is past 64 bits, see `gremlin_core::pyjson`), a float
//! that is `inf` or `nan` (`"\0py-float:Infinity"`), and the texts `str()` makes of them. No Qt.

use gremlin_core::py_repr::float_repr;
use gremlin_core::pyjson::{held_literal, json_float, non_finite_of};
use gremlin_core::pytext::{decimal_digit, strip};
use serde_json::{json, Value};

/// The most digits Python turns into an `int` (`sys.get_int_max_str_digits()`).
const MAX_DIGITS: usize = 4300;

/// A Python `int`: held as a number up to 64 bits, as its digits (with a `-` when negative)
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

/// Python `int(text)` for a string: surrounding white space, a sign, decimal digits of any
/// script with single underscores between them, no more than 4300 digits. `None` when Python
/// raises `ValueError`.
pub fn py_int(text: &str) -> Option<PyInt> {
    let s = strip(text);
    let (negative, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') {
        return None;
    }
    let mut ascii = String::new();
    let mut last_underscore = false;
    for c in digits.chars() {
        if c == '_' {
            if last_underscore {
                return None;
            }
            last_underscore = true;
            continue;
        }
        last_underscore = false;
        ascii.push(char::from(b'0' + u8::try_from(decimal_digit(c)?).ok()?));
    }
    if ascii.len() > MAX_DIGITS {
        return None;
    }
    Some(from_digits(negative, &ascii))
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

/// Python `str(value)` of a JSON value.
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

/// What Python raises where Rust returns an error: its type name and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raise {
    pub kind: &'static str,
    pub message: &'static str,
}

/// `int(float)` of an infinity or a `nan`.
pub fn int_of_non_finite(n: f64) -> Raise {
    if n.is_nan() {
        Raise {
            kind: "ValueError",
            message: "cannot convert float NaN to integer",
        }
    } else {
        Raise {
            kind: "OverflowError",
            message: "cannot convert float infinity to integer",
        }
    }
}

/// A string that holds a wide int, a non-finite float or a lone surrogate (see
/// `gremlin_core::pyjson`).
pub fn is_held(text: &str) -> bool {
    text.starts_with('\u{0}')
}
