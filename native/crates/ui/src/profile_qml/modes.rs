// SPDX-License-Identifier: GPL-3.0-only

//! The mode lists (`ModeListModel`) and Manage Modes (`ModeHierarchyModel`), and the one
//! path every mode rename, delete and undo of a delete takes (`rename_mode`,
//! `delete_mode` (Python `gremlin/mode_delete.py`), `undo_delete_mode`), from
//! `gremlin/ui/profile.py`. Undo Delete Mode's list (`_deleted_modes`, 04 S46a) is kept
//! per open profile: entries of another profile are dropped when it is read (GL-027).

use std::sync::Mutex;

use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::{modes::clean_mode_name, DeletedMode, ProfileModel};
use gremlin_core::pytext::casefold;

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

/// The rows of the open profile's modes, sorted as a person reads them: capitals don't sort
/// first (`sorted(names, key=lambda n: (n.casefold(), n))`).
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
    rows.sort_by(|a, b| (casefold(&a.name), &a.name).cmp(&(casefold(&b.name), &b.name)));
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

/// The Undo Delete Mode list: (profile id, memo), newest last.
static DELETED: Mutex<Vec<(u64, DeletedMode)>> = Mutex::new(Vec::new());

fn open_id(port: &dyn ProfilePort) -> Option<u64> {
    with_open(port, |m| m.id())
}

/// `_undoable_deletes()`: the open profile's undoable deletes; the others are dropped.
pub fn undoable_deletes(port: &dyn ProfilePort) -> Vec<DeletedMode> {
    let id = open_id(port);
    let mut list = DELETED.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|(p, _)| Some(*p) == id);
    list.iter().map(|(_, memo)| memo.clone()).collect()
}

/// `_rename_in_deletes`: a deleted mode's parent or moved child renamed since is found by
/// its new name (04 S46a).
fn rename_in_deletes(port: &dyn ProfilePort, old: &str, new: &str) {
    undoable_deletes(port);
    let mut list = DELETED.lock().unwrap_or_else(|e| e.into_inner());
    for (_, memo) in list.iter_mut() {
        if memo.parent == old {
            memo.parent = new.to_owned();
        }
        for child in &mut memo.children {
            if child == old {
                *child = new.to_owned();
            }
        }
    }
}

