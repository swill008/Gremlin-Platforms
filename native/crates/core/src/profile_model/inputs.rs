// SPDX-License-Identifier: GPL-3.0-only

//! Inputs and bindings: the input lists, bindings, behaviour, and what actions inputs use.

use super::*;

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

    /// Every input, per device in Python's order.
    pub fn inputs(&self) -> impl Iterator<Item = &Input> {
        self.groups.iter().flat_map(|(_, items)| items)
    }

    /// The device ids in Python's `inputs` order (a device whose inputs all left stays).
    pub fn device_order(&self) -> Vec<&str> {
        self.groups.iter().map(|(d, _)| d.as_str()).collect()
    }

    /// Python `get_input_item` without creating.
    pub fn input(&self, key: &InputKey) -> Option<&Input> {
        self.inputs().find(|i| key.matches(i))
    }

    pub(super) fn input_mut(&mut self, key: &InputKey) -> Option<&mut Input> {
        self.groups
            .iter_mut()
            .flat_map(|(_, items)| items.iter_mut())
            .find(|i| key.matches(i))
    }

    /// Python `get_input_item(..., create_if_missing=True)`: an empty input is added at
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

    /// Python `item.osc_uid = uid` on an input that is there: no edit is noted (the field is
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

    /// Python `InputItem.add_item_binding`: a new binding with a new Root, the input's own
    /// type as behaviour. Returns the root's id.
    pub fn add_binding(&mut self, key: &InputKey) -> String {
        if self.refuse_edit() {
            return String::new();
        }
        self.get_or_create_input(key);
        let id = (self.new_id)();
        self.doc.library.push(actions::new_root(&id));
        let behavior = key.input_type.name().to_owned();
        if let Some(input) = self.input_mut(key) {
            input.bindings.push(Binding {
                root_action: id.clone(),
                behavior,
                virtual_button: None,
            });
        }
        self.note_edit();
        self.sync();
        id
    }

    /// Python `InputItem.remove_item_binding`. Its actions stay in the library (Undo) but
    /// are no longer saved.
    pub fn remove_binding(&mut self, key: &InputKey, index: usize) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        if index >= input.bindings.len() {
            return Err(profile_error(format!(
                "{} has no binding {index}",
                key.descriptor()
            )));
        }
        input.bindings.remove(index);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// Puts a binding back at `index` (clamped to the end; Python `sequences.insert(min(index,
    /// len), binding)`, the undo of [`remove_binding`](Self::remove_binding), `binding_edit`).
    pub fn insert_binding(&mut self, key: &InputKey, index: usize, binding: Binding) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        let at = index.min(input.bindings.len());
        input.bindings.insert(at, binding);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// The binding header's behaviour change (Python `InputItemBindingModel._set_behavior`):
    /// a new virtual button when one is needed, and the root's actions removed.
    pub fn set_behavior(
        &mut self,
        key: &InputKey,
        index: usize,
        behavior: InputType,
    ) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let input = self
            .input_mut(key)
            .ok_or_else(|| profile_error(format!("No input {}", key.descriptor())))?;
        let binding = input
            .bindings
            .get_mut(index)
            .ok_or_else(|| profile_error(format!("{} has no binding {index}", key.descriptor())))?;
        if InputType::from_name(&binding.behavior).ok() == Some(behavior) {
            return Ok(());
        }
        binding.behavior = behavior.name().to_owned();
        binding.virtual_button = if needs_virtual_button(key.input_type, behavior) {
            default_virtual_button(key.input_type)
        } else {
            None
        };
        let root = binding.root_action.clone();
        let removed = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(root.as_str()))
            .map(actions::clear_containers)
            .unwrap_or_default();
        self.release(&removed);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// Replaces a binding's virtual button (the Virtual Button editor).
    pub fn set_virtual_button(
        &mut self,
        key: &InputKey,
        index: usize,
        button: Element,
    ) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let binding = self
            .input_mut(key)
            .and_then(|i| i.bindings.get_mut(index))
            .ok_or_else(|| profile_error(format!("{} has no binding {index}", key.descriptor())))?;
        binding.virtual_button = Some(button);
        self.note_edit();
        self.sync();
        Ok(())
    }

    /// The root actions of every binding of these inputs (Python `roots_of`).
    pub(super) fn roots_of<'a>(inputs: impl IntoIterator<Item = &'a Input>) -> Vec<String> {
        inputs
            .into_iter()
            .flat_map(|i| i.bindings.iter().map(|b| b.root_action.clone()))
            .collect()
    }

    /// Ids of every action an input uses, with every action inside them.
    pub fn in_use(&self) -> HashSet<String> {
        let roots = Self::roots_of(self.inputs());
        actions::reachable(&self.doc.library, &roots)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The inputs that use this action (directly or inside another).
    pub fn users_of(&self, id: &str) -> Vec<InputKey> {
        self.inputs()
            .filter(|i| actions::reachable(&self.doc.library, &Self::roots_of([*i])).contains(&id))
            .map(InputKey::of)
            .collect()
    }

    /// The one removal rule (Python `Library.release`): these actions and everything in
    /// them leave the library unless an input uses them.
    pub fn release(&mut self, roots: &[String]) {
        let mut keep = self.in_use();
        keep.extend(self.draft_held());
        let gone: HashSet<String> = actions::reachable(&self.doc.library, roots)
            .into_iter()
            .filter(|id| !keep.contains(*id))
            .map(str::to_owned)
            .collect();
        self.doc
            .library
            .retain(|a| a.attribute("id").is_none_or(|id| !gone.contains(id)));
        for id in &gone {
            self.copied_from.remove(id);
        }
        self.note_edit();
    }

    /// Removes these inputs of a device and the actions only they used.
    pub fn drop_inputs(&mut self, device_id: &str, doomed: &[InputKey]) {
        let device_id = normalize_uuid(device_id);
        let mut removed = Vec::new();
        if let Some((_, items)) = self.groups.iter_mut().find(|(d, _)| *d == device_id) {
            let doomed: HashSet<&InputKey> = doomed.iter().collect();
            let (gone, kept): (Vec<Input>, Vec<Input>) = std::mem::take(items)
                .into_iter()
                .partition(|i| doomed.contains(&InputKey::of(i)));
            *items = kept;
            removed = gone;
        }
        let roots = Self::roots_of(&removed);
        self.sync();
        self.release(&roots);
    }

    /// Python `inputs.pop(key)` for every device with no inputs left (`_drop_inputs` and
    /// `_prune_empty_inputs` in `hardware_profile.py`): the empty groups leave the profile.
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

    /// Python `DeviceDatabase.update_for_uuids(self.inputs)`, at a save only (GL-153).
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
