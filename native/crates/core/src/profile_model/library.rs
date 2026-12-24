// SPDX-License-Identifier: GPL-3.0-only

//! The library of boxes: reading, editing, adding and deleting them, and the input type each
//! box was bound or made with. Connections are `flow_edit`'s.

use std::collections::HashSet;

use super::flow_edit;
use super::*;
use crate::action_registry;
use crate::event::InputType;
use crate::flow;
use crate::profile_xml::Element;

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
        self.copied_from.remove(id);
        self.note_edit();
    }

    /// Binds a start's input type at load (16 S6; 05 S164): each box it reaches takes the type
    /// that arrives, through each point's type (a Tempo's points pass a button). A box two
    /// bindings of different types reach keeps the first and is logged once.
    pub fn bind_behavior(&mut self, start: &str, behavior: InputType, place: &str) {
        self.bound_types.insert(start.to_owned(), behavior);
        let Some(binding) = self
            .inputs()
            .flat_map(|i| &i.bindings)
            .find(|b| b.id == start)
        else {
            return;
        };
        let mut todo: Vec<(String, InputType)> = binding
            .connections
            .iter()
            .rev()
            .map(|c| (c.to.clone(), behavior))
            .collect();
        let mut seen: HashSet<String> = HashSet::new();
        while let Some((id, mut wanted)) = todo.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(action) = self.doc.action(&id) else {
                continue;
            };
            let first = *self.bound_types.entry(id.clone()).or_insert(wanted);
            if first != wanted {
                if self.clash_logged.insert(id.clone()) {
                    let label = flow_edit::box_name(action);
                    log::warn!(
                        target: "system",
                        "Action '{label}' is used by inputs of different types; at {place} it \
                         keeps working as {}.",
                        first.name()
                    );
                }
                wanted = first;
            }
            let kind = action.attribute("type").unwrap_or_default();
            let passed = action_registry::get(kind)
                .and_then(|d| d.point_type)
                .unwrap_or(wanted);
            let next = flow::connections_of(action);
            todo.extend(next.into_iter().rev().map(|c| (c.to, passed)));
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
