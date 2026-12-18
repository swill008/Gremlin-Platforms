// SPDX-License-Identifier: GPL-3.0-only

//! J2-W1A: fixing a binding from Search or Health (01 S195, S197), the part both windows
//! share (`rust_install._SearchBackend` and `_HealthBackend` had the same code): the edits
//! `gremlin_core::binding_edit` makes on the open profile, and the Undo records they keep for
//! that profile.
//!
//! The open profile and the edit environment (what the profile's actions point at, the run
//! lock, names) belong to the app (group D, `profile_host.rs`): [`EditHost`] is that port. This
//! file holds the rules the Python backends held: which edits make one Undo step, how long
//! Undo lasts (until the profile is saved or closed), what is logged when an edit is refused,
//! and how a Search row becomes the edit's row.
//!
//! No lock of this file is held while the host runs: an edit announces `actionsChanged`, and
//! a notice handler may call back in.

use std::sync::{Arc, Mutex};

use gremlin_core::binding_edit::{
    self, EditEnv, EditError, InputId, RowRef, Target as EditTarget, Undo,
};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::references::IdKey;
use gremlin_core::search_index::SearchRow;
use gremlin_core::sync::lock;

use crate::py_value::py_str;
use crate::search_window::{input_type_name, EditFailure, UndoOutcome, REFUSED_GENERIC};

/// The open profile and its edit environment (`shared_state.current_profile`, `binding_edit`'s
/// view of the program). Implemented by the app.
pub trait EditHost: Send + Sync {
    /// Which profile is open: a number that changes when another is opened (Python compared
    /// the profile objects); `None` when none is open.
    fn profile_serial(&self) -> Option<u64>;
    /// Runs `f` with the open profile (`None`: there is none) and the environment. The host
    /// holds the profile for the call; it is the only way to reach it.
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>, &dyn EditEnv));
}

/// The row an edit finds its binding by (Python's `row_ref`).
pub fn row_ref(row: &SearchRow) -> RowRef {
    RowRef {
        device_guid: row.device_guid.clone(),
        mode: row.mode.clone(),
        inherited_from: row.inherited_from.clone(),
        input_type: input_type_name(row.input_type).and_then(|n| InputType::from_name(n).ok()),
        input_id: match &row.input_id {
            IdKey::Num(n) => InputId::Number(*n),
            IdKey::Key(scan, extended) => InputId::Key {
                scan: *scan,
                extended: *extended,
            },
            other => InputId::Other(other.to_string()),
        },
        binding_index: row.binding_index,
        path: row.path.clone(),
        action_tag: row.action_tag.clone(),
        target_keys: row.target_keys.iter().map(target_parts).collect(),
        source: row.source.clone(),
        action_name: row.action_name.clone(),
        input_label: row.input_label.clone(),
        custom_name: row.custom_name.clone(),
        file: row
            .unlinked
            .as_ref()
            .map(|u| u.path.clone())
            .unwrap_or_default(),
    }
}

/// A target tuple's parts as text (`EditEnv::targets` gives the same form).
fn target_parts(target: &gremlin_core::references::Target) -> EditTarget {
    match target.to_value() {
        serde_json::Value::Array(parts) => parts.iter().map(py_str).collect(),
        other => vec![py_str(&other)],
    }
}

#[derive(Default)]
struct State {
    /// One list of records per change, for the profile `profile` is.
    undo: Vec<Vec<Undo>>,
    profile: Option<u64>,
    /// The change being made.
    pending: Vec<Undo>,
}

/// The edits one window makes and their Undo steps. `label` ("Search", "Health") starts the
/// log lines.
pub struct Edits {
    host: Arc<dyn EditHost>,
    label: &'static str,
    state: Mutex<State>,
}

impl Edits {
    pub fn new(host: Arc<dyn EditHost>, label: &'static str) -> Self {
        Self {
            host,
            label,
            state: Mutex::new(State::default()),
        }
    }

    /// `binding_edit.describe(row)`: the Remove question and the Undo text.
    pub fn describe(&self, row: &RowRef) -> String {
        let mut text = String::new();
        self.host.with_profile(&mut |model, env| {
            text = binding_edit::describe(row, model.as_deref(), env);
        });
        text
    }

    /// `binding_edit.device_name(guid)`; `None` when it has nothing to say.
    pub fn device_name(&self, guid: &str) -> Option<String> {
        let mut name = String::new();
        self.host.with_profile(&mut |model, env| {
            name = binding_edit::device_name(guid, model.as_deref(), env);
        });
        Some(name).filter(|n| !n.is_empty())
    }

