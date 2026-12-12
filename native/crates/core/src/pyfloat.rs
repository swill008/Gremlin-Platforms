// SPDX-License-Identifier: GPL-3.0-only

//! Python's `int(text)` and `float(text)` of a string, the one owner (before: private copies
//! in `wiring.rs` and `action_write.rs`).
//!
//! CPython first rewrites a text holding any non-ASCII character
//! (`_PyUnicode_TransformDecimalAndSpaceToASCII`): Unicode white space becomes a space and a
//! decimal digit of any script its ASCII digit; any other non-ASCII character fails the read.
//! ASCII characters stay as they are, so only ASCII white space (`Py_ISSPACE`: space, `\t`,
//! `\n`, `\v`, `\f`, `\r`) is dropped around the number; `\x1c`..`\x1f` are not (Python 3.13:
//! `float("\x1c7")` raises).

use crate::pytext;

/// The text as CPython hands it to the number reader; None for a non-ASCII character that is
/// neither white space nor a decimal digit.
fn to_ascii(text: &str) -> Option<String> {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                Some(c)
            } else if pytext::is_space(c) {
                Some(' ')
            } else {
                pytext::decimal_digit(c).and_then(|d| char::from_digit(d, 10))
            }
        })
        .collect()
}

/// `Py_ISSPACE` trimming: the ASCII white space `int()` and `float()` drop around a number.
fn strip_ascii_space(text: &str) -> &str {
    text.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r'))
}

/// A Python `int`: sign and decimal digits, no leading zeros (any size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyInt {
    negative: bool,
    digits: String,
}

impl PyInt {
    pub fn from_i64(value: i64) -> Self {
        Self {
            negative: value < 0,
            digits: value.unsigned_abs().to_string(),
        }
    }

    /// Python `int(text)` (base 10): white space around, `+`/`-`, decimal digits of any
    /// script with single `_` between digits. None when Python raises `ValueError`.
    pub fn parse(text: &str) -> Option<Self> {
        let ascii = to_ascii(text)?;
        let t = strip_ascii_space(&ascii);
        let (negative, body) = match t.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        if body.is_empty()
            || body.starts_with('_')
            || body.ends_with('_')
            || body.contains("__")
            || !body.chars().all(|c| c.is_ascii_digit() || c == '_')
        {
            return None;
        }
        let digits: String = body.chars().filter(|c| *c != '_').collect();
        let trimmed = digits.trim_start_matches('0');
        let digits = if trimmed.is_empty() { "0" } else { trimmed };
        Some(Self {
            negative: negative && digits != "0",
            digits: digits.to_owned(),
        })
    }

