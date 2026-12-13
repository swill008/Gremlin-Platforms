// SPDX-License-Identifier: GPL-3.0-only

//! Map to Logical Device's own backend calls
//! (`action_plugins/map_to_logical_device/model.py`): the control picker object
//! (`controlPicker`), the identifier of the target (`logicalInputIdentifier`) and the two
//! calls that read and take an identifier object (`identifierFields`, `setIdentifier`).
//! The type, number, axis mode, scaling and inversion are table fields (`fields.rs`).
//!
//! The picker's own rules (its choices, the "this control" mark, the can't-send text; Python
//! `ControlPicker`) and its connections to the Logical Device notices are the Qt side's;
//! here it is only the object whose address QML gets ([`Identifiers::control_picker`]).

use std::sync::Arc;

use serde_json::{json, Value};

use gremlin_core::action_write::{read_int, read_text_of};
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::profile_xml::Element;

use crate::action_editor_host::PyError;

use super::fields::set_property;
use super::rest_world::{action_of, IdFields, Identifiers};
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
