// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor's world (Python `action_plugins/condition/model.py` `_env`, the
//! `cond_env` hook): what the conditions read from the program (the Logical Device, OSC's
//! rows, the sticks, the output module, the key names, the Options > Input names), and the Qt
//! objects of the editors (identifiers, the editor's `conditionChanged` and `followNames`).

use std::sync::Arc;

use serde_json::{json, Value};

use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::health;
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::logical_rows::Ref;
use gremlin_core::osc_device::OscDevice;
use gremlin_core::profile_model::VjoyInput;
use gremlin_core::references::{self as refs, IdKey};
use gremlin_ui::action_editor_backend::condition::ConditionEnv;
use gremlin_ui::action_editor_backend::rest_world::IdFields;
use gremlin_ui::action_editor_backend::{gremlin_py_error, py_error};
use gremlin_ui::action_editor_host::PyError;

use super::objects::EditorObjects;
use crate::editor_world::OutputClaims;

/// `get_mapping_by_uuid(..).input_name(..)`, Options > Input names applied.
pub(crate) trait InputNamesPort: Send + Sync {
    /// The device has a mapping in the device database.
    fn has_mapping(&self, guid: &str) -> bool;
    /// The input's name; None when the device has no mapping.
    fn input_name(&self, guid: &str, kind: InputType, id: i64) -> Option<String>;
}

impl InputNamesPort for crate::device_names::AppInputNames {
    fn has_mapping(&self, guid: &str) -> bool {
        self.mapping_of(guid).is_some()
    }

    fn input_name(&self, guid: &str, kind: InputType, id: i64) -> Option<String> {
        crate::device_names::AppInputNames::input_name(self, guid, kind, id)
    }
}

/// What the Condition world reads.
pub(crate) struct ConditionSources {
    pub(crate) logical: Arc<LogicalDeviceRows>,
    pub(crate) osc: Arc<OscDevice>,
    pub(crate) claims: Arc<dyn OutputClaims>,
    pub(crate) facts: Arc<dyn health::Facts + Send + Sync>,
    pub(crate) names: Arc<dyn InputNamesPort>,
    /// `device_aliases.shown_name(guid)`.
    pub(crate) shown_name: Arc<dyn Fn(&str) -> String + Send + Sync>,
    /// `output.vjoy_module_name(vjoy_id)`.
    pub(crate) vjoy_module_name: Arc<dyn Fn(u32) -> String + Send + Sync>,
    pub(crate) keys: Arc<std::sync::Mutex<KeyTables>>,
    pub(crate) layout: Arc<dyn KeyLayout + Send + Sync>,
    pub(crate) objects: Arc<dyn EditorObjects>,
}

/// The Condition editor's world over the program.
pub(crate) struct AppConditionEnv {
    src: ConditionSources,
}

impl AppConditionEnv {
    pub(crate) fn new(src: ConditionSources) -> Self {
        Self { src }
    }
}

/// `_it(kind)`: an input type by its name.
fn kind_arg(args: &[Value], at: usize) -> Result<Option<InputType>, PyError> {
    match args.get(at) {
        Some(Value::String(name)) => InputType::from_name(name)
            .map(Some)
            .map_err(|e| gremlin_py_error("GremlinError", &e.to_string())),
        Some(Value::Null) | None => Ok(None),
        Some(_) => Err(py_error("TypeError", "an input type is a text")),
    }
}

fn text_arg(args: &[Value], at: usize) -> Result<&str, PyError> {
    args.get(at)
        .and_then(Value::as_str)
        .ok_or_else(|| py_error("TypeError", format!("argument {at} is not a text")))
}

fn number_arg(args: &[Value], at: usize) -> Result<i64, PyError> {
    args.get(at)
        .and_then(Value::as_i64)
        .ok_or_else(|| py_error("TypeError", format!("argument {at} is not a number")))
}

/// `_pair(ident)`: `[type text, number]`, null for none.
fn pair(ident: Option<(InputType, i64)>) -> Value {
    ident.map_or(Value::Null, |(kind, id)| json!([kind.name(), id]))
}

fn string_or_null(text: Option<String>) -> Value {
    text.map_or(Value::Null, Value::String)
}

