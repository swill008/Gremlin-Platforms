// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the properties QML reads and their setters.

use super::*;

impl qobject::SensitivityWindowModel {
    pub(super) fn get_title(&self) -> QString {
        text(&self.rust().title)
    }

    pub(super) fn get_input_key(&self) -> QString {
        text(&self.rust().key)
    }

    pub(super) fn get_running(&self) -> bool {
        self.rust().rules.running()
    }

    pub(super) fn get_shape(&self) -> QString {
        text(self.rust().rules.shape())
    }

    pub(super) fn get_gentle(&self) -> QString {
        text(self.rust().rules.gentle())
    }

    pub(super) fn get_gentle_end(&self) -> QString {
        text(self.rust().rules.gentle_end())
    }

    pub(super) fn get_normal_curvature(&self) -> i32 {
        self.rust().rules.normal_curvature() as i32
    }

    pub(super) fn get_normal_output(&self) -> i32 {
        self.rust().rules.normal_output() as i32
    }

    pub(super) fn get_precision_on(&self) -> bool {
        self.rust().rules.precision_on()
    }

    pub(super) fn get_precision_curvature(&self) -> i32 {
        self.rust().rules.precision_curvature() as i32
    }

    pub(super) fn get_precision_output(&self) -> i32 {
        self.rust().rules.precision_output() as i32
    }

    pub(super) fn get_works(&self) -> QString {
        text(self.rust().rules.works())
    }

    /// The button's name as it reads now (`_Button.name()`).
    pub(super) fn button_name(&self) -> String {
        match self.rust().rules.button() {
            Some(button) => be(
                self.handle(),
                "buttonText",
                "button_name",
                vec![json!(button.ident)],
            )
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
            None => String::new(),
        }
    }

    pub(super) fn get_button_text(&self) -> QString {
        text(&self.button_name())
    }

    pub(super) fn get_has_sensitivity(&self) -> bool {
        self.rust().rules.has_sensitivity()
    }

    pub(super) fn get_dirty(&self) -> bool {
        self.rust().rules.dirty()
    }

    /// The shown axis or another axis of the device has edits that aren't saved.
    pub(super) fn get_unsaved(&self) -> bool {
        self.rust().rules.dirty() || !self.rust().parked.is_empty()
    }

    /// The axis list, each row with `edited` (D-NF2-UNSAVED-MARK).
    pub(super) fn get_axes(&self) -> QList<QVariant> {
        let state = self.rust();
        let rows = win::axis_rows(&state.axes, &state.key, state.rules.dirty(), &|key| {
            state.parked.contains_key(key)
        });
        list_of(&rows)
    }

    pub(super) fn get_precision_tip(&self) -> QString {
        let rules = &self.rust().rules;
        if !rules.precision_on() || rules.button().is_none() {
            return text("");
        }
        let how = if rules.works() == "switched" {
            "toggle"
        } else {
            "hold"
        };
        text(&format!("Precision button: {} ({how})", self.button_name()))
    }

    pub(super) fn graph(&self, name: &str, slot: Slot) -> QVariant {
        match self.rust().rules.graph(slot) {
            Ok(values) => floats_of(&values),
            Err(e) => no_value(name, e),
        }
    }

    pub(super) fn get_graph_normal(&self) -> QVariant {
        self.graph("graphNormal", Slot::Normal)
    }

    pub(super) fn get_graph_precision(&self) -> QVariant {
        self.graph("graphPrecision", Slot::Precision)
    }

    pub(super) fn get_stick_table(&self) -> QVariant {
        let mut rows = Vec::new();
        for (slot, name) in [
            (Slot::Normal, win::NORMAL_LABEL),
            (Slot::Precision, win::PRECISION_LABEL),
        ] {
            match self.rust().rules.stick_table_values(slot) {
                Ok(values) => {
                    rows.push(json!({"name": name, "curve": slot.name(), "values": values}))
                }
                Err(e) => return no_value("stickTable", e),
            }
        }
        QVariant::from(&list_of(&rows))
    }

    pub(super) fn get_normal_pick(&self) -> QString {
        text(&self.rust().rules.normal_pick())
    }

    pub(super) fn get_precision_pick(&self) -> QString {
        text(&self.rust().rules.precision_pick())
    }

