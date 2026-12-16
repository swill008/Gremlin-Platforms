// SPDX-License-Identifier: GPL-3.0-only

//! Modes of the open profile (Python `ModeHierarchy`). The document's mode list is kept
//! in Python's saved order: a pre-order walk of the tree, each parent's children in the
//! order they joined it.

use crate::error::{GremlinError, Result};
use crate::profile_xml::{Mode, Node};

use super::{actions, InputKey, InputSnapshot, ProfileModel, EDIT_REFUSED_TEXT, LAST_ACTIVE};

/// What [`ProfileModel::restore_mode`] needs to put a deleted mode back (GL-027, 04 Q6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedMode {
    pub name: String,
    /// "" at the top.
    pub parent: String,
    pub children: Vec<String>,
    pub startup: bool,
    pub inputs: Vec<(InputKey, InputSnapshot)>,
}

/// A mode name as it is compared: spacing collapsed, ends trimmed.
pub fn clean_mode_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn error(text: impl Into<String>) -> GremlinError {
    GremlinError::gremlin(text)
}

/// Python `str.casefold` for sorting (`core::pytext`).
fn fold(text: &str) -> String {
    crate::pytext::casefold(text)
}

/// Pre-order walk: roots in list order, each mode's children in list order.
fn ordered(modes: &[Mode]) -> Vec<Mode> {
    fn visit(modes: &[Mode], parent: Option<&str>, out: &mut Vec<Mode>) {
        for mode in modes.iter().filter(|m| m.parent.as_deref() == parent) {
            out.push(mode.clone());
            visit(modes, Some(&mode.name), out);
        }
    }
    let mut out = Vec::with_capacity(modes.len());
    visit(modes, None, &mut out);
    out
}

impl ProfileModel {
    fn modes(&self) -> &[Mode] {
        &self.doc.modes
    }

    fn reorder_modes(&mut self) {
        self.doc.modes = ordered(&self.doc.modes);
    }

    /// Moves a mode to the end of the list, so it becomes its parent's last child.
    fn move_to_end(&mut self, name: &str, parent: Option<String>) {
        if let Some(at) = self.doc.modes.iter().position(|m| m.name == name) {
            let mut mode = self.doc.modes.remove(at);
            mode.parent = parent;
            self.doc.modes.push(mode);
        }
    }

