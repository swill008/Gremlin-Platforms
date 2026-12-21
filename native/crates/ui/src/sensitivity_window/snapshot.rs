// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: Undo snapshots, a kept (parked) axis, and the axis list
//! rows.

use super::*;

/// What `commit_step` compares (`snapshot()["same"]`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Same {
    pub(super) shape: SensitivityShape,
    pub(super) gentle_end: GentleEnd,
    pub(super) gentle_none: bool,
    pub(super) normal: (i64, i64),
    pub(super) precision: (i64, i64),
    pub(super) precision_on: bool,
    pub(super) button: Option<String>,
    pub(super) works: Works,
    pub(super) kind: [Kind; 2],
    pub(super) advanced: [Option<String>; 2],
}

/// `_snapshot()`: every editable setting.
#[derive(Debug, Clone)]
pub(super) struct Snapshot {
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
    pub(super) kept: [Option<Kept>; 2],
    pub(super) dirty: bool,
    pub(super) same: Same,
}

/// One axis's unsaved edits, kept while the window shows another axis of the device
/// (05 S155, D-05-KEPT-EDITS; to-do 159 answer 3a): its settings (with the Advanced curves
/// and their kept curves per Curve type) and its own Undo/Redo, until Save or Cancel.
#[derive(Debug, Clone)]
pub struct Parked {
    pub(super) now: Snapshot,
    pub(super) undo: Vec<Snapshot>,
    pub(super) redo: Vec<Snapshot>,
    pub(super) base: Option<Snapshot>,
}

impl Parked {
    /// This kept axis would not save: Precision is on and no button is set (the check
    /// `Rules::problem` makes on the shown axis, run on the kept edits).
    pub fn lacks_button(&self) -> bool {
        self.now.precision_on && self.now.button.is_none()
    }
}

/// The axis list's rows (`{key, name, has}`) with `edited` added: true on the shown axis
/// when it has unsaved edits and on every axis whose edits are kept (D-NF2-UNSAVED-MARK).
pub fn axis_rows(
    axes: &[serde_json::Value],
    shown: &str,
    shown_dirty: bool,
    kept: &dyn Fn(&str) -> bool,
) -> Vec<serde_json::Value> {
    axes.iter()
        .map(|row| {
            let mut row = row.clone();
            let key = row
                .get("key")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let edited = if key == shown {
                shown_dirty
            } else {
                kept(&key)
            };
            if let Some(map) = row.as_object_mut() {
                map.insert("edited".to_owned(), serde_json::Value::Bool(edited));
            }
            row
        })
        .collect()
}
