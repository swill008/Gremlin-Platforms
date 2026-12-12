// SPDX-License-Identifier: GPL-3.0-only

//! OSC's input rows as the module file's `"inputs"` list loads them: the one owner of that
//! load (`gremlin/osc_rows.py` `OscRows.load_dict` -> `create`, `check_settings`,
//! `check_address`, `_lowest_free`). An entry that can't be read is skipped and handed back
//! in [`Loaded::skipped`] with its place in the list, as Python keeps it in `unreadable` for
//! Save to write back. Addresses fold with `core::pytext::casefold`, as Python's `casefold`.

use serde_json::Value;

use crate::event::InputType;
use crate::osc;
use crate::py_repr::value_str;

/// One loaded input: what the other systems look it up by.
#[derive(Clone, Debug, PartialEq)]
pub struct OscInput {
    /// The permanent id as the file gave it (Python keeps any truthy value as it is, a
    /// number too); None: the file gave none or a falsy one, so Python made a fresh
    /// `uuid4` that nothing can look up.
    pub uid: Option<Value>,
    pub input_type: InputType,
    /// The number (any integer, as Python's `int`).
    pub id: i64,
    pub address: String,
}

impl OscInput {
    /// The uid when it is text (what every lookup by a saved reference's uid compares).
    pub fn uid_text(&self) -> Option<&str> {
        self.uid.as_ref().and_then(Value::as_str)
    }
}

/// What a load gives: the rows, and the entries it couldn't read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
    pub rows: Vec<OscInput>,
    /// (place in the file's list, the entry as it is), in file order (`unreadable`).
    pub skipped: Vec<(usize, Value)>,
}

/// Python truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `a == b` for parsed JSON values (a bool is the number 0 or 1; 1 == 1.0).
fn py_eq(a: &Value, b: &Value) -> bool {
    let number = |v: &Value| match v {
        Value::Bool(x) => Some(f64::from(u8::from(*x))),
        Value::Number(n) => n.as_f64(),
        _ => None,
    };
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return x == y;
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| py_eq(v, w)))
        }
        _ => false,
    }
}

/// `_norm_value`: numbers compare as numbers, everything else as text.
#[derive(Clone, Debug, PartialEq)]
enum Norm {
    Num(f64),
    Text(String),
}

/// `OscRow.match_key`: two rows with the same key answer the same messages.
#[derive(Clone, Debug, PartialEq)]
struct MatchKey {
    address: String,
    cmd_mode: String,
    data: Vec<Norm>,
    source: i64,
}

/// What `check_settings` keeps for the load (the rest is only validated).
struct Settings {
    mode: String,
    cmd_mode: String,
    data: Vec<String>,
    source: i64,
    range: (f64, f64),
    enc_output: String,
}

const MODES: [&str; 4] = ["button", "axis", "change", "encoder"];
const ENC_FORMATS: [&str; 3] = ["auto", "direction", "signed"];
const ENC_OUTPUTS: [&str; 3] = ["axis", "pulse_cw", "pulse_ccw"];
const ENC_ACCELS: [&str; 4] = ["off", "low", "medium", "high"];
const CMD_MODES: [&str; 2] = ["message", "data"];
const MAX_DELAY_MS: i64 = 10_000;
const MAX_ENC_STEP: f64 = 2.0;

/// Python `float(value)` for a JSON value (not a bool): numbers and numeric text.
fn float_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Python `int(value)` for a JSON value (bools count as 0/1).
fn int_of(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite() && f.abs() < 9.0e18)
                // Truncates toward zero, as `int(1.9)`.
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn one_of(value: &Value, allowed: &[&str]) -> Option<String> {
    value
        .as_str()
        .filter(|s| allowed.contains(s))
        .map(str::to_owned)
}

fn norm(text: &str) -> Norm {
    match crate::pyfloat::python_float(text) {
        Some(n) if n.is_finite() => Norm::Num(n),
        _ => Norm::Text(text.to_owned()),
    }
}

/// `_deadzone`: (low, high) with -1 < low <= 0 <= high < 1.
fn deadzone_ok(value: &Value) -> bool {
    let Some([low, high]) = value.as_array().map(Vec::as_slice).and_then(|a| match a {
        [x, y] => Some([x, y]),
        _ => None,
    }) else {
        return false;
    };
    if low.is_boolean() || high.is_boolean() {
        return false;
    }
    match (float_of(low), float_of(high)) {
        (Some(l), Some(h)) if l.is_finite() && h.is_finite() => {
            -1.0 < l && l <= 0.0 && (0.0..1.0).contains(&h)
        }
        _ => false,
    }
}

/// `type_of_mode`: an encoder's type follows its output; axis mode is an axis.
fn type_of_mode(mode: &Value, enc_output: &Value) -> InputType {
    let is = |value: &Value, text: &str| value.as_str() == Some(text);
    if is(mode, "axis") || (is(mode, "encoder") && is(enc_output, "axis")) {
        InputType::JoystickAxis
    } else {
        InputType::JoystickButton
    }
}

