// SPDX-License-Identifier: GPL-3.0-only

//! The action library: reading, editing, adding, deleting and moving actions in it.

use super::*;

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

    /// Changes one action in place and notes no edit: Python's list changes of a Macro's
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

    /// Stores an action made elsewhere (Python `Library.add_action`): one with the same id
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
    /// edited in place (Python's object identity; 0 for an action never replaced).
    pub fn object_generation(&self, id: &str) -> u64 {
        self.object_of(id)
    }

    pub(super) fn object_of(&self, id: &str) -> u64 {
        self.obj_gen.get(id).copied().unwrap_or(0)
    }

    /// A new empty Root action (Python `Library.create("Root", ...)`); returns its id.
    pub fn create_root(&mut self) -> String {
        let id = (self.new_id)();
        self.add_action(actions::new_root(&id));
        id
    }

    /// Deletes an action, used or not (Python `Library.delete_action`).
    pub fn delete_action(&mut self, id: &str) {
        let before = self.doc.library.len();
        self.doc.library.retain(|a| a.attribute("id") != Some(id));
        if before == self.doc.library.len() {
            log::warn!(target: "system", "Attempting to remove non-existent action with id {id}.");
        }
        self.copied_from.remove(id);
        self.note_edit();
    }

    /// Puts `child` into `parent`'s container `selector` (its XML tag, e.g. `actions`,
    /// `true-actions`) at `index` (None: the end; Python `insert_action`).
    pub fn insert_action(
        &mut self,
        parent: &str,
        selector: &str,
        index: Option<usize>,
        child: &str,
    ) -> Result<()> {
        if self.action(child).is_none() {
            return Err(profile_error(format!(
                "Invalid key for library action: {child}"
            )));
        }
        let entry = Element::with_text("action-id", child);
        self.with_container(parent, selector, |container| {
            let ids: Vec<usize> = container
                .children
                .iter()
                .enumerate()
                .filter(|(_, n)| matches!(n, Node::Element(_)))
                .map(|(i, _)| i)
                .collect();
            let at = match index {
                Some(i) if i < ids.len() => ids[i],
                _ => container.children.len(),
            };
            container.children.insert(at, Node::Element(entry));
            container.children.retain(|n| matches!(n, Node::Element(_)));
            Ok(())
        })
    }

    /// Takes the action at `index` out of `parent`'s container (Python `remove_action`);
    /// returns its id. The action stays in the library ([`release`](Self::release) removes).
    pub fn remove_action(&mut self, parent: &str, selector: &str, index: usize) -> Result<String> {
        self.with_container(parent, selector, |container| {
            container.children.retain(|n| matches!(n, Node::Element(_)));
            if index >= container.children.len() {
                return Err(profile_error(format!(
                    "{parent}: attempting to remove action with invalid index ({index}) from \
                     container '{selector}'"
                )));
            }
            match container.children.remove(index) {
                Node::Element(e) => Ok(e.text().unwrap_or_default().trim().to_owned()),
                Node::Text(t) => Ok(t),
            }
        })
    }

    /// Moves an action inside one container (a drag in the action tree).
    pub fn move_action(
        &mut self,
        parent: &str,
        selector: &str,
        from: usize,
        to: usize,
    ) -> Result<()> {
        let id = self.remove_action(parent, selector, from)?;
        self.insert_action(parent, selector, Some(to), &id)
    }

    /// The ids in one container of an action.
    pub fn container(&self, parent: &str, selector: &str) -> Option<Vec<String>> {
        self.action(parent)
            .and_then(|a| actions::container_ids(a, selector))
    }

    pub(super) fn with_container<T>(
        &mut self,
        parent: &str,
        selector: &str,
        change: impl FnOnce(&mut Element) -> Result<T>,
    ) -> Result<T> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let action = self
            .doc
            .library
            .iter_mut()
            .find(|a| a.attribute("id") == Some(parent))
            .ok_or_else(|| profile_error(format!("Invalid key for library action: {parent}")))?;
        let container = actions::container_mut(action, selector)
            .ok_or_else(|| profile_error(format!("{parent}: no container '{selector}'")))?;
        let out = change(container)?;
        self.note_edit();
        Ok(out)
    }

    /// Python `Library.bind_behavior` (05 S164): the root and its actions take the
    /// binding's behaviour, a container's actions the type it declares; an action two
    /// bindings of different types share keeps the first and is logged once.
    pub fn bind_behavior(&mut self, root: &str, behavior: InputType, place: &str) {
        let Some(root_el) = self.doc.action(root) else {
            return;
        };
        let root_type = root_el.attribute("type").unwrap_or_default().to_owned();
        self.bound_types.insert(root.to_owned(), behavior);
        let mut seen: HashSet<String> = HashSet::from([root.to_owned()]);
        let inner = actions::child_behavior(&root_type, behavior);
        let mut todo: Vec<(String, InputType)> = actions::child_ids(root_el)
            .into_iter()
            .map(|c| (c, inner))
            .collect();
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
                    let label = action_label(action);
                    log::warn!(
                        target: "system",
                        "Action '{label}' is used by inputs of different types; at {place} it \
                         keeps working as {}.",
                        first.name()
                    );
                }
                wanted = first;
            }
            let inner =
                actions::child_behavior(action.attribute("type").unwrap_or_default(), wanted);
            todo.extend(actions::child_ids(action).into_iter().map(|c| (c, inner)));
        }
    }

    /// The input type an action works as (Python `behavior_type`): the binding it was read
    /// under, else the type it was made with or a copy took from its original (None: loaded
    /// and not under a binding read so far).
    pub fn behavior_of(&self, id: &str) -> Option<InputType> {
        self.bound_types
            .get(id)
            .or_else(|| self.made_types.get(id))
            .copied()
    }
}
