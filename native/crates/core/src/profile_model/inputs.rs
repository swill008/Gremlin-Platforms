// SPDX-License-Identifier: GPL-3.0-only

//! Inputs: the input lists per device, the starts they hold, and the boxes their starts reach.
//! A start's own edits (add, remove, move, Treat as, Note) are `flow_edit`'s.

use std::collections::HashSet;

use super::*;
use crate::event::InputType;
use crate::profile_xml::{Device, Input};

impl ProfileModel {
    // ---- keeping the document in step --------------------------------------------

    pub(super) fn sync(&mut self) {
        self.doc.inputs = self
            .groups
            .iter()
            .flat_map(|(_, items)| items.iter().cloned())
            .collect();
        self.doc.settings = self.settings.to_element(self.options_macro_delay);
    }

    pub(super) fn group_mut(&mut self, device: &str) -> &mut Vec<Input> {
        let at = match self.groups.iter().position(|(d, _)| d == device) {
            Some(i) => i,
            None => {
                self.groups.push((device.to_owned(), Vec::new()));
                self.groups.len() - 1
            }
        };
        &mut self.groups[at].1
    }

    // ---- inputs and bindings -----------------------------------------------------

    /// Every input, per device, in the saved order.
    pub fn inputs(&self) -> impl Iterator<Item = &Input> {
        self.groups.iter().flat_map(|(_, items)| items)
    }

    /// The device ids in the order the inputs are kept (a device whose inputs all left stays).
    pub fn device_order(&self) -> Vec<&str> {
        self.groups.iter().map(|(d, _)| d.as_str()).collect()
    }

    /// The input with this key, without creating one.
    pub fn input(&self, key: &InputKey) -> Option<&Input> {
        self.inputs().find(|i| key.matches(i))
    }

    pub(super) fn input_mut(&mut self, key: &InputKey) -> Option<&mut Input> {
        self.groups
            .iter_mut()
            .flat_map(|(_, items)| items.iter_mut())
            .find(|i| key.matches(i))
    }

    /// An empty input is added at
    /// the end of its device's inputs.
    pub fn get_or_create_input(&mut self, key: &InputKey) -> &Input {
        if self.input(key).is_none() {
            let input = Input {
                device_id: key.device_id.clone(),
                input_type: key.input_type.name().to_owned(),
                mode: key.mode.clone(),
                input_id: key.input_id.to_string(),
                osc_uid: None,
                bindings: Vec::new(),
                action_name: String::new(),
            };
            self.group_mut(&key.device_id).push(input);
            self.sync();
        }
        self.inputs()
            .find(|i| key.matches(i))
            .unwrap_or_else(|| unreachable!("the input was just added"))
    }

    /// Sets the OSC uid of an input that is there: no edit is noted (the field is
    /// set on the item, as the Logical Device page does when it links an OSC input).
    pub fn set_input_osc_uid(&mut self, key: &InputKey, uid: &str) {
        if let Some(input) = self.input_mut(key) {
            input.osc_uid = Some(uid.to_owned());
        }
    }

