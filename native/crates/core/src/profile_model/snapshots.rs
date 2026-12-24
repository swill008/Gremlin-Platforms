// SPDX-License-Identifier: GPL-3.0-only

//! Input snapshots for Undo, Device Pack and History: take one, put one back, add inputs. A
//! snapshot carries an input with its binding starts and the boxes they hold (04 S73), and
//! putting one back removes nothing (13 S188).

use super::*;
use crate::flow::{self, FlowGraph, StartRef};

/// The boxes an input holds, each once, in reach order (16 S19): every box its starts reach,
/// and every box whose `<lane binding>` names one of its starts (a box after a deleted box keeps
/// its binding, 3.1) with what it reaches.
fn boxes_of(input: &Input, library: &[Element]) -> Vec<String> {
    let starts = input
        .bindings
        .iter()
        .zip(1u32..)
        .map(|(binding, n)| {
            let start = StartRef {
                device: input.device_id.clone(),
                input_type: input.input_type.clone(),
                input_id: input.input_id.clone(),
                mode: input.mode.clone(),
                start: binding.id.clone(),
                n,
            };
            (start, binding.connections.clone())
        })
        .collect();
    let mut from: Vec<&str> = input.bindings.iter().map(|b| b.id.as_str()).collect();
    from.extend(
        library
            .iter()
            .filter(|a| {
                flow::lane_of(a)
                    .and_then(|lane| lane.binding)
                    .is_some_and(|b| from_start(input, &b))
            })
            .filter_map(|a| a.attribute("id")),
    );
    FlowGraph::from_parts(starts, library).reach(&from)
}

fn from_start(input: &Input, start: &str) -> bool {
    input.bindings.iter().any(|b| b.id == start)
}

impl ProfileModel {
    // ---- snapshots, Device Pack and History --------------------------------------

    /// An input and its boxes as XML; None for an input with no binding starts.
    pub fn input_snapshot(&self, key: &InputKey) -> Option<InputSnapshot> {
        self.snapshot_of(key, false)
    }

    /// None only for an input that is not in
    /// the profile; an input with no starts gives a snapshot with none, so a restore of it
    /// keeps the input (the pages' Undo steps, KBD-REDO-LAST-ACTION).
    pub fn input_snapshot_keeping_empty(&self, key: &InputKey) -> Option<InputSnapshot> {
        self.snapshot_of(key, true)
    }

    /// The input's `<input>` text with its starts, and the text of every box it holds
    /// ([`boxes_of`]) with its connections, place and lane (04 S73).
    pub(super) fn snapshot_of(&self, key: &InputKey, keep_empty: bool) -> Option<InputSnapshot> {
        let input = self.input(key)?;
        if input.bindings.is_empty() && !keep_empty {
            return None;
        }
        Some(InputSnapshot {
            input: actions::et_tostring(&input_element(input)),
            actions: boxes_of(input, &self.doc.library)
                .iter()
                .filter_map(|id| self.doc.action(id))
                .map(actions::et_tostring)
                .collect(),
        })
    }

    /// Replaces an input with a snapshot (None: the input goes). A snapshot that can't be read
    /// changes nothing. A box still in the library keeps its place and takes the kept element
    /// (settings, connections, place, lane), so a box other inputs' connections reach is restored
    /// for all of them, one box (04 S74; 05 S41). Nothing is removed from the library: a box the
    /// old input held stays (13 S188), and leaves only by a delete (the one removal rule, 3.5).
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
        if let Some((_, items)) = self.groups.iter_mut().find(|(d, _)| *d == device) {
            items.retain(|i| !key.matches(i));
        }
        if let Some((library, mut input)) = parsed {
            for fresh in library {
                let id = fresh.attribute("id").unwrap_or_default().to_owned();
                let same_type = self
                    .doc
                    .action(&id)
                    .is_some_and(|e| e.attribute("type") == fresh.attribute("type"));
                if !same_type {
                    // A box of the same kind in place; another kind is a new object.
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
        Ok(())
    }

    /// Adds inputs, and the boxes they hold, given as XML (a Device Pack, a History entry). All
    /// or nothing. `remap`: ids the profile already has (a box's, a start's or a connection's)
    /// get new ones, so the same blocks added twice never clash.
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
        // Actions already here stay first, the file's in order.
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
        let mut taken: HashSet<String> = HashSet::new();
        for action in &self.doc.library {
            taken.extend(action.attribute("id").map(str::to_ascii_lowercase));
            taken.extend(
                flow::connections_of(action)
                    .iter()
                    .map(|c| c.id.to_ascii_lowercase()),
            );
        }
        for binding in self.inputs().flat_map(|i| &i.bindings) {
            taken.insert(binding.id.to_ascii_lowercase());
            taken.extend(
                binding
                    .connections
                    .iter()
                    .map(|c| c.id.to_ascii_lowercase()),
            );
        }
        let mut mapping: HashMap<String, String> = HashMap::new();
        for block in action_xml.iter().chain(input_xml) {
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
