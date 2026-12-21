// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the page helpers and opening an axis (reading it back, S157).

use super::*;

impl qobject::SensitivityWindowModel {
    // ---- helpers ------------------------------------------------------------------------

    /// What the rules read of the page before a call that checks the axis row.
    pub(super) fn sync_item(mut self: Pin<&mut Self>) {
        let handle = self.handle();
        let key = self.rust().key.clone();
        let present = be_bool(handle, "item", "item_present", vec![json!(key)]);
        self.as_mut().rust_mut().rules.set_item_present(present);
    }

    /// `_problem()` as it is now (the page is asked where Python asked it).
    pub(super) fn problem(&self) -> &'static str {
        let handle = self.handle();
        let key = self.rust().key.clone();
        self.rust().rules.problem_live(
            &mut || be_bool(handle, "_problem", "item_present", vec![json!(key)]),
            &mut |keys| be_bool(handle, "_pane_holds", "pane_holds", vec![json!(keys)]),
        )
    }

    /// Why Save is off, as the whole sentence ("" when it can run): covers every edited axis
    /// (D-SENS-CLEANUP 2a; `win::save_problem_text`).
    pub(super) fn problem_text(&self) -> String {
        let state = self.rust();
        win::save_problem_text(&state.axes, &state.key, self.problem(), &state.parked)
    }

    /// `saveProblem`: the live reason, else why the last Save wrote nothing.
    pub(super) fn shown_problem(&self) -> String {
        win::shown_save_problem(self.problem_text(), &self.rust().save_refused)
    }

    /// The pre-check of Save stopped: nothing was written; the bar says why.
    pub(super) fn refuse_save(mut self: Pin<&mut Self>, problem: String) {
        log::info!("Sensitivity: not saved: {problem}");
        self.as_mut().rust_mut().save_refused = problem;
        self.as_mut().emit_changed();
        self.saved(false);
    }

    pub(super) fn end_capture(mut self: Pin<&mut Self>, taken: bool) {
        if !self.rust().capturing {
            return;
        }
        self.as_mut().rust_mut().capturing = false;
        self.as_mut().capture_changed();
        self.as_mut().capture_done(taken);
    }

    pub(super) fn quiet<R>(self: Pin<&mut Self>, run: impl FnOnce(&mut Rules) -> R) -> R {
        let mut me = self;
        if !me.rust().save_refused.is_empty() {
            me.as_mut().rust_mut().save_refused.clear();
            me.as_mut().changed();
        }
        let out = run(&mut me.as_mut().rust_mut().rules);
        me.drain();
        out
    }

    // ---- open: read the axis back (S157) ------------------------------------------------

    pub(super) fn read(mut self: Pin<&mut Self>, key: &str) {
        let handle = self.handle();
        self.as_mut().end_capture(false);
        {
            let mut state = self.as_mut().rust_mut();
            state.save_refused.clear();
            state.key = key.to_owned();
            state.rules.reset_values();
            state.rules.set_pane_held(Vec::new());
            state.rules.set_has_sensitivity(false);
            state.rules.set_left_out(Vec::new());
        }
        self.as_mut().drain();
        // The device's axes: the list (opened for the device) and Copy to other axes.
        let axes = be(handle, "axes", "axes", Vec::new())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        self.as_mut().rust_mut().axes = axes;
        let read = be(handle, "_read", "read", vec![json!(key)]).unwrap_or(Value::Null);
        let found = read.get("parsed").and_then(Value::as_bool) == Some(true)
            && read.get("item").and_then(Value::as_bool) == Some(true);
        if !found {
            self.as_mut().rust_mut().title = "Sensitivity".to_owned();
            self.as_mut().rust_mut().rules.finish_read();
            self.as_mut().sync_item();
            self.as_mut().quiet(|rules| rules.sync_poll());
            self.emit_all();
            return;
        }
        {
            let mut state = self.as_mut().rust_mut();
            state.title = str_of(&read, "title");
            let rules = &mut state.rules;
            rules.set_has_sensitivity(read.get("has").and_then(Value::as_bool) == Some(true));
            for slot in Slot::ALL {
                let Some(curve) = read.get(slot.name()).filter(|v| !v.is_null()) else {
                    continue;
                };
                if str_of(curve, "kind") == "advanced" {
                    let id = rules.new_id();
                    if let Some(adv) = curve.get("adv").and_then(|a| adv_of(a, id)) {
                        rules.read_advanced(slot, adv);
                    }
                } else {
                    let shape = win::parse_shape(&str_of(curve, "shape"));
                    let end = win::parse_gentle_end(&str_of(curve, "gentle_end"));
                    if let (Some(shape), Some(end)) = (shape, end) {
                        rules.read_basic(
                            slot,
                            shape,
                            end,
                            int_of(curve, "curvature"),
                            int_of(curve, "output_range"),
                        );
                    }
                }
            }
            if let Some(button) = read.get("button").filter(|v| !v.is_null()) {
                let made = rules.make_button(&str_of(button, "ident"), &str_of(button, "name"));
                let works = Works::parse(&str_of(&read, "works")).unwrap_or(Works::Held);
                rules.read_precision(made, works);
            }
            rules.finish_read();
            let left_out: Vec<String> = read
                .get("left_out")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            rules.set_left_out(left_out);
        }
        self.as_mut().drain();
        be(handle, "_connect_feed", "connect_feed", Vec::new());
        let live = be(handle, "_cached_live", "cached_live", Vec::new())
            .and_then(|v| as_num(&v))
            .unwrap_or(f64::NAN);
        {
            let mut state = self.as_mut().rust_mut();
            state.live_pending = None;
            state.rules.set_live(live);
        }
        self.as_mut().do_refresh();
        self.emit_all();
    }

    /// `refresh()`: reads the Run state again (Save off while it runs).
    pub(super) fn do_refresh(mut self: Pin<&mut Self>) {
        let handle = self.handle();
        let running = be_bool(handle, "refresh", "running", Vec::new());
        let changed = running != self.rust().rules.running();
        let mut seeded = None;
        if changed && self.rust().live_pending.is_none() {
            let key = self.rust().key.clone();
            if be_bool(handle, "refresh", "item_present", vec![json!(key)]) {
                seeded = be(handle, "refresh", "cached_live", Vec::new()).and_then(|v| as_num(&v));
            }
        }
        self.as_mut().sync_item();
        self.quiet(|rules| {
            rules.refresh(running, seeded);
        });
    }

    pub(super) fn after(mut self: Pin<&mut Self>, done: bool) {
        if done {
            // Read back what was written (ids, ticks, names).
            let key = self.rust().key.clone();
            self.as_mut().open_key(&key);
        }
        self.saved(done);
    }

    pub(super) fn open_key(mut self: Pin<&mut Self>, key: &str) {
        let handle = self.handle();
        self.as_mut().read(key);
        self.as_mut().quiet(|rules| rules.clear_history());
        let title = self.rust().title.clone();
        be(handle, "open", "trace_opened", vec![json!(title)]);
    }

    /// The shown axis's unsaved edits kept under its key (nothing kept without edits).
    pub(super) fn park_shown(mut self: Pin<&mut Self>) {
        let key = self.rust().key.clone();
        if key.is_empty() {
            return;
        }
        if let Some(parked) = self.as_mut().quiet(Rules::park) {
            self.as_mut().rust_mut().parked.insert(key, parked);
        }
    }

    /// Shows `key`: read from the profile, then its kept edits (and their Undo) on top.
    pub(super) fn show_axis(mut self: Pin<&mut Self>, key: &str) {
        let handle = self.handle();
        let parked = self.as_mut().rust_mut().parked.remove(key);
        self.as_mut().read(key);
        match parked {
            Some(parked) => self.as_mut().quiet(|rules| rules.unpark(parked)),
            None => self.as_mut().quiet(|rules| rules.clear_history()),
        }
        let title = self.rust().title.clone();
        be(handle, "open", "trace_opened", vec![json!(title)]);
    }

    /// The kept axes' keys in write order: the list's order, then any kept key the list no
    /// longer holds (it still gets written).
    pub(super) fn kept_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .axis_keys()
            .into_iter()
            .filter(|key| self.rust().parked.contains_key(key))
            .collect();
        let extra: Vec<String> = self
            .rust()
            .parked
            .keys()
            .filter(|key| !keys.contains(*key))
            .cloned()
            .collect();
        keys.extend(extra);
        keys
    }

    /// The device's axis keys in the list's order.
    pub(super) fn axis_keys(&self) -> Vec<String> {
        self.rust()
            .axes
            .iter()
            .map(|row| str_of(row, "key"))
            .collect()
    }

    pub(super) fn pane_block(mut self: Pin<&mut Self>, keys: &[String]) -> bool {
        let handle = self.handle();
        let Some(answer) = be(handle, "_pane_blocks", "pane_block", vec![json!(keys)]) else {
            return false;
        };
        if answer.get("blocked").and_then(Value::as_bool) != Some(true) {
            return false;
        }
        let held: Vec<String> = answer
            .get("held")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        self.as_mut().rust_mut().rules.set_pane_held(held);
        self.emit_changed();
        true
    }

    pub(super) fn take_button(mut self: Pin<&mut Self>, spec: Value) {
        let handle = self.handle();
        let Some(made) = be(handle, "_take", "make_button", vec![spec]) else {
            return;
        };
        let button = self
            .as_mut()
            .rust_mut()
            .rules
            .make_button(&str_of(&made, "ident"), &str_of(&made, "name"));
        self.as_mut().sync_item();
        self.as_mut().quiet(|rules| rules.take_button(button));
        self.end_capture(true);
    }
}
