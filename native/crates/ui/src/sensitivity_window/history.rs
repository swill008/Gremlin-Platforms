// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the window's Undo/Redo, kept edits and the menu actions.

use super::*;

impl Rules {
    // Window Undo/Redo and the menu actions.

    pub(super) fn snapshot(&self) -> Snapshot {
        let same = Same {
            shape: self.shape,
            gentle_end: self.gentle_end,
            gentle_none: self.gentle_none,
            normal: self.normal,
            precision: self.precision,
            precision_on: self.precision_on,
            button: self.button.as_ref().map(|b| b.ident.clone()),
            works: self.works,
            kind: self.kind,
            advanced: [
                self.advanced[0].as_ref().map(Advanced::fingerprint),
                self.advanced[1].as_ref().map(Advanced::fingerprint),
            ],
        };
        Snapshot {
            shape: self.shape,
            gentle_end: self.gentle_end,
            gentle_none: self.gentle_none,
            normal: self.normal,
            precision: self.precision,
            precision_on: self.precision_on,
            button: self.button.clone(),
            works: self.works,
            kind: self.kind,
            advanced: self.advanced.clone(),
            kept: [self.kept_of(Slot::Normal), self.kept_of(Slot::Precision)],
            dirty: self.dirty,
            same,
        }
    }

    pub(super) fn restore(&mut self, snap: &Snapshot) {
        self.shape = snap.shape;
        self.gentle_end = snap.gentle_end;
        self.gentle_none = snap.gentle_none;
        self.normal = snap.normal;
        self.precision = snap.precision;
        self.precision_on = snap.precision_on;
        let same_button = match (&snap.button, &self.button) {
            (Some(a), Some(b)) => a.id == b.id,
            (None, None) => true,
            _ => false,
        };
        if !same_button || snap.works != self.works {
            self.preview_switched = false;
        }
        self.button = snap.button.clone();
        self.works = snap.works;
        self.kind = snap.kind;
        for slot in Slot::ALL {
            let i = slot.index();
            match &snap.advanced[i] {
                None => {
                    if self.advanced[i].is_some() {
                        self.drop_editor(slot);
                        self.advanced[i] = None;
                    }
                }
                Some(want) => {
                    let differs = match &self.advanced[i] {
                        None => true,
                        Some(have) => have.fingerprint() != want.fingerprint(),
                    };
                    if differs {
                        self.set_advanced(slot, want.clone());
                    }
                }
            }
            if self.advanced[i].is_some() {
                self.editor_event(EditorEvent::RestoreKept(slot, snap.kept[i].clone()));
            }
        }
        self.dirty = snap.dirty;
        self.emit_changed();
        self.emit_live();
        self.sync_poll();
    }

    /// `_clear_history`.
    pub fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.base = Some(self.snapshot());
        self.emit_history();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// `commitStep`: ends a step; everything changed since the last one is one Undo step,
    /// nothing changed is no step.
    pub fn commit_step(&mut self) {
        let now = self.snapshot();
        let Some(base) = self.base.take() else {
            self.base = Some(now);
            return;
        };
        if now.same == base.same {
            self.base = Some(base);
            return;
        }
        self.undo.push(base);
        if self.undo.len() > UNDO_LIMIT {
            let extra = self.undo.len() - UNDO_LIMIT;
            self.undo.drain(..extra);
        }
        self.redo.clear();
        self.base = Some(now);
        self.emit_history();
    }

    pub fn undo(&mut self) {
        self.commit_step();
        let Some(previous) = self.undo.pop() else {
            return;
        };
        self.trace("Undo".to_owned());
        if let Some(base) = self.base.take() {
            self.redo.push(base);
        }
        self.base = Some(previous.clone());
        self.restore(&previous);
        self.emit_history();
    }

    pub fn redo(&mut self) {
        self.commit_step();
        let Some(next) = self.redo.pop() else {
            return;
        };
        self.trace("Redo".to_owned());
        if let Some(base) = self.base.take() {
            self.undo.push(base);
        }
        self.base = Some(next.clone());
        self.restore(&next);
        self.emit_history();
    }

    /// The shown axis's edits taken out to keep while another axis is shown (the device's
    /// axis list); `None` when it has no unsaved edits (it is read again from the profile).
    pub fn park(&mut self) -> Option<Parked> {
        self.commit_step();
        if !self.dirty {
            return None;
        }
        Some(Parked {
            now: self.snapshot(),
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            base: self.base.clone(),
        })
    }

