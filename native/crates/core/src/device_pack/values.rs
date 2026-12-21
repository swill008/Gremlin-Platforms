// SPDX-License-Identifier: GPL-3.0-only

//! Python-shaped value helpers (`bool(x)`, `str(x)`, `int(x)`, names and the module text). Moved out of `device_pack.rs`, no change.

use serde_json::Value;

use super::*;

// ---- small Python-shaped helpers --------------------------------------------------

/// Python `bool(x)`.
pub(super) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `str(x)`.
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

/// Python `int(x)` for a JSON value (None: it raises).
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

/// Python `int(x)` that raises: the exception's message.
pub(super) fn py_int_strict(v: &Value) -> Result<i64, String> {
    py_int(v).ok_or_else(|| match v {
        Value::String(s) => format!("invalid literal for int() with base 10: '{s}'"),
        Value::Array(_) => {
            "int() argument must be a string, a bytes-like object or a real number, not 'list'"
                .to_owned()
        }
        Value::Object(_) => {
            "int() argument must be a string, a bytes-like object or a real number, not 'dict'"
                .to_owned()
        }
        other => format!("cannot convert {other} to int"),
    })
}

/// `" ".join(text.split())`.
pub(super) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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

/// `json.dumps(doc, indent=2) + "\n"` (non-ASCII as `\uXXXX`, as Python writes it).
pub fn module_text(doc: &Doc) -> String {
    let mut out = crate::device_zip::dumps_indent2(&Value::Object(doc.clone()));
    out.push('\n');
    out
}
