// SPDX-License-Identifier: GPL-3.0-only

//! Reading one setting from the file's JSON.

use super::*;

/// One saved setting as held in memory (Python `_parse_entry`); an error means the setting
/// can't be read and falls back to its default.
pub(super) fn parse_entry(entry: &Json) -> std::result::Result<Entry, String> {
    let obj = entry.as_object().ok_or("not an entry")?;
    let type_name = obj
        .get("data_type")
        .and_then(Json::as_str)
        .ok_or("data_type")?;
    let data_type = PropertyType::from_name(type_name).ok_or("unknown data_type")?;
    let raw = obj.get("value").ok_or("value")?;
    let value = parse_value(data_type, raw)?;
    let properties = obj
        .get("properties")
        .and_then(Json::as_object)
        .ok_or("properties")?
        .clone();
    let expose = truthy(obj.get("expose").ok_or("expose")?);
    Ok(Entry {
        value,
        data_type,
        description: String::new(),
        properties,
        expose,
        registered: false,
        default: None,
    })
}

pub(super) fn parse_value(
    data_type: PropertyType,
    raw: &Json,
) -> std::result::Result<Value, String> {
    use PropertyType as T;
    let bad = || format!("not a {} value: {raw}", data_type.name());
    if !data_type.is_text_form() {
        return Ok(Value::Json(raw.clone()));
    }
    match data_type {
        T::Bool => {
            // Saved as "True"/"False": anything else is unreadable, not False.
            match raw {
                Json::Bool(b) => Ok(Value::Bool(*b)),
                Json::String(s) if s.eq_ignore_ascii_case("true") => Ok(Value::Bool(true)),
                Json::String(s) if s.eq_ignore_ascii_case("false") => Ok(Value::Bool(false)),
                _ => Err(bad()),
            }
        }
        T::Int => match raw {
            Json::String(s) => parse_py_int(s).map(Value::Int).ok_or_else(bad),
            Json::Number(n) => number_to_int(n).map(Value::Int).ok_or_else(bad),
            Json::Bool(b) => Ok(Value::Int(i64::from(*b))),
            _ => Err(bad()),
        },
        T::Float => match raw {
            Json::String(s) => python_float(s).map(Value::Float).ok_or_else(bad),
            Json::Number(n) => n.as_f64().map(Value::Float).ok_or_else(bad),
            Json::Bool(b) => Ok(Value::Float(f64::from(u8::from(*b)))),
            _ => Err(bad()),
        },
        T::HatDirection => raw
            .as_str()
            .and_then(HatDirection::from_name)
            .map(Value::Hat)
            .ok_or_else(bad),
        T::String | T::Selection => match raw {
            // An empty value has no text; it loads as "".
            Json::Null => Ok(Value::Text(String::new())),
            Json::String(s) => Ok(Value::Text(s.clone())),
            _ => Err(bad()),
        },
        T::Path => raw.as_str().map(Value::path).ok_or_else(bad),
        _ => raw
            .as_str()
            .map(|s| Value::Text(s.to_owned()))
            .ok_or_else(bad),
    }
}

/// Python `int(number)`: a float is cut toward zero.
fn number_to_int(n: &Number) -> Option<i64> {
    if let Some(i) = n.as_i64() {
        return Some(i);
    }
    let f = n.as_f64()?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "range checked just above; Python int() cuts toward zero"
    )]
    (f.is_finite() && f.abs() < 9.0e18).then(|| f.trunc() as i64)
}
