// SPDX-License-Identifier: GPL-3.0-only

//! What Map to Logical Device's control picker reads from the program (its choices and the
//! can't-send text): the Logical Device's controls, the control the action sits on, and whether its
//! own control is gone.

use std::sync::Arc;

use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::profile_model::{normalize_uuid, ItemRef, ProfileModel};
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

    /// The Logical Device control the first start that reaches the box is on (None: another
    /// device's input, or no start reaches the box).
    fn own_control(&self, item: &ItemRef) -> Option<(InputType, i64)> {
        self.host.with_open(|model| own_control_of(model, item))
    }
}

/// [`AppPickerSource::own_control`] over a model.
fn own_control_of(model: &ProfileModel, item: &ItemRef) -> Option<(InputType, i64)> {
    let input = model.item_input(item)?;
    if !normalize_uuid(&input.device_id).eq_ignore_ascii_case(&normalize_uuid(UUID_LOGICAL_DEVICE))
    {
        return None;
    }
    let kind = InputType::from_name(&input.input_type).ok()?;
    Some((kind, input.input_id.trim().parse().ok()?))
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
            own: self.own_control(&record.item),
            // `logical_missing`: `resolve_logical_reference` finds nothing.
            missing: self
                .logical
                .resolve_reference(uid, Some(kind), Some(id))
                .0
                .is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::flow::{Lane, OUT};
    use gremlin_core::profile_model::{CreateEnv, InputKey};

    use super::*;

    /// The editor of a box reached from a start on a Logical Device control reads that control
    /// as its own (06 S92); a box no start reaches has none. Fails on the old code, which read
    /// `model.draft(..).item()`.
    #[test]
    fn the_logical_picker_reads_the_drafts_input() {
        crate::test_registry::ensure_registry();
        let mut model = ProfileModel::new();
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        let lane = || Lane {
            mode: "Default".to_owned(),
            binding: None,
        };
        let env = CreateEnv::default();
        let made = model
            .add_box("description", InputType::JoystickButton, lane(), None, &env)
            .unwrap();
        let alone = model
            .add_box("description", InputType::JoystickButton, lane(), None, &env)
            .unwrap();
        let key = InputKey::new(UUID_LOGICAL_DEVICE, InputType::JoystickButton, 4, "Default");
        let start = model.add_start(&key, InputType::JoystickButton).unwrap();
        model.connect(&start, OUT, &made).unwrap();
        let draft = ItemRef::Draft(model.open_box_draft(&made).unwrap());
        assert_eq!(
            own_control_of(&model, &draft),
            Some((InputType::JoystickButton, 4))
        );
        let alone = ItemRef::Draft(model.open_box_draft(&alone).unwrap());
        assert_eq!(own_control_of(&model, &alone), None);
        // A stick's input is no Logical Device control.
        let stick = InputKey::new(
            "11111111-1111-4111-8111-111111111111",
            InputType::JoystickButton,
            1,
            "Default",
        );
        let other = model.add_start(&stick, InputType::JoystickButton).unwrap();
        let second = model
            .add_box("description", InputType::JoystickButton, lane(), None, &env)
            .unwrap();
        model.connect(&other, OUT, &second).unwrap();
        let second = ItemRef::Draft(model.open_box_draft(&second).unwrap());
        assert_eq!(own_control_of(&model, &second), None);
    }
}