    fn parent_of(&self, name: &str) -> Option<&str> {
        self.modes()
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| m.parent.as_deref())
    }

    /// True when `other` is under `name` (any depth).
    fn is_descendant(&self, name: &str, other: &str) -> bool {
        let mut cursor = self.parent_of(other);
        let mut steps = 0;
        while let Some(p) = cursor {
            if p == name {
                return true;
            }
            steps += 1;
            if steps > self.modes().len() {
                return false;
            }
            cursor = self.parent_of(p);
        }
        false
    }

    /// The modes in saved order with their parents.
    pub fn mode_list(&self) -> &[Mode] {
        self.modes()
    }

    /// All mode names, sorted (Python `mode_names`).
    pub fn mode_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.modes().iter().map(|m| m.name.clone()).collect();
        names.sort();
        names
    }

    pub fn mode_exists(&self, name: &str) -> bool {
        self.modes().iter().any(|m| m.name == name)
    }

    /// The name a mode that was called `name` has now (04 S44: what names a mode follows its
    /// rename); `name` itself when it was never renamed.
    pub fn mode_now_called(&self, name: &str) -> String {
        self.renamed
            .iter()
            .find(|(old, _)| old == name)
            .map_or_else(|| name.to_owned(), |(_, new)| new.clone())
    }

    /// The alphabetically first mode without a parent.
    pub fn first_mode(&self) -> String {
        self.modes()
            .iter()
            .filter(|m| m.parent.is_none())
            .map(|m| m.name.clone())
            .min_by_key(|n| fold(n))
            .unwrap_or_else(|| "Default".to_owned())
    }

    /// The top row of Manage Modes: alphabetical, capitals not first, children included.
    pub fn top_listed_mode(&self) -> String {
        self.modes()
            .iter()
            .map(|m| m.name.clone())
            .min_by_key(|n| (fold(n), n.clone()))
            .unwrap_or_else(|| "Default".to_owned())
    }

    /// The modes `name` may take as parent: not itself or one under it, sorted.
    pub fn valid_parents(&self, name: &str) -> Result<Vec<String>> {
        self.find_mode(name)?;
        let mut out: Vec<String> = self
            .modes()
            .iter()
            .filter(|m| m.name != name && !self.is_descendant(name, &m.name))
            .map(|m| m.name.clone())
            .collect();
        out.sort();
        Ok(out)
    }

    /// The mode's parent ("" at the top); an error when there is no such mode.
    pub fn find_mode(&self, name: &str) -> Result<String> {
        match self.modes().iter().find(|m| m.name == name) {
            Some(m) => Ok(m.parent.clone().unwrap_or_default()),
            None => Err(error(format!("No node with the name '{name}' exists"))),
        }
    }

    /// True when `name` is blank or matches a mode other than `ignore`, ignoring capitals
    /// and spacing (04 S40, Q21).
    pub fn name_taken(&self, name: &str, ignore: &str) -> bool {
        let text = clean_mode_name(name);
        if text.is_empty() {
            return true;
        }
        self.modes()
            .iter()
            .any(|m| m.name != ignore && fold(&clean_mode_name(&m.name)) == fold(&text))
    }

    /// Mode edits are refused while a Run is going (04 S49, D-04-NO-PROFILE-EDITS-RUNNING,
    /// user 2026-12-13): this is the one place every path that changes modes passes (Manage
    /// Modes, Undo Delete Mode, History Restore, Device Pack Import and Undo Import, scripts
    /// and the control API). Switching modes is not an edit and is not asked here.
    fn refuse_while_running(&self) -> Result<()> {
        if self.refuse_edit() {
            // UNLOGGED: a refused edit is silent apart from the INFO "Edit refused" line.
            return Err(GremlinError::Gremlin(crate::error::ErrorText::unlogged(
                EDIT_REFUSED_TEXT,
            )));
        }
        Ok(())
    }

    /// Adds a top-level mode.
    pub fn add_mode(&mut self, name: &str) -> Result<()> {
        self.refuse_while_running()?;
        self.note_edit();
        if clean_mode_name(name).is_empty() {
            return Err(error("A mode needs a name."));
        }
        if self.name_taken(name, "") {
            return Err(error(format!(
                "Attempting to add an already existing mode '{name}'."
            )));
        }
        self.doc.modes.push(Mode {
            name: name.to_owned(),
            parent: None,
        });
        self.renamed.retain(|(old, _)| old != name);
        Ok(())
    }

    /// How many bindings deleting the mode would remove.
    pub fn bindings_in_mode(&self, name: &str) -> usize {
        self.inputs()
            .filter(|i| i.mode == name)
            .map(|i| i.bindings.len())
            .sum()
    }

    /// Deletes a mode: its children move to its parent, its inputs and the actions only
    /// they used go, a Startup Mode naming it becomes Last Active.
    pub fn delete_mode(&mut self, name: &str) -> Result<DeletedMode> {
        self.refuse_while_running()?;
        self.note_edit();
        if !self.mode_exists(name) {
            return Err(error(format!(
                "Attempting to delete a non-existent mode '{name}'."
            )));
        }
        if self.modes().len() <= 1 {
            return Err(error("A profile needs at least one mode."));
        }
        let parent = self.parent_of(name).map(str::to_owned);
        let children: Vec<String> = self
            .modes()
            .iter()
            .filter(|m| m.parent.as_deref() == Some(name))
            .map(|m| m.name.clone())
            .collect();
        let keys: Vec<InputKey> = self
            .inputs()
            .filter(|i| i.mode == name)
            .map(InputKey::of)
            .collect();
        let memo = DeletedMode {
            name: name.to_owned(),
            parent: parent.clone().unwrap_or_default(),
            children: children.clone(),
            startup: self.settings.startup_mode == name,
            inputs: keys
                .iter()
                .filter_map(|k| self.input_snapshot(k).map(|s| (k.clone(), s)))
                .collect(),
        };
        self.doc.modes.retain(|m| m.name != name);
        for child in &children {
            self.move_to_end(child, parent.clone());
        }
        self.reorder_modes();
        let devices: Vec<String> = self.groups.iter().map(|(d, _)| d.clone()).collect();
        for device in devices {
            let doomed: Vec<InputKey> = keys
                .iter()
                .filter(|k| k.device_id == device)
                .cloned()
                .collect();
            self.drop_inputs(&device, &doomed);
        }
        if self.settings.startup_mode == name {
            self.settings.startup_mode = LAST_ACTIVE.to_owned();
        }
        self.sync();
        Ok(memo)
    }

    /// Puts back a mode [`delete_mode`](Self::delete_mode) removed: under its parent, its
    /// children still where the delete moved them, its bindings and the Startup Mode. All
    /// or nothing.
    pub fn restore_mode(&mut self, memo: &DeletedMode) -> Result<()> {
        self.refuse_while_running()?;
        self.note_edit();
        let name = &memo.name;
        if self.name_taken(name, "") {
            return Err(error(format!(
                "The mode '{name}' can't be put back: a mode with that name is in the profile \
                 now."
            )));
        }
        for (key, snapshot) in &memo.inputs {
            super::check_snapshot(snapshot)?;
            let _ = key;
        }
        self.add_mode(name)?;
        if !memo.parent.is_empty() && self.mode_exists(&memo.parent) {
            self.set_parent(name, Some(&memo.parent))?;
        }
        for child in &memo.children {
            if !self.mode_exists(child) {
                continue;
            }
            if self.find_mode(child)? == memo.parent {
                self.set_parent(child, Some(name))?;
            }
        }
        for (key, snapshot) in &memo.inputs {
            let key = InputKey {
                mode: name.clone(),
                ..key.clone()
            };
            self.put_input(&key, Some(snapshot), false)?;
        }
        if memo.startup && self.settings.startup_mode == LAST_ACTIVE {
            self.settings.startup_mode = name.clone();
        }
        self.sync();
        Ok(())
    }

    /// Renames a mode: its inputs, Change Mode targets, script mode settings and the
    /// Startup Mode follow.
    pub fn rename_mode(&mut self, old: &str, new: &str) -> Result<()> {
        self.refuse_while_running()?;
        self.note_edit();
        if old == new {
            return Ok(());
        }
        if !self.mode_exists(old) {
            return Err(error(format!(
                "Attempting to rename non-existent mode '{old}'"
            )));
        }
        if clean_mode_name(new).is_empty() {
            return Err(error("A mode needs a name."));
        }
        if self.name_taken(new, old) {
            return Err(error(format!(
                "Unable to rename '{old}' to '{new}' as a mode with that name already exists"
            )));
        }
        for mode in &mut self.doc.modes {
            if mode.name == old {
                mode.name = new.to_owned();
            }
            if mode.parent.as_deref() == Some(old) {
                mode.parent = Some(new.to_owned());
            }
        }
        for (_, items) in &mut self.groups {
            for input in items.iter_mut().filter(|i| i.mode == old) {
                input.mode = new.to_owned();
            }
        }
        // In an open pane's copy too (its OK still goes through): Python
        // `keeping_drafts_current`.
        let current = self.drafts_current();
        for action in &mut self.doc.library {
            actions::rename_target_modes(action, old, new);
        }
        self.keep_drafts_current(&current);
        for node in &mut self.doc.scripts.children {
            let Node::Element(script) = node else {
                continue;
            };
            for inner in &mut script.children {
                if let Node::Element(variable) = inner {
                    if variable.tag == "variable" && variable.attribute("type") == Some("mode") {
                        actions::rename_named_value(variable, "value", old, new);
                    }
                }
            }
        }
        if self.settings.startup_mode == old {
            self.settings.startup_mode = new.to_owned();
        }
        // Every earlier name of this mode now leads to the newest; the name it had is its own
        // again only if a mode of that name is made.
        for (_, now) in &mut self.renamed {
            if now == old {
                new.clone_into(now);
            }
        }
        self.renamed.retain(|(was, now)| was != now);
        self.renamed.retain(|(was, _)| was != old);
        self.renamed.push((old.to_owned(), new.to_owned()));
        self.renamed.retain(|(was, now)| was != now);
        self.sync();
        Ok(())
    }

    /// Sets a mode's parent (None or "": top level); refused when it would make a loop.
    pub fn set_parent(&mut self, name: &str, parent: Option<&str>) -> Result<()> {
        self.refuse_while_running()?;
        self.note_edit();
        self.find_mode(name)?;
        let parent = parent.filter(|p| !p.is_empty());
        if let Some(p) = parent {
            self.find_mode(p)?;
            if p == name || self.is_descendant(name, p) {
                return Err(error(format!(
                    "Mode '{p}' can't be the parent of '{name}': it would cause a cycle"
                )));
            }
        }
        self.move_to_end(name, parent.map(str::to_owned));
        self.reorder_modes();
        Ok(())
    }
}
