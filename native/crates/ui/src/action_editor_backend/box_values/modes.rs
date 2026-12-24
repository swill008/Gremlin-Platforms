// SPDX-License-Identifier: GPL-3.0-only

//! Change Mode's and Condition's values (contract 3.2; C-4, C-7): Change Mode's type and its mode ("Switch to
//! Combat"; the profile's modes, then New Mode...), Condition's tests (a summary in core's words) and its all/any.

use serde_json::{json, Map, Value};

use gremlin_core::action_registry::{BoxValue, ValueEditor};
use gremlin_core::action_write::read_string;
use gremlin_core::health::Facts;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::Element;
use gremlin_core::usages;
use gremlin_core::usages::shared_items::SharedRef;

use super::super::{CallCx, RustEditorBackend};
use super::{table, Choice, ChoiceState, Own, Seg, ValueFacts};
use crate::editor_error::EditorError;

/// The words of the mode list's last row (C-7; question 4 a: the flow editor makes the mode at the top level, as
/// Manage Modes does, then picks it).
pub const NEW_MODE: &str = "New Mode...";

/// Change Mode's `<target-mode>` names.
fn target_modes(action: &Element) -> Vec<String> {
    table::read("change-mode", "target_modes", action)
        .and_then(|v| {
            v.as_array().map(|list| {
                list.iter()
                    .filter_map(|m| m.as_str().map(str::to_owned))
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// Change Mode's mode as a shared item (3.7): the mode it names, by name; None when it names none.
pub(super) fn shared_mode(action: &Element) -> Option<(SharedRef, String)> {
    let mode = target_modes(action).into_iter().find(|m| !m.is_empty())?;
    Some((SharedRef::Mode(mode.clone()), mode))
}

fn change_type(action: &Element) -> String {
    table::read("change-mode", "change_type", action)
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A Condition's tests in core's words (the words its stop reason says false, 16 S109).
fn tests_of(action: &Element, facts: &ValueFacts, own: Own<'_>) -> Vec<Option<String>> {
    let facts: &dyn Facts = facts.usage();
    usages::condition_tests(facts, action, Some(own.profile), own.device)
        .into_iter()
        .map(|t| t.map(|t| t.asks))
        .collect()
}

fn operator_words(stored: &str) -> &'static str {
    if stored.trim() == "any" {
        "any of"
    } else {
        "all of"
    }
}

pub(super) fn segments(
    values: &[BoxValue],
    action: &Element,
    facts: &ValueFacts,
    own: Own<'_>,
) -> Vec<Seg> {
    let mut out = Vec::new();
    if action.attribute("type") == Some("change-mode") {
        let kind = change_type(action);
        let modes = target_modes(action);
        for v in values {
            match v.key {
                "change_type" => out.push(Seg::of(
                    v,
                    table::list_text("change-mode", v.key, &json!(kind)),
                )),
                "target" if !modes.is_empty() => {
                    // "Switch to Combat"; a Cycle names its modes after the type.
                    let word = if kind == "Cycle" { " " } else { " to " };
                    out.push(Seg::of(v, modes.join(", ")).after(word));
                }
                _ => {}
            }
        }
        return out;
    }
    let tests = tests_of(action, facts, own);
    let mut tests_seg = None;
    let mut operator_seg = None;
    for v in values {
        match v.key {
            // No label as a stand-in: a Condition with no tests has no line (3.2 names none; the same rule as a Card).
            "tests" => {
                let text = match tests.as_slice() {
                    [] => String::new(),
                    [Some(asks)] => asks.clone(),
                    [None] => "1 test".to_owned(),
                    many => format!("{} tests", many.len()),
                };
                if !text.is_empty() {
                    tests_seg = Some(Seg::of(v, text));
                }
            }
            // Only with 2 or more tests (3.2).
            "operator" if tests.len() > 1 => {
                let stored = read_string(action, "logical-operator").unwrap_or_default();
                operator_seg = Some(Seg::of(v, operator_words(&stored)));
            }
            _ => {}
        }
    }
    // "any of 2 tests" (3.2): the operator's words come first, and the count follows them with a space.
    match (operator_seg, tests_seg) {
        (Some(mut op), Some(count)) => {
            // On the count's line, whichever line the declaration gave the operator.
            op.line = count.line;
            out.push(op);
            out.push(count.after(" "));
        }
        (None, Some(count)) => out.push(count),
        (Some(op), None) => out.push(op),
        (None, None) => {}
    }
    out
}

/// The profile's modes in Manage Modes' own order (parents before their children, as saved), Default first (C-7).
fn profile_order(model: &ProfileModel) -> Vec<String> {
    let mut names: Vec<String> = model.mode_list().iter().map(|m| m.name.clone()).collect();
    // Stable: only Default moves.
    names.sort_by_key(|name| name != "Default");
    names
}

pub(super) fn choices(cx: &CallCx<'_>, value: &BoxValue) -> Result<Vec<Choice>, EditorError> {
    match (cx.record.tag.as_str(), value.key) {
        ("change-mode", "target") => {
            let (modes, now) = cx.with_settings(|m, a| Ok((profile_order(m), target_modes(a))))?;
            let mut out: Vec<Choice> = modes
                .into_iter()
                .map(|name| {
                    let ticked = now.contains(&name);
                    Choice::normal(json!(name), name, ticked)
                })
                .collect();
            // question 4 a: the new mode is made by the flow editor (`make_mode_for_box`), not here.
            let mut new = Choice::normal(Value::Null, NEW_MODE, false);
            new.state = ChoiceState::New;
            out.push(new);
            Ok(out)
        }
        ("condition", "operator") => {
            let now = cx
                .with_settings(|_, a| Ok(read_string(a, "logical-operator").unwrap_or_default()))?;
            Ok(["all", "any"]
                .into_iter()
                .map(|stored| {
                    Choice::normal(json!(stored), operator_words(stored), now.trim() == stored)
                })
                .collect())
        }
        _ => table::choices(cx, value),
    }
}

/// Change Mode's mode through the field `target_modes` (its setter checks only the count for the type).
fn write_target(
    backend: &RustEditorBackend,
    cx: &CallCx<'_>,
    name: &str,
) -> Result<(), EditorError> {
    let mut values = Map::new();
    values.insert("target_modes".to_owned(), json!([name]));
    backend.simple_write(cx.record.handle, &values).map(|_| ())
}

/// New Mode... (3.4, question 4 a): the box's mode is one this step makes, so the profile doesn't have it yet; the
/// caller makes it in the same step.
pub(super) fn write_new_mode(
    backend: &RustEditorBackend,
    cx: &CallCx<'_>,
    name: &str,
) -> Result<(), EditorError> {
    if cx.record.tag != "change-mode" {
        return Err(EditorError::Refused(format!(
            "'{}' has no mode to make.",
            cx.record.tag
        )));
    }
    write_target(backend, cx, name)
}

/// One value into the draft: Change Mode's mode through the field `target_modes` (its setter's count check refuses
/// a Previous or Unwind, which name no mode), a mode the profile doesn't have refused; Condition's all/any through
/// its own call (`ConditionCalls::set_operator`).
pub(super) fn write(
    backend: &RustEditorBackend,
    cx: &CallCx<'_>,
    value: &BoxValue,
    to: &Value,
) -> Result<(), EditorError> {
    match (cx.record.tag.as_str(), value.key) {
        ("change-mode", "target") => {
            let name = to
                .as_str()
                .ok_or_else(|| EditorError::BadValue(format!("{to} is not a mode")))?;
            let known = cx.with_settings(|m, _| Ok(m.mode_exists(name)))?;
            if !known {
                return Err(EditorError::NotFound(format!("mode '{name}'")));
            }
            write_target(backend, cx, name)
        }
        ("condition", "operator") => {
            let n = match to.as_str() {
                Some("any") => 1,
                Some("all") => 2,
                _ => return Err(EditorError::BadValue(format!("{to} is not all or any"))),
            };
            backend.condition()?.set_operator(cx, n)
        }
        _ if value.editor == ValueEditor::Card => Err(EditorError::Refused(format!(
            "'{}' is edited in the box's settings.",
            value.key
        ))),
        _ => table::write(backend, cx, value, to),
    }
}
