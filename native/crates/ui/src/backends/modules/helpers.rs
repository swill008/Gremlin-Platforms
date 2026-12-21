// SPDX-License-Identifier: GPL-3.0-only

//! Small helpers of the page's rules: claim names, file stamps, the picture state's files and
//! the config values.

use std::collections::BTreeMap;
use std::path::Path;

use base64::Engine as _;
use gremlin_core::config::Value as CfgValue;
use gremlin_core::modules::{Claim, Kind};
use serde_json::{json, Value};

use super::world::ModulesWorld;
use crate::driver_input_window::Key;

/// `claim.claim_friendly(claim, kind, hid)`.
pub(super) fn claim_friendly(
    world: &dyn ModulesWorld,
    claim: &Claim,
    kind: &str,
    hid: i64,
) -> String {
    let kind = match kind {
        "button" => Kind::Button,
        "axis" => Kind::Axis,
        "hat" => Kind::Hat,
        "key" => Kind::Key,
        _ => return String::new(),
    };
    let Ok(number) = u32::try_from(hid) else {
        return String::new();
    };
    claim.friendly_with(kind, number, &|k, n| world.osc_uid_of(k, n))
}

/// The module file's stamp: (mtime in ns, size).
pub(super) fn stamp_of(path: &Path) -> Option<(i64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let ns = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((i64::try_from(ns).ok()?, i64::try_from(meta.len()).ok()?))
}

/// `base64.b64encode` of each file, as the models carry a picture state.
pub(super) fn encode_files(files: &BTreeMap<String, Vec<u8>>) -> Value {
    let engine = base64::engine::general_purpose::STANDARD;
    Value::Object(
        files
            .iter()
            .map(|(name, data)| (name.clone(), Value::String(engine.encode(data))))
            .collect(),
    )
}

/// `_unb64`.
pub(super) fn decode_files(files: Option<&Value>) -> BTreeMap<String, Vec<u8>> {
    let engine = base64::engine::general_purpose::STANDARD;
    files
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(name, text)| {
                    let data = engine.decode(text.as_str()?).ok()?;
                    Some((name.clone(), data))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(super) fn config_json(value: &CfgValue) -> Value {
    match value {
        CfgValue::Text(s) | CfgValue::Path(s) => Value::String(s.clone()),
        CfgValue::Int(i) => json!(i),
        CfgValue::Float(f) => json!(f),
        CfgValue::Bool(b) => json!(b),
        CfgValue::Json(v) => v.clone(),
        CfgValue::Hat(_) => Value::Null,
    }
}

pub(super) fn config_value(value: &Value) -> CfgValue {
    match value {
        Value::String(s) => CfgValue::Text(s.clone()),
        Value::Bool(b) => CfgValue::Bool(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => CfgValue::Int(i),
            None => CfgValue::Float(n.as_f64().unwrap_or(0.0)),
        },
        other => CfgValue::Json(other.clone()),
    }
}
