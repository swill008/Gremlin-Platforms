// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the calls to the backend and the JSON helpers of its data.

use super::*;

// ---- the backend --------------------------------------------------------------------------

/// A backend call; a Python raise (or no backend) is logged as `<what> raised: ...` and reads
/// as `None`.
pub(super) fn be(handle: u64, what: &str, name: &str, args: Vec<Value>) -> Option<Value> {
    let backend = backend_port::backend()?;
    match backend.call(handle, name, args) {
        Ok(v) => Some(v),
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

pub(super) fn be_bool(handle: u64, what: &str, name: &str, args: Vec<Value>) -> bool {
    be(handle, what, name, args)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub(super) fn trace_lines(handle: u64, lines: Vec<String>) {
    if !lines.is_empty() {
        be(handle, "trace", "trace", vec![json!(lines)]);
    }
}

/// A float as the backend takes it: NaN and infinities as text.
pub(super) fn num(value: f64) -> Value {
    if value.is_finite() {
        json!(value)
    } else if value.is_nan() {
        json!("nan")
    } else if value > 0.0 {
        json!("inf")
    } else {
        json!("-inf")
    }
}

pub(super) fn as_num(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(t) => match t.as_str() {
            "nan" => Some(f64::NAN),
            "inf" | "Infinity" => Some(f64::INFINITY),
            "-inf" | "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        },
        Value::Null => Some(f64::NAN),
        _ => None,
    }
}

pub(super) fn adv_json(adv: &Advanced) -> Value {
    json!({
        "id": adv.id,
        "deadzone": adv.deadzone.iter().map(|v| num(*v)).collect::<Vec<_>>(),
        "kind": adv.curve_kind,
        "points": adv.points.iter().map(|(x, y)| json!([num(*x), num(*y)])).collect::<Vec<_>>(),
        "symmetric": adv.symmetric,
    })
}

pub(super) fn adv_of(value: &Value, id: u64) -> Option<Advanced> {
    let dz = value.get("deadzone")?.as_array()?;
    let mut deadzone = [0.0; 4];
    for (slot, item) in deadzone.iter_mut().zip(dz) {
        *slot = as_num(item)?;
    }
    let mut points = Vec::new();
    for p in value.get("points")?.as_array()? {
        points.push((as_num(p.get(0)?)?, as_num(p.get(1)?)?));
    }
    Advanced::with_symmetric(
        id,
        deadzone,
        value.get("kind")?.as_str()?,
        points,
        value
            .get("symmetric")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    )
}

pub(super) fn str_of(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn int_of(value: &Value, name: &str) -> i64 {
    value.get(name).and_then(Value::as_i64).unwrap_or(0)
}
