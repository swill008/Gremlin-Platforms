// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the slots QML calls (open, the setters, Quick picks, copy,
//! capture, Undo/Redo).

use super::*;

impl qobject::SensitivityWindowModel {
    pub(super) fn trace_cancel(self: Pin<&mut Self>) {
        trace_lines(self.handle(), vec!["Cancel".to_owned()]);
    }

    pub(super) fn trace_tab(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        if is_curve(&curve) {
            trace_lines(self.handle(), vec![format!("Editing: {curve}")]);
        }
    }

    pub(super) fn open(mut self: Pin<&mut Self>, input_key: &QString) {
        {
            let mut state = self.as_mut().rust_mut();
            state.device_wide = false;
            state.parked.clear();
        }
        self.as_mut().open_key(&input_key.to_string());
    }

    pub(super) fn open_device(mut self: Pin<&mut Self>, input_key: &QString) {
        {
            let mut state = self.as_mut().rust_mut();
            state.device_wide = true;
            state.parked.clear();
        }
        let mut key = input_key.to_string();
        if key.is_empty() {
            let handle = self.handle();
            key = be(handle, "axes", "axes", Vec::new())
                .and_then(|v| v.as_array().and_then(|rows| rows.first().cloned()))
                .map(|row| str_of(&row, "key"))
                .unwrap_or_default();
        }
        self.as_mut().open_key(&key);
    }

    pub(super) fn select_axis(mut self: Pin<&mut Self>, input_key: &QString) {
        let key = input_key.to_string();
        if key == self.rust().key || !self.rust().device_wide {
            return;
        }
        self.as_mut().park_shown();
        self.as_mut().show_axis(&key);
    }

    pub(super) fn set_shape(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.quiet(|rules| rules.set_shape(&value));
    }

    pub(super) fn set_gentle(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.quiet(|rules| rules.set_gentle(&value));
    }

    pub(super) fn set_gentle_end(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.quiet(|rules| rules.set_gentle_end(&value));
    }

    pub(super) fn set_normal_curvature(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_normal_curvature(i64::from(value)));
    }

    pub(super) fn set_normal_output(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_normal_output(i64::from(value)));
    }

    pub(super) fn set_precision_on(mut self: Pin<&mut Self>, value: bool) {
        self.as_mut().sync_item();
        self.quiet(|rules| rules.set_precision_on(value));
    }

    pub(super) fn set_precision_curvature(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_precision_curvature(i64::from(value)));
    }

    pub(super) fn set_precision_output(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_precision_output(i64::from(value)));
    }

    pub(super) fn set_works(mut self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.as_mut().sync_item();
        self.quiet(|rules| rules.set_works(&value));
    }

    pub(super) fn set_kind(self: Pin<&mut Self>, curve: &QString, kind: &QString) -> bool {
        let (curve, kind) = (curve.to_string(), kind.to_string());
        self.quiet(|rules| rules.set_kind(&curve, &kind))
    }

    pub(super) fn quick_pick(self: Pin<&mut Self>, curve: &QString, name: &QString) {
        let (curve, name) = (curve.to_string(), name.to_string());
        self.quiet(|rules| rules.quick_pick(&curve, &name));
    }

    pub(super) fn copy_to_axes(mut self: Pin<&mut Self>, keys: &QStringList) {
        // Editing waits while the profile runs (06 S13).
        if self.rust().rules.running() {
            return;
        }
        let keys: &QList<QString> = keys;
        let shown = self.rust().key.clone();
        let known = self.axis_keys();
        let mut done = 0;
        for key in keys.iter().map(ToString::to_string) {
            if key == shown || !known.contains(&key) {
                continue;
            }
            let kept = self.as_mut().rust_mut().parked.remove(&key);
            let copied = self.as_mut().quiet(|rules| rules.copy_to(kept));
            self.as_mut().rust_mut().parked.insert(key, copied);
            done += 1;
        }
        if done > 0 {
            trace_lines(
                self.handle(),
                vec![format!("Copy to other axes: {done} axes")],
            );
            self.emit_changed();
        }
    }

    pub(super) fn start_capture(mut self: Pin<&mut Self>) {
        if self.rust().capturing {
            return;
        }
        let handle = self.handle();
        be(handle, "_connect_feed", "connect_feed", Vec::new());
        self.as_mut().rust_mut().capturing = true;
        self.capture_changed();
    }

    pub(super) fn cancel_capture(self: Pin<&mut Self>) {
        self.end_capture(false);
    }

    pub(super) fn refresh(self: Pin<&mut Self>) {
        self.do_refresh();
    }

    pub(super) fn commit_step(self: Pin<&mut Self>) {
        self.quiet(|rules| rules.commit_step());
    }

    pub(super) fn undo(mut self: Pin<&mut Self>) {
        self.as_mut().sync_item();
        self.quiet(|rules| rules.undo());
    }

    pub(super) fn redo(mut self: Pin<&mut Self>) {
        self.as_mut().sync_item();
        self.quiet(|rules| rules.redo());
    }

    pub(super) fn copy_curve(self: Pin<&mut Self>, from: &QString, to: &QString) {
        let (from, to) = (from.to_string(), to.to_string());
        self.quiet(|rules| rules.copy_curve(&from, &to));
    }

    pub(super) fn reset_to_linear(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        self.quiet(|rules| rules.reset_to_linear(&curve));
    }

    pub(super) fn reset_basic_to_default(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        self.quiet(|rules| rules.reset_basic_to_default(&curve));
    }
}
