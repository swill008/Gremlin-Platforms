// SPDX-License-Identifier: GPL-3.0-only

//! The mode lists (`ModeListModel`) and Manage Modes (`ModeHierarchyModel`), and the one path
//! every edit of the modes there takes, from the old profile code: one step of the open
//! profile's Undo and Redo (`ProfileModel::edit_modes`, 04 S46a), then the rest of the
//! program is told ([`announce`]).

use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::modes::{clean_mode_name, list_order};
use gremlin_core::profile_model::{ModeChange, ModeEdit, ProfileModel};

use super::{with_open, Out, ProfilePort, SlotError};

/// One row of a mode list (roles `name`, `parentName`, `depth`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeRow {
    pub name: String,
    /// "" for a mode at the top.
    pub parent_name: String,
    /// 1 for a mode at the top (the hidden root is depth 0).
    pub depth: i32,
}

/// The rows of the open profile's modes, in the order of every mode list.
fn mode_rows(model: &ProfileModel) -> Vec<ModeRow> {
    let modes = model.mode_list();
    let parent_of = |name: &str| -> Option<String> {
        modes
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| m.parent.clone())
    };
    let mut rows: Vec<ModeRow> = modes
        .iter()
        .map(|m| {
            let mut depth = 1;
            let mut current = m.parent.clone();
            // Bounded by the mode count: the tree has no loops (set_parent refuses them).
            while let Some(p) = current {
                depth += 1;
                if depth > modes.len() as i32 + 1 {
                    break;
                }
                current = parent_of(&p);
            }
            ModeRow {
                name: m.name.clone(),
                parent_name: m.parent.clone().unwrap_or_default(),
                depth,
            }
        })
        .collect();
    rows.sort_by(|a, b| list_order(&a.name, &b.name));
    rows.dedup_by(|a, b| a.name == b.name);
    rows
}

/// `ModeListModel`: every mode of the open profile; made again on `profileChanged` and
/// `modesChanged`.
#[derive(Debug, Default)]
pub struct ModeList {
    rows: Vec<ModeRow>,
}

impl ModeList {
    pub fn new(port: &dyn ProfilePort) -> Self {
        Self {
            rows: with_open(port, |m| mode_rows(m)).unwrap_or_default(),
        }
    }

    /// `_reset` (on `profileChanged` and `modesChanged`).
    pub fn reset(&mut self, port: &dyn ProfilePort) -> Vec<Out> {
        self.rows = with_open(port, |m| mode_rows(m)).unwrap_or_default();
        vec![Out::Reset]
    }

    pub fn rows(&self) -> &[ModeRow] {
        &self.rows
    }
}

/// What a change of the modes means for the rest of the program: a rename and a delete reach
/// the stored last mode, the main window and the pages, whose Undo steps follow a renamed
/// mode and go with a deleted one (04 S44, S46), whether it was made, undone or redone.
fn announce(port: &dyn ProfilePort, change: ModeChange) -> Vec<Out> {
    let modes_changed = Out::Notice(Notice::Plain(Topic::ModesChanged));
    match change {
        ModeChange::Added | ModeChange::Moved => vec![modes_changed],
        ModeChange::Renamed { old, new } => {
            port.rename_running_mode(&old, &new);
            port.follow_editor(&old, &new);
            vec![Out::Notice(Notice::ModeRenamed { old, new }), modes_changed]
        }
        ModeChange::Deleted { name } => {
            port.drop_running_mode(&name);
            let first = with_open(port, |m| m.first_mode()).unwrap_or_default();
            port.follow_editor(&name, &first);
            vec![Out::Notice(Notice::ModeDeleted(name)), modes_changed]
        }
        ModeChange::Restored => vec![
            modes_changed,
            Out::Notice(Notice::Plain(Topic::ReloadCurrentInputItem)),
        ],
    }
}

/// One edit made in Manage Modes, as one Undo step.
fn edit(port: &dyn ProfilePort, edit: &ModeEdit) -> Result<Vec<Out>, SlotError> {
    match with_open(port, |m| m.edit_modes(edit)) {
        Some(Ok(change)) => Ok(announce(port, change)),
        Some(Err(e)) => Err(SlotError::gremlin(&e)),
        None => Ok(Vec::new()),
    }
}

const CHANGED: Out = Out::Signal("modesChanged");

/// While a Run goes the mode slots do nothing and say nothing (04 S49,
/// D-04-NO-PROFILE-EDITS-RUNNING): the model refuses every edit at its one owner, and the window
/// greys the controls out; the program's existing log line is the only trace.
fn refused(port: &dyn ProfilePort) -> bool {
    with_open(port, |m| m.refuse_edit()).unwrap_or(false)
}

/// `ModeHierarchyModel`: Manage Modes and Change Mode's mode questions. Every answer reads
/// the open profile; without one every slot does nothing and answers empty (the old program raised
/// `AttributeError` on `None.modes`; only tests and tools have no profile).
#[derive(Debug, Default)]
pub struct ModeHierarchy;

impl ModeHierarchy {
    /// `_on_profile_changed`.
    pub fn on_profile_changed(&self) -> Vec<Out> {
        vec![CHANGED]
    }

    /// `nameTaken(name, ignore)`: blank, or another mode's name ignoring capitals and
    /// spacing (`ModeHierarchy.name_taken`).
    pub fn name_taken(&self, port: &dyn ProfilePort, name: &str, ignore: &str) -> bool {
        with_open(port, |m| m.name_taken(name, ignore)).unwrap_or(false)
    }