    /// A kept axis shown again, over its fresh read-back: its edits and its Undo/Redo come
    /// back as they were left.
    pub fn unpark(&mut self, parked: Parked) {
        self.restore(&parked.now);
        self.undo = parked.undo;
        self.redo = parked.redo;
        self.base = parked.base;
        self.emit_history();
    }

    /// Copy to other axes (D-SENS-FLOW): the shown axis's settings as another axis's kept
    /// edits, nothing written until Save. `target` is that axis's kept edits, if any: they
    /// become one step of its own Undo, so Undo there brings them back; an axis without
    /// kept edits starts with no Undo (Revert to Saved, or Cancel, gives its saved settings
    /// back). The shown axis is unchanged.
    pub fn copy_to(&mut self, target: Option<Parked>) -> Parked {
        self.commit_step();
        let mut now = self.snapshot();
        now.dirty = true;
        match target {
            Some(mut kept) => {
                let before = kept.now;
                kept.undo.push(before);
                if kept.undo.len() > UNDO_LIMIT {
                    let extra = kept.undo.len() - UNDO_LIMIT;
                    kept.undo.drain(..extra);
                }
                kept.redo.clear();
                kept.base = Some(now.clone());
                kept.now = now;
                kept
            }
            None => Parked {
                now: now.clone(),
                undo: Vec::new(),
                redo: Vec::new(),
                base: Some(now),
            },
        }
    }

    /// `copyCurve`.
    pub fn copy_curve(&mut self, from: &str, to: &str) {
        let (Some(from_slot), Some(to_slot)) = (Slot::parse(from), Slot::parse(to)) else {
            return;
        };
        if from_slot == to_slot {
            return;
        }
        self.commit_step();
        self.trace(format!("Copy {from} to {to}"));
        let values = match from_slot {
            Slot::Normal => self.normal,
            Slot::Precision => self.precision,
        };
        match to_slot {
            Slot::Normal => self.normal = values,
            Slot::Precision => self.precision = values,
        }
        self.kind[to_slot.index()] = self.kind[from_slot.index()];
        if let Some(data) = self.active(from_slot).cloned() {
            // A new Response Curve (own id) with the same deadzone and curve.
            let id = self.new_id();
            let mut copy = data;
            copy.id = id;
            let kept = self.kept_of(from_slot);
            self.set_advanced(to_slot, copy);
            self.editor_event(EditorEvent::RestoreKept(to_slot, kept));
        }
        self.edit();
        self.commit_step();
    }

    /// `resetToLinear`.
    pub fn reset_to_linear(&mut self, curve: &str) {
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        self.commit_step();
        self.trace(format!("Reset to Linear: {curve}"));
        match self.active(slot).cloned() {
            None => {
                let linear = (QUICK_PICKS[0].1, QUICK_PICKS[0].2);
                match slot {
                    Slot::Normal => self.normal = linear,
                    Slot::Precision => self.precision = linear,
                }
            }
            Some(data) => {
                let (kind, points) = linear_curve(&data.curve_kind);
                if let Some(new) = Advanced::new(data.id, DEFAULT_DEADZONE, &kind, points) {
                    let kept = self.kept_of(slot);
                    self.set_advanced(slot, new);
                    self.editor_event(EditorEvent::RestoreKept(slot, kept));
                }
            }
        }
        self.edit();
        self.commit_step();
    }

    /// `resetBasicToDefault`.
    pub fn reset_basic_to_default(&mut self, curve: &str) {
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        if self.active(slot).is_some() {
            return;
        }
        self.commit_step();
        self.trace(format!("{curve} Basic reset to default"));
        match slot {
            Slot::Precision => self.precision = (0, 100),
            Slot::Normal => self.normal = (0, 100),
        }
        self.gentle_none = true;
        self.edit();
        self.commit_step();
    }
}

/// `_linear_curve`: the straight line in the curve's type; a Cubic Bezier Spline gets the
/// smooth Linear Bezier (handles along the line), the others their default points.
pub(super) fn linear_curve(old_kind: &str) -> (String, Vec<(f64, f64)>) {
    if old_kind == "CubicBezierSpline" {
        let flat = bezier_through(&[(-1.0, -1.0), (1.0, 1.0)], &[1.0, 1.0]).unwrap_or_default();
        return (old_kind.to_owned(), flat);
    }
    (old_kind.to_owned(), vec![(-1.0, -1.0), (1.0, 1.0)])
}
