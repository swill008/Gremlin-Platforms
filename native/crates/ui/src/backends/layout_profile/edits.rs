// SPDX-License-Identifier: GPL-3.0-only

//! What a page changes in the profile inside one step (D2's `ProfileEdits`): the model calls over
//! the page's keys. Only `RustLayoutProfile::edit_step` makes one, inside `record_step`, so
//! nothing here asks the program (R7) except `RustEditorBackend::start_new_box`, which touches
//! only the model it is lent (L5).

use std::collections::BTreeMap;

use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::profile_model::{
    normalize_uuid, CreateEnv, InputKey as CoreKey, ProfileModel, Refusal,
};
use serde_json::Value;

use super::{core_id, to_core, to_page};
use crate::binding_pages::control_layout::{InputKey, ProfileEdits};

pub(super) struct ModelEdits<'a> {
    pub(super) model: &'a mut ProfileModel,
}

impl ModelEdits<'_> {
    fn core(guid: &str, kind: InputType, id: i64, mode: &str) -> CoreKey {
        CoreKey::new(guid, kind, core_id(kind, id), mode)
    }
}

impl ProfileEdits for ModelEdits<'_> {
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey> {
        let key = Self::core(guid, kind, id, mode);
        self.model.input(&key).map(|_| to_page(&key))
    }

    fn start_count(&self, real: &InputKey) -> usize {
        self.model.starts_of(&to_core(real)).len()
    }

    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Result<InputKey, Refusal> {
        let key = Self::core(guid, kind, id, mode);
        self.model.get_or_create_input(&key);
        Ok(to_page(&key))
    }

    fn drop_inputs(&mut self, keys: &[InputKey]) -> Result<(), Refusal> {
        // Each device's inputs go together, as `drop_inputs` takes them.
        let mut by_device: BTreeMap<String, Vec<CoreKey>> = BTreeMap::new();
        for key in keys {
            let key = to_core(key);
            if self.model.input(&key).is_some() {
                by_device
                    .entry(key.device_id.clone())
                    .or_default()
                    .push(key);
            }
        }
        for (device, doomed) in by_device {
            self.model.drop_inputs(&device, &doomed);
        }
        Ok(())
    }

    fn drop_control(&mut self, guid: &str, kind: InputType, id: i64) -> Result<(), Refusal> {
        let device = normalize_uuid(guid);
        let number = core_id(kind, id);
        let doomed: Vec<CoreKey> = self
            .model
            .inputs()
            .filter(|i| {
                i.device_id == device
                    && i.input_type == kind.name()
                    && i.input_id.trim() == number.to_string()
            })
            .map(CoreKey::of)
            .collect();
        if !doomed.is_empty() {
            self.model.drop_inputs(&device, &doomed);
        }
        Ok(())
    }

    fn remove_starts(&mut self, real: &InputKey) -> Result<usize, Refusal> {
        let starts = self.model.starts_of(&to_core(real));
        for start in &starts {
            self.model.remove_start(start)?;
        }
        Ok(starts.len())
    }

    fn insert_item(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
        tag: &str,
        env: &CreateEnv,
    ) -> Result<String, Refusal> {
        let key = Self::core(guid, kind, id, mode);
        self.model.get_or_create_input(&key);
        let start = match self.model.starts_of(&key).into_iter().next() {
            Some(start) => start,
            None => self.model.add_start(&key, kind)?,
        };
        let (made, _) = self.model.add_box_after(&start, "out", tag, env)?;
        if let Some(backend) = crate::action_editor_backend::installed() {
            backend.start_new_box(self.model, &made);
        }
        Ok(made)
    }

    fn detach_logical_links(&mut self, kind: InputType, id: i64) -> Result<(), Refusal> {
        crate::backends::logical_layout::detach_logical_links(self.model, kind, id)
    }

    fn add_logical_link(&mut self, records: &[Value]) -> Result<(), Refusal> {
        // The record names the Logical Device's control, so the box's settings come from it:
        // the controls' uids are read first, the model is lent to the call.
        let logical = normalize_uuid(UUID_LOGICAL_DEVICE);
        let uids: Vec<(InputType, i64, String)> = self
            .model
            .inputs()
            .filter(|i| i.device_id == logical)
            .filter_map(|i| {
                let kind = InputType::from_name(&i.input_type).ok()?;
                let id = i.input_id.trim().parse().ok()?;
                let uid = i.osc_uid.clone().filter(|u| !u.is_empty())?;
                Some((kind, id, uid))
            })
            .collect();
        let uid_of = |kind: InputType, id: i64| {
            uids.iter()
                .find(|(k, i, _)| *k == kind && *i == id)
                .map(|(_, _, uid)| uid.clone())
        };
        crate::backends::logical_layout::add_logical_links(
            self.model,
            records,
            &CreateEnv::default(),
            &uid_of,
        )
    }

    fn remove_logical_link(&mut self, records: &[Value]) -> Result<(), Refusal> {
        crate::backends::logical_layout::remove_logical_links(self.model, records)
    }
}
