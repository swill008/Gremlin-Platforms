// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's answers as the JSON the Device Library window's backend gives
//! (LIB-VIEW): a device row (`_view`), a configuration (`_setup_out`), and the answers of
//! the operations (`_result(ok, error, **extra)`), each as the dict the old program built, so the
//! backend over the Rust owners answers in that form.
//! Spec: `claude/program-map/10-device-library.md`.
//!
//! `_result` always has `ok`, `error`, `warnings` and `notes`; what else an answer has
//! depends on the function that built it, so [`LibResult::json`] and [`OpResult::json`]
//! give those four and the caller (the backend) adds the rest by method.

use serde_json::{json, Map, Value};

use crate::library::{setup_title, DeviceRow, LibResult, RemovalPlan, SetupRow};
use crate::library_copy::OpResult;
use crate::library_profiles::ProfileRow;

fn strings(list: &[String]) -> Value {
    Value::Array(list.iter().map(|s| Value::String(s.clone())).collect())
}

/// `_setup_out(rec, setup)`: a configuration as the window reads it.
pub fn setup_json(s: &SetupRow) -> Value {
    let mut out = Map::new();
    out.insert("key".into(), json!(s.key));
    out.insert("device".into(), json!(s.device));
    out.insert("name".into(), json!(s.name));
    out.insert("title".into(), json!(setup_title(s)));
    out.insert("description".into(), json!(s.description));
    out.insert("madeBy".into(), json!(s.made_by));
    out.insert("made".into(), json!(s.made));
    out.insert("created".into(), json!(s.created));
    out.insert("origin".into(), json!(s.origin));
    out.insert("own".into(), json!(s.own));
    out.insert("reason".into(), json!(s.reason));
    out.insert("holds".into(), strings(&s.holds));
    out.insert("profiles".into(), Value::Array(s.profiles.clone()));
    out.insert("vjoys".into(), Value::Object(s.vjoys.clone()));
    out.insert("pack".into(), json!(s.pack));
    out.insert("history".into(), Value::Array(s.history.clone()));
    if let Some(covers) = &s.covers {
        out.insert("covers".into(), strings(covers));
        out.insert("moduleFile".into(), json!(s.module_file));
    }
    Value::Object(out)
}

/// `_view(doc)`'s row, with the key of the active configuration ("": none).
pub fn device_json(d: &DeviceRow) -> Value {
    json!({
        "key": d.key,
        "name": d.name,
        "description": d.description,
        "state": d.state,
        "guid": d.guid,
        "module": d.module,
        "builtIn": d.built_in,
        "ownName": d.own_name,
        "renamed": d.renamed,
        "seen": d.seen,
        "active": d.active.as_ref().map_or("", |a| a.setup.as_str()),
        "setups": d.setups.iter().map(setup_json).collect::<Vec<_>>(),
    })
}

/// `removal_plan`'s extra keys.
pub fn removal_json(plan: &RemovalPlan) -> [(&'static str, Value); 5] {
    [
        ("name", json!(plan.name)),
        ("shown", json!(plan.shown)),
        ("setups", json!(plan.setups)),
        ("module_file", json!(plan.module_file)),
        ("connected", json!(plan.connected)),
    ]
}

/// `{"path", "name", "open", "actions", "problem"}` (`problem`: why the file can't be read, "" when it can).
pub fn profile_json(row: &ProfileRow) -> Value {
    json!({
        "path": row.path,
        "name": row.name,
        "open": row.open,
        "actions": row.actions,
        "problem": row.problem,
    })
}

/// `_result(ok, error)`: `ok`, `error`, `warnings` and `notes`.
pub fn result_map(
    ok: bool,
    error: &str,
    warnings: &[String],
    notes: &[String],
) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("ok".into(), json!(ok));
    out.insert("error".into(), json!(error));
    out.insert("warnings".into(), strings(warnings));
    out.insert("notes".into(), strings(notes));
    out
}

impl LibResult {
    /// `_result(ok, error, warnings=..., notes=...)`.
    pub fn json(&self) -> Map<String, Value> {
        result_map(self.ok, &self.error, &self.warnings, &self.notes)
    }
}

impl OpResult {
    /// `_result(ok, error, warnings=..., notes=...)` of a Copy, Swap or plan answer; an Undo
    /// that asks first also carries `ask`, the question's title (10 S41).
    pub fn json(&self) -> Map<String, Value> {
        let mut out = result_map(self.ok, &self.error, &self.warnings, &self.notes);
        if !self.ask.is_empty() {
            out.insert("ask".into(), json!(self.ask));
        }
        out
    }
}
