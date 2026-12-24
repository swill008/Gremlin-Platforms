// SPDX-License-Identifier: GPL-3.0-only

//! Map to Logical Device's values (contract 3.2, 3.7; C-4 "Button 1 · Gear lever"): the input (a list of the
//! Logical Device's inputs of the kind the box takes, by their `choice_label`) and the input's name (its user label,
//! shared: every box that sends to the input shows it). Question 2 a: no kind change in this work; the list holds
//! only the box's own kind.

use serde_json::{json, Map, Value};

use gremlin_core::action_registry::BoxValue;
use gremlin_core::event::InputType;
use gremlin_core::flow_insert::shared_edit::SharedEdit;
use gremlin_core::logical_rows::LogicalRow;
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::shared_items::SharedRef;

use super::super::{CallCx, RustEditorBackend};
use super::{table, Choice, Seg, ValueFacts};
use crate::editor_error::EditorError;

const TAG: &str = "map-to-logical-device";

/// The input the box sends to: its kind and number.
fn target(action: &Element) -> (InputType, i64) {
    let kind = table::read(TAG, "logical_input_type", action)
        .and_then(|v| v.as_str().and_then(|s| InputType::from_name(s).ok()))
        .unwrap_or(InputType::JoystickButton);
    let id = table::read(TAG, "logical_input_id", action)
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    (kind, id)
}

fn row_of<'a>(facts: &'a ValueFacts, kind: InputType, id: i64) -> Option<&'a LogicalRow> {
    facts.logical.iter().find(|r| r.kind == kind && r.id == id)
}

/// The input's system name ("Button 1") when the Logical Device has no such row.
fn system_name(kind: InputType, id: i64) -> String {
    LogicalRow {
        kind,
        id,
        label: String::new(),
        uid: String::new(),
        user_label: String::new(),
        group: String::new(),
        hide_system: false,
    }
    .system_name()
}

fn value<'a>(values: &'a [BoxValue], key: &str) -> Option<&'a BoxValue> {
    values.iter().find(|v| v.key == key)
}

pub(super) fn segments(values: &[BoxValue], action: &Element, facts: &ValueFacts) -> Vec<Seg> {
    let (kind, id) = target(action);
    let row = row_of(facts, kind, id);
    let mut out = Vec::new();
    if let Some(v) = value(values, "input") {
        let text = row.map_or_else(|| system_name(kind, id), LogicalRow::system_name);
        out.push(Seg::of(v, text).red(row.is_none()));
    }
    if let (Some(v), Some(row)) = (value(values, "name"), row) {
        let name = row.second_name();
        if !name.is_empty() {
            out.push(Seg::of(v, name));
        }
    }
    out
}

/// The input the box sends to as a shared item (3.7): its uid and its choice label; None when the Logical Device has
/// no such input.
pub(super) fn shared_input(action: &Element, facts: &ValueFacts) -> Option<(SharedRef, String)> {
    let (kind, id) = target(action);
    let row = row_of(facts, kind, id)?;
    Some((SharedRef::LogicalInput(row.uid.clone()), row.choice_label()))
}

/// The Logical Device's inputs of the box's kind (question 2 a), by their `choice_label`; the box's input ticked.
pub(super) fn choices(
    cx: &CallCx<'_>,
    _value: &BoxValue,
    facts: &ValueFacts,
) -> Result<Vec<Choice>, EditorError> {
    let (kind, id) = cx.with_settings(|_, a| Ok(target(a)))?;
    let mut rows: Vec<&LogicalRow> = facts.logical.iter().filter(|r| r.kind == kind).collect();
    rows.sort_by_key(|r| r.id);
    let mut out: Vec<Choice> = rows
        .into_iter()
        .map(|r| Choice::normal(json!(r.id), r.choice_label(), r.id == id))
        .collect();
    if id > 0 && !out.iter().any(|c| c.ticked) {
        // A saved input the Logical Device no longer has: shown ticked, as the window shows it.
        out.push(Choice::normal(json!(id), system_name(kind, id), true));
    }
    Ok(out)
}

/// The box's input into the draft (the table field `logical_input_id`; its kind stays, question 2 a).
pub(super) fn write(
    backend: &RustEditorBackend,
    cx: &CallCx<'_>,
    value: &BoxValue,
    to: &Value,
    facts: &ValueFacts,
) -> Result<(), EditorError> {
    if value.key != "input" {
        return Err(EditorError::Refused(format!(
            "'{}' is shared: it changes every box that uses it.",
            value.key
        )));
    }
    let id = to
        .as_i64()
        .ok_or_else(|| EditorError::BadValue(format!("{to} is not an input number")))?;
    let (kind, _) = cx.with_settings(|_, a| Ok(target(a)))?;
    if row_of(facts, kind, id).is_none() {
        return Err(EditorError::Refused(format!(
            "Logical Device {} is not Found.",
            system_name(kind, id)
        )));
    }
    let mut values = Map::new();
    values.insert("logical_input_id".to_owned(), json!(id));
    backend
        .simple_write(cx.record.handle, &values)
        .map(|_| ())
}

/// The input's own name, its user label (S325): the Logical Device's rows keep their one rule (the text stripped,
/// the system name cleared, `set_user_label`), so nothing is refused here but an input that is gone.
pub(super) fn name_edit(uid: &str, text: &str, facts: &ValueFacts) -> Result<SharedEdit, String> {
    let Some(row) = facts.logical.iter().find(|r| r.uid == uid) else {
        return Err(format!("The Logical Device has no input {uid}."));
    };
    Ok(SharedEdit::LogicalName {
        uid: row.uid.clone(),
        name: text.to_owned(),
    })
}
