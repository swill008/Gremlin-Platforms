// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: making the rules, the inputs the owner keeps and
//! reading the axis back.

use super::*;

impl Rules {
    /// the constructor without the page: Basic Center, Normal and Precision 0 / 100, nothing open.
    pub fn new() -> Rules {
        let mut rules = Rules {
            shape: SensitivityShape::Center,
            gentle_end: GentleEnd::Start,
            gentle_none: true,
            normal: (0, 100),
            precision: (0, 100),
            precision_on: false,
            button: None,
            works: Works::Held,
            kind: [Kind::Basic; 2],
            advanced: [None, None],
            seen: [None, None],
            preview_switched: false,
            left_out: Vec::new(),
            has: false,
            dirty: false,
            running: false,
            item_present: false,
            pane_held: Vec::new(),
            pane_holds: false,
            live: f64::NAN,
            precision_live: String::new(),
            poll_active: false,
            next_id: 1,
            next_button: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            base: None,
            button_test: None,
            signals: Signals::default(),
            trace: Vec::new(),
            editors: Vec::new(),
            events: Vec::new(),
            kept_source: None,
        };
        rules.base = Some(rules.snapshot());
        rules
    }

    // Inputs the owner (the old program today) keeps.

    /// The Run state (`editing_locked()`); the model calls `refresh` after changing it.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    /// Whether the axis row is still on the page (`_item(key) is not None`).
    pub fn set_item_present(&mut self, present: bool) {
        self.item_present = present;
    }

    /// Whether a refused write's action pane is still open with changes.
    #[cfg(test)]
    pub fn set_pane_holds(&mut self, holds: bool) {
        self.pane_holds = holds;
    }

    /// The pane keys a refused write waits on (`_pane_held`).
    pub fn set_pane_held(&mut self, keys: Vec<String>) {
        self.pane_held = keys;
    }

    /// The last known stick value, NaN without one.
    pub fn set_live(&mut self, value: f64) {
        self.live = value;
    }

    /// Where the kept curves of a slot's editor are read (`_kept_of`).
    pub fn set_kept_source(&mut self, source: KeptSource) {
        self.kept_source = Some(source);
    }

    pub(super) fn kept_of(&self, slot: Slot) -> Option<Kept> {
        self.kept_source.as_ref().and_then(|source| source(slot))
    }

    /// The button's state (`_Button.test`); an unplugged stick reads off by returning false.
    pub fn set_button_test(&mut self, test: ButtonTest) {
        self.button_test = Some(test);
    }

    /// Basic shows this: what the axis's other actions change (`leftOut`).
    pub fn set_left_out(&mut self, names: Vec<String>) {
        self.left_out = names;
    }

    pub fn set_has_sensitivity(&mut self, has: bool) {
        self.has = has;
    }

    /// A new unique id for an Advanced curve.
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// A new button the rules can tell from every earlier one.
    pub fn make_button(&mut self, ident: &str, name: &str) -> Button {
        let id = self.next_button;
        self.next_button += 1;
        Button {
            id,
            ident: ident.to_owned(),
            name: name.to_owned(),
        }
    }

    // Reading the axis back (`_reset_values` and `_read_curve`).

    /// `_reset_values`: Basic Center, 0 / 100 both curves, no button, Held, editors dropped.
    pub fn reset_values(&mut self) {
        self.shape = SensitivityShape::Center;
        self.gentle_end = GentleEnd::Start;
        self.gentle_none = true;
        self.normal = (0, 100);
        self.precision_on = false;
        self.precision = (0, 100);
        self.button = None;
        self.works = Works::Held;
        self.drop_editors();
        self.kind = [Kind::Basic; 2];
        self.advanced = [None, None];
        self.seen = [None, None];
        self.preview_switched = false;
    }

    /// `_read_curve` for a Basic slot.
    pub fn read_basic(
        &mut self,
        slot: Slot,
        shape: SensitivityShape,
        gentle_end: GentleEnd,
        curvature: i64,
        output_range: i64,
    ) {
        self.shape = shape;
        self.gentle_end = gentle_end;
        match slot {
            Slot::Normal => self.normal = (curvature, output_range),
            Slot::Precision => self.precision = (curvature, output_range),
        }
    }

    /// `_read_curve` for an Advanced slot (a copy of the saved Response Curve).
    pub fn read_advanced(&mut self, slot: Slot, data: Advanced) {
        self.set_advanced(slot, data);
        self.kind[slot.index()] = Kind::Advanced;
    }

    /// The Precision part of the read-back.
    pub fn read_precision(&mut self, button: Button, works: Works) {
        self.precision_on = true;
        self.button = Some(button);
        self.works = works;
    }

    /// `gentle_none = basic_flat()` after the read-back.
    pub fn finish_read(&mut self) {
        self.gentle_none = self.basic_flat();
        self.dirty = false;
    }

    // Basic curvatures and gentle at.

    pub(super) fn active(&self, slot: Slot) -> Option<&Advanced> {
        if self.kind[slot.index()] != Kind::Advanced {
            return None;
        }
        self.advanced[slot.index()].as_ref()
    }

    pub(super) fn basic_curvatures(&self) -> Vec<i64> {
        let mut out = Vec::new();
        if self.active(Slot::Normal).is_none() {
            out.push(self.normal.0);
        }
        if self.precision_on && self.active(Slot::Precision).is_none() {
            out.push(self.precision.0);
        }
        out
    }

    pub(super) fn basic_flat(&self) -> bool {
        let values = self.basic_curvatures();
        !values.is_empty() && values.iter().all(|v| *v == 0)
    }

    pub(super) fn emit_changed(&mut self) {
        self.signals.changed += 1;
        self.events.push(Ev::Changed);
    }

    pub(super) fn emit_live(&mut self) {
        self.signals.live += 1;
        self.events.push(Ev::Live);
    }

    pub(super) fn emit_history(&mut self) {
        self.signals.history += 1;
        self.events.push(Ev::History);
    }

    pub(super) fn editor_event(&mut self, event: EditorEvent) {
        self.editors.push(event.clone());
        self.events.push(Ev::Editor(event));
    }

    pub(super) fn trace(&mut self, text: String) {
        self.trace.push(text.clone());
        self.events.push(Ev::Trace(text));
    }

    /// `_edit`: a Curvature set while Gentle at is None means it is not None.
    pub(super) fn edit(&mut self) {
        if self.gentle_none && self.basic_curvatures().iter().any(|v| *v != 0) {
            self.gentle_none = false;
        }
        self.dirty = true;
        self.emit_changed();
        self.emit_live();
    }
}
