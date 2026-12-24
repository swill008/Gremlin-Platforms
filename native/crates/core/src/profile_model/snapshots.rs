// SPDX-License-Identifier: GPL-3.0-only

//! Input snapshots for Undo, Device Pack and History: take one, put one back, add inputs. A
//! snapshot carries an input with its binding starts and the boxes they hold (04 S73), and
//! putting one back removes nothing (13 S188).

use super::*;
use crate::flow::{self, FlowGraph, StartRef};

/// The boxes an input holds, each once, in reach order (16 S19): what its starts cover, by
/// [`FlowGraph::covered_by`], the one rule of what an input holds.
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
    let ids: Vec<&str> = input.bindings.iter().map(|b| b.id.as_str()).collect();
    FlowGraph::from_parts(starts, library).covered_by(&ids)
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
    /// changes nothing, and neither does one whose input is another control than the key's (C5,
    /// post-C batch 2: a copy goes back on ITS row, never emptying it; the key names the device
    /// and the mode). A box still in the library keeps its place and takes the kept element
    /// (settings, connections, place, lane), so a box other inputs' connections reach is restored
    /// for all of them, one box (04 S74; 05 S41). Nothing is removed from the library: a box the
    /// old input held stays (13 S188), and leaves only by a delete (the one removal rule, 3.5).
    pub fn put_input(
        &mut self,
        key: &InputKey,
        snapshot: Option<&InputSnapshot>,
        check_only: bool,
    ) -> Result<()> {
        self.put_input_inner(key, snapshot, check_only).map(|_| ())
    }

    /// [`Self::put_input`] for History's Restore, which says what it did: the other inputs the
    /// kept copy changed, each once, in the profile's order (C6, post-C batch 2: "a shared box may
    /// be restored (04 S74), and the notice names every other input it changed"). An input is
    /// changed when it held ([`boxes_of`]) a box the copy put back with other content, or of
    /// another kind.
    pub fn restore_input(
        &mut self,
        key: &InputKey,
        snapshot: Option<&InputSnapshot>,
    ) -> Result<Vec<InputKey>> {
        self.put_input_inner(key, snapshot, false)
    }

    fn put_input_inner(
        &mut self,
        key: &InputKey,
        snapshot: Option<&InputSnapshot>,
        check_only: bool,
    ) -> Result<Vec<InputKey>> {
        self.note_edit();
        let parsed = match snapshot {
            Some(snap) => {
                if !self.mode_exists(&key.mode) {
                    return Err(profile_error(format!(
                        "The mode '{}' isn't in the profile.",
                        key.mode
                    )));
                }
                let (library, input, fresh) =
                    check_snapshot_mended(snap, &|copy| self.ids_outside(key, copy))?;
                check_same_control(key, &input)?;
                Some((library, input, fresh))
            }
            None => None,
        };
        if check_only {
            return Ok(Vec::new());
        }
        // F1-F3 (post-C batch 1): a kept copy has no notice of its own, so what the repair did
        // is said once in the log, in the lead's line, naming the input.
        let parsed = parsed.map(|(library, input, fresh)| {
            if let Some(line) =
                crate::flow::fresh_ids_line(fresh.count, &[missing_input_name(&input)])
            {
                log::warn!(target: "system", "{line}");
            }
            (library, input)
        });
        let others = parsed
            .as_ref()
            .map(|(library, _)| self.others_changed_by(key, library))
            .unwrap_or_default();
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
        Ok(others)
    }

    /// The ids of the profile a kept copy for `key` with the boxes `copy` doesn't put back, in lower
    /// case (V3b, rv4-S3): every other input's start and connection ids, and the boxes the copy
    /// doesn't replace with their connection ids. The row's own input is replaced, so its ids are
    /// free to come back.
    fn ids_outside(&self, key: &InputKey, copy: &[Element]) -> HashSet<String> {
        let lower = |id: &str| id.to_ascii_lowercase();
        let replaced: HashSet<String> = copy
            .iter()
            .filter_map(|a| a.attribute("id").map(lower))
            .collect();
        let mut taken: HashSet<String> = HashSet::new();
        for input in self.inputs().filter(|i| !key.matches(i)) {
            for binding in &input.bindings {
                taken.insert(lower(&binding.id));
                taken.extend(binding.connections.iter().map(|c| lower(&c.id)));
            }
        }
        for action in &self.doc.library {
            let Some(id) = action.attribute("id").map(lower) else {
                continue;
            };
            if replaced.contains(&id) {
                continue;
            }
            taken.insert(id);
            taken.extend(flow::connections_of(action).iter().map(|c| lower(&c.id)));
        }
        taken
    }

    /// The inputs other than `key`'s that hold a box `library` (a kept copy's boxes) puts back
    /// with other content (C6), before it is put back.
    fn others_changed_by(&self, key: &InputKey, library: &[Element]) -> Vec<InputKey> {
        let changed: HashSet<&str> = library
            .iter()
            .filter_map(|fresh| {
                let id = fresh.attribute("id")?;
                self.doc
                    .action(id)
                    .is_some_and(|here| here != fresh)
                    .then_some(id)
            })
            .collect();
        if changed.is_empty() {
            return Vec::new();
        }
        let mut others: Vec<InputKey> = Vec::new();
        for input in self.inputs().filter(|i| !key.matches(i)) {
            let holds = boxes_of(input, &self.doc.library)
                .iter()
                .any(|id| changed.contains(id.as_str()));
            let other = InputKey::of(input);
            if holds && !others.contains(&other) {
                others.push(other);
            }
        }
        others
    }

    /// Adds inputs, and the boxes they hold, given as XML (a Device Pack, a Library copy, a control
    /// API import). All or nothing. Every id is made canonical first (RF-5). Every id the profile
    /// already has (a box's, a start's or a connection's, compared without case) gets a new one, so
    /// the same blocks added twice never clash and no box here is replaced; `shared` are the boxes
    /// here the inputs link to as they are (a Device Pack's shared boxes, 08 S69): their ids stay,
    /// each must be a box in the profile, and none comes as a block. History's restore is not a way
    /// in here: it puts back a kept copy ([`Self::put_input`]).
    pub fn add_inputs(
        &mut self,
        device_id: &str,
        input_xml: &[String],
        action_xml: &[String],
        shared: &HashSet<String>,
    ) -> Result<AddedInputs> {
        self.note_edit();
        let device = normalize_uuid(device_id);
        let mut actions = canonical_blocks(action_xml)?;
        let mut nodes = canonical_blocks(input_xml)?;
        let shared: HashSet<String> = shared.iter().map(|id| id_key(id)).collect();
        let here: HashSet<String> = self
            .doc
            .library
            .iter()
            .filter_map(|a| a.attribute("id").map(id_key))
            .collect();
        if let Some(id) = shared.iter().find(|id| !here.contains(*id)) {
            return Err(profile_error(format!(
                "The shared library action '{id}' isn't in the profile."
            )));
        }
        let mut added_ids: HashSet<String> = HashSet::new();
        for action in &actions {
            // Only an `<action>` has its ids read and given fresh ones.
            let (true, Some(id), Some(_)) = (
                action.tag == "action",
                action.attribute("id"),
                action.attribute("type"),
            ) else {
                return Err(profile_error("Incomplete library action specification"));
            };
            if !added_ids.insert(id.to_owned()) || shared.contains(&id_key(id)) {
                return Err(profile_error(format!(
                    "Duplicate library action entry with id '{id}'"
                )));
            }
        }
        // F1-F3 (post-C batch 1): the one duplicate-id repair of every way in, inside the blocks,
        // before the ids the profile has are given new ones (that keeps one id one id).
        let fresh = crate::flow::fresh_duplicate_ids(&mut nodes, &mut actions);
        let moved = self.remap_action_ids(&mut actions, &mut nodes, &shared);
        let added_ids: Vec<String> = actions
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect();
        // Actions already here stay first, the file's in order.
        let mut library = self.doc.library.clone();
        library.extend(actions);
        let known: HashSet<&str> = library.iter().filter_map(|a| a.attribute("id")).collect();
        let mut items = Vec::new();
        for node in &nodes {
            let mut input = parse_input(node, |id| known.contains(id))?;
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
        let fresh_line = self.fresh_ids_said(&fresh, &moved);
        // Said once in the log too, so no caller drops it silently (main, 2026-12-24); a caller
        // with a notice of its own (the Device Pack import) shows `fresh_line` there.
        if let Some(line) = &fresh_line {
            log::warn!(target: "system", "{line}");
        }
        Ok(AddedInputs {
            keys,
            moved,
            fresh_line,
        })
    }

    /// The lead's line for what the duplicate-id repair did to blocks just added, naming them as
    /// the load does, by their ids after `moved` ([`load_repair::fresh_ids_report`]).
    fn fresh_ids_said(
        &self,
        fresh: &crate::flow::FreshIds,
        moved: &[(String, String)],
    ) -> Option<String> {
        let now = |id: &String| {
            moved
                .iter()
                .find(|(was, _)| was == id)
                .map_or_else(|| id.clone(), |(_, new)| new.clone())
        };
        let after = crate::flow::FreshIds {
            count: fresh.count,
            starts: fresh.starts.iter().map(now).collect(),
            boxes: fresh.boxes.iter().map(now).collect(),
        };
        // Its text: the import's notice and the log say it (no load warning here).
        load_repair::fresh_ids_report(&self.doc, &after).map(|line| line.text().to_owned())
    }

    /// Gives every incoming id the profile already has a fresh one, on the parsed blocks, through
    /// the one list of ids ([`flow::for_each_id`]), but for the `shared` ones (lower case). An id is
    /// taken when a box, start or connection here has it, compared without case, whatever its form
    /// (a UUID, a word, or a word with a UUID in it). The same id written in a box, a start and the
    /// connections or lanes that name it gets the same fresh one; nothing that is not an id is
    /// touched. Returns each id moved, as written, with its new id, in file order.
    pub(super) fn remap_action_ids(
        &mut self,
        actions: &mut [Element],
        inputs: &mut [Element],
        shared: &HashSet<String>,
    ) -> Vec<(String, String)> {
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
        let mut moved: Vec<(String, String)> = Vec::new();
        let mut mapping: HashMap<String, String> = HashMap::new();
        for block in actions.iter_mut().chain(inputs.iter_mut()) {
            flow::for_each_id(block, &mut |id| {
                let key = id.to_ascii_lowercase();
                if taken.contains(&key) && !shared.contains(&key) && !mapping.contains_key(id) {
                    let fresh = (self.new_id)();
                    mapping.insert(id.clone(), fresh.clone());
                    moved.push((id.clone(), fresh));
                }
            });
        }
        for block in actions.iter_mut().chain(inputs.iter_mut()) {
            flow::remap_ids(block, &mapping);
        }
        moved
    }
}

/// An id as the ways in compare it: canonical, without case (RF-5).
fn id_key(id: &str) -> String {
    normalize_uuid(id).to_ascii_lowercase()
}

/// The blocks read, with every id made canonical ([`crate::profile_xml::canonical_ids`], RF-5).
fn canonical_blocks(blocks: &[String]) -> Result<Vec<Element>> {
    blocks
        .iter()
        .map(|block| {
            let mut node = parse_element(block)?;
            crate::profile_xml::canonical_ids(&mut node);
            Ok(node)
        })
        .collect()
}
