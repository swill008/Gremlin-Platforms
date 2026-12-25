// SPDX-License-Identifier: GPL-3.0-only

//! The library of boxes: reading, editing, adding and deleting them, and the input type each
//! box was bound or made with. Connections are `flow_edit`'s.

use std::collections::{HashMap, HashSet};

use super::*;
use crate::event::{normalize_guid, InputId, InputType};
use crate::flow::BoxId;
use crate::profile_xml::Element;
use crate::wiring::{box_types, describe_input, start_behavior};

impl ProfileModel {
    // ---- library -----------------------------------------------------------------

    /// The library action with this id (used or not).
    pub fn action(&self, id: &str) -> Option<&Element> {
        self.doc.action(id)
    }

    /// Every library action, in the saved file's order.
    pub fn library(&self) -> &[Element] {
        &self.doc.library
    }

    /// Changes one action in place; counted as an edit.
    pub fn edit_action<T>(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Element) -> T,
    ) -> Option<T> {
        let out = self.edit_action_unnoted(id, change)?;
        self.note_edit();
        Some(out)
    }

    /// Changes one action in place and notes no edit: list changes of a Macro's
    /// steps (`macro_insert` / `macro_remove` / `macro_move`) noted none; the editor's own
    /// `note_edit` follows.
    pub fn edit_action_unnoted<T>(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Element) -> T,
    ) -> Option<T> {
        if self.refuse_edit() {
            return None;
        }
        let action = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(id))?;
        Some(change(action))
    }

    /// [`edit_action`](Self::edit_action) noting `edits` edits instead of one (the
    /// Condition editor notes the counted edits its rule listed, none for an uncounted
    /// change).
    pub fn edit_action_counted<T>(
        &mut self,
        id: &str,
        edits: u64,
        change: impl FnOnce(&mut Element) -> T,
    ) -> Option<T> {
        if self.refuse_edit() {
            return None;
        }
        let action = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(id))?;
        let out = change(action);
        self.edits += edits;
        Some(out)
    }

    /// Stores an action made elsewhere: one with the same id
    /// is replaced in its place, with a warning.
    pub fn add_action(&mut self, action: Element) {
        let id = action.attribute("id").unwrap_or_default().to_owned();
        self.new_object(&id);
        match self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(id.as_str()))
        {
            Some(slot) => {
                log::warn!(target: "system", "Action with id {id} already exists, skipping.");
                *slot = action;
            }
            None => self.doc.library.push(action),
        }
        self.note_edit();
    }

    /// The library holds a new object under this id (a replacement or a new action).
    pub(super) fn new_object(&mut self, id: &str) {
        self.obj_gen.insert(id.to_owned(), self.next_gen);
        self.next_gen += 1;
    }

    /// Which "object" the library action `id` is: it changes when the action is replaced by
    /// another (`add_action`, `add_inputs`, a `put_input` of another type), not when it is
    /// edited in place (0 for an action never replaced).
    pub fn object_generation(&self, id: &str) -> u64 {
        self.object_of(id)
    }

    pub(super) fn object_of(&self, id: &str) -> u64 {
        self.obj_gen.get(id).copied().unwrap_or(0)
    }

    /// Deletes a box, used or not, with the connections into it (its own go with it).
    pub fn delete_action(&mut self, id: &str) {
        if self.doc.action(id).is_none() {
            log::warn!(target: "system", "Attempting to remove non-existent action with id {id}.");
        }
        self.remove_boxes(&HashSet::from([id.to_owned()]));
        self.note_edit();
    }

    /// The input type each box works as, read with the profile (16 S6; 05 S164): the Run's one
    /// rule (`wiring::box_types`) with the Run's stops, so a box only past a loop without a Wait
    /// box, or past a box of a kind this program doesn't have (`known`: the program's kinds;
    /// None: every kind), gets no type. Each start keeps the type it brings. A box bindings of
    /// two types reach keeps the first, and the load names it for the person in a warning; the
    /// Run's build is what logs it.
    pub(super) fn bind_types(&mut self, known: Option<&[String]>) {
        let graph = self.flow_graph();
        let mut stops: HashSet<BoxId> = graph.loops_without_wait().into_iter().flatten().collect();
        if let Some(known) = known {
            let unknown = graph.boxes().iter().filter(|id| {
                let kind = graph.kind(id).unwrap_or_default();
                !known.iter().any(|k| k == kind)
            });
            stops.extend(unknown.cloned());
        }
        let mut brought: HashMap<String, (InputType, String)> = HashMap::new();
        for input in &self.doc.inputs {
            let Ok(input_type) = InputType::from_name(&input.input_type) else {
                continue;
            };
            let place = start_place(&self.doc, input, input_type);
            for binding in &input.bindings {
                let behavior = start_behavior(input_type, binding);
                brought.insert(binding.id.clone(), (behavior, place.clone()));
            }
        }
        let (types, clashes) = box_types(&graph, |start| brought.get(start).map(|b| b.0), &stops);
        for (start, (behavior, _)) in &brought {
            self.bound_types.insert(start.clone(), *behavior);
        }
        for (id, (behavior, _)) in types {
            self.bound_types.insert(id.to_owned(), behavior);
        }
        for clash in clashes {
            let place = brought.get(&clash.start).map_or("", |b| b.1.as_str());
            let line = clash.line(&self.doc, place);
            self.load_warnings
                .push(LoadWarning::new(WarningKind::Note, line));
        }
    }

    /// The input type an action works as: the binding it was read
    /// under, else the type it was made with or a copy took from its original (None: loaded
    /// and not under a binding read so far).
    pub fn behavior_of(&self, id: &str) -> Option<InputType> {
        self.bound_types
            .get(id)
            .or_else(|| self.made_types.get(id))
            .copied()
    }
}

/// Where a start's input is, for the person reading a load warning: the Run's own words for it
/// (`wiring::describe_input`), e.g. "T.16000M axis 1 (Default)" or "Keyboard key (28, True)
/// (Default)". An input number the Run can't read (its build refuses the profile) is named as
/// stored.
fn start_place(doc: &Profile, input: &Input, input_type: InputType) -> String {
    let device = normalize_guid(&input.device_id);
    match InputId::parse(input_type, &input.input_id) {
        Ok(identifier) => describe_input(doc, &device, input_type, identifier, &input.mode),
        Err(_) => describe_input(doc, &device, input_type, &input.input_id, &input.mode),
    }
}
