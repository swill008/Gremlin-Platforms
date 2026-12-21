// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the state of the window ([`Rules`]).

use super::*;

/// The Sensitivity window's state and rules.
pub struct Rules {
    pub(super) shape: SensitivityShape,
    pub(super) gentle_end: GentleEnd,
    pub(super) gentle_none: bool,
    pub(super) normal: (i64, i64),
    pub(super) precision: (i64, i64),
    pub(super) precision_on: bool,
    pub(super) button: Option<Button>,
    pub(super) works: Works,
    pub(super) kind: [Kind; 2],
    pub(super) advanced: [Option<Advanced>; 2],
    pub(super) seen: [Option<String>; 2],
    pub(super) preview_switched: bool,
    pub(super) left_out: Vec<String>,
    pub(super) has: bool,
    pub(super) dirty: bool,
    pub(super) running: bool,
    pub(super) item_present: bool,
    pub(super) pane_held: Vec<String>,
    pub(super) pane_holds: bool,
    pub(super) live: f64,
    pub(super) precision_live: String,
    pub(super) poll_active: bool,
    pub(super) next_id: u64,
    pub(super) next_button: u64,
    pub(super) undo: Vec<Snapshot>,
    pub(super) redo: Vec<Snapshot>,
    pub(super) base: Option<Snapshot>,
    pub(super) button_test: Option<ButtonTest>,
    /// Signals emitted since the model last took them.
    pub signals: Signals,
    /// Trace lines ("Control style: one-end"), oldest first.
    pub trace: Vec<String>,
    /// Editor changes since the model last took them.
    pub editors: Vec<EditorEvent>,
    /// Everything above in the order it happened (trace lines, signals, editor changes).
    pub events: Vec<Ev>,
    pub(super) kept_source: Option<KeptSource>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::new()
    }
}