    /// The user's name for an input (05 Q15).
    pub fn set_action_name(&mut self, key: &InputKey, name: &str) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        input.action_name = name.to_owned();
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// The starts of these inputs (a binding is a start, 16 S70).
    pub(super) fn start_ids<'a>(inputs: impl IntoIterator<Item = &'a Input>) -> Vec<String> {
        inputs
            .into_iter()
            .flat_map(|i| i.bindings.iter().map(|b| b.id.clone()))
            .collect()
    }

    /// Ids of every box a start reaches (16 S2).
    pub fn in_use(&self) -> HashSet<String> {
        let starts = Self::start_ids(self.inputs());
        let starts: Vec<&str> = starts.iter().map(String::as_str).collect();
        self.flow_graph().reach(&starts).into_iter().collect()
    }

    /// The inputs whose starts reach this box (04 S71, 05 S62), each once, in start order.
    pub fn users_of(&self, id: &str) -> Vec<InputKey> {
        let mut users: Vec<InputKey> = Vec::new();
        for start in self.flow_graph().starts_reaching(id) {
            let key = InputKey::new(
                &start.device,
                InputType::from_name(&start.input_type).unwrap_or(InputType::Invalid),
                start.input_id.trim().parse().unwrap_or(0),
                &start.mode,
            );
            if !users.contains(&key) {
                users.push(key);
            }
        }
        users
    }

    /// Removes these inputs of a device with their starts, as
    /// [`remove_start`](Self::remove_start) removes one: the boxes only their starts reach go
    /// with them, and a box another start reaches stays (the one removal rule, 04 S71). A loose
    /// leader on one of those starts goes too (16 D-16-LEADERS-SWAP-BACKUP).
    pub fn drop_inputs(&mut self, device_id: &str, doomed: &[InputKey]) {
        let device_id = normalize_uuid(device_id);
        let graph = self.flow_graph();
        let mut removed = Vec::new();
        if let Some((_, items)) = self.groups.iter_mut().find(|(d, _)| *d == device_id) {
            let doomed: HashSet<&InputKey> = doomed.iter().collect();
            let (gone, kept): (Vec<Input>, Vec<Input>) = std::mem::take(items)
                .into_iter()
                .partition(|i| doomed.contains(&InputKey::of(i)));
            *items = kept;
            removed = gone;
        }
        if removed.is_empty() {
            return;
        }
        let starts: HashSet<String> = Self::start_ids(&removed).into_iter().collect();
        let boxes = self.owned_boxes(&graph, &starts, None);
        self.doc
            .leaders
            .retain(|l| !starts.iter().any(|s| l.touches(s)));
        self.remove_boxes(&boxes);
        self.note_edit();
        self.sync();
    }

    /// Takes back boxes a way in kept in a lane with nothing reaching them (the Device Pack
    /// import's P1 boxes, rv4-S1): each box in `ids` goes, with what only it holds; a box a start
    /// or another lane still holds stays. Ids not here are skipped.
    pub fn drop_kept_boxes(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let graph = self.flow_graph();
        let ours = |holder: crate::flow::Holder<'_>| matches!(holder, crate::flow::Holder::Laned(id, _) if ids.contains(id));
        let kept: HashSet<String> = graph.held_by(&|h| !ours(h)).into_iter().collect();
        let doomed: HashSet<String> = graph
            .held_by(&ours)
            .into_iter()
            .filter(|id| !kept.contains(id))
            .collect();
        if doomed.is_empty() {
            return;
        }
        self.remove_boxes(&doomed);
        self.note_edit();
        self.sync();
    }

    /// Removes every device with no inputs left: the empty groups leave the profile.
    pub fn drop_empty_devices(&mut self) {
        self.groups.retain(|(_, items)| !items.is_empty());
        self.sync();
    }

    /// Records a device's name in the profile's device list.
    pub fn remember_device(&mut self, device_id: &str, name: &str) {
        let device_id = normalize_uuid(device_id);
        match self
            .doc
            .devices
            .iter_mut()
            .find(|d| d.device_id == device_id)
        {
            Some(d) => d.device_name = name.to_owned(),
            None => self.doc.devices.push(Device {
                device_id,
                device_name: name.to_owned(),
            }),
        }
        self.note_edit();
    }

    /// Takes a device out of the profile's device list: a step that put it there
    /// ([`Self::remember_device`]) is taken back.
    pub fn forget_device_name(&mut self, device_id: &str) {
        let device_id = normalize_uuid(device_id);
        self.doc.devices.retain(|d| d.device_id != device_id);
        self.note_edit();
    }

    /// Updates the device names from the device database, at a save only (GL-153).
    pub fn update_device_names(&mut self, name_of: impl Fn(&str) -> Option<String>) {
        let order: Vec<String> = self.groups.iter().map(|(d, _)| d.clone()).collect();
        for device in order {
            if let Some(name) = name_of(&device) {
                match self.doc.devices.iter_mut().find(|d| d.device_id == device) {
                    Some(d) => d.device_name = name,
                    None => self.doc.devices.push(Device {
                        device_id: device,
                        device_name: name,
                    }),
                }
            }
        }
    }
}
