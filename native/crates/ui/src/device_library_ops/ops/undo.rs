// SPDX-License-Identifier: GPL-3.0-only

//! Undo and Redo steps (S53): `_take_step` and `undo` / `redo`.

use std::sync::{Arc, Mutex};

use serde_json::json;

use super::{Action, Ops};
use crate::device_library_ops::backend::{has, Backend, Failure};
use crate::device_library_ops::effects::Effect;
use crate::device_library_ops::steps::Own;
use crate::device_library_ops::work::{call, followed, grouped, last_change, PutBack, Work};
use crate::device_library_window::{get, truthy};

impl Ops {
    /// `_take_step`: the action that started at `since` has ended; what it recorded is a step
    /// for Undo. Copy, Swap, Change vJoy Output and Make Active (`action`) undo from the
    /// autosaves they kept and redo by running again.
    pub fn take_step(&mut self, be: &dyn Backend, since: Option<f64>, action: Option<Action>) {
        let Some(since) = since else {
            return;
        };
        let (mut undo, mut redo): (Option<Own>, Option<Own>) = (None, None);
        let title = action.as_ref().map(|a| a.title.clone()).unwrap_or_default();
        if let Some(action) = action {
            let kept = Arc::new(Mutex::new(last_change(be)));
            // What the last Undo changed, for the Redo after it.
            let put_back: Arc<Mutex<PutBack>> = Arc::default();
            let told = Arc::clone(&put_back);
            let undo_title = format!("Undid {}", action.title);
            let held = Arc::clone(&kept);
            undo = Some(Arc::new(move |be: &dyn Backend, anyway: bool| {
                let change = held.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let work = if has(be, "undo_change") {
                    // A yes to the Undo's question (S41): the files saved since go back too.
                    let mut args = vec![change];
                    if anyway {
                        args.push(json!(true));
                    }
                    call("undo_change", args)
                } else {
                    call("undo_last", vec![])
                };
                let out = grouped(be, &undo_title, work).run(be)?;
                if truthy(get(&out, "ok")) {
                    let changed = get(&out, "changed").filter(|c| c.is_array()).cloned();
                    *told.lock().unwrap_or_else(|e| e.into_inner()) =
                        changed.map(|c| (c, last_change(be)));
                }
                Ok(out)
            }));
            let (redo_title, work) = (action.title.clone(), action.work.clone());
            redo = Some(Arc::new(move |be: &dyn Backend, _anyway: bool| {
                let undone = put_back.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let again = followed(be, work.clone(), &undone);
                let out = grouped(be, &redo_title, again).run(be)?;
                if out.is_object() && truthy(get(&out, "ok")) {
                    let change = last_change(be);
                    *kept.lock().unwrap_or_else(|e| e.into_inner()) = change;
                }
                Ok(out)
            }));
        }
        if let Err(f) = self.steps.note(be, since, &title, undo, redo) {
            f.log("Device Library: no Undo step");
        }
        self.emit(Effect::StepsChanged);
    }

    /// `undo` / `redo`: 0 when there is nothing to put back or do again.
    pub fn undo(&mut self, be: &dyn Backend, redo: bool) -> Result<i64, Failure> {
        self.run_step(be, redo, false)
    }

    /// Undo after the user said yes to its question (files saved again since the change,
    /// 10 S41, question 8 a).
    pub fn undo_anyway(&mut self, be: &dyn Backend) -> Result<i64, Failure> {
        self.run_step(be, false, true)
    }

    fn run_step(&mut self, be: &dyn Backend, redo: bool, anyway: bool) -> Result<i64, Failure> {
        let text = if redo {
            self.steps.redo_text()
        } else {
            self.steps.undo_text()
        };
        if text.is_empty() {
            return Ok(0);
        }
        let steps = Arc::clone(&self.steps);
        let (op, work) = if redo {
            ("redo", Work::Redo(steps))
        } else {
            ("undo", Work::Undo(steps, anyway))
        };
        self.start(be, op, work, true, true, &[], "")
    }
}