    pub(super) fn get_left_out(&self) -> QList<QVariant> {
        strings_of(self.rust().rules.left_out())
    }

    pub(super) fn get_live_value(&self) -> f64 {
        self.rust().rules.live_value()
    }

    pub(super) fn get_precision_live(&self) -> QString {
        text(self.rust().rules.precision_live())
    }

    pub(super) fn get_previewing(&self) -> bool {
        self.rust().rules.previewing()
    }

    pub(super) fn get_output_now(&self) -> QVariant {
        match self.rust().rules.output_now() {
            Ok(value) => QVariant::from(&value),
            Err(e) => no_value("outputNow", e),
        }
    }

    pub(super) fn get_output_tip(&self) -> QVariant {
        match self.rust().rules.output_tip() {
            Ok(tip) => QVariant::from(&text(&tip)),
            Err(e) => no_value("outputTip", e),
        }
    }

    pub(super) fn get_normal_kind(&self) -> QString {
        text(self.rust().rules.kind(Slot::Normal).name())
    }

    pub(super) fn get_precision_kind(&self) -> QString {
        text(self.rust().rules.kind(Slot::Precision).name())
    }

    pub(super) fn curve_editor(&self, slot: Slot) -> *mut qobject::QObject {
        let state = self.rust();
        if state.rules.kind(slot) != Kind::Advanced {
            return qobject::sensitivity_object(0);
        }
        match state.editors[index(slot)] {
            Some(editor) => qobject::sensitivity_object(editor.address),
            None => qobject::sensitivity_object(0),
        }
    }

    pub(super) fn get_normal_curve_editor(&self) -> *mut qobject::QObject {
        self.curve_editor(Slot::Normal)
    }

    pub(super) fn get_precision_curve_editor(&self) -> *mut qobject::QObject {
        self.curve_editor(Slot::Precision)
    }

    pub(super) fn get_can_save(&self) -> bool {
        self.shown_problem().is_empty()
    }

    pub(super) fn get_save_problem(&self) -> QString {
        text(&self.shown_problem())
    }

    pub(super) fn get_capturing(&self) -> bool {
        self.rust().capturing
    }

    pub(super) fn get_can_undo(&self) -> bool {
        self.rust().rules.can_undo()
    }

    pub(super) fn get_can_redo(&self) -> bool {
        self.rust().rules.can_redo()
    }

    pub(super) fn get_layout(&self) -> *mut qobject::QObject {
        qobject::sensitivity_object(self.rust().layout)
    }

    /// `_set_layout`: the page model; the backend follows its pane notices.
    pub(super) unsafe fn set_layout_to(mut self: Pin<&mut Self>, value: *mut qobject::QObject) {
        let address = value as usize;
        if address == self.rust().layout {
            return;
        }
        let handle = self.handle();
        self.as_mut().rust_mut().layout = address;
        be(handle, "_set_layout", "set_layout", vec![json!(address)]);
        self.layout_changed();
    }

    pub(super) fn set_shape_to(self: Pin<&mut Self>, value: &QString) {
        self.set_shape(value);
    }

    pub(super) fn set_gentle_to(self: Pin<&mut Self>, value: &QString) {
        self.set_gentle(value);
    }

    pub(super) fn set_gentle_end_to(self: Pin<&mut Self>, value: &QString) {
        self.set_gentle_end(value);
    }

    pub(super) fn set_normal_curvature_to(self: Pin<&mut Self>, value: i32) {
        self.set_normal_curvature(value);
    }

    pub(super) fn set_normal_output_to(self: Pin<&mut Self>, value: i32) {
        self.set_normal_output(value);
    }

    pub(super) fn set_precision_on_to(self: Pin<&mut Self>, value: bool) {
        self.set_precision_on(value);
    }

    pub(super) fn set_precision_curvature_to(self: Pin<&mut Self>, value: i32) {
        self.set_precision_curvature(value);
    }

    pub(super) fn set_precision_output_to(self: Pin<&mut Self>, value: i32) {
        self.set_precision_output(value);
    }

    pub(super) fn set_works_to(self: Pin<&mut Self>, value: &QString) {
        self.set_works(value);
    }
}