/// `check_settings` over the settings an entry has, filled with the defaults. None: refused.
fn check_settings(entry: &serde_json::Map<String, Value>, kind: InputType) -> Option<Settings> {
    let get = |key: &str| entry.get(key);
    let mut out = Settings {
        mode: if kind == InputType::JoystickAxis {
            "axis"
        } else {
            "button"
        }
        .to_owned(),
        cmd_mode: "message".to_owned(),
        data: Vec::new(),
        source: 0,
        range: (0.0, 1.0),
        enc_output: "axis".to_owned(),
    };
    if let Some(v) = get("mode") {
        out.mode = one_of(v, &MODES)?;
    }
    if let Some(v) = get("cmd_mode") {
        out.cmd_mode = one_of(v, &CMD_MODES)?;
    }
    if let Some(v) = get("data") {
        out.data = match v {
            Value::Null => Vec::new(),
            Value::Array(items) => items.iter().map(value_str).collect(),
            _ => return None,
        };
    }
    if let Some(v) = get("source") {
        out.source = v.as_i64().filter(|n| *n >= 0)?;
    }
    for (key, slot) in [("range_min", 0), ("range_max", 1)] {
        if let Some(v) = get(key) {
            if v.is_boolean() {
                return None;
            }
            let f = float_of(v).filter(|f| f.is_finite())?;
            if slot == 0 {
                out.range.0 = f;
            } else {
                out.range.1 = f;
            }
        }
    }
    if let Some(v) = get("trigger") {
        if !(v.is_null() || v.is_boolean()) {
            return None;
        }
    }
    if let Some(v) = get("delay_ms") {
        if !v.is_null() && !v.as_i64().is_some_and(|n| (0..=MAX_DELAY_MS).contains(&n)) {
            return None;
        }
    }
    if let Some(v) = get("enc_format") {
        one_of(v, &ENC_FORMATS)?;
    }
    if let Some(v) = get("enc_output") {
        out.enc_output = one_of(v, &ENC_OUTPUTS)?;
    }
    if let Some(v) = get("enc_step") {
        if v.is_boolean() {
            return None;
        }
        float_of(v).filter(|f| f.is_finite() && *f > 0.0 && *f <= MAX_ENC_STEP)?;
    }
    if let Some(v) = get("invert") {
        v.as_bool()?;
    }
    if let Some(v) = get("deadzone") {
        if !deadzone_ok(v) {
            return None;
        }
    }
    if let Some(v) = get("enc_accel") {
        one_of(v, &ENC_ACCELS)?;
    }
    Some(out)
}

/// Loads the file's `"inputs"` entries like `OscRows.load_dict`: each entry added by
/// `create` in order, one that can't be added skipped. A type follows the entry's `mode`; an
/// id that is missing or taken becomes the lowest free number of its type.
pub fn load_inputs(entries: &Value) -> Loaded {
    let mut rows: Vec<(OscInput, MatchKey)> = Vec::new();
    let mut skipped = Vec::new();
    for (place, entry) in entries.as_array().into_iter().flatten().enumerate() {
        match create(entry, &rows) {
            Some(added) => rows.push(added),
            None => skipped.push((place, entry.clone())),
        }
    }
    Loaded {
        rows: rows.into_iter().map(|(row, _)| row).collect(),
        skipped,
    }
}

fn create(entry: &Value, rows: &[(OscInput, MatchKey)]) -> Option<(OscInput, MatchKey)> {
    let entry = entry.as_object()?;
    // The type: by name (an unknown name is refused), or a non-text value that only a
    // `mode` can replace.
    let mut kind: Option<InputType> = match entry.get("type") {
        None => Some(InputType::JoystickButton),
        Some(Value::String(name)) => Some(InputType::from_name(name).ok()?),
        Some(_) => None,
    };
    let has = |key: &str| entry.contains_key(key);
    if has("mode") {
        let wanted = type_of_mode(
            &entry["mode"],
            entry.get("enc_output").unwrap_or(&Value::from("axis")),
        );
        if kind != Some(wanted) {
            kind = Some(wanted);
        }
    }
    let raw_id = match entry.get("id") {
        None | Some(Value::Null) => None,
        Some(v) => Some(int_of(v)?),
    };
    // check_address: the text trimmed, refused with the reason osc.check gives.
    let address = match entry.get("label") {
        None => String::new(),
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Null) => String::new(),
        Some(_) => return None,
    };
    if !osc::check(&address, true).is_empty() {
        return None;
    }
    let kind = kind.filter(|k| matches!(k, InputType::JoystickAxis | InputType::JoystickButton))?;
    let settings = check_settings(entry, kind)?;
    if type_of_mode(
        &Value::from(settings.mode.clone()),
        &Value::from(settings.enc_output.clone()),
    ) != kind
    {
        return None;
    }
    if settings.range.0 == settings.range.1 {
        return None;
    }
    // `uid or None`: any truthy value is kept as it is.
    let uid = entry.get("uid").filter(|u| truthy(u)).cloned();
    if uid.as_ref().is_some_and(|u| {
        rows.iter()
            .any(|(r, _)| r.uid.as_ref().is_some_and(|x| py_eq(x, u)))
    }) {
        return None;
    }
    let taken = |id: i64| rows.iter().any(|(r, _)| r.input_type == kind && r.id == id);
    let id = match raw_id {
        Some(id) if !taken(id) => id,
        _ => (1..).find(|n| !taken(*n)).unwrap_or(1),
    };
    let key = MatchKey {
        address: crate::pytext::casefold(&address),
        cmd_mode: settings.cmd_mode.clone(),
        data: if settings.cmd_mode == "data" {
            settings.data.iter().map(|t| norm(t)).collect()
        } else {
            Vec::new()
        },
        source: settings.source,
    };
    if rows.iter().any(|(_, k)| *k == key) {
        return None;
    }
    Some((
        OscInput {
            uid,
            input_type: kind,
            id,
            address,
        },
        key,
    ))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn norm_reads_python_float_text() {
        assert_eq!(norm("1_0"), Norm::Num(10.0));
        assert_eq!(norm("\u{ff11}"), Norm::Num(1.0));
    }
}
