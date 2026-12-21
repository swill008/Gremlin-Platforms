// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: Revert to saved, Save and Remove.

use super::*;

impl qobject::SensitivityWindowModel {
    pub(super) fn revert_to_saved(mut self: Pin<&mut Self>) {
        let key = self.rust().key.clone();
        if key.is_empty() {
            return;
        }
        self.as_mut().quiet(|rules| {
            rules.commit_step();
            rules.trace_line("Revert to Saved");
        });
        self.as_mut().read(&key);
        self.quiet(|rules| rules.commit_step());
    }

    /// Writes every axis with unsaved edits, one Undo step each (S156; D-05-KEPT-EDITS, 3a):
    /// the kept axes in the list's order, each shown and written as it was left, then the
    /// shown one. Every edited axis is checked first (`problem_text`): with a problem on any,
    /// nothing is written. An axis whose write then fails stays shown with its edits, and the
    /// axes not reached yet keep theirs.
    pub(super) fn save(mut self: Pin<&mut Self>) -> bool {
        if self.rust().parked.is_empty() {
            return self.save_shown(true);
        }
        // Every edited axis is checked before any is written: one with a problem, nothing is.
        self.as_mut().do_refresh();
        if self.rust().layout == 0 {
            return false;
        }
        let problem = self.problem_text();
        if !problem.is_empty() {
            log::info!("Sensitivity: not saved: {problem}");
            self.saved(false);
            return false;
        }
        // The kept axes' axis rows and open action editors too (asked here only, not live).
        let handle = self.handle();
        let mut written = Vec::new();
        if self.rust().rules.dirty() {
            written.push(self.rust().key.clone());
        }
        written.extend(self.kept_keys());
        let problem = win::kept_write_problem(
            &self.rust().axes,
            &written,
            &mut |key| be_bool(handle, "save", "item_present", vec![json!(key)]),
            &mut |key| be_bool(handle, "save", "pane_holds", vec![json!([key])]),
        );
        if !problem.is_empty() {
            self.refuse_save(problem);
            return false;
        }
        let shown = self.rust().key.clone();
        self.as_mut().park_shown();
        let keys = self.kept_keys();
        for key in keys {
            self.as_mut().show_axis(&key);
            if !self.as_mut().save_shown(false) {
                return false;
            }
        }
        self.as_mut().show_axis(&shown);
        self.saved(true);
        true
    }

    /// Writes the shown axis, one Undo step (S156); `reopen`: read it back and tell the window
    /// (`after`).
    pub(super) fn save_shown(mut self: Pin<&mut Self>, reopen: bool) -> bool {
        let handle = self.handle();
        self.as_mut().do_refresh();
        if self.rust().layout == 0 {
            return false;
        }
        let problem = self.problem_text();
        if !problem.is_empty() {
            log::info!("Sensitivity: not saved: {problem}");
            self.saved(false);
            return false;
        }
        let mut keys = vec![self.rust().key.clone()];
        keys.retain(|key| be_bool(handle, "save", "item_present", vec![json!(key)]));
        if self.as_mut().pane_block(&keys) {
            self.saved(false);
            return false;
        }
        let state = {
            let rules = &self.rust().rules;
            let button = rules.button().map(|b| b.ident.clone());
            json!({
                "precision_on": rules.precision_on(),
                "button": button,
                "works": rules.works(),
                "shape": rules.shape(),
                "gentle_end": rules.gentle_end(),
                "normal": [rules.normal_curvature(), rules.normal_output()],
                "precision": [rules.precision_curvature(), rules.precision_output()],
                "kind": {
                    "normal": rules.kind(Slot::Normal).name(),
                    "precision": rules.kind(Slot::Precision).name(),
                },
            })
        };
        let done = be_bool(handle, "save", "save_write", vec![json!(keys), state]);
        trace_lines(
            handle,
            vec![format!(
                "Save: {} ({} axes)",
                if done { "written" } else { "failed" },
                keys.len()
            )],
        );
        if reopen || !done {
            self.after(done);
        }
        done
    }

    /// Takes the window's pieces off the axis, keeps the rest (S159).
    pub(super) fn remove(mut self: Pin<&mut Self>) -> bool {
        let handle = self.handle();
        self.as_mut().do_refresh();
        if self.rust().layout == 0 {
            return false;
        }
        let key = self.rust().key.clone();
        if self.rust().rules.running()
            || !be_bool(handle, "remove", "item_present", vec![json!(key)])
        {
            self.saved(false);
            return false;
        }
        if !self.rust().rules.has_sensitivity() {
            return false;
        }
        if self.as_mut().pane_block(std::slice::from_ref(&key)) {
            self.saved(false);
            return false;
        }
        let done = be_bool(
            handle,
            "remove",
            "remove_write",
            vec![json!(key), Value::Null],
        );
        trace_lines(
            handle,
            vec![format!("Remove: {}", if done { "done" } else { "failed" })],
        );
        self.after(done);
        done
    }
}
