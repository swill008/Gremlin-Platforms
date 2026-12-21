// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor's world (Python `action_plugins/condition/model.py` `_env`, the
//! `cond_env` hook), typed: what the conditions read from the program (the Logical Device, OSC's
//! rows, the sticks, the output module, the key names, the Options > Input names), and the Qt
//! objects of the editors (identifiers, the editor's `followNames`).

use std::sync::Arc;

use serde_json::json;

use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::health;
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::logical_rows::Ref;
use gremlin_core::osc_device::OscDevice;
use gremlin_core::profile_model::VjoyInput;
use gremlin_core::references::{self as refs, IdKey};
use gremlin_ui::action_editor_backend::condition::{
    input_type_of, it_of, ConditionEnv, It, OscRow, Resolved,
};
use gremlin_ui::action_editor_backend::gremlin_py_error;
use gremlin_ui::action_editor_backend::rest_world::IdFields;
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

/// `_pair(ident)`: a control as the rules name it.
fn pair(ident: Option<(InputType, i64)>) -> Option<(It, i64)> {
    ident.map(|(kind, id)| (it_of(kind), id))
}

impl ConditionEnv for AppConditionEnv {
    fn logical_controls(&self) -> Result<Vec<(It, i64)>, PyError> {
        Ok(self
            .src
            .logical
            .inputs_of_type(&[])
            .into_iter()
            .map(|row| (it_of(row.kind), row.id))
            .collect())
    }

    fn logical_resolve(&self, uid: Option<&str>, it: It, id: i64) -> Result<Resolved, PyError> {
        let uid = uid.filter(|u| !u.is_empty());
        let (ident, found) =
            self.src
                .logical
                .resolve_reference(uid, Some(input_type_of(it)), Some(id));
        Ok((pair(ident.map(|i| (i.kind, i.id))), found))
    }

    fn logical_label(&self, it: It, id: i64) -> Result<Option<String>, PyError> {
        let logical = &self.src.logical;
        let (ident, _) = logical.resolve_reference(None, Some(input_type_of(it)), Some(id));
        Ok(ident.and_then(|i| logical.get(Ref::Ident(i)).ok().map(|row| row.label)))
    }

    fn logical_guid(&self) -> Result<String, PyError> {
        Ok(UUID_LOGICAL_DEVICE.to_owned())
    }

    fn first_claimed_output(&self) -> Result<Option<(i64, It, i64)>, PyError> {
        // `_VJOY_KINDS`: a new vJoy condition looks at buttons, axes, hats in that order.
        let kinds = [
            InputType::JoystickButton,
            InputType::JoystickAxis,
            InputType::JoystickHat,
        ];
        Ok(self
            .src
            .claims
            .first_claimed_output(&kinds, &no_exclude())
            .map(|(vjoy, kind, id)| (vjoy, it_of(kind), id)))
    }

    fn vjoy_module_name(&self, id: i64) -> Result<Option<String>, PyError> {
        let name = (self.src.vjoy_module_name)(u32::try_from(id).unwrap_or(0));
        Ok((!name.is_empty()).then_some(name))
    }

    fn key_name(&self, scan: i64, ext: bool) -> Result<String, PyError> {
        let scan = u32::try_from(scan)
            .map_err(|_| gremlin_py_error("KeyboardError", "Invalid scan code"))?;
        let key = self
            .src
            .keys
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .key_from_code(self.src.layout.as_ref(), scan, ext)
            .map_err(|e| gremlin_py_error("KeyboardError", e.to_string().as_str()))?;
        Ok(key.name().to_owned())
    }

    // `Joystick()[uuid]` raises for a stick the device list lacks: whether it is plugged in
    // (a name is no answer: the one naming rule names any id).
    fn joystick_present(&self, guid: &str) -> Result<bool, PyError> {
        Ok(self.src.facts.plugged(guid, ""))
    }

    fn has_mapping(&self, guid: &str) -> Result<bool, PyError> {
        Ok(self.src.names.has_mapping(guid))
    }

    fn input_name(&self, guid: &str, it: It, id: i64) -> Result<Option<String>, PyError> {
        Ok(self.src.names.input_name(guid, input_type_of(it), id))
    }

    fn ui_string(&self, it: It, id: i64) -> Result<Option<String>, PyError> {
        Ok(refs::input_to_ui_string(
            self.src.facts.as_ref(),
            input_type_of(it),
            &IdKey::Num(id),
        ))
    }

    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        Ok((self.src.shown_name)(guid))
    }

    fn osc_resolve(&self, uid: Option<&str>, it: It, id: i64) -> Result<Resolved, PyError> {
        let uid = uid.filter(|u| !u.is_empty());
        let (ident, found) = osc_resolve(&self.src.osc, uid, input_type_of(it), id);
        Ok((pair(ident), found))
    }

    fn osc_identifier(&self, uid: &str) -> Result<Option<(It, i64)>, PyError> {
        Ok(pair(self.src.osc.identifier_of_uid(uid)))
    }

    fn osc_label(&self, uid: &str) -> Result<Option<String>, PyError> {
        Ok(self.src.osc.by_uid(uid).map(|row| row.label))
    }

    fn osc_rows(&self) -> Result<Vec<OscRow>, PyError> {
        Ok(self
            .src
            .osc
            .rows()
            .into_iter()
            .map(|row| OscRow {
                uid: row.uid_text().unwrap_or_default().to_owned(),
                label: row.label,
                it: it_of(row.input_type),
            })
            .collect())
    }

    fn identifier_made(&self, parent: u64, it: It, number: i64) -> u64 {
        let objects = &self.src.objects;
        let address = objects.identifier_new(parent);
        objects.identifier_set(
            address,
            &IdFields {
                guid: Some(UUID_LOGICAL_DEVICE.to_owned()),
                kind: Some(input_type_of(it)),
                id: json!(number),
            },
        );
        address
    }

    fn identifier_read(&self, address: u64) -> (It, i64) {
        match self.src.objects.identifier_get(address) {
            Some(IdFields {
                kind: Some(kind),
                id,
                ..
            }) => (it_of(kind), id.as_i64().unwrap_or(0)),
            _ => (It::Invalid, 0),
        }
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
    kind: InputType,
    number: i64,
) -> (Option<(InputType, i64)>, Option<String>) {
    if let Some(uid) = uid {
        return (osc.identifier_of_uid(uid), Some(uid.to_owned()));
    }
    match osc.by_number(kind, number) {
        Some(row) => (
            Some((row.input_type, row.input_id)),
            row.uid_text().map(str::to_owned),
        ),
        None => (None, None),
    }
}

#[cfg(test)]
mod tests;
