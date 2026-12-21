// SPDX-License-Identifier: GPL-3.0-only

//! Map to Logical Device's own backend calls
//! (`action_plugins/map_to_logical_device/model.py`): the control picker object
//! (`controlPicker`), the identifier of the target (`logicalInputIdentifier`) and the two
//! calls that read and take an identifier object (`identifierFields`, `setIdentifier`).
//! The type, number, axis mode, scaling and inversion are table fields (`fields.rs`).
//!
//! The picker's rules (its choices, the "this control" mark, the can't-send text; Python
//! `ControlPicker`) are [`picker_state`], answered to the Qt object (`control_picker_model`)
//! as the call `pickerState`; the object itself (whose address QML gets) is the program's
//! ([`Identifiers::control_picker`]).

use std::sync::Arc;

use serde_json::{json, Value};

use gremlin_core::action_write::{read_int, read_text_of};
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::profile_xml::Element;

use crate::action_editor_host::PyError;

use super::fields::set_property;
use super::rest_world::{action_of, IdFields, Identifiers, PickerFacts};
use super::{gremlin_py_error, CallCx, RustEditorBackend, TagCalls};

/// Map to Logical Device's calls.
pub struct MapToLogicalDeviceCalls {
    ids: Arc<dyn Identifiers>,
}

/// Registers Map to Logical Device's calls (`register_tag`).
pub fn register(backend: &RustEditorBackend, ids: Arc<dyn Identifiers>) {
    backend.register_tag(
        "map-to-logical-device",
        Arc::new(MapToLogicalDeviceCalls { ids }),
    );
}

fn unreadable(name: &str) -> PyError {
    gremlin_py_error("ProfileError", &format!("Property '{name}' can't be read"))
}

/// `ControlPicker.SELF_MARK`.
pub const SELF_MARK: &str = " (this control: blocked by the loop guard)";

/// What the picker shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerState {
    /// The row texts.
    pub choices: Vec<String>,
    /// The control each row drives.
    pub targets: Vec<(InputType, i64)>,
    /// The row of the action's control (-1: none).
    pub index: i64,
    /// Why the action can't send ("" when it can).
    pub cant_send_text: String,
    /// The action's control by its system name ("Button 3").
    pub missing_label: String,
}

/// `output.logical_control_label`.
fn control_label(kind: InputType, id: i64) -> String {
    let name = kind.name();
    let mut chars = name.chars();
    let head: String = chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{head}{} {id}", chars.as_str().to_lowercase())
}

/// `ControlPicker._choices`, `_get_index`, `_get_cant_send_text` and `_get_missing_label`
/// for an action driving control `id` of `kind`: the controls of the action's type, never
/// the one it sits on as a new choice (06 S93); an action loaded with its own control as
/// the target shows it selected and marked (S96).
pub fn picker_state(facts: &PickerFacts, kind: InputType, id: i64) -> PickerState {
    let mut choices = Vec::new();
    let mut targets = Vec::new();
    let mut index = -1;
    for (number, label) in &facts.controls {
        if facts.own != Some((kind, *number)) {
            choices.push(label.clone());
        } else if *number == id {
            choices.push(format!("{label}{SELF_MARK}"));
        } else {
            continue;
        }
        if *number == id && index < 0 {
            index = i64::try_from(choices.len() - 1).unwrap_or(-1);
        }
        targets.push((kind, *number));
    }
    let missing_label = control_label(kind, id);
    let cant_send_text = if facts.missing {
        format!("Logical Device {missing_label} is not Found.")
    } else {
        String::new()
    };
    PickerState {
        choices,
        targets,
        index,
        cant_send_text,
        missing_label,
    }
}

/// The target the action holds: its input type and number.
fn target_of(action: &Element) -> Result<(InputType, i64), PyError> {
    let kind = read_text_of(action, "logical-input-type", &["input_type"])
        .and_then(|t| InputType::from_name(&t).ok())
        .ok_or_else(|| unreadable("logical-input-type"))?;
    let id = read_int(action, "logical-input-id")
        .and_then(|i| i.as_i64())
        .ok_or_else(|| unreadable("logical-input-id"))?;
    Ok((kind, id))
}

impl MapToLogicalDeviceCalls {
    fn target(cx: &CallCx<'_>) -> Result<(InputType, i64), PyError> {
        cx.with_action(|m, id| target_of(action_of(m, id)?))
    }

    /// A new identifier of the target.
    fn make_identifier(&self, cx: &CallCx<'_>) -> Result<u64, PyError> {
        let (kind, id) = Self::target(cx)?;
        Ok(self.ids.make(
            cx.record.handle,
            Some(UUID_LOGICAL_DEVICE),
            Some(kind),
            &json!(id),
        ))
    }
}

impl TagCalls for MapToLogicalDeviceCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        Some(match name {
            "controlPicker" => Ok(json!(self.ids.control_picker(&cx.record))),
            "pickerState" => (|| {
                let (kind, id) = Self::target(cx)?;
                let uid = cx.with_action(|m, a| {
                    Ok(
                        read_text_of(action_of(m, a)?, "logical-input-uid", &["string"])
                            .filter(|u| !u.is_empty()),
                    )
                })?;
                let facts = self.ids.picker_facts(&cx.record, kind, id, uid.as_deref());
                let state = picker_state(&facts, kind, id);
                Ok(json!({
                    "choices": state.choices,
                    "targets": state.targets.iter()
                        .map(|(k, n)| json!([k.name(), n])).collect::<Vec<_>>(),
                    "index": state.index,
                    "cantSendText": state.cant_send_text,
                    "missingLabel": state.missing_label,
                }))
            })(),
            "logicalInputIdentifier" => self.make_identifier(cx).map(|a| json!(a)),
            "identifierFields" => {
                let address = args.first().and_then(Value::as_u64).unwrap_or(0);
                let fields = self.ids.fields(address);
                Ok(match fields {
                    Some(IdFields {
                        guid: Some(guid),
                        kind: Some(kind),
                        id,
                    }) if guid.eq_ignore_ascii_case(UUID_LOGICAL_DEVICE) && id.is_i64() => {
                        json!([true, kind.name(), id])
                    }
                    _ => json!([false, null, null]),
                })
            }
            "setIdentifier" => (|| {
                let address = args.first().and_then(Value::as_u64).unwrap_or(0);
                let Some(identifier) = self.ids.fields(address) else {
                    return Ok(json!(false));
                };
                let current = self.make_identifier(cx)?;
                if self.ids.fields(current).as_ref() == Some(&identifier) {
                    return Ok(json!(false));
                }
                // `data.logical_input_id = ident` then `data.logical_input_type = kind`.
                let ident = match &identifier.id {
                    Value::Number(n) => n.to_string(),
                    other => gremlin_core::py_repr::value_str(other),
                };
                super::rest_world::commit(cx, "map-to-logical-device", |a| {
                    set_property(a, "logical-input-id", "int", &ident);
                    if let Some(kind) = identifier.kind {
                        set_property(a, "logical-input-type", "input_type", kind.name());
                    }
                })?;
                Ok(json!(true))
            })(),
            _ => return None,
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    _backend: &super::RustEditorBackend,
    _handle: crate::action_editor_host::Handle,
    _name: &str,
    _args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::action_editor_host::PyError>> {
    None
}

#[cfg(test)]
mod tests;
