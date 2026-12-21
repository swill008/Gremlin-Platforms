// SPDX-License-Identifier: GPL-3.0-only

//! What a parsed JSON value means as in the old program, the one owner: `bool(value)`, `a == b` and
//! `int(value)`. Text rules (`str`, `repr`) are `py_repr`'s; number reading from text is
//! `pyfloat`'s.

use serde_json::Value;

/// `bool(value)`: `None`, `False`, `0`, `0.0`, `""`, `[]` and `{}` are false.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// [`truthy`] of a value that may be missing (`d.get(key)`): a missing value is false.
pub fn truthy_opt(value: Option<&Value>) -> bool {
    value.is_some_and(truthy)
}

/// `a == b`: a bool is the number 0 or 1 (`True == 1`, `1 == 1.0`), lists item by item, dicts
/// without regard to key order; values of other kinds are never equal.
pub fn py_eq(a: &Value, b: &Value) -> bool {
    fn number(v: &Value) -> Option<f64> {
        match v {
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            Value::Number(n) => n.as_f64(),
            _ => None,
        }
    }
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return x == y;
    }
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| py_eq(v, w)))
        }
        _ => a == b,
    }
}

/// `int(value)`: a number cut toward zero, a bool as 0 or 1, text read as the old program read it
/// (`pyfloat::python_int`); `None` where there is no number.
pub fn to_int(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => crate::pyfloat::python_int(s),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The cases the private `truthy` / `py_truthy` copies (now removed) were written for.
    #[test]
    fn truthy_matches_the_removed_copies() {
        for falsy in [
            json!(null),
            json!(false),
            json!(0),
            json!(0.0),
            json!(-0.0),
            json!(""),
            json!([]),
            json!({}),
        ] {
            assert!(!truthy(&falsy), "{falsy}");
            assert!(!truthy_opt(Some(&falsy)), "{falsy}");
        }
        for true_ in [
            json!(true),
            json!(1),
            json!(-1),
            json!(0.5),
            json!(u64::MAX),
            json!(" "),
            json!("0"),
            json!("False"),
            json!([0]),
            json!({"a": null}),
        ] {
            assert!(truthy(&true_), "{true_}");
            assert!(truthy_opt(Some(&true_)), "{true_}");
        }
        assert!(!truthy_opt(None));
    }

    /// The cases of the removed `device_forget::py_equal`, `osc_rows::py_eq` and
    /// `osc_feedback_window::py_eq` copies.
    #[test]
    fn py_eq_matches_the_removed_copies() {
        assert!(py_eq(&json!([1, 0.0, true]), &json!([true, 0, 1.0])));
        assert!(!py_eq(&json!([1]), &json!([1, 2])));
        assert!(!py_eq(&json!("1"), &json!(1)));
        assert!(py_eq(
            &json!({"a": 1, "b": [2]}),
            &json!({"b": [2.0], "a": true})
        ));
        assert!(!py_eq(&json!({"a": 1}), &json!({"a": 1, "b": 2})));
        assert!(py_eq(&json!(null), &json!(null)));
        assert!(!py_eq(&json!(null), &json!(0)));
        assert!(!py_eq(&json!(false), &json!(null)));
        assert!(py_eq(&json!("x"), &json!("x")));
        assert!(!py_eq(&json!([]), &json!({})));
    }

    /// The cases of the removed `module_import::py_int` and `screen_saver_window` `py_int`.
    #[test]
    fn to_int_matches_the_removed_copies() {
        assert_eq!(to_int(&json!(true)), Some(1));
        assert_eq!(to_int(&json!(false)), Some(0));
        assert_eq!(to_int(&json!(7)), Some(7));
        assert_eq!(to_int(&json!(3.7)), Some(3));
        assert_eq!(to_int(&json!(-3.7)), Some(-3));
        assert_eq!(to_int(&json!(" 1_000 ")), Some(1000));
        assert_eq!(to_int(&json!("\u{663}")), Some(3));
        assert_eq!(to_int(&json!("1.5")), None);
        assert_eq!(to_int(&json!("")), None);
        assert_eq!(to_int(&json!(null)), None);
        assert_eq!(to_int(&json!([1])), None);
    }
}
