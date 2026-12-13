// SPDX-License-Identifier: GPL-3.0-only

//! How a wire's destination is described in short, for chips (`gremlin/modules/wiring.py`:
//! `vjoy_dest(..., short=True)`, `xbox_dest(..., short=True)`, `XBOX_SHORT`, `_input_short`)
//! and the claim reads they stand on (`gremlin/modules/claim.py`: `_ints`, `claim_ids`,
//! `claim_allows`, `kind_of`; `gremlin/axis_names.py`: `short_name`).
//!
//! The claim is the plain dict Python holds, so a bucket that is no list reads the way
//! Python's `for raw in values or []` reads it: a string's characters, a dict's keys, and a
//! `TypeError` for a bare number. The output module facts (`output.vjoy_module_name`,
//! `output.vjoy_claim`) come through [`DestFacts`].

use serde_json::Value;

use crate::error::ErrorText;

/// `wiring.NOT_CLAIMED`.
pub const NOT_CLAIMED: &str = "(not claimed)";
/// `wiring.NO_MODULE`.
pub const NO_MODULE: &str = "(no output module)";

/// What Python raised: its class name and `str(exc)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyRaise {
    pub class: &'static str,
    pub text: String,
}

impl PyRaise {
    fn type_error(text: String) -> Self {
        Self {
            class: "TypeError",
            text,
        }
    }
}

/// What the output modules hold (`gremlin/modules/output.py`).
pub trait DestFacts {
    /// `output.vjoy_module_name(vjoy_id)`: "" when no module drives it.
    fn vjoy_module_name(&self, vjoy_id: i64) -> String;
    /// `output.vjoy_claim(vjoy_id)`: the claim dict, `{}` when none.
    fn vjoy_claim(&self, vjoy_id: i64) -> Value;
}

/// Python's type name of a JSON value, as `TypeError` texts give it (a held big integer is
/// an int, a held `NaN` / `Infinity` a float).
fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(s) => match crate::pyjson::held_literal(s) {
            Some("NaN" | "Infinity" | "-Infinity") => "float",
            Some(_) => "int",
            None => "str",
        },
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// Python `bool(v)`.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `int(text)`: blanks around, one sign, decimal digits of any script with single `_`
/// between them. None for `ValueError` (and past the core wide int, `i128`, where Python's
/// int keeps going).
pub fn int_of_str(text: &str) -> Option<i128> {
    let t = crate::pytext::strip(text);
    let (negative, digits) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') {
        return None;
    }
    let mut value: i128 = 0;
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
        let d = crate::pytext::decimal_digit(c)?;
        value = value.checked_mul(10)?.checked_add(i128::from(d))?;
    }
    Some(if negative { -value } else { value })
}

/// Python `int(v)` of one JSON value as `crate::pyjson` reads it (a held big integer is its
/// digits, `NaN` / `Infinity` are floats). Ok(None) for `TypeError` / `ValueError`; Err for
/// the `OverflowError` of an infinite float, which `_ints` does not catch.
pub fn int_of(v: &Value) -> Result<Option<i128>, PyRaise> {
    Ok(match v {
        Value::Number(n) => match n.as_i64() {
            Some(i) => Some(i128::from(i)),
            None => match n.as_u64() {
                Some(u) => Some(i128::from(u)),
                // An integral float is exact in i128 up to its range.
                None => n.as_f64().map(|f| f.trunc() as i128),
            },
        },
        Value::Bool(b) => Some(i128::from(*b)),
        Value::String(s) => match crate::pyjson::held_literal(s) {
            Some("NaN") => None,
            Some("Infinity" | "-Infinity") => {
                return Err(PyRaise {
                    class: "OverflowError",
                    text: "cannot convert float infinity to integer".to_owned(),
                })
            }
            Some(digits) => digits.parse::<i128>().ok(),
            None => int_of_str(s),
        },
        _ => None,
    })
}

/// A whole number as `crate::pyjson` holds it: a JSON number within 64 bits, a held big
/// integer beyond.
pub fn int_json(n: i128) -> Value {
    if let Ok(i) = i64::try_from(n) {
        return Value::from(i);
    }
    if let Ok(u) = u64::try_from(n) {
        return Value::from(u);
    }
    crate::pyjson::parse(&n.to_string()).unwrap_or(Value::Null)
}

/// `claim._ints(values)`: the positive whole numbers of `for raw in values or []`, in order.
/// Err: the `TypeError` of iterating a bare number, the `OverflowError` of an infinite float.
pub fn ints(values: Option<&Value>) -> Result<Vec<i128>, PyRaise> {
    let Some(values) = values.filter(|v| truthy(v)) else {
        return Ok(Vec::new());
    };
    let raws: Vec<Value> = match values {
        Value::Array(a) => a.clone(),
        Value::String(s) if crate::pyjson::held_literal(s).is_none() => {
            s.chars().map(|c| Value::String(c.to_string())).collect()
        }
        Value::Object(o) => o.keys().map(|k| Value::String(k.clone())).collect(),
        other => {
            return Err(PyRaise::type_error(format!(
                "'{}' object is not iterable",
                type_name(other)
            )))
        }
    };
    let mut out = Vec::new();
    for raw in &raws {
        if let Some(n) = int_of(raw)?.filter(|n| *n > 0) {
            out.push(n);
        }
    }
    Ok(out)
}

/// `claim._BUCKET`.
fn bucket_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "button" => "buttons",
        "axis" => "axes",
        "hat" => "hats",
        "key" => "keys",
        _ => return None,
    })
}