/// Forgets every undoable delete (tests; a new program).
pub fn clear_deletes() {
    DELETED.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// `rename_mode(old, new)`: renames a mode of the open profile everywhere it is named: the
/// profile, the running mode stack, the main window and the pages (`modeRenamed`).
pub fn rename_mode(port: &dyn ProfilePort, old: &str, new: &str) -> Result<Vec<Out>, SlotError> {
    let Some(result) = with_open(port, |m| m.rename_mode(old, new)) else {
        return Ok(Vec::new());
    };
    result.map_err(|e| SlotError::gremlin(&e))?;
    rename_in_deletes(port, old, new);
    port.rename_running_mode(old, new);
    port.follow_editor(old, new);
    Ok(vec![
        Out::Notice(Notice::ModeRenamed {
            old: old.to_owned(),
            new: new.to_owned(),
        }),
        Out::Notice(Notice::Plain(Topic::ModesChanged)),
    ])
}

/// `mode_delete.delete_mode(name)`: deletes a mode of the open profile everywhere: the
/// profile, the running mode stack, the main window (moves to the first mode) and the pages
/// (`modeDeleted`). Returns what [`undo_delete_mode`] needs (None without a profile).
pub fn delete_mode(
    port: &dyn ProfilePort,
    name: &str,
) -> Result<(Option<DeletedMode>, Vec<Out>), SlotError> {
    let Some(result) = with_open(port, |m| {
        m.delete_mode(name).map(|memo| (memo, m.first_mode()))
    }) else {
        return Ok((None, Vec::new()));
    };
    let (memo, first) = result.map_err(|e| SlotError::gremlin(&e))?;
    port.drop_running_mode(name);
    port.follow_editor(name, &first);
    Ok((
        Some(memo),
        vec![
            Out::Notice(Notice::ModeDeleted(name.to_owned())),
            Out::Notice(Notice::Plain(Topic::ModesChanged)),
        ],
    ))
}

/// `undo_delete_mode(memo)`: puts a deleted mode of the open profile back, with its
/// bindings (GL-027, 04 Q6); fails when it can't (a mode with that name was added since).
pub fn undo_delete_mode(port: &dyn ProfilePort, memo: &DeletedMode) -> Result<Vec<Out>, SlotError> {
    let Some(result) = with_open(port, |m| m.restore_mode(memo)) else {
        return Ok(Vec::new());
    };
    result.map_err(|e| SlotError::gremlin(&e))?;
    Ok(vec![
        Out::Notice(Notice::Plain(Topic::ModesChanged)),
        Out::Notice(Notice::Plain(Topic::ReloadCurrentInputItem)),
    ])
}

const CHANGED: Out = Out::Signal("modesChanged");

/// While a Run goes the mode slots do nothing and say nothing (04 S49,
/// D-04-NO-MODE-EDITS-RUNNING): the model refuses every edit at its one owner, and the window
/// greys the controls out; the program's existing log line is the only trace.
fn refused(port: &dyn ProfilePort) -> bool {
    let locked = with_open(port, |m| m.edits_locked()).unwrap_or(false);
    if locked {
        log::info!(target: "system", "{}", gremlin_core::profile_model::EDIT_REFUSED_TEXT);
    }
    locked
}

/// `ModeHierarchyModel`: Manage Modes and Change Mode's mode questions. Every answer reads
/// the open profile; without one every slot does nothing and answers empty (Python raised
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
        let added = with_open(port, |m| {
            if m.name_taken(&name, "") {
                Ok(false)
            } else {
                m.add_mode(&name).map(|()| true)
            }
        });
        match added {
            Some(Ok(true)) => Ok(vec![
                CHANGED,
                Out::Notice(Notice::Plain(Topic::ModesChanged)),
            ]),
            Some(Err(e)) => Err(SlotError::gremlin(&e)),
            _ => Ok(Vec::new()),
        }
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
        let mut outs = rename_mode(port, old, &new)?;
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
        let (memo, mut outs) = delete_mode(port, name)?;
        if let (Some(memo), Some(id)) = (memo, open_id(port)) {
            DELETED
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((id, memo));
        }
        outs.push(CHANGED);
        Ok(outs)
    }

    /// `canUndoDelete`.
    pub fn can_undo_delete(&self, port: &dyn ProfilePort) -> bool {
        !undoable_deletes(port).is_empty()
    }

    /// `undoDeleteName`: the mode Undo Delete brings back ("" when none).
    pub fn undo_delete_name(&self, port: &dyn ProfilePort) -> String {
        undoable_deletes(port)
            .last()
            .map(|m| m.name.clone())
            .unwrap_or_default()
    }

    /// `undoDelete()`: brings back the mode deleted last, with its bindings; answers why it
    /// couldn't ("" when it did). A failure is logged and shown as a notification.
    pub fn undo_delete(&self, port: &dyn ProfilePort) -> (String, Vec<Out>) {
        if refused(port) {
            return (String::new(), Vec::new());
        }
        let deletes = undoable_deletes(port);
        let Some(memo) = deletes.last().cloned() else {
            return (String::new(), Vec::new());
        };
        let (answer, mut outs) = match undo_delete_mode(port, &memo) {
            Ok(outs) => (String::new(), outs),
            Err(e) => {
                log::warn!(target: "system", "Undo Delete Mode: {}", e.text);
                (
                    e.text.clone(),
                    vec![Out::Notice(Notice::ShowNotification {
                        title: "Undo Delete Mode".to_owned(),
                        text: e.text,
                    })],
                )
            }
        };
        // `finally`: the memo goes either way (`e[1] is not memo`; after the prune every
        // entry is the open profile's, and the memo was the newest).
        {
            let mut list = DELETED.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(at) = list.iter().rposition(|(_, m)| *m == memo) {
                list.remove(at);
            }
        }
        outs.push(CHANGED);
        (answer, outs)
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
        let changed = with_open(port, |m| {
            let current = m.find_mode(mode)?;
            if parent == current {
                return Ok(false);
            }
            m.set_parent(mode, Some(parent)).map(|()| true)
        });
        match changed {
            Some(Ok(true)) => Ok(vec![
                CHANGED,
                Out::Notice(Notice::Plain(Topic::ModesChanged)),
            ]),
            Some(Err(e)) => Err(SlotError::gremlin(&e)),
            _ => Ok(Vec::new()),
        }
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
