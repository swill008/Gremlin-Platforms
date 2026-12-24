// SPDX-License-Identifier: GPL-3.0-only

//! Send OSC's values (contract 3.2, 3.7; C-2, C-3, C-4): the target (the form's own choices), the target's address
//! ("host:port", shared: checked by Module Setup's own `check_target`), the address, the values summary and the
//! input range. Writes go through `SendOscCalls::write`, the form's own.

use serde_json::{json, Map, Value};

use gremlin_core::action_registry::BoxValue;
use gremlin_core::flow_insert::shared_edit::SharedEdit;
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::shared_items::SharedRef;

use super::super::send_osc::{read_data, OscChanges, OscState};
use super::super::CallCx;
use super::{number_text, Choice, Seg, ValueFacts};
use crate::action_editors::send_osc::{SendOscEditor, Target, REPLY};
use crate::editor_error::EditorError;
use crate::osc_server_window::check_target;

/// A text field of a target as OSC's files hold it (a port may be a number).
fn doc_text(doc: &Map<String, Value>, key: &str) -> String {
    match doc.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// The targets as the form takes them, from every reader's list (the pending one first, D-OWNERS 7.1).
fn targets(facts: &ValueFacts) -> Vec<Target> {
    facts
        .osc_targets
        .iter()
        .map(|t| Target {
            id: doc_text(t, "id"),
            name: doc_text(t, "name"),
            host: doc_text(t, "host"),
            port: doc_text(t, "port"),
        })
        .collect()
}

fn value<'a>(values: &'a [BoxValue], key: &str) -> Option<&'a BoxValue> {
    values.iter().find(|v| v.key == key)
}

/// The values summary (3.10 o): "Input value" when a value comes from the input, else the fixed values.
fn values_text(state: &OscState) -> String {
    if state.values.iter().any(|r| r.source == "input") {
        return "Input value".to_owned();
    }
    state
        .values
        .iter()
        .map(|r| r.value.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn segments(values: &[BoxValue], action: &Element, facts: &ValueFacts) -> Vec<Seg> {
    let Ok(state) = read_data(action) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let all = targets(facts);
    let held = all.iter().find(|t| t.id == state.target);
    if let Some(v) = value(values, "target") {
        let (text, gone) = if state.target == REPLY {
            ("Reply to sender".to_owned(), false)
        } else if let Some(t) = held {
            (t.name.clone(), false)
        } else if state.target_name.is_empty() {
            ("Missing target".to_owned(), true)
        } else {
            (state.target_name.clone(), true)
        };
        out.push(Seg::of(v, text).red(gone));
    }
    if let (Some(v), Some(t)) = (value(values, "target_address"), held) {
        out.push(Seg::of(v, format!("{}:{}", t.host, t.port)));
    }
    if let Some(v) = value(values, "address") {
        if !state.address.is_empty() {
            out.push(Seg::of(v, state.address.clone()));
        }
    }
    if let Some(v) = value(values, "values") {
        let text = values_text(&state);
        out.push(Seg::of(
            v,
            if text.is_empty() {
                v.label.to_owned()
            } else {
                text
            },
        ));
    }
    if let (Some(min), Some(max)) = (value(values, "min"), value(values, "max")) {
        out.push(Seg::of(min, number_text(&min.editor, state.input_min)));
        out.push(Seg::of(max, number_text(&max.editor, state.input_max)).after(" \u{2013} "));
    }
    out
}

/// The box's target as a shared item (3.7): its id and name; None for Reply to sender or a target that isn't there.
pub(super) fn shared_target(action: &Element, facts: &ValueFacts) -> Option<(SharedRef, String)> {
    let state = read_data(action).ok()?;
    let held = targets(facts).into_iter().find(|t| t.id == state.target)?;
    Some((SharedRef::OscTarget(held.id), held.name))
}

/// The form's own target choices (`SendOscEditor::target_choices`): every target, "Reply to sender", and a missing
/// target last by its saved name.
pub(super) fn choices(
    cx: &CallCx<'_>,
    _value: &BoxValue,
    facts: &ValueFacts,
) -> Result<Vec<Choice>, EditorError> {
    let state = cx.with_settings(|_, a| read_data(a))?;
    let current = state.target.clone();
    let mut form = SendOscEditor::new(
        state.target,
        state.target_name,
        state.address,
        state.values,
        state.input_min,
        state.input_max,
    );
    let listed = form
        .target_choices(&targets(facts))
        .result
        .map_err(|e| EditorError::Internal(format!("{e:?}")))?;
    Ok(listed
        .into_iter()
        .map(|c| {
            let id = c["id"].as_str().unwrap_or_default().to_owned();
            let ticked = id == current;
            Choice::normal(json!(id), c["name"].as_str().unwrap_or_default(), ticked)
        })
        .collect())
}

/// The address's check as it is typed (the form's `addressError`, `osc::check`).
pub(super) fn check_text(key: &str, text: &str) -> Result<Value, String> {
    if key == "address" {
        let why = gremlin_core::osc::check(text.trim(), false);
        if !why.is_empty() {
            return Err(why);
        }
    }
    Ok(json!(text))
}

/// One Send OSC value into the draft through the form's write.
pub(super) fn write(cx: &CallCx<'_>, value: &BoxValue, to: &Value) -> Result<(), EditorError> {
    let text = || {
        to.as_str()
            .map(str::to_owned)
            .ok_or_else(|| EditorError::BadValue(format!("{to} is not text")))
    };
    let number = || {
        to.as_f64()
            .ok_or_else(|| EditorError::BadValue(format!("{to} is not a number")))
    };
    let changes = match value.key {
        "target" => OscChanges {
            target: Some(text()?),
            ..OscChanges::default()
        },
        "address" => {
            let address = text()?;
            check_text("address", &address).map_err(EditorError::Refused)?;
            OscChanges {
                address: Some(address),
                ..OscChanges::default()
            }
        }
        "min" => OscChanges {
            input_min: Some(number()?),
            ..OscChanges::default()
        },
        "max" => OscChanges {
            input_max: Some(number()?),
            ..OscChanges::default()
        },
        other => {
            return Err(EditorError::NoSuchPart(format!(
                "Send OSC's '{other}' is not written in place"
            )))
        }
    };
    cx.backend.osc()?.write(cx, &changes)
}

/// The Send OSC box's "host:port" (C-2) checked by Module Setup's own check, with the target's own name and id and
/// every reader's list (3.7): split at its last ":", a missing port is the port's sentence.
pub(super) fn check_address(
    id: &str,
    text: &str,
    facts: &ValueFacts,
) -> Result<SharedEdit, String> {
    let Some(target) = facts.osc_targets.iter().find(|t| doc_text(t, "id") == id) else {
        return Err(format!("OSC target {id} is not Found."));
    };
    let typed = text.trim();
    let (host, port) = typed.rsplit_once(':').unwrap_or((typed, ""));
    let (_, host, port) = check_target(
        &doc_text(target, "name"),
        host,
        port,
        &facts.osc_targets,
        id,
    )?;
    Ok(SharedEdit::OscTargetAddress {
        id: id.to_owned(),
        host,
        port,
    })
}