/// `claim.claim_ids(claim, kind)`: claimed ids of one kind, sorted without repeats; `[]` for
/// an unknown kind or an empty claim. `claim` is the dict (any other value reads as Python's
/// falsy / missing `get`).
pub fn claim_ids(claim: &Value, kind: &str) -> Result<Vec<i128>, PyRaise> {
    let Some(bucket) = bucket_of(kind) else {
        return Ok(Vec::new());
    };
    let Value::Object(map) = claim else {
        return Ok(Vec::new());
    };
    if map.is_empty() {
        return Ok(Vec::new());
    }
    let mut ids = ints(map.get(bucket))?;
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// `claim.claim_allows(claim, kind, hid)` for a whole number.
pub fn claim_allows(claim: &Value, kind: &str, hid: i64) -> Result<bool, PyRaise> {
    Ok(claim_ids(claim, kind)?.contains(&i128::from(hid)))
}

/// `claim.kind_of(InputType(number))` for the seven `InputType` values: "key", "axis",
/// "button", "hat", "" (Mouse, Invalid), "button" (VirtualButton, by its name).
pub fn kind_of_type(input_type: i64) -> &'static str {
    match input_type {
        1 => "key",
        2 => "axis",
        3 | 6 => "button",
        4 => "hat",
        _ => "",
    }
}

/// `axis_names.short_name(number)`: "X" ... "S2", else "A<n>".
pub fn axis_short(number: i64) -> String {
    const SHORT: [&str; 8] = ["X", "Y", "Z", "Rx", "Ry", "Rz", "S1", "S2"];
    usize::try_from(number - 1)
        .ok()
        .and_then(|i| SHORT.get(i))
        .map_or_else(|| format!("A{number}"), |s| (*s).to_owned())
}

/// `wiring._input_short(input_type, input_id)`.
fn input_short(input_type: i64, input_id: i64) -> String {
    match kind_of_type(input_type) {
        "axis" => axis_short(input_id),
        "hat" => format!("H{input_id}"),
        _ => format!("B{input_id}"),
    }
}

/// `wiring.vjoy_dest(vjoy_id, InputType(input_type), input_id, short=True)`: "vJoy 3 B5",
/// with " (no output module)" or " (not claimed)" when it can't be sent. `input_type` is an
/// `InputType` value (1-7). Err: the claim's `TypeError`.
pub fn vjoy_dest_short(
    facts: &dyn DestFacts,
    vjoy_id: i64,
    input_type: i64,
    input_id: i64,
) -> Result<String, PyRaise> {
    // Map to vJoy treats keys as buttons.
    let input_type = if input_type == 1 { 3 } else { input_type };
    let kind = kind_of_type(input_type);
    let name = facts.vjoy_module_name(vjoy_id);
    let text = format!("vJoy {vjoy_id} {}", input_short(input_type, input_id));
    if name.is_empty() {
        return Ok(format!("{text} {NO_MODULE}"));
    }
    if !claim_allows(&facts.vjoy_claim(vjoy_id), kind, input_id)? {
        return Ok(format!("{text} {NOT_CLAIMED}"));
    }
    Ok(text)
}

/// `wiring.XBOX_SHORT`.
pub fn xbox_short_name(value: &str) -> Option<&'static str> {
    Some(match value {
        "left_stick_x" => "LSX",
        "left_stick_y" => "LSY",
        "right_stick_x" => "RSX",
        "right_stick_y" => "RSY",
        "left_trigger" => "LT",
        "right_trigger" => "RT",
        "a" => "A",
        "b" => "B",
        "x" => "X",
        "y" => "Y",
        "left_shoulder" => "LB",
        "right_shoulder" => "RB",
        "left_thumb" => "LS",
        "right_thumb" => "RS",
        "start" => "Str",
        "back" => "Bak",
        "guide" => "G",
        "dpad_up" => "U",
        "dpad_down" => "D",
        "dpad_left" => "L",
        "dpad_right" => "R",
        "dpad" => "Hat",
        _ => return None,
    })
}

/// `wiring.xbox_dest(pad, target, short=True)` for a text target: "Xbox 1 LT"; an unknown
/// target shows its first three characters (lower case), "xb" when empty. Python first asks
/// `XboxTarget.from_string` for the long label, whose `XboxError` for an unknown target is
/// made (so logged) though the short form doesn't use it.
pub fn xbox_dest_short(pad: i64, target: &str) -> String {
    let value = crate::pytext::lower(target);
    let key = crate::pytext::lower(crate::pytext::strip(&value)).replace('-', "_");
    if xbox_short_name(&key).is_none() {
        // The text is made where Python raises it; the error itself is dropped.
        let _ = ErrorText::made(format!("Unknown Xbox target '{value}'"));
    }
    xbox_dest_text(pad, &value)
}

/// [`xbox_dest_short`] for a target that already has a label: Python doesn't ask
/// `XboxTarget.from_string` then, so nothing is made or logged.
pub fn xbox_dest_labelled(pad: i64, target: &str) -> String {
    xbox_dest_text(pad, &crate::pytext::lower(target))
}

fn xbox_dest_text(pad: i64, value: &str) -> String {
    let short = match xbox_short_name(value) {
        Some(s) => s.to_owned(),
        None => {
            let head: String = value.chars().take(3).collect();
            if head.is_empty() {
                "xb".to_owned()
            } else {
                head
            }
        }
    };
    format!("Xbox {pad} {short}")
}

#[cfg(test)]
mod tests;