    /// The log line of a refused edit or undo: a warning "<label>: <why>" (the traceback
    /// Python added is the error's own text here).
    pub fn log_refused(&self, error: Option<&EditError>) {
        let text = match error {
            Some(error) if !error.0.is_empty() => error.0.as_str(),
            _ => REFUSED_GENERIC,
        };
        log::warn!(target: "system", "{}: {text}", self.label);
    }

    /// The failure the window shows: the reason of an `EditError` that has a text.
    fn failure(error: &EditError) -> EditFailure {
        Some(error.0.clone()).filter(|text| !text.is_empty())
    }

    /// An edit that could not find its row (a snapshot that moved on): refused, no reason of
    /// its own.
    pub fn row_gone(&self) -> EditFailure {
        self.log_refused(None);
        None
    }

    /// Does one edit and keeps its record for the change being made.
    fn edit(
        &self,
        make: &mut dyn FnMut(&mut ProfileModel, &dyn EditEnv) -> Result<Undo, EditError>,
    ) -> Result<(), EditFailure> {
        let mut result = Err(EditError("No profile is open.".to_owned()));
        self.host.with_profile(&mut |model, env| {
            if let Some(model) = model {
                result = make(model, env);
            }
        });
        match result {
            Ok(record) => {
                lock(&self.state).pending.push(record);
                Ok(())
            }
            Err(error) => {
                self.log_refused(Some(&error));
                Err(Self::failure(&error))
            }
        }
    }

    /// `binding_edit.remove_binding(row)`.
    pub fn remove_binding(&self, row: &RowRef) -> Result<(), EditFailure> {
        self.edit(&mut |model, env| binding_edit::remove_binding(model, env, row))
    }

    /// `binding_edit.change_vjoy_target(row, vjoy_id, kind, control)`.
    pub fn change_vjoy_target(
        &self,
        row: &RowRef,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure> {
        self.edit(&mut |model, env| {
            binding_edit::change_vjoy_target(model, env, row, vjoy_id, kind, control)
        })
    }

    /// `binding_edit::link_file(row, path)`: Health's Link….
    pub fn link_file(&self, row: &RowRef, path: &str) -> Result<(), EditFailure> {
        self.edit(&mut |model, env| binding_edit::link_file(model, env, row, path))
    }

    /// What was done becomes one Undo step (`finish_edits`; Search calls it after each edit).
    pub fn finish(&self) {
        let serial = self.host.profile_serial();
        let mut state = lock(&self.state);
        let done = std::mem::take(&mut state.pending);
        if done.is_empty() {
            return;
        }
        if state.profile != serial {
            state.undo.clear();
        }
        state.profile = serial;
        state.undo.push(done);
    }

    /// Undo lasts until the profile is saved or closed.
    pub fn can_undo(&self) -> bool {
        let serial = self.host.profile_serial();
        {
            let state = lock(&self.state);
            if state.undo.is_empty() || serial.is_none() || serial != state.profile {
                return false;
            }
        }
        let mut unsaved = true;
        self.host.with_profile(&mut |model, _| {
            if let Some(model) = model {
                unsaved = model.has_unsaved_changes();
            }
        });
        unsaved
    }

    /// Takes back the last change, all its lines, last first.
    pub fn undo(&self) -> UndoOutcome {
        if !self.can_undo() {
            let mut state = lock(&self.state);
            if state.undo.is_empty() {
                return UndoOutcome::Nothing { ended: false };
            }
            state.undo.clear();
            return UndoOutcome::Nothing { ended: true };
        }
        let Some(mut group) = lock(&self.state).undo.pop() else {
            return UndoOutcome::Nothing { ended: false };
        };
        while let Some(record) = group.last_mut() {
            let mut result = Err(EditError("No profile is open.".to_owned()));
            self.host.with_profile(&mut |model, env| {
                if let Some(model) = model {
                    result = binding_edit::undo(model, env, record);
                }
            });
            if let Err(error) = result {
                // Refused (the profile is running): it can be undone later.
                if !record.done {
                    lock(&self.state).undo.push(group);
                }
                self.log_refused(Some(&error));
                return UndoOutcome::Refused(Self::failure(&error));
            }
            group.pop();
        }
        UndoOutcome::Done
    }
}
