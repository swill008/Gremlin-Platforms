// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the Advanced curve data, the button, the signal counts
//! and the editor events.

use super::*;

/// An Advanced curve: a private Response Curve (`ResponseCurveData`) the window edits.
/// `id` is the data's own id; the fingerprint (the old program's XML of the data) is its id, curve
/// type, deadzone and points, so two curves with the same id and content are the same.
#[derive(Debug, Clone)]
pub struct Advanced {
    pub id: u64,
    pub deadzone: [f64; 4],
    /// `PiecewiseLinear`, `CubicSpline` or `CubicBezierSpline`.
    pub curve_kind: String,
    /// The profile's point list (Bezier: handles and knots flat).
    pub points: Vec<(f64, f64)>,
    /// The curve's Symmetric flag (part of the data's XML, so of the fingerprint).
    pub symmetric: bool,
    pub(super) curve: Curve,
}

impl Advanced {
    /// A Response Curve of `curve_kind` through `points`; `None` where the curve cannot
    /// be made (too few points).
    pub fn new(
        id: u64,
        deadzone: [f64; 4],
        curve_kind: &str,
        points: Vec<(f64, f64)>,
    ) -> Option<Advanced> {
        Self::with_symmetric(id, deadzone, curve_kind, points, false)
    }

    /// The same with the curve's Symmetric flag.
    pub fn with_symmetric(
        id: u64,
        deadzone: [f64; 4],
        curve_kind: &str,
        points: Vec<(f64, f64)>,
        symmetric: bool,
    ) -> Option<Advanced> {
        let curve = Curve::from_profile(curve_kind, &points, symmetric).ok()?;
        Some(Advanced {
            id,
            deadzone,
            curve_kind: curve_kind.to_owned(),
            points,
            symmetric,
            curve,
        })
    }

    /// `response_value(data, x)`: the deadzone, then the curve (NaN where the old program raises).
    pub fn value(&self, x: f64) -> f64 {
        response_value(&self.deadzone, &self.curve, x)
    }

    /// The same, with the same-x division as an error (the window's call sites).
    pub fn try_value(&self, x: f64) -> Result<f64, MathsError> {
        try_response_value(&self.deadzone, &self.curve, x).ok_or(MathsError::SameX)
    }

    /// What tells two curves apart (the old program: the data's XML).
    pub fn fingerprint(&self) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{}",
            self.id, self.curve_kind, self.deadzone, self.points, self.symmetric
        )
    }
}

/// The precision button as the rules know it: `id` tells two apart the way the old program's object
/// identity does, `ident` is `_Button.ident()` (kind, device, input or key code) and `name`
/// its shown name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub id: u64,
    pub ident: String,
    pub name: String,
}

/// Signals the old model emits, counted (`changed`, `liveChanged`, `historyChanged`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Signals {
    pub changed: u32,
    pub live: u32,
    pub history: u32,
}

/// The faint other curve an Advanced editor shows: its points and colour.
pub type ExtraCurve = (Vec<(f64, f64)>, &'static str);

/// A slot's kept curves per Curve type as the Rust editor gives them (`rc_kept_curves`).
pub type Kept = serde_json::Value;

/// The precision button's test: its ident and how it works; true when it is on.
pub type ButtonTest = Box<dyn Fn(&str, Works) -> bool>;

/// Asks the slot's editor for its kept curves (None without an editor).
pub type KeptSource = Box<dyn Fn(Slot) -> Option<Kept>>;

/// What the Advanced editors need after a call (the old program's `_set_advanced` / `_drop_editor`).
#[derive(Debug, Clone, PartialEq)]
pub enum EditorEvent {
    /// A new editor on the slot's (new) Advanced curve.
    New(Slot),
    /// The slot's editor is dropped.
    Drop(Slot),
    /// The editor gets these kept curves back (`restoreKept`); None: nothing to give back.
    RestoreKept(Slot, Option<Kept>),
}

/// One thing the old model did, in the order it did it: a trace line, a signal or an
/// editor change. The model replays these so a signal reaches its listeners at the same
/// point in the call as the old program's.
#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    Trace(String),
    Changed,
    Live,
    History,
    Editor(EditorEvent),
    /// `runningChanged`.
    Running,
    /// The poll timer wanted on (true) or off (false): start or stop it.
    Poll(bool),
}
