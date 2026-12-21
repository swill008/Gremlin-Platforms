// SPDX-License-Identifier: GPL-3.0-only

//! Result maps for QML and the cleaning of what QML hands in (`setSettings`, `_moves`, the
//! ticked guids), and the saved-profile maps.

use gremlin_core::library::PARTS;
use serde_json::{json, Map, Value};

use crate::device_library_window::{
    get, int_or_zero, py_int, py_str, s, str_or_empty, to_local_path, truthy, PART_LABELS,
    SPLIT_MAX, SPLIT_MIN,
};

/// A Result map for QML: always op, ok, error, warnings, notes (`_result`).
pub fn result(op: &str, value: &Value) -> Value {
    let mut out: Map<String, Value> = match value {
        Value::Object(m) => m.clone(),
        other => {
            let mut m = Map::new();
            m.insert("ok".to_owned(), json!(truthy(Some(other))));
            m
        }
    };
    out.insert("op".to_owned(), json!(op));
    out.entry("ok").or_insert(json!(true));
    out.entry("error").or_insert(json!(""));
    for key in ["warnings", "notes"] {
        let list = match out.get(key) {
            Some(Value::Array(a)) => Value::Array(a.clone()),
            Some(Value::String(t)) => {
                Value::Array(t.chars().map(|c| json!(c.to_string())).collect())
            }
            _ => json!([]),
        };
        out.insert(key.to_owned(), list);
    }
    Value::Object(out)
}

/// `min(_SPLIT_MAX, max(_SPLIT_MIN, float(share)))`.
pub fn clamp_split(share: f64) -> f64 {
    SPLIT_MAX.min(SPLIT_MIN.max(share))
}

/// What `setSettings` hands the Library: "keep" at least 1, the known parts, the folder as a
/// local path (`""` for none). `None` where Python raises (a "keep" that is not a number).
pub fn clean_settings(values: &Value) -> Option<Map<String, Value>> {
    let mut clean = Map::new();
    if let Some(keep) = get(values, "keep") {
        clean.insert("keep".to_owned(), json!(py_int(keep)?.max(1)));
    }
    if let Some(parts) = get(values, "default_parts") {
        let kept: Vec<Value> = parts
            .as_array()?
            .iter()
            .filter(|p| p.as_str().is_some_and(|t| PARTS.contains(&t)))
            .cloned()
            .collect();
        clean.insert("default_parts".to_owned(), Value::Array(kept));
    }
    if let Some(folder) = get(values, "folder") {
        let text = match folder.as_str() {
            Some(t) if !t.is_empty() => to_local_path(t).0,
            _ => String::new(),
        };
        clean.insert("folder".to_owned(), json!(text));
    }
    Some(clean)
}

/// `{int(k): int(v)}` (`_moves`), in Python's dict order (a repeated key keeps its first place,
/// the last value). `None` where Python raises.
pub fn moves(moves: &Value) -> Option<Vec<(i64, i64)>> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    if let Some(map) = moves.as_object() {
        for (k, v) in map {
            let key = py_int(&Value::String(k.clone()))?;
            let val = py_int(v)?;
            match out.iter_mut().find(|(a, _)| *a == key) {
                Some(slot) => slot.1 = val,
                None => out.push((key, val)),
            }
        }
    }
    Some(out)
}

/// The ticked guids as the owners take them: `[str(g) for g in guids if str(g)]`.
pub fn clean_guids(guids: &[Value]) -> Vec<String> {
    guids.iter().map(py_str).filter(|g| !g.is_empty()).collect()
}

/// `profilesUsing`, the part before the background read: the open profile's path, and the row
/// to keep (dropped when it has no bindings and the caller did not ask for it always).
pub fn profiles_open_row(row: Option<&Value>, always_open: bool) -> (String, Option<Value>) {
    let Some(row) = row else {
        return (String::new(), None);
    };
    let open_path = if truthy(Some(row)) {
        str_or_empty(row, "path")
    } else {
        String::new()
    };
    let keep = always_open || int_or_zero(row, "actions").unwrap_or(0) != 0;
    (open_path, keep.then(|| row.clone()))
}

/// `profilesUsing`, the Result the background work gives: the open row first, then the saved
/// profiles, each with its path as text.
pub fn profiles_result(row: Option<&Value>, found: &[Value]) -> Value {
    let rows = row.into_iter().chain(found.iter()).map(|p| {
        let mut m = p.as_object().cloned().unwrap_or_default();
        m.insert("path".to_owned(), json!(s(p, "path", "")));
        Value::Object(m)
    });
    json!({"ok": true, "profiles": Value::Array(rows.collect())})
}

/// The Library's `removal_plan` failing: what is still known (`removalPlan`).
pub fn removal_plan_fallback(dev: Option<&Value>) -> Value {
    json!({"module_file": dev.map_or_else(String::new, |d| s(d, "module", ""))})
}

/// `partList`: the parts, in the order they are shown.
pub fn part_list() -> Value {
    Value::Array(
        PART_LABELS
            .iter()
            .map(|(k, l)| json!({"key": k, "label": l}))
            .collect(),
    )
}
