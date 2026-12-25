// SPDX-License-Identifier: GPL-3.0-only

//! Modes of the open profile. The document's mode list is kept
//! in the saved order: a pre-order walk of the tree, each parent's children in the
//! order they joined it.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::error::{GremlinError, Result};
use crate::profile_xml::{Element, Input, Mode, Node};

use crate::flow::xml::lane_of;

use super::undo_record::DeleteChanges;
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
    /// Every mode in saved order before the delete.
    pub order: Vec<String>,
    /// Every box the delete took out of the library (04 S46): the boxes of the mode's lane,
    /// what only they reach and the boxes of the mode's inputs, put back with the mode.
    pub boxes: Vec<Element>,
    /// The library's box ids before the delete: the order the boxes are put back in.
    pub library_order: Vec<String>,
    /// The boxes the delete changed (their mode tests named the mode, 16 S44), as (before,
    /// after), each pair one box by its id: the mode is put back in the test with the mode.
    pub tests: Vec<(Element, Element)>,
    /// The place of the mode lane's inherited chip (D-16-MOVE-ANY), put back with the mode.
    pub lane_place: Option<crate::flow::Place>,
    /// The mode's free control boxes (D-16-FREE-CONTROL), put back with the mode.
    pub free_controls: Vec<crate::flow::FreeControl>,
}

/// What [`ProfileModel::undo_rename`] needs to put a rename back exactly: what named the new
/// name before any mode had it (a Change Mode action whose target was deleted) keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct RenamedMode {
    pub old: String,
    pub new: String,
    startup: bool,
    /// The actions and scripts that named `new`, as (before, after) the rename.
    actions: Vec<(Element, Element)>,
    scripts: Vec<(Element, Element)>,
    /// The earlier names ([`ProfileModel::mode_now_called`]) that were, or led to, `new`.
    earlier: Vec<(String, String)>,
}

/// One edit of Manage Modes; playing it gives the edit that takes it back.
#[derive(Debug, Clone, PartialEq)]
pub enum ModeEdit {
    Add {
        name: String,
    },
    Rename {
        old: String,
        new: String,
    },
    RenameBack(RenamedMode),
    /// "" puts the mode at the top; `order`: the saved order to put back with it.
    Parent {
        mode: String,
        parent: String,
        order: Option<Vec<String>>,
    },
    /// `led_to`: where the name led before the mode was added
    /// ([`ProfileModel::mode_now_called`]), for an added mode taken away again.
    Delete {
        name: String,
        led_to: Option<String>,
    },
    Restore(DeletedMode),
}

impl ModeEdit {
    /// The step's name beside Undo and Redo.
    fn label(&self) -> String {
        match self {
            Self::Add { name } => format!("Add mode {name}"),
            Self::Restore(memo) => format!("Add mode {}", memo.name),
            Self::Rename { old, new } => format!("Rename mode {old} to {new}"),
            Self::RenameBack(memo) => format!("Rename mode {} to {}", memo.new, memo.old),
            Self::Parent { mode, parent, .. } => {
                let parent = if parent.is_empty() {
                    "(none)"
                } else {
                    parent.as_str()
                };
                format!("Set {mode} to inherit from {parent}")
            }
            Self::Delete { name, .. } => format!("Delete mode {name}"),
        }
    }
}

/// What a played [`ModeEdit`] did, for the rest of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeChange {
    Added,
    Renamed { old: String, new: String },
    Moved,
    Deleted { name: String },
    Restored,
}

#[derive(Debug)]
struct ModeStep {
    label: String,
    /// What playing the step does now: the way back in Undo, the way forward in Redo.
    edit: ModeEdit,
}

/// The Undo and Redo steps of Manage Modes (04 S46a), newest last. They are the profile's
/// own, so they go with it. Every rename of a mode is a step, so the names in an older step
/// are right again once the steps after it are undone.
#[derive(Debug, Default)]
pub(super) struct ModeSteps {
    undo: Vec<ModeStep>,
    redo: Vec<ModeStep>,
    just_undid: bool,
}

/// The order of every mode list: by name, capitals not first.
pub fn list_order(a: &str, b: &str) -> Ordering {
    fold(a).cmp(&fold(b)).then_with(|| a.cmp(b))
}

