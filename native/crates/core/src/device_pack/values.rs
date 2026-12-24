// SPDX-License-Identifier: GPL-3.0-only

//! Value helpers (`bool(x)`, `str(x)`, `int(x)`, names and the module text).

use serde_json::Value;

use super::*;

use crate::json_value::truthy;

// ---- small value helpers --------------------------------------------------

/// The text of a JSON value.
pub(super) fn py_str(v: &Value) -> String {
    match v {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `str(a or b or ... or "")`.
pub(super) fn first_text(vals: &[Option<&Value>]) -> String {
    vals.iter()
        .flatten()
        .find(|v| truthy(v))
        .map(|v| py_str(v))
        .unwrap_or_default()
}

/// The whole number of a JSON value (None: it has none).
pub(super) fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite() && f.abs() < 9.0e18)
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// The whole number of a JSON value, or the plain reason it has none (`the number 'x1' in the
/// file isn't a whole number`).
pub(super) fn py_int_strict(v: &Value) -> Result<i64, String> {
    py_int(v).ok_or_else(|| match v {
        Value::String(s) => format!("the number '{s}' in the file isn't a whole number"),
        Value::Number(n) => format!("the number {n} in the file isn't a whole number"),
        // null, a Yes or No value, a list or a set of settings: no number to quote.
        _ => "a value in the file isn't a whole number".to_owned(),
    })
}

/// `" ".join(text.split())`.
pub(super) fn collapse(text: &str) -> String {
    crate::naming::clean(text)
}

pub(super) fn object(v: Option<&Value>) -> Option<&Doc> {
    v.and_then(Value::as_object)
}

/// A dict's value, or `{}`.
pub(super) fn dict_of(v: Option<&Value>) -> Doc {
    object(v).cloned().unwrap_or_default()
}

/// `Path(text).name`: the last part, either separator; "" for "." and "".
pub(crate) fn path_name(text: &str) -> String {
    let trimmed = text.trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or("");
    if name == "." {
        String::new()
    } else {
        name.to_owned()
    }
}

/// `Path(name).suffix`.
pub(super) fn suffix_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

pub(super) fn stem_of(name: &str) -> &str {
    &name[..name.len() - suffix_of(name).len()]
}

/// `json.dumps(doc, indent=2) + "\n"` (non-ASCII as `\uXXXX`).
pub fn module_text(doc: &Doc) -> String {
    let mut out = crate::device_zip::dumps_indent2(&Value::Object(doc.clone()));
    out.push('\n');
    out
}

#[cfg(test)]
mod strict_tests {
    use super::{collapse, py_int_strict};
    use serde_json::json;

    /// A null (or other non-number, non-text) value says "a value", not "the number null".
    /// Fails on the old code: null read "the number null in the file isn't a whole number".
    #[test]
    fn a_value_that_is_not_a_number_is_not_quoted_as_one() {
        for v in [json!(null), json!([1]), json!({})] {
            assert_eq!(
                py_int_strict(&v).unwrap_err(),
                "a value in the file isn't a whole number"
            );
        }
        assert_eq!(
            py_int_strict(&json!("x1")).unwrap_err(),
            "the number 'x1' in the file isn't a whole number"
        );
    }

    /// 02 S151: the squeeze is the naming rule's (`naming::clean`), so a device name written
    /// into a pack is trimmed and its runs of white space become one space.
    #[test]
    fn collapse_is_the_naming_rule() {
        assert_eq!(collapse(" A  B "), "A B");
        assert_eq!(collapse("\tA \u{a0}\n B"), "A B");
        assert_eq!(collapse("   "), "");
    }
}
