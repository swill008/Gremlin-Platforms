// SPDX-License-Identifier: GPL-3.0-only

//! Moving, swapping and forgetting a device's inputs.

use super::*;

impl ProfileModel {
    /// Moves these inputs of `source` to `target` (Python `move_inputs`). Returns how many
    /// of them have actions.
    pub fn move_inputs(&mut self, keys: &[InputKey], source: &str, target: &str) -> usize {
        let (source, target) = (normalize_uuid(source), normalize_uuid(target));
        let items = std::mem::take(self.group_mut(&source));
        let (mut moving, kept): (Vec<Input>, Vec<Input>) = items
            .into_iter()
            .partition(|i| keys.iter().any(|k| k.matches(i)));
        *self.group_mut(&source) = kept;
        for item in &mut moving {
            item.device_id = target.clone();
        }
        let with_actions = moving.iter().filter(|i| !i.bindings.is_empty()).count();
        self.group_mut(&target).extend(moving);
        self.note_edit();
        self.sync();
        with_actions
    }

    /// Every input of one device moves to the other and back (Swap Devices, 04 S77, S78).
    /// Returns how many moved inputs have actions.
    pub fn swap_device_inputs(&mut self, first: &str, second: &str) -> Result<usize> {
        let (first, second) = (normalize_uuid(first), normalize_uuid(second));
        self.note_edit();
        if first == second {
            return Err(GremlinError::gremlin(
                "A device can't be swapped with itself.",
            ));
        }
        let take = |groups: &mut Vec<(String, Vec<Input>)>, d: &str| {
            groups
                .iter_mut()
                .find(|(g, _)| g == d)
                .map(|(_, items)| std::mem::take(items))
                .unwrap_or_default()
        };
        let mut first_items = take(&mut self.groups, &first);
        let mut second_items = take(&mut self.groups, &second);
        let mut moved = 0;
        for item in &mut first_items {
            item.device_id = second.clone();
            moved += usize::from(!item.bindings.is_empty());
        }
        for item in &mut second_items {
            item.device_id = first.clone();
            moved += usize::from(!item.bindings.is_empty());
        }
        *self.group_mut(&second) = first_items;
        *self.group_mut(&first) = second_items;
        self.sync();
        Ok(moved)
    }

    /// Everything of device `source` becomes `target`'s, called `name` (03 S153): its inputs,
    /// what the actions name (`rewrite` gives an action's text with the id moved), the script
    /// variables and its entry in the device list. Of an input both have bindings for, the
    /// moved one stays.
    pub fn move_device(
        &mut self,
        source: &str,
        target: &str,
        name: &str,
        rewrite: &dyn Fn(&str) -> String,
    ) {
        let (source, target) = (normalize_uuid(source), normalize_uuid(target));
        let mut keys: Vec<InputKey> = Vec::new();
        let (mut emptied, mut replaced) = (Vec::new(), Vec::new());
        for input in self.inputs().filter(|i| i.device_id == source) {
            let key = InputKey::of(input);
            let same = InputKey {
                device_id: target.clone(),
                ..key.clone()
            };
            if self.input(&same).is_some() {
                if input.bindings.is_empty() {
                    emptied.push(key);
                    continue;
                }
                replaced.push(same);
            }
            keys.push(key);
        }
        self.drop_inputs(&source, &emptied);
        self.drop_inputs(&target, &replaced);
        self.move_inputs(&keys, &source, &target);
        self.groups.retain(|(device, _)| *device != source);
        for action in &mut self.doc.library {
            let before = actions::et_tostring(action);
            let after = rewrite(&before);
            if after != before {
                if let Ok(moved) = parse_element(&after) {
                    *action = moved;
                }
            }
        }
        for node in &mut self.doc.scripts.children {
            if let Node::Element(script) = node {
                actions::swap_uuid_values(script, &source, &target);
            }
        }
        if self.doc.devices.iter().any(|d| d.device_id == source) {
            self.doc.devices.retain(|d| d.device_id != source);
            self.remember_device(&target, name);
        }
        self.note_edit();
        self.sync();
    }

    /// Python `swap_devices.swap_devices`: actions, inputs and script variables of one
    /// stick move to the other and back. `limits` (each stick's controls): an input for a
    /// control one of them lacks stays (10 S27). The caller checks both are sticks.
    pub fn swap_devices(
        &mut self,
        source: &str,
        target: &str,
        limits: Option<(&Controls, &Controls)>,
    ) -> Result<SwapResult> {
        let (source, target) = (normalize_uuid(source), normalize_uuid(target));
        if source == target {
            return Err(GremlinError::gremlin(format!(
                "Device {source} can't be swapped with itself"
            )));
        }
        let middle = (self.new_id)();
        let swap_all = |elements: &mut [Element], old: &str, new: &str| {
            elements
                .iter_mut()
                .map(|e| actions::swap_uuid_values(e, old, new))
                .filter(|changed| *changed)
                .count()
        };
        let mut action_swaps = swap_all(&mut self.doc.library, &source, &middle);
        action_swaps += swap_all(&mut self.doc.library, &target, &source);
        swap_all(&mut self.doc.library, &middle, &target);

        let input_swaps = match limits {
            None => self.swap_device_inputs(&source, &target)?,
            Some((first_has, second_has)) => {
                let stays = |i: &Input| {
                    let key = InputKey::of(i);
                    let kind = match key.input_type {
                        InputType::JoystickButton => "button",
                        InputType::JoystickAxis => "axis",
                        InputType::JoystickHat => "hat",
                        _ => return false,
                    };
                    let has = |c: &Controls| c.get(kind).is_some_and(|s| s.contains(&key.input_id));
                    !has(first_has) || !has(second_has)
                };
                let keys_of = |groups: &Vec<(String, Vec<Input>)>, d: &str| -> Vec<InputKey> {
                    groups
                        .iter()
                        .filter(|(g, _)| g == d)
                        .flat_map(|(_, items)| items.iter().filter(|i| stays(i)).map(InputKey::of))
                        .collect()
                };
                let first_stay = keys_of(&self.groups, &source);
                let second_stay = keys_of(&self.groups, &target);
                let mut moved = self.swap_device_inputs(&source, &target)?;
                for (stay, home, away) in [
                    (first_stay, &source, &target),
                    (second_stay, &target, &source),
                ] {
                    if stay.is_empty() {
                        continue;
                    }
                    let moved_keys: Vec<InputKey> = stay
                        .into_iter()
                        .map(|mut k| {
                            k.device_id = away.clone();
                            k
                        })
                        .collect();
                    moved -= self.move_inputs(&moved_keys, away, home);
                }
                moved
            }
        };

        let middle = (self.new_id)();
        let scripts: &mut Vec<Node> = &mut self.doc.scripts.children;
        let mut user_script_swaps = 0;
        for pass in [(&source, &middle), (&target, &source)] {
            for node in scripts.iter_mut() {
                if let Node::Element(script) = node {
                    user_script_swaps +=
                        usize::from(actions::swap_uuid_values(script, pass.0, pass.1));
                }
            }
        }
        for node in scripts.iter_mut() {
            if let Node::Element(script) = node {
                actions::swap_uuid_values(script, &middle, &target);
            }
        }
        self.note_edit();
        self.sync();
        Ok(SwapResult {
            action_swaps,
            input_swaps,
            user_script_swaps,
        })
    }
}