    /// `newMode(name)`.
    pub fn new_mode(&self, port: &dyn ProfilePort, name: &str) -> Result<Vec<Out>, SlotError> {
        if refused(port) {
            return Ok(Vec::new());
        }
        let name = clean_mode_name(name);
        if with_open(port, |m| m.name_taken(&name, "")).unwrap_or(true) {
            return Ok(Vec::new());
        }
        let mut outs = vec![CHANGED];
        outs.extend(edit(port, &ModeEdit::Add { name })?);
        Ok(outs)
    }

    /// `renameMode(old, new)`.
    pub fn rename_mode(
        &self,
        port: &dyn ProfilePort,
        old: &str,
        new: &str,
    ) -> Result<Vec<Out>, SlotError> {
        if refused(port) {
            return Ok(Vec::new());
        }
        let new = clean_mode_name(new);
        if old == new || with_open(port, |m| m.name_taken(&new, old)).unwrap_or(true) {
            return Ok(Vec::new());
        }
        let old = old.to_owned();
        let mut outs = edit(port, &ModeEdit::Rename { old, new })?;
        outs.push(CHANGED);
        Ok(outs)
    }

    /// `bindingCount(name)`.
    pub fn binding_count(&self, port: &dyn ProfilePort, name: &str) -> i32 {
        with_open(port, |m| {
            i32::try_from(m.bindings_in_mode(name)).unwrap_or(i32::MAX)
        })
        .unwrap_or(0)
    }

    /// `deleteMode(name)`: a profile keeps at least one mode (the window disables Delete).
    pub fn delete_mode(&self, port: &dyn ProfilePort, name: &str) -> Result<Vec<Out>, SlotError> {
        if refused(port) {
            return Ok(Vec::new());
        }
        let Some(count) = with_open(port, |m| m.mode_names().len()) else {
            return Ok(Vec::new());
        };
        if count <= 1 {
            return Ok(Vec::new());
        }
        let name = name.to_owned();
        let mut outs = edit(port, &ModeEdit::Delete { name, led_to: None })?;
        outs.push(CHANGED);
        Ok(outs)
    }

    /// `undoTip`: "" when there is nothing to undo.
    pub fn undo_tip(&self, port: &dyn ProfilePort) -> String {
        with_open(port, |m| m.mode_undo_label().map(|l| format!("Undo {l}")))
            .flatten()
            .unwrap_or_default()
    }

    /// `redoTip`: "" when there is nothing to redo.
    pub fn redo_tip(&self, port: &dyn ProfilePort) -> String {
        with_open(port, |m| m.mode_redo_label().map(|l| format!("Redo {l}")))
            .flatten()
            .unwrap_or_default()
    }

    /// `lastChange`.
    pub fn last_change(&self, port: &dyn ProfilePort) -> String {
        with_open(port, |m| {
            m.mode_undo_label().map(|l| format!("Last change: {l}"))
        })
        .flatten()
        .unwrap_or_default()
    }

    /// `undone`: the step an Undo just took back, until the next change.
    pub fn undone(&self, port: &dyn ProfilePort) -> String {
        with_open(port, |m| {
            m.mode_redo_label()
                .filter(|_| m.mode_just_undid())
                .map(|l| format!("Undone: {l}"))
        })
        .flatten()
        .unwrap_or_default()
    }

    /// `undo()`: takes back the newest step of Manage Modes.
    pub fn undo(&self, port: &dyn ProfilePort) -> Vec<Out> {
        self.replay(port, true)
    }

    /// `redo()`: plays the step undone last again.
    pub fn redo(&self, port: &dyn ProfilePort) -> Vec<Out> {
        self.replay(port, false)
    }

    /// A step that can't be played is dropped, logged and shown as a notification.
    fn replay(&self, port: &dyn ProfilePort, back: bool) -> Vec<Out> {
        let played = with_open(port, |m| if back { m.undo_modes() } else { m.redo_modes() });
        let Some((label, result)) = played.flatten() else {
            return Vec::new();
        };
        let mut outs = match result {
            Ok(change) => announce(port, change),
            Err(e) => {
                let title = if back { "Undo" } else { "Redo" };
                log::warn!(target: "system", "{title} {label}: {e}");
                vec![Out::Notice(Notice::ShowNotification {
                    title: title.to_owned(),
                    text: e.to_string(),
                })]
            }
        };
        outs.push(CHANGED);
        outs
    }

    /// `setParent(mode, parent)`: "" puts the mode at the top.
    pub fn set_parent(
        &self,
        port: &dyn ProfilePort,
        mode: &str,
        parent: &str,
    ) -> Result<Vec<Out>, SlotError> {
        if refused(port) {
            return Ok(Vec::new());
        }
        match with_open(port, |m| m.find_mode(mode)) {
            None => return Ok(Vec::new()),
            Some(Err(e)) => return Err(SlotError::gremlin(&e)),
            Some(Ok(current)) if current == parent => return Ok(Vec::new()),
            Some(Ok(_)) => {}
        }
        let (mode, parent) = (mode.to_owned(), parent.to_owned());
        let mut outs = vec![CHANGED];
        outs.extend(edit(
            port,
            &ModeEdit::Parent {
                mode,
                parent,
                order: None,
            },
        )?);
        Ok(outs)
    }

    /// `validParents(name)`: "" (the top) first, then the modes it may move under.
    pub fn valid_parents(
        &self,
        port: &dyn ProfilePort,
        name: &str,
    ) -> Result<Vec<String>, SlotError> {
        match with_open(port, |m| m.valid_parents(name)) {
            Some(Ok(names)) => Ok(std::iter::once(String::new()).chain(names).collect()),
            Some(Err(e)) => Err(SlotError::gremlin(&e)),
            None => Ok(Vec::new()),
        }
    }
}
