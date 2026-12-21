// SPDX-License-Identifier: GPL-3.0-only

//! Send OSC's own backend calls (`action_plugins/send_osc/model.py`), typed: the action's
//! fields as `_from_xml` reads them ([`SendOscCalls::state`]), the targets of the OSC device
//! file (`targets`), why the action can't send (`cant_send_text`) and writing what the
//! editor's rule changed (`write`). Nothing is sent: the targets and the can't-send
//! text come from [`OscWorld`].
//!
//! The two notices the editor follows while open (OSC Setup renaming a target, OSC output on
//! or off; Python's `init`) are the Qt model's own connections, not backend calls.

use std::sync::Arc;

use serde_json::Value;

use gremlin_core::action_write::{read_float_or, read_string_or};
use gremlin_core::osc_files::VALUE_TYPES;
use gremlin_core::profile_xml::Element;
use gremlin_core::py_repr::{float_repr, value_str};
use gremlin_core::pyjson::{self, Style};

use crate::action_editors::send_osc::ValueRow;
use crate::editor_error::EditorError;

use super::fields::set_property;
use super::rest_world::{action_of, py_float_of};
use super::{CallCx, RustEditorBackend};

/// One target of the OSC device file as the editor shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscTarget {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: String,
}

/// What Send OSC reads from outside the profile.
pub trait OscWorld: Send + Sync {
    /// `_targets()`: the OSC device file's targets (none when it can't be read).
    fn targets(&self) -> Vec<OscTarget>;
    /// `output.osc_cant_send_text(target, name=name) or ""`.
    fn cant_send_text(&self, target: &str, name: &str) -> String;
}

/// The id of "reply to the last sender" (`osc_output.REPLY`).
const REPLY: &str = "reply";

/// Send OSC's calls.
pub struct SendOscCalls {
    world: Arc<dyn OscWorld>,
}

/// Registers Send OSC's calls with the backend (Python `register_tag`).
pub fn register(backend: &RustEditorBackend, world: Arc<dyn OscWorld>) {
    backend.set_family(Arc::new(SendOscCalls { world }));
}

impl RustEditorBackend {
    /// Send OSC's calls ([`register`]).
    pub fn osc(&self) -> Result<Arc<SendOscCalls>, EditorError> {
        self.family()
    }
}

/// The action's data as Python's `_from_xml` reads it (`osc_state`).
#[derive(Clone, Debug, PartialEq)]
pub struct OscState {
    pub target: String,
    pub target_name: String,
    pub address: String,
    pub values: Vec<ValueRow>,
    pub input_min: f64,
    pub input_max: f64,
}

/// What an editor's rule changed (`osc_write`): each field given is assigned, in this order;
/// a target goes through the data's own setter (which clears and refreshes the saved name),
/// so a name is only taken when no target is given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OscChanges {
    pub target: Option<String>,
    pub target_name: Option<String>,
    pub address: Option<String>,
    pub values: Option<Vec<ValueRow>>,
    pub input_min: Option<f64>,
    pub input_max: Option<f64>,
}

impl OscChanges {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

fn unreadable(name: &str) -> EditorError {
    EditorError::ProfileData(format!("Property '{name}' can't be read"))
}

/// `clean_values` of one entry: the source is `input` or `fixed`, the type one of the known
/// types or `auto`.
fn clean_row(source: &str, value: String, kind: &str) -> ValueRow {
    let kind = if VALUE_TYPES.contains(&kind) {
        kind
    } else {
        "auto"
    };
    ValueRow {
        source: if source == "input" { "input" } else { "fixed" }.to_owned(),
        value,
        kind: kind.to_owned(),
    }
}

/// `clean_values` of the stored list: each entry a dict, its source, value text and type
/// made valid.
fn clean_values(raw: &Value) -> Vec<ValueRow> {
    let truthy = |v: &Value| match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        Value::Bool(true) => true,
    };
    let mut out = Vec::new();
    for entry in raw.as_array().map(Vec::as_slice).unwrap_or_default() {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let source = entry
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let kind = match entry.get("type") {
            Some(v) if truthy(v) => value_str(v),
            _ => "auto".to_owned(),
        };
        let value = match entry.get("value") {
            None | Some(Value::Null) => String::new(),
            Some(v) => value_str(v),
        };
        out.push(clean_row(source, value, &kind));
    }
    out
}

fn read_data(action: &Element) -> Result<OscState, EditorError> {
    let target = read_string_or(action, "target", REPLY).ok_or_else(|| unreadable("target"))?;
    let target_name =
        read_string_or(action, "target-name", "").ok_or_else(|| unreadable("target-name"))?;
    let address = read_string_or(action, "address", "").ok_or_else(|| unreadable("address"))?;
    let raw = read_string_or(action, "values", "[]").ok_or_else(|| unreadable("values"))?;
    let raw = if raw.is_empty() { "[]" } else { raw.as_str() };
    let parsed = pyjson::parse(raw).unwrap_or(Value::Null);
    let input_min =
        read_float_or(action, "input-min", 0.0).ok_or_else(|| unreadable("input-min"))?;
    let input_max =
        read_float_or(action, "input-max", 1.0).ok_or_else(|| unreadable("input-max"))?;
    Ok(OscState {
        target,
        target_name,
        address,
        values: clean_values(&parsed),
        input_min,
        input_max,
    })
}

