// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: what the program's relay and the tests call back into.

use super::*;

impl qobject::SensitivityWindowModel {
    /// A settings dialog's edits were applied, dropped or made (the open profile's one fact,
    /// `ProfileModel::settings_have_edits`, turned): the axes a write waited on are asked
    /// again, and once nothing holds them the window shows Save as it can run.
    pub(super) fn on_settings_have_edits_changed(mut self: Pin<&mut Self>) {
        let handle = self.handle();
        let held: Vec<String> = self.rust().rules.pane_held().to_vec();
        if held.is_empty() {
            return;
        }
        if be_bool(
            handle,
            "_on_settings_edits",
            "pane_holds",
            vec![json!(held)],
        ) {
            return;
        }
        self.as_mut().rust_mut().rules.set_pane_held(Vec::new());
        self.emit_changed();
    }

    /// An Advanced editor changed its curve.
    pub(super) fn on_curve_edited(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        let Some(slot) = Slot::parse(&curve) else {
            return;
        };
        let handle = self.handle();
        let Some(id) = self.rust().rules.advanced(slot).map(|a| a.id) else {
            return;
        };
        let Some(state) = be(
            handle,
            "_on_curve_edited",
            "data_state",
            vec![json!(slot.name())],
        ) else {
            return;
        };
        let Some(data) = adv_of(&state, id) else {
            return;
        };
        self.quiet(|rules| rules.curve_edited(&curve, data));
    }

    /// The pending stick value is shown.
    pub(super) fn flush_live(mut self: Pin<&mut Self>) {
        let Some(value) = self.as_mut().rust_mut().live_pending.take() else {
            return;
        };
        self.quiet(|rules| rules.flush_live(value));
    }

    /// Runs the rules' precision poll.
    pub(super) fn poll_precision(self: Pin<&mut Self>) {
        self.quiet(|rules| rules.poll_precision());
    }

    /// An axis event for this window's axis (the relay checked the event).
    pub(super) fn heard_axis(mut self: Pin<&mut Self>, value: f64) {
        let handle = self.handle();
        self.as_mut().rust_mut().live_pending = Some(py_max(-1.0, py_min(1.0, value)));
        if !be_bool(
            handle,
            "_on_event",
            "timer",
            vec![json!("live"), json!("active")],
        ) {
            be(
                handle,
                "_on_event",
                "timer",
                vec![json!("live"), json!("start")],
            );
        }
    }

    /// A joystick button event (not synthetic): Press... takes it, else it may be the
    /// precision button's.
    pub(super) fn heard_button(mut self: Pin<&mut Self>, spec: &QString, pressed: bool) {
        let Ok(spec) = serde_json::from_str::<Value>(&spec.to_string()) else {
            return;
        };
        if self.rust().capturing && pressed {
            self.take_button(spec);
            return;
        }
        self.as_mut().sync_item();
        let is_button = self
            .rust()
            .rules
            .button()
            .is_some_and(|b| b.ident == str_of(&spec, "ident"));
        self.quiet(|rules| rules.on_button(is_button, pressed));
    }

    /// A claimed key event (not synthetic).
    pub(super) fn heard_key(mut self: Pin<&mut Self>, spec: &QString, pressed: bool, esc: bool) {
        let Ok(spec) = serde_json::from_str::<Value>(&spec.to_string()) else {
            return;
        };
        if !self.rust().capturing {
            self.as_mut().sync_item();
            let is_button = self
                .rust()
                .rules
                .button()
                .is_some_and(|b| b.ident == str_of(&spec, "ident"));
            self.quiet(|rules| rules.on_button(is_button, pressed));
            return;
        }
        // Esc is the window's cancel key, never the button.
        if !pressed || esc {
            return;
        }
        self.take_button(spec);
    }

    pub(super) fn undo_depth(&self) -> i32 {
        self.rust().rules.undo_depth() as i32
    }

    pub(super) fn redo_depth(&self) -> i32 {
        self.rust().rules.redo_depth() as i32
    }

    pub(super) fn clear_history(self: Pin<&mut Self>) {
        self.quiet(|rules| rules.clear_history());
    }
}
