// SPDX-License-Identifier: GPL-3.0-only

//! What Map to Logical Device's control picker reads from the program (Python
//! `ControlPicker._choices` and `output.logical_cant_send_text`): the Logical Device's
//! controls, the control the action sits on, and whether its own control is gone.

use std::sync::Arc;

use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::profile_model::{normalize_uuid, ItemRef};
use gremlin_ui::action_editor_backend::rest_world::PickerFacts;
use gremlin_ui::action_editor_backend::Record;

use crate::profile_host::ProfileHost;

/// The picker's facts for an editor.
pub(crate) trait PickerSource: Send + Sync {
    /// The facts for the editor's action, which drives control `id` of `kind` (`uid`: its
    /// saved permanent id).
    fn facts(&self, record: &Record, kind: InputType, id: i64, uid: Option<&str>) -> PickerFacts;
}

/// The program's: the Logical Device's rows and the open profile.
pub(crate) struct AppPickerSource {
    host: Arc<ProfileHost>,
    logical: Arc<LogicalDeviceRows>,
}

impl AppPickerSource {
    pub(crate) fn new(host: Arc<ProfileHost>, logical: Arc<LogicalDeviceRows>) -> Self {
        Self { host, logical }
    }

    /// The Logical Device control the binding's input is (None: another device's input).
    fn own_control(&self, item: &ItemRef) -> Option<(InputType, i64)> {
        let input = self.host.with_open(|model| match item {
            ItemRef::Input(key) => model.input(key).cloned(),
            ItemRef::Draft(draft) => model.draft(*draft).map(|d| d.item().clone()),
        })?;
        if !normalize_uuid(&input.device_id)
            .eq_ignore_ascii_case(&normalize_uuid(UUID_LOGICAL_DEVICE))
        {
            return None;
        }
        let kind = InputType::from_name(&input.input_type).ok()?;
        Some((kind, input.input_id.trim().parse().ok()?))
    }
}

impl PickerSource for AppPickerSource {
    fn facts(&self, record: &Record, kind: InputType, id: i64, uid: Option<&str>) -> PickerFacts {
        PickerFacts {
            controls: self
                .logical
                .inputs_of_type(&[kind])
                .iter()
                .map(|row| (row.id, row.choice_label()))
                .collect(),
            own: self.own_control(&record.at.item),
            // `logical_missing`: `resolve_logical_reference` finds nothing.
            missing: self
                .logical
                .resolve_reference(uid, Some(kind), Some(id))
                .0
                .is_none(),
        }
    }
}
