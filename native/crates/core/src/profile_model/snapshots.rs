// SPDX-License-Identifier: GPL-3.0-only

//! Input snapshots for undo, Device Pack and History: take one, put one back, add inputs.

use super::*;

impl ProfileModel {
    // ---- snapshots, Device Pack and History --------------------------------------

    /// An input and its actions as XML (Python `input_snapshot`); None without actions.
    pub fn input_snapshot(&self, key: &InputKey) -> Option<InputSnapshot> {
        self.snapshot_of(key, false)
    }

    /// Python `Library.snapshot(item, keep_empty=True)`: None only for an input that is not in
    /// the profile; an input with no actions gives a snapshot with none, so a restore of it
    /// keeps the input (the pages' Undo steps, KBD-REDO-LAST-ACTION).
    pub fn input_snapshot_keeping_empty(&self, key: &InputKey) -> Option<InputSnapshot> {
        self.snapshot_of(key, true)
    }

    pub(super) fn snapshot_of(&self, key: &InputKey, keep_empty: bool) -> Option<InputSnapshot> {
        let input = self.input(key)?;
        if input.bindings.is_empty() && !keep_empty {
            return None;
        }
        let tree = actions::reachable(&self.doc.library, &Self::roots_of([input]));
        Some(InputSnapshot {
            input: actions::et_tostring(&input_element(input)),
            actions: tree
                .iter()
                .filter_map(|id| self.doc.action(id))
                .map(actions::et_tostring)
                .collect(),
        })
    }

    /// Replaces an input's actions with a snapshot (None: no actions; Python
    /// `put_input` / `Library.restore`). A snapshot that can't be read changes nothing.
    /// An action still in the library keeps its place and takes the kept settings, so a
    /// shared action is restored for every input using it (decision A2).
    pub fn put_input(
        &mut self,
        key: &InputKey,
        snapshot: Option<&InputSnapshot>,
        check_only: bool,
    ) -> Result<()> {
        self.note_edit();
        let parsed = match snapshot {
            Some(snap) => {
                if !self.mode_exists(&key.mode) {
                    return Err(profile_error(format!(
                        "The mode '{}' isn't in the profile.",
                        key.mode
                    )));
                }
                Some(check_snapshot(snap)?)
            }
            None => None,
        };
        if check_only {
            return Ok(());
        }
        let device = key.device_id.clone();
        let mut old_roots = Vec::new();
        if let Some((_, items)) = self.groups.iter_mut().find(|(d, _)| *d == device) {
            items.retain(|i| {
                let same = key.matches(i);
                if same {
                    old_roots.extend(i.bindings.iter().map(|b| b.root_action.clone()));
                }
                !same
            });
        }
        let old_actions: Vec<String> = actions::reachable(&self.doc.library, &old_roots)
            .into_iter()
            .map(str::to_owned)
            .collect();
        if let Some((library, mut input)) = parsed {
            for fresh in library {
                let id = fresh.attribute("id").unwrap_or_default().to_owned();
                let same_type = self
                    .doc
                    .action(&id)
                    .is_some_and(|e| e.attribute("type") == fresh.attribute("type"));
                if !same_type {
                    // Python updates an action of the same type in place; another type is
                    // a new object.
                    self.new_object(&id);
                }
                match self
                    .doc
                    .library
                    .iter_mut()
                    .find(|a| a.attribute("id") == Some(id.as_str()))
                {
                    Some(slot) => *slot = fresh,
                    None => self.doc.library.push(fresh),
                }
            }
            input.device_id = device.clone();
            // The key names the mode now; the copy may hold the name it had when it was
            // taken (04 S44: a step follows a renamed mode, so Undo puts it under the new name).
            input.mode.clone_from(&key.mode);
            self.group_mut(&device).push(input);
        }
        self.sync();
        self.release(&old_actions);
        Ok(())
    }

    /// Adds inputs, and the actions they use, given as XML (a Device Pack, a History
    /// entry; Python `add_inputs`). All or nothing. `remap`: ids the library already has
    /// get new ones (the same actions added twice must not clash).
    pub fn add_inputs(
        &mut self,
        device_id: &str,
        input_xml: &[String],
        action_xml: &[String],
        remap: bool,
    ) -> Result<Vec<InputKey>> {
        self.note_edit();
        let device = normalize_uuid(device_id);
        let (action_xml, input_xml) = if remap {
            self.remap_action_ids(action_xml, input_xml)
        } else {
            (action_xml.to_vec(), input_xml.to_vec())
        };
        let mut library = self.doc.library.clone();
        let mut added_ids: HashSet<String> = HashSet::new();
        let mut new_actions = Vec::new();
        for block in &action_xml {
            let action = parse_element(block)?;
            let (Some(id), Some(_)) = (action.attribute("id"), action.attribute("type")) else {
                return Err(profile_error("Incomplete library action specification"));
            };
            if !added_ids.insert(id.to_owned()) {
                return Err(profile_error(format!(
                    "Duplicate library action entry with id '{id}'"
                )));
            }
            new_actions.push(action);
        }
        // Python `Library.from_xml`: actions already here stay first, the file's in order.
        library.retain(|a| a.attribute("id").is_none_or(|id| !added_ids.contains(id)));
        library.extend(new_actions);
        let known: HashSet<&str> = library.iter().filter_map(|a| a.attribute("id")).collect();
        let mut items = Vec::new();
        for block in &input_xml {
            let node = parse_element(block)?;
            let mut input = parse_input(&node, |id| known.contains(id))?;
            input.device_id = device.clone();
            if input.mode.is_empty() {
                input.mode = "Default".into();
            }
            items.push(input);
        }
        self.doc.library = library;
        for id in &added_ids {
            self.new_object(id);
        }
        let keys = items.iter().map(InputKey::of).collect();
        self.group_mut(&device).extend(items);
        self.sync();
        Ok(keys)
    }

    pub(super) fn remap_action_ids(
        &mut self,
        action_xml: &[String],
        input_xml: &[String],
    ) -> (Vec<String>, Vec<String>) {
        let library = self.doc.library.iter();
        let taken: HashSet<String> = library
            .filter_map(|a| a.attribute("id").map(str::to_ascii_lowercase))
            .collect();
        let mut mapping: HashMap<String, String> = HashMap::new();
        for block in action_xml {
            for (_, found) in uuids_in(block) {
                if taken.contains(&found) && !mapping.contains_key(&found) {
                    let new = (self.new_id)();
                    mapping.insert(found, new);
                }
            }
        }
        let swap = |text: &String| swap_uuids(text, &mapping);
        (
            action_xml.iter().map(swap).collect(),
            input_xml.iter().map(swap).collect(),
        )
    }
}