impl ConditionEnv for AppConditionEnv {
    fn ask(&self, name: &str, args: &[Value]) -> Result<Value, PyError> {
        let src = &self.src;
        Ok(match name {
            "logical_controls" => Value::Array(
                src.logical
                    .inputs_of_type(&[])
                    .into_iter()
                    .map(|row| json!([row.kind.name(), row.id]))
                    .collect(),
            ),
            "logical_resolve" => {
                let uid = args
                    .first()
                    .and_then(Value::as_str)
                    .filter(|u| !u.is_empty());
                let kind = kind_arg(args, 1)?;
                let number = args.get(2).and_then(Value::as_i64);
                let (ident, found) = src.logical.resolve_reference(uid, kind, number);
                json!([pair(ident.map(|i| (i.kind, i.id))), string_or_null(found)])
            }
            "logical_label" => {
                let (Some(kind), Some(number)) =
                    (kind_arg(args, 0)?, args.get(1).and_then(Value::as_i64))
                else {
                    return Ok(Value::Null);
                };
                let (ident, _) = src
                    .logical
                    .resolve_reference(None, Some(kind), Some(number));
                string_or_null(
                    ident.and_then(|i| src.logical.get(Ref::Ident(i)).ok().map(|row| row.label)),
                )
            }
            "logical_guid" => json!(UUID_LOGICAL_DEVICE),
            "first_claimed_output" => {
                // `_VJOY_KINDS`: a new vJoy condition looks at buttons, axes, hats in that order.
                let kinds = [
                    InputType::JoystickButton,
                    InputType::JoystickAxis,
                    InputType::JoystickHat,
                ];
                match src.claims.first_claimed_output(&kinds, &no_exclude()) {
                    Some((vjoy, kind, id)) => json!([vjoy, kind.name(), id]),
                    None => Value::Null,
                }
            }
            "vjoy_module_name" => {
                let id = u32::try_from(number_arg(args, 0)?).unwrap_or(0);
                let name = (src.vjoy_module_name)(id);
                if name.is_empty() {
                    Value::Null
                } else {
                    Value::String(name)
                }
            }
            "key_name" => {
                let scan = u32::try_from(number_arg(args, 0)?)
                    .map_err(|_| gremlin_py_error("KeyboardError", "Invalid scan code"))?;
                let extended = args.get(1).and_then(Value::as_bool).unwrap_or(false);
                let key = src
                    .keys
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .key_from_code(src.layout.as_ref(), scan, extended)
                    .map_err(|e| gremlin_py_error("KeyboardError", e.to_string().as_str()))?;
                json!(key.name())
            }
            // `Joystick()[uuid]` raises for a stick the device list lacks.
            "joystick_present" => json!(!src.facts.device_name(text_arg(args, 0)?).is_empty()),
            "has_mapping" => json!(src.names.has_mapping(text_arg(args, 0)?)),
            "input_name" => {
                let (guid, kind, id) =
                    (text_arg(args, 0)?, kind_arg(args, 1)?, number_arg(args, 2)?);
                match kind {
                    Some(kind) => string_or_null(src.names.input_name(guid, kind, id)),
                    None => Value::Null,
                }
            }
            "ui_string" => {
                let Some(kind) = kind_arg(args, 0)? else {
                    return Ok(Value::Null);
                };
                let id = id_key(args.get(1));
                string_or_null(refs::input_to_ui_string(src.facts.as_ref(), kind, &id))
            }
            "shown_name" => json!((src.shown_name)(text_arg(args, 0)?)),
            "osc_resolve" => {
                let uid = args
                    .first()
                    .and_then(Value::as_str)
                    .filter(|u| !u.is_empty());
                let kind = kind_arg(args, 1)?;
                let number = args.get(2).and_then(Value::as_i64);
                let (ident, found) = osc_resolve(&src.osc, uid, kind, number);
                json!([pair(ident), string_or_null(found)])
            }
            "osc_identifier" => pair(src.osc.identifier_of_uid(text_arg(args, 0)?)),
            "osc_label" => string_or_null(src.osc.by_uid(text_arg(args, 0)?).map(|row| row.label)),
            "osc_rows" => Value::Array(
                src.osc
                    .rows()
                    .into_iter()
                    .map(|row| {
                        json!([
                            row.uid_text().unwrap_or_default(),
                            row.label,
                            row.input_type.name()
                        ])
                    })
                    .collect(),
            ),
            other => return Err(py_error("KeyError", format!("'{other}'"))),
        })
    }

    fn identifier_made(&self, parent: u64, kind: &str, number: i64) -> u64 {
        let objects = &self.src.objects;
        let address = objects.identifier_new(parent);
        objects.identifier_set(
            address,
            &IdFields {
                guid: Some(UUID_LOGICAL_DEVICE.to_owned()),
                kind: InputType::from_name(kind).ok(),
                id: json!(number),
            },
        );
        address
    }

    fn identifier_read(&self, address: u64) -> (String, i64) {
        match self.src.objects.identifier_get(address) {
            Some(IdFields {
                kind: Some(kind),
                id,
                ..
            }) => (kind.name().to_owned(), id.as_i64().unwrap_or(0)),
            _ => (String::new(), 0),
        }
    }

    fn condition_changed(&self, address: u64, what: &str) {
        self.src
            .objects
            .invoke(address, "conditionChanged", vec![json!(what)]);
    }

    fn follow_names(&self, address: u64) {
        self.src.objects.invoke(address, "followNames", Vec::new());
    }
}

fn no_exclude() -> Vec<VjoyInput> {
    Vec::new()
}

/// `resolve_osc_reference(uid, type, id)`: a uid wins (one OSC's file lacks is missing, never
/// found again by number); without one the type and number; (None, None) when nothing matches.
fn osc_resolve(
    osc: &OscDevice,
    uid: Option<&str>,
    kind: Option<InputType>,
    number: Option<i64>,
) -> (Option<(InputType, i64)>, Option<String>) {
    if let Some(uid) = uid {
        return (osc.identifier_of_uid(uid), Some(uid.to_owned()));
    }
    let (Some(kind), Some(number)) = (kind, number) else {
        return (None, None);
    };
    match osc.by_number(kind, number) {
        Some(row) => (
            Some((row.input_type, row.input_id)),
            row.uid_text().map(str::to_owned),
        ),
        None => (None, None),
    }
}

/// An input number as the Condition sends it: a number, or `[scan code, extended]`.
fn id_key(value: Option<&Value>) -> IdKey {
    match value {
        Some(Value::Array(parts)) => IdKey::Key(
            parts.first().and_then(Value::as_i64).unwrap_or(0),
            parts.get(1).and_then(Value::as_bool).unwrap_or(false),
        ),
        Some(other) => IdKey::Num(other.as_i64().unwrap_or(0)),
        None => IdKey::Num(0),
    }
}

#[cfg(test)]
mod tests;
