// SPDX-License-Identifier: GPL-3.0-only

//! Changes, one at a time: `_start` and the three parts of `_finish`; the open profile's row
//! for `profilesUsing`.

use serde_json::{json, Value};

use super::{Action, Ops};
use crate::device_library_ops::backend::{step_start, Backend, Failure};
use crate::device_library_ops::effects::Effect;
use crate::device_library_ops::work::{grouped, Job, Work};
use crate::device_library_window::{self as win, get, result, truthy, BUSY_TEXT, NOT_STEPS};

impl Ops {
    /// `_start`: a change (or, `change` false, background work); its Result comes back with
    /// op and the returned ticket. A change is refused while another runs (0). `title`:
    /// one History entry, undone from its autosaves and redone by running it again.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        be: &dyn Backend,
        op: &str,
        work: Work,
        change: bool,
        main: bool,
        keys: &[String],
        title: &str,
    ) -> Result<i64, Failure> {
        if change && self.lib.busy {
            self.result(op, &json!({"ok": false, "error": BUSY_TEXT}));
            return Ok(0);
        }
        self.ticket += 1;
        let ticket = self.ticket;
        let mut work = work;
        if change {
            self.lib.busy = true;
            self.busy_op = op.to_owned();
            self.busy_keys = keys.iter().filter(|k| !k.is_empty()).cloned().collect();
            self.emit(Effect::BusyChanged);
            if !NOT_STEPS.contains(&op) {
                if self.since.is_none() {
                    // Python raised here: busy stays on, nothing runs.
                    self.since = Some(step_start(be)?);
                }
                if !title.is_empty() {
                    self.action = Some(Action {
                        title: title.to_owned(),
                        work: work.clone(),
                    });
                    work = grouped(be, title, work);
                }
            }
        }
        let job = Job {
            op: op.to_owned(),
            ticket,
            work,
            change,
        };
        self.emit(if main {
            Effect::Main(job)
        } else {
            Effect::Thread(job)
        });
        Ok(ticket)
    }

    /// `_finish`'s start: a Remove from Library's group ends, busy goes off. Returns the
    /// Result map (Python raised out of `_finish` when the group's end raised).
    pub fn finish_begin(
        &mut self,
        be: &dyn Backend,
        op: &str,
        ticket: i64,
        value: &Value,
        change: bool,
    ) -> Result<Value, Failure> {
        let mut res = result(op, value);
        if let Value::Object(map) = &mut res {
            map.insert("ticket".to_owned(), json!(ticket));
        }
        if op == "remove" || op == "deleteMany" {
            self.end_remove(be)?;
        }
        if change {
            self.lib.busy = false;
            self.busy_op.clear();
            self.busy_keys.clear();
            self.emit(Effect::BusyChanged);
        }
        Ok(res)
    }

    /// `_finish`'s step for Undo (a change only).
    pub fn finish_step(&mut self, be: &dyn Backend, op: &str, res: &Value) {
        if NOT_STEPS.contains(&op) {
            self.emit(Effect::StepsChanged);
        } else {
            let action = self.action.take();
            let since = self.since.take();
            let ok = truthy(get(res, "ok"));
            self.take_step(be, since, if ok { action } else { None });
        }
    }

    /// `_finish`'s end: the Result. Returns the plans that waited for a change.
    pub fn finish_end(&mut self, res: Value, change: bool) -> Vec<String> {
        self.emit(Effect::Result(res));
        if change {
            self.plans.iter().map(|(op, _)| op.clone()).collect()
        } else {
            Vec::new()
        }
    }

    /// `profilesUsing`: the open profile's row is read here; the saved ones in the background.
    pub fn profiles_using(&mut self, be: &dyn Backend, guids: &[Value], always_open: bool) -> i64 {
        let clean = win::clean_guids(guids);
        let row = match be.call("open_profile_row", vec![json!(clean), json!(true)]) {
            Ok(Value::Null) => None,
            Ok(v) => Some(v),
            Err(f) => {
                f.log("Device Library: open profile");
                None
            }
        };
        let (open_path, row) = win::profiles_open_row(row.as_ref(), always_open);
        let work = Work::Profiles {
            guids: clean,
            open_path,
            row,
        };
        // Background work (no change) never takes a start time: it can't fail.
        self.start(be, "profiles", work, false, false, &[], "")
            .unwrap_or(0)
    }
}
