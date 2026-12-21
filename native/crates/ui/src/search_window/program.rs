// SPDX-License-Identifier: GPL-3.0-only

//! What the Search window needs from the program ([`SearchBackend`]) and the installed backend.

use std::sync::{Arc, Mutex};

use gremlin_core::search_query::Labels;
use serde_json::Value;

use super::WindowRow;

/// Where the index stands (`SearchIndex.status()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexStatus {
    /// "ready" | "building"
    pub state: String,
    pub done: i64,
    pub total: i64,
    /// (file path or source name, why).
    pub unreadable: Vec<(String, String)>,
}

impl IndexStatus {
    /// What the window assumes when the index can't say.
    pub fn building() -> IndexStatus {
        IndexStatus {
            state: "building".into(),
            done: 0,
            total: 0,
            unreadable: Vec::new(),
        }
    }
}

/// Why an edit or an Undo could not be made: the reason when it is an `EditError` with a
/// text (the box shows it), `None` for anything else (the box shows [`REFUSED_GENERIC`]).
pub type EditFailure = Option<String>;

/// What Undo came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoOutcome {
    /// Put back; the window shows the results again.
    Done,
    /// Nothing could be undone (no record, or the profile was saved or closed). `ended` is
    /// true when records were dropped (the Undo button's state changed).
    Nothing { ended: bool },
    /// Refused; the record stays when it can be undone later.
    Refused(EditFailure),
}

/// What the Search window needs from the program (Python's index, `window_placement`,
/// `shared_state`, `binding_edit`, `hardware` and the clipboard).
pub trait SearchBackend: Send + Sync {
    /// `search_index().rows()` (nothing when there is no index yet).
    fn rows(&self) -> Vec<Arc<WindowRow>>;
    /// `search_index().status()`; `None` when there is no index yet.
    fn status(&self) -> Option<IndexStatus>;
    /// The program's names for controls and devices, as the query reads them.
    fn labels(&self) -> &dyn Labels;
    /// The remembered state (`window_placement.tool_row_state("search")`; `{}` early).
    fn load_state(&self) -> Value;
    fn save_state(&self, state: &Value);
    /// Text on the clipboard (the GUI thread only).
    fn set_clipboard(&self, text: &str);
    /// Whether Open can go to the row's device page: it is plugged in, or it has a module
    /// here (03 S151, D-OFFLINE-EDIT).
    fn can_open(&self, row: &WindowRow) -> bool;
    /// `binding_edit.device_name(guid)`; `None` when it can't say.
    fn device_name(&self, guid: &str) -> Option<String>;
    /// The modes the open profile's `mode` inherits from, nearest first (the hidden root
    /// left out); empty when there is no open profile or no such mode.
    fn parent_modes(&self, mode: &str) -> Vec<String>;
    /// `binding_edit.describe(row)`.
    fn describe(&self, row: &WindowRow) -> String;
    /// `binding_edit.remove_binding(row)`; the backend keeps the Undo record.
    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure>;
    /// `binding_edit.change_vjoy_target(row, vjoy_id, kind, control)`.
    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure>;
    /// Search's edits can be undone until the profile is saved or closed.
    fn can_undo(&self) -> bool;
    fn undo(&self) -> UndoOutcome;
    /// Index the open profile again (`_rebuild_open`).
    fn rebuild_open(&self);
    /// A window opens: follow the index (it may be older than the window, so the open
    /// profile and the Device Library's setups are read again).
    fn follow(&self) {}
    /// An open window becomes active again: files new, changed or gone in the profiles
    /// folder are read.
    fn look_again(&self) {}
    /// Listen starts: the input listener is enabled; true when the OSC runtime is listening
    /// (the backend then forwards its messages).
    fn listen_start(&self) -> bool {
        false
    }
    /// Listen stopped: the listener is disabled and, when `unhook_osc`, OSC is let go.
    fn listen_stop(&self, _unhook_osc: bool) {}
}

static BACKEND: Mutex<Option<Arc<dyn SearchBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn SearchBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn SearchBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