/// A box with the mode renamed wherever it names it: a Change Mode target, a Condition's mode
/// test, its lane (04 S44, 16 S44). True when it named `old`. The whole-box rename of copies kept
/// outside the library (the Undo list's steps, the control API's journal);
/// [`actions::rename_mode_in_box`] is the mode tests and lane only.
pub fn rename_mode_in_whole_box(element: &mut Element, old: &str, new: &str) -> bool {
    let target = actions::rename_target_modes(element, old, new);
    actions::rename_mode_in_box(element, old, new) | target
}

/// Renames the mode in a script's mode settings.
fn rename_in_script(script: &mut Element, old: &str, new: &str) -> bool {
    let mut changed = false;
    for inner in &mut script.children {
        if let Node::Element(variable) = inner {
            if variable.tag == "variable" && variable.attribute("type") == Some("mode") {
                changed |= actions::rename_named_value(variable, "value", old, new);
            }
        }
    }
    changed
}

/// A mode name as it is compared: spacing collapsed, ends trimmed.
pub fn clean_mode_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn error(text: impl Into<String>) -> GremlinError {
    GremlinError::gremlin(text)
}

/// Case-folds text for sorting (`core::pytext`).
fn fold(text: &str) -> String {
    crate::pytext::casefold(text)
}

/// True when two mode names are one mode name, ignoring capitals and spacing (04 S40, Q21):
/// the rule [`ProfileModel::name_taken`] compares with.
pub(crate) fn same_mode_name(a: &str, b: &str) -> bool {
    fold(&clean_mode_name(a)) == fold(&clean_mode_name(b))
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

    fn saved_order(&self) -> Vec<String> {
        self.modes().iter().map(|m| m.name.clone()).collect()
    }

    /// Puts the modes back in a saved order; one it doesn't name goes last under its parent.
    fn put_in_order(&mut self, order: &[String]) {
        self.doc.modes.sort_by_key(|m| {
            order
                .iter()
                .position(|n| *n == m.name)
                .unwrap_or(usize::MAX)
        });
        self.reorder_modes();
    }

    /// The modes in saved order with their parents.
    pub fn mode_list(&self) -> &[Mode] {
        self.modes()
    }

    /// All mode names, in the order of every mode list ([`list_order`]).
    pub fn mode_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.modes().iter().map(|m| m.name.clone()).collect();
        names.sort_by(|a, b| list_order(a, b));
        names
    }

    pub fn mode_exists(&self, name: &str) -> bool {
        self.modes().iter().any(|m| m.name == name)
    }

    /// The name a mode that was called `name` has now (04 S44: what names a mode follows its
    /// rename); `name` itself when it was never renamed.
    pub fn mode_now_called(&self, name: &str) -> String {
        self.led_to(name).unwrap_or_else(|| name.to_owned())
    }

    fn led_to(&self, name: &str) -> Option<String> {
        self.renamed
            .iter()
            .find(|(old, _)| old == name)
            .map(|(_, new)| new.clone())
    }

    fn lead_to(&mut self, name: &str, now: Option<String>) {
        if let Some(now) = now {
            self.renamed.retain(|(old, _)| old != name);
            self.renamed.push((name.to_owned(), now));
        }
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
            .min_by(|a, b| list_order(a, b))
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
        out.sort_by(|a, b| list_order(a, b));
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
            .any(|m| m.name != ignore && same_mode_name(&m.name, &text))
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

    /// Deletes a mode: its children move to its parent, its inputs and the boxes only they
    /// reach go with the boxes of its lane, it leaves the Conditions' mode tests, and the Undo
    /// steps that name it go (04 S46); a Startup Mode naming it becomes Last Active.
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
        let mut memo = DeletedMode {
            name: name.to_owned(),
            parent: parent.clone().unwrap_or_default(),
            children: children.clone(),
            startup: self.settings.startup_mode == name,
            inputs: keys
                .iter()
                .filter_map(|k| self.input_snapshot(k).map(|s| (k.clone(), s)))
                .collect(),
            order: self.saved_order(),
            boxes: Vec::new(),
            library_order: Vec::new(),
            tests: Vec::new(),
            lane_place: self.doc.lane_places.get(name).copied(),
            free_controls: self
                .doc
                .free_controls
                .iter()
                .filter(|f| f.mode == name)
                .cloned()
                .collect(),
        };
        let library_before = self.doc.library.clone();
        let inputs_before: Vec<Input> = self.groups.iter().flat_map(|(_, i)| i.clone()).collect();
        self.forget_mode_in_mode_tests(name);
        self.doc.modes.retain(|m| m.name != name);
        self.doc.lane_places.remove(name);
        self.doc.free_controls.retain(|f| f.mode != name);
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
        // The boxes of the mode's lane that no start of its inputs took along (04 S46).
        self.doc
            .library
            .retain(|a| !lane_of(a).is_some_and(|lane| lane.mode == name));
        let inputs_after: Vec<Input> = self.groups.iter().flat_map(|(_, i)| i.clone()).collect();
        let changed = DeleteChanges::between(
            &library_before,
            &inputs_before,
            &self.doc.library,
            &inputs_after,
        );
        self.forget_mode_steps(name, &changed);
        if self.settings.startup_mode == name {
            self.settings.startup_mode = LAST_ACTIVE.to_owned();
        }
        self.sync();
        // What the delete did to the library, box by box and by id, never by place (04 S46):
        // the boxes it took out and the boxes whose mode tests it changed.
        let now: HashMap<&str, &Element> = self
            .doc
            .library
            .iter()
            .filter_map(|a| Some((a.attribute("id")?, a)))
            .collect();
        for before in library_before {
            let Some(id) = before.attribute("id").map(str::to_owned) else {
                continue;
            };
            match now.get(id.as_str()) {
                None => memo.boxes.push(before),
                Some(&after) if *after != before => memo.tests.push((before, after.clone())),
                Some(_) => {}
            }
            memo.library_order.push(id);
        }
        Ok(memo)
    }

    /// Puts back a mode [`delete_mode`](Self::delete_mode) removed: in its place under its
    /// parent, its children still where the delete moved them, its bindings, every box the
    /// delete took out (in its old place), its mode tests and the Startup Mode. All or nothing.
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
        self.put_in_order(&memo.order);
        for (key, snapshot) in &memo.inputs {
            let key = InputKey {
                mode: name.clone(),
                ..key.clone()
            };
            self.put_input(&key, Some(snapshot), false)?;
        }
        // Each changed box by its id, when it is still as the delete left it.
        for (before, after) in &memo.tests {
            let id = before.attribute("id");
            if let Some(slot) = self
                .doc
                .library
                .iter_mut()
                .find(|a| a.attribute("id") == id && **a == *after)
            {
                *slot = before.clone();
            }
        }
        // Every box the delete took out, each in its old place; boxes added since stay after.
        self.put_back(&memo.boxes, &memo.library_order);
        if let Some(place) = memo.lane_place {
            self.doc.lane_places.insert(name.clone(), place);
        }
        self.doc
            .free_controls
            .extend(memo.free_controls.iter().cloned());
        if memo.startup && self.settings.startup_mode == LAST_ACTIVE {
            self.settings.startup_mode = name.clone();
        }
        self.sync();
        Ok(())
    }

    /// Renames a mode: its inputs, Change Mode targets, script mode settings and the
    /// Startup Mode follow. Returns what [`undo_rename`](Self::undo_rename) needs.
    pub fn rename_mode(&mut self, old: &str, new: &str) -> Result<RenamedMode> {
        self.refuse_while_running()?;
        self.note_edit();
        let mut memo = RenamedMode {
            old: old.to_owned(),
            new: new.to_owned(),
            startup: self.settings.startup_mode == new,
            actions: Vec::new(),
            scripts: Vec::new(),
            earlier: self
                .renamed
                .iter()
                .filter(|(was, now)| was == new || now == new)
                .cloned()
                .collect(),
        };
        if old == new {
            return Ok(memo);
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
        // An open settings dialog follows the rename (04 S44): its OK still goes through.
        let current = self.drafts_current();
        for mode in &mut self.doc.modes {
            if mode.name == old {
                mode.name = new.to_owned();
            }
            if mode.parent.as_deref() == Some(old) {
                mode.parent = Some(new.to_owned());
            }
        }
        if let Some(place) = self.doc.lane_places.remove(old) {
            self.doc.lane_places.insert(new.to_owned(), place);
        }
        for free in self.doc.free_controls.iter_mut().filter(|f| f.mode == old) {
            new.clone_into(&mut free.mode);
        }
        for (_, items) in &mut self.groups {
            for input in items.iter_mut().filter(|i| i.mode == old) {
                input.mode = new.to_owned();
            }
        }
        // Every box that names the mode follows it: Change Mode targets, mode tests and lanes
        // (04 S44, 16 S44), and so do the steps of the one Undo list (their boxes too) and the
        // settings open dialogs hold.
        let originals = self.doc.library.clone();
        self.rename_mode_in_mode_tests(old, new);
        for (action, before) in self.doc.library.iter_mut().zip(originals) {
            if action.attribute("type") != Some("change-mode") {
                continue;
            }
            actions::rename_target_modes(action, old, new);
            if actions::rename_target_modes(&mut before.clone(), new, old) {
                memo.actions.push((before, action.clone()));
            }
        }
        let (from, to) = (old.to_owned(), new.to_owned());
        let rename_box = move |element: &mut Element| {
            rename_mode_in_whole_box(element, &from, &to);
        };
        self.rename_mode_in_binding_steps(old, new, &rename_box);
        self.rename_mode_in_box_drafts(&rename_box);
        for node in &mut self.doc.scripts.children {
            let Node::Element(script) = node else {
                continue;
            };
            let before = script.clone();
            rename_in_script(script, old, new);
            if rename_in_script(&mut before.clone(), new, old) {
                memo.scripts.push((before, script.clone()));
            }
        }
        if self.settings.startup_mode == old {
            self.settings.startup_mode = new.to_owned();
        }
        // The central boxes of its lane follow it (16 S70).
        crate::flow_layout::joined::rename_joined_mode(&mut self.doc, old, new);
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
        self.keep_drafts_current(&current);
        Ok(memo)
    }

    /// Takes a rename back: everything that names the mode follows, edits made since
    /// included; what named the new name before the rename, and wasn't edited since, is put
    /// back as it was.
    pub fn undo_rename(&mut self, memo: &RenamedMode) -> Result<()> {
        let current = self.drafts_current();
        // A rename keeps the places in both lists.
        let mut library = Vec::new();
        for (at, action) in self.doc.library.iter().enumerate() {
            if let Some((before, _)) = memo.actions.iter().find(|(_, after)| after == action) {
                library.push((at, before.clone()));
            }
        }
        let mut scripts = Vec::new();
        for (at, node) in self.doc.scripts.children.iter().enumerate() {
            let Node::Element(script) = node else {
                continue;
            };
            if let Some((before, _)) = memo.scripts.iter().find(|(_, after)| after == script) {
                scripts.push((at, before.clone()));
            }
        }
        let startup_stays = memo.startup && self.settings.startup_mode == memo.new;
        self.rename_mode(&memo.new, &memo.old)?;
        // An open settings dialog follows what is put back as it follows the rename (04 S44).
        let shown = self.draft_boxes_shown();
        for (at, before) in library {
            self.doc.library[at] = before;
        }
        for (at, before) in scripts {
            self.doc.scripts.children[at] = Node::Element(before);
        }
        if startup_stays {
            self.settings.startup_mode.clone_from(&memo.new);
        }
        for (was, now) in &memo.earlier {
            self.lead_to(was, Some(now.clone()));
        }
        self.drafts_follow_boxes(&shown);
        self.sync();
        self.keep_drafts_current(&current);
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

    // ---- Undo and Redo of Manage Modes (04 S46a) -----------------------------------

    /// Plays one edit; returns what it did and the edit that takes it back.
    fn play_mode_edit(&mut self, edit: &ModeEdit) -> Result<(ModeChange, ModeEdit)> {
        match edit {
            ModeEdit::Add { name } => {
                let led_to = self.led_to(name);
                self.add_mode(name)?;
                let name = name.clone();
                Ok((ModeChange::Added, ModeEdit::Delete { name, led_to }))
            }
            ModeEdit::Restore(memo) => {
                let led_to = self.led_to(&memo.name);
                self.restore_mode(memo)?;
                let name = memo.name.clone();
                Ok((ModeChange::Restored, ModeEdit::Delete { name, led_to }))
            }
            ModeEdit::Delete { name, led_to } => {
                let memo = self.delete_mode(name)?;
                self.lead_to(name, led_to.clone());
                let name = name.clone();
                Ok((ModeChange::Deleted { name }, ModeEdit::Restore(memo)))
            }
            ModeEdit::Rename { old, new } => {
                let memo = self.rename_mode(old, new)?;
                let (old, new) = (old.clone(), new.clone());
                Ok((ModeChange::Renamed { old, new }, ModeEdit::RenameBack(memo)))
            }
            ModeEdit::RenameBack(memo) => {
                self.undo_rename(memo)?;
                let (old, new) = (memo.old.clone(), memo.new.clone());
                Ok((
                    ModeChange::Renamed {
                        old: new.clone(),
                        new: old.clone(),
                    },
                    ModeEdit::Rename { old, new },
                ))
            }
            ModeEdit::Parent {
                mode,
                parent,
                order,
            } => {
                let back = ModeEdit::Parent {
                    mode: mode.clone(),
                    parent: self.find_mode(mode)?,
                    order: Some(self.saved_order()),
                };
                self.set_parent(mode, Some(parent))?;
                if let Some(order) = order {
                    self.put_in_order(order);
                }
                Ok((ModeChange::Moved, back))
            }
        }
    }

    /// One edit of Manage Modes, as one Undo step; the Redo steps go.
    pub fn edit_modes(&mut self, edit: &ModeEdit) -> Result<ModeChange> {
        let label = edit.label();
        let (change, back) = self.play_mode_edit(edit)?;
        self.mode_steps.undo.push(ModeStep { label, edit: back });
        self.mode_steps.redo.clear();
        self.mode_steps.just_undid = false;
        Ok(change)
    }

    /// Undoes the newest step of Manage Modes: its label and what it did, or why it couldn't
    /// (a mode of that name came in with an import). None: no step, or a Run is going.
    pub fn undo_modes(&mut self) -> Option<(String, Result<ModeChange>)> {
        self.replay_modes(true)
    }

    /// Redoes the step undone last; as [`undo_modes`](Self::undo_modes).
    pub fn redo_modes(&mut self) -> Option<(String, Result<ModeChange>)> {
        self.replay_modes(false)
    }

    fn replay_modes(&mut self, back: bool) -> Option<(String, Result<ModeChange>)> {
        if self.refuse_edit() {
            return None;
        }
        let steps = &mut self.mode_steps;
        let from = if back {
            &mut steps.undo
        } else {
            &mut steps.redo
        };
        let ModeStep { label, edit } = from.pop()?;
        let played = self.play_mode_edit(&edit);
        let steps = &mut self.mode_steps;
        let (from, to) = if back {
            (&mut steps.undo, &mut steps.redo)
        } else {
            (&mut steps.redo, &mut steps.undo)
        };
        let result = match played {
            Ok((change, edit)) => {
                to.push(ModeStep {
                    label: label.clone(),
                    edit,
                });
                steps.just_undid = back;
                Ok(change)
            }
            Err(e) => {
                // The step is dropped. The ones behind a rename that stays name the mode by
                // its other name, so they go too.
                if matches!(edit, ModeEdit::Rename { .. } | ModeEdit::RenameBack(_)) {
                    from.clear();
                }
                Err(e)
            }
        };
        Some((label, result))
    }

    /// The label of the step Undo takes back.
    pub fn mode_undo_label(&self) -> Option<&str> {
        self.mode_steps.undo.last().map(|s| s.label.as_str())
    }

    /// The label of the step Redo plays.
    pub fn mode_redo_label(&self) -> Option<&str> {
        self.mode_steps.redo.last().map(|s| s.label.as_str())
    }

    /// The newest change of Manage Modes was an Undo.
    pub fn mode_just_undid(&self) -> bool {
        self.mode_steps.just_undid
    }
}
