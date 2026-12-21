// SPDX-License-Identifier: GPL-3.0-only

//! Small Python rules the tester's files and messages follow: `int()` of a value, and the
//! core's `str()` and truthiness of a JSON value under the names the tester uses.

use serde_json::Value;

pub use gremlin_core::json_value::truthy;
pub use gremlin_core::py_repr::value_str as py_str;

/// Python `int(value)` for a value the shape check let through (number or numeric text);
/// `None` when it is not convertible.
pub fn to_int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_u64().map(|u| u as i64))
            .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f as i64)),
        Value::String(s) => {
            let t = s.trim();
            let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'_') {
                return None;
            }
            if digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
                return None;
            }
            t.replace('_', "").parse::<i64>().ok()
        }
        _ => None,
    }
}

/// Python `x or 0` then `int(...)`: a falsy value is 0.
pub fn int_or_zero(value: Option<&Value>) -> i64 {
    match value {
        Some(v) if truthy(v) => to_int(v).unwrap_or(0),
        _ => 0,
    }
}

/// Python `str.casefold()` (the one owner is `gremlin_core::pytext`).
pub fn casefold(text: &str) -> String {
    gremlin_core::pytext::casefold(text)
}

/// Python `" ".join(str(name).split()).casefold()`.
pub fn norm_name(text: &str) -> String {
    casefold(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn str_of_values() {
        assert_eq!(py_str(&json!(null)), "None");
        assert_eq!(py_str(&json!(true)), "True");
        assert_eq!(py_str(&json!(3)), "3");
        assert_eq!(py_str(&json!(1.0)), "1.0");
        assert_eq!(py_str(&json!(1.5)), "1.5");
        assert_eq!(py_str(&json!(["a", 1])), "['a', 1]");
        assert_eq!(py_str(&json!({"k": null})), "{'k': None}");
    }

    #[test]
    fn int_conversion() {
        assert_eq!(to_int(&json!("12")), Some(12));
        assert_eq!(to_int(&json!(" -4 ")), Some(-4));
        assert_eq!(to_int(&json!("1_0")), Some(10));
        assert_eq!(to_int(&json!("0x1")), None);
        assert_eq!(to_int(&json!(2.9)), Some(2));
        assert_eq!(int_or_zero(Some(&json!(null))), 0);
        assert_eq!(int_or_zero(Some(&json!(""))), 0);
        assert_eq!(int_or_zero(Some(&json!("7"))), 7);
        assert_eq!(int_or_zero(None), 0);
    }

    #[test]
    fn names_normalise() {
        assert_eq!(norm_name("  Foo   BAR "), "foo bar");
    }
}