fn write_data(action: &mut Element, d: &OscState) {
    set_property(action, "target", "string", &d.target);
    set_property(action, "target-name", "string", &d.target_name);
    set_property(action, "address", "string", &d.address);
    let rows = Value::Array(d.values.iter().map(ValueRow::json).collect());
    let values = pyjson::dumps(&rows, &Style::DEFAULT);
    set_property(action, "values", "string", &values);
    set_property(action, "input-min", "float", &float_repr(d.input_min));
    set_property(action, "input-max", "float", &float_repr(d.input_max));
}

/// A limit as Python's `float(...)` took it: a value with no JSON form (NaN, infinity)
/// crossed as null and raised.
fn finite(value: f64) -> Result<f64, EditorError> {
    if value.is_finite() {
        Ok(value)
    } else {
        py_float_of(&Value::Null)
    }
}

impl SendOscCalls {
    /// `refresh_target_name`: the target's current name when its id is still a target.
    fn refresh_target_name(d: &mut OscState, targets: &[OscTarget]) {
        if d.target == REPLY {
            return;
        }
        if let Some(t) = targets.iter().find(|t| t.id == d.target) {
            if t.name != d.target_name {
                d.target_name = t.name.clone();
            }
        }
    }

    /// The assignments of `_write`, in Python's order; the error stops the rest.
    fn apply(
        d: &mut OscState,
        changed: &OscChanges,
        targets: &[OscTarget],
    ) -> Result<(), EditorError> {
        if let Some(value) = &changed.target {
            if *value != d.target {
                d.target = value.clone();
                d.target_name = String::new();
                Self::refresh_target_name(d, targets);
            }
        } else if let Some(value) = &changed.target_name {
            d.target_name = value.clone();
        }
        if let Some(value) = &changed.address {
            d.address = value.clone();
        }
        if let Some(rows) = &changed.values {
            d.values = rows
                .iter()
                .map(|r| clean_row(&r.source, r.value.clone(), &r.kind))
                .collect();
        }
        if let Some(value) = changed.input_min {
            d.input_min = finite(value)?;
        }
        if let Some(value) = changed.input_max {
            d.input_max = finite(value)?;
        }
        Ok(())
    }

    /// `osc_state`: the action's fields as they are now.
    pub fn state(&self, cx: &CallCx<'_>) -> Result<OscState, EditorError> {
        cx.with_action(|m, id| read_data(action_of(m, id)?))
    }

    /// `osc_targets`: the targets of the OSC device file, read now.
    pub fn targets(&self) -> Vec<OscTarget> {
        self.world.targets()
    }

    /// `osc_cant_send`: why the action can't send ("" when it can).
    pub fn cant_send_text(&self, cx: &CallCx<'_>) -> Result<String, EditorError> {
        cx.with_action(|m, id| {
            let d = read_data(action_of(m, id)?)?;
            Ok((d.target, d.target_name))
        })
        .map(|(target, name)| self.world.cant_send_text(&target, &name))
    }

    /// `osc_write`: what a rule changed, into the action's data (any change given is an
    /// edit, as Python's assignments were).
    pub fn write(&self, cx: &CallCx<'_>, changed: &OscChanges) -> Result<(), EditorError> {
        // The device file is read before the profile is (the world never calls the port).
        let targets = if changed.target.is_some() {
            self.world.targets()
        } else {
            Vec::new()
        };
        cx.with_action(|m, id| {
            let mut d = read_data(action_of(m, id)?)?;
            let result = Self::apply(&mut d, changed, &targets);
            if !changed.is_empty() {
                m.edit_action(id, |a| write_data(a, &d));
            }
            result
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
/// A recorded `osc_write` holds Python's values; the typed call takes them as the editor
/// sends them (a limit that is no number raises in the reading, as `float()` did).
#[cfg(test)]
pub(crate) fn golden(
    backend: &super::RustEditorBackend,
    handle: crate::action_editor_host::Handle,
    name: &str,
    args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::editor_error::EditorError>> {
    use serde_json::json;
    let answer = |f: &dyn Fn(&CallCx<'_>) -> Result<Value, EditorError>| {
        backend
            .on_editor(handle, f)
            .map(|answer| answer.unwrap_or(Value::Null))
    };
    Some(match name {
        "osc_state" => answer(&|cx| {
            let d = cx.backend.osc()?.state(cx)?;
            Ok(json!({
                "target": d.target,
                "target_name": d.target_name,
                "address": d.address,
                "values": d.values.iter().map(ValueRow::json).collect::<Vec<_>>(),
                "input_min": d.input_min,
                "input_max": d.input_max,
            }))
        }),
        "osc_targets" => answer(&|cx| {
            Ok(Value::Array(
                cx.backend
                    .osc()?
                    .targets()
                    .iter()
                    .map(|t| json!({"id": t.id, "name": t.name, "host": t.host, "port": t.port}))
                    .collect(),
            ))
        }),
        "osc_cant_send" => answer(&|cx| Ok(json!(cx.backend.osc()?.cant_send_text(cx)?))),
        "osc_write" => answer(&|cx| {
            let given = args
                .first()
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let text = |key: &str| given.get(key).map(value_str);
            let float = |key: &str| given.get(key).map(py_float_of).transpose();
            let changed = OscChanges {
                target: text("target"),
                target_name: text("target_name"),
                address: text("address"),
                values: given.get("values").map(clean_values),
                input_min: float("input_min")?,
                input_max: float("input_max")?,
            };
            cx.backend.osc()?.write(cx, &changed)?;
            Ok(Value::Null)
        }),
        _ => return None,
    })
}