    /// `str(int)`.
    pub fn text(&self) -> String {
        if self.negative {
            format!("-{}", self.digits)
        } else {
            self.digits.clone()
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        self.text().parse().ok()
    }

    /// `float(int)` (None: Python raises OverflowError).
    pub fn as_f64(&self) -> Option<f64> {
        let v: f64 = self.text().parse().ok()?;
        v.is_finite().then_some(v)
    }

    /// `max(low, min(high, self))` kept exact for any size.
    pub fn clamp(&self, low: i64, high: i64) -> i64 {
        match self.as_i64() {
            Some(v) => v.clamp(low, high),
            None if self.negative => low,
            None => high,
        }
    }
}

/// Python's `int(text)` of a string (base 10), as an `i64`: a number too big for `i64`
/// saturates (Python's int is unbounded; callers clamp). None when Python raises `ValueError`.
pub fn python_int(text: &str) -> Option<i64> {
    PyInt::parse(text).map(|v| v.clamp(i64::MIN, i64::MAX))
}

/// Python's `int(text, base)` of a string for base 10 or 16, limited to 128 bits: white
/// space around it, a sign, a `0x` prefix for base 16 (an `_` may follow it), digits (any
/// script's decimal digits, and ASCII `a`-`f` for base 16) with single `_` between them.
/// None when Python raises `ValueError` (or the value needs more than 128 bits).
pub fn python_int_radix(text: &str, base: u32) -> Option<i128> {
    let (negative, value) = python_int_magnitude(text, base)?;
    let value = i128::try_from(value).ok()?;
    Some(if negative { -value } else { value })
}

/// [`python_int_radix`] as a sign and a magnitude of up to 128 unsigned bits (a UUID's
/// `int(hex, 16)` reaches the top bit).
pub fn python_int_magnitude(text: &str, base: u32) -> Option<(bool, u128)> {
    let ascii = to_ascii(text)?;
    let t = strip_ascii_space(&ascii);
    let (negative, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let t = if base == 16 && (t.starts_with("0x") || t.starts_with("0X")) {
        let rest = &t[2..];
        // `0x_1` is fine; `0x` alone is not.
        rest.strip_prefix('_').unwrap_or(rest)
    } else {
        t
    };
    if t.is_empty() || t.starts_with('_') || t.ends_with('_') || t.contains("__") {
        return None;
    }
    let mut value: u128 = 0;
    for c in t.chars().filter(|c| *c != '_') {
        let digit = c.to_digit(base)?;
        value = value
            .checked_mul(u128::from(base))?
            .checked_add(u128::from(digit))?;
    }
    Some((negative, value))
}

/// Python's `float(text)` of a string: the text rules above, one `_` may sit between two
/// digits, and `inf`, `infinity` and `nan` (any case, with a sign) are numbers. None when
/// Python raises `ValueError`.
pub fn python_float(text: &str) -> Option<f64> {
    let ascii = to_ascii(text)?;
    let body = strip_ascii_space(&ascii);
    let unsigned = body.strip_prefix(['+', '-']).unwrap_or(body);
    let lower = unsigned.to_ascii_lowercase();
    if matches!(lower.as_str(), "inf" | "infinity" | "nan") {
        return body.to_ascii_lowercase().parse().ok();
    }
    // digits, then an optional point and digits, then an optional exponent
    let bytes = unsigned.as_bytes();
    let digits = |at: &mut usize| -> bool {
        let start = *at;
        while *at < bytes.len() {
            match bytes[*at] {
                b'0'..=b'9' => *at += 1,
                b'_' if *at > start && bytes.get(*at + 1).is_some_and(u8::is_ascii_digit) => {
                    *at += 1;
                }
                _ => break,
            }
        }
        *at > start
    };
    let mut at = 0;
    let whole = digits(&mut at);
    let mut fraction = false;
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        fraction = digits(&mut at);
    }
    if !whole && !fraction {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        if !digits(&mut at) {
            return None;
        }
    }
    if at != bytes.len() {
        return None;
    }
    let sign = if body.starts_with('-') { "-" } else { "" };
    format!("{sign}{}", unsigned.replace('_', "")).parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values printed by `int()` / `float()` of Python 3.13.

    #[test]
    fn python_int_reads_other_scripts_digits_and_ascii_white_space_only() {
        assert_eq!(
            PyInt::parse(" +\u{663}\u{664} \t").map(|v| v.text()),
            Some("34".into())
        );
        assert_eq!(
            PyInt::parse("\u{ff11}_\u{ff10}").map(|v| v.text()),
            Some("10".into())
        );
        assert_eq!(
            PyInt::parse("\u{3000}-0\u{a0}").map(|v| v.text()),
            Some("0".into())
        );
        // int("\x1c +٣٤ \x1f") raises: \x1c..\x1f are not dropped around a number.
        assert!(PyInt::parse("\u{1c} +\u{663}\u{664} \u{1f}").is_none());
        assert!(PyInt::parse("1__0").is_none());
        assert!(PyInt::parse("0x10").is_none());
        assert!(PyInt::parse("\u{bd}").is_none());
        assert_eq!(python_int("99999999999999999999"), Some(i64::MAX));
        assert_eq!(python_int("-99999999999999999999"), Some(i64::MIN));
    }

    #[test]
    fn python_float_reads_other_scripts_digits_and_ascii_white_space_only() {
        assert_eq!(python_float(" \u{663}.\u{665}\u{2003}"), Some(3.5));
        assert_eq!(python_float(" Infinity\u{85}"), Some(f64::INFINITY));
        // float("\x1e٣.٥\x1d") and float("\x1c7") raise.
        assert!(python_float("\u{1e}\u{663}.\u{665}\u{1d}").is_none());
        assert!(python_float("\u{1c}7").is_none());
        assert!(python_float("1_.5").is_none());
        assert!(python_float("\u{1c}").is_none());
    }
}
