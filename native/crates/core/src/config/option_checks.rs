// SPDX-License-Identifier: GPL-3.0-only

//! The checks of an option's names and properties, and the version key.

use super::*;

pub(super) fn version_key() -> Key {
    (
        VERSION_KEY.0.to_owned(),
        VERSION_KEY.1.to_owned(),
        VERSION_KEY.2.to_owned(),
    )
}

/// Python `updater.is_newer`: dotted integers compared as tuples; unreadable is not newer.
pub(super) fn is_newer(latest: &str, running: &str) -> bool {
    fn tuple(text: &str) -> Option<Vec<i64>> {
        text.split('.').map(|p| p.trim().parse().ok()).collect()
    }
    matches!((tuple(latest), tuple(running)), (Some(l), Some(r)) if l > r)
}

/// Python `Configuration._validate`: names are lower-case letters, digits and `-`
/// (calibration keys are free).
pub(super) fn validate_names(section: &str, group: &str, name: &str) -> Result<()> {
    if section == "calibration" {
        return Ok(());
    }
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    if !ok(section) {
        return Err(err(format!("Invalid section name '{section}'.")));
    }
    if !ok(group) {
        return Err(err(format!("Invalid group name '{group}'.")));
    }
    if !ok(name) {
        return Err(err(format!("Invalid name '{name}'.")));
    }
    Ok(())
}

fn is_float(value: &Json) -> bool {
    json_float(value).is_some()
}

/// Python `_required_properties`.
pub(super) fn check_properties(
    data_type: PropertyType,
    props: &Map<String, Json>,
    key: &Key,
) -> Result<()> {
    // Python `_required_properties`: the property, the class `isinstance` is asked about.
    type Check = fn(&Json) -> bool;
    let int: (&str, Check) = ("<class 'int'>", |v| {
        v.is_i64() || v.is_u64() || v.is_boolean() || held_int(v)
    });
    let float: (&str, Check) = ("<class 'float'>", is_float);
    let required: Vec<(&str, (&str, Check))> = match data_type {
        PropertyType::Int => vec![("min", int), ("max", int)],
        PropertyType::Float => vec![("min", float), ("max", float)],
        PropertyType::Selection => {
            vec![("valid_options", ("<class 'list'>", |v| v.is_array()))]
        }
        PropertyType::Path => vec![("is_folder", ("<class 'bool'>", Json::is_boolean))],
        _ => Vec::new(),
    };
    for (name, (class, check)) in required {
        match props.get(name) {
            None => {
                return Err(err(format!(
                    "Missing property '{name}' of type {class} in entry '{}'",
                    key_repr(key)
                )));
            }
            Some(v) if !check(v) => {
                return Err(err(format!(
                    "Incorrect type for property '{name}', expected '{class}' but got '{}' in entry {}",
                    json_type_text(v),
                    key_repr(key)
                )));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// A big integer a file or a caller held as text (an `int` in Python).
fn held_int(v: &Json) -> bool {
    matches!(v, Json::String(s) if pyjson::held_literal(s).is_some() && !is_float(v))
}

/// Python's `str(type(value))` for a JSON value.
fn json_type_text(v: &Json) -> &'static str {
    Value::Json(v.clone()).python_type_text()
}
