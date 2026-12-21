// SPDX-License-Identifier: GPL-3.0-only

//! The model's state ([`Ops`]): the list ([`Library`]) and the changes, plans and steps, with
//! its properties, the list's read and the size measure. The rest of its methods are in
//! the files of this folder, one per subject: quick writes, changes, plans, Undo steps,
//! Remove from Library, small reads.

mod changes;
mod plans;
mod queries;
mod quick;
mod removal;
mod undo;

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{json, Map, Value};

use super::backend::{Backend, STICK_GONE_TEXT};
use super::effects::Effect;
use super::reads::BackendReads;
use super::steps::Steps;
use super::work::Work;
use crate::device_library_window::{result, Library};

/// An action recorded for Undo with its own Undo and Redo (`_action`).
#[derive(Clone, Debug)]
pub struct Action {
    title: String,
    work: Work,
}

#[derive(Clone, Debug)]
struct Plan {
    ticket: i64,
    method: String,
    args: Vec<Value>,
}

#[derive(Clone, Debug, Default)]
struct PlanTimer {
    active: bool,
    generation: u64,
}

/// What the last refresh read: the devices and the settings.
type LastRead = (Vec<Value>, Option<Map<String, Value>>);

/// The model's state: the list ([`Library`]) and the changes, plans and steps.
pub struct Ops {
    pub lib: Library,
    ticket: i64,
    busy_op: String,
    busy_keys: Vec<String>,
    since: Option<f64>,
    action: Option<Action>,
    /// op -> the newest plan asked for, in the order first asked (Python's dict).
    plans: Vec<(String, Plan)>,
    plan_running: HashSet<String>,
    timers: Vec<(String, PlanTimer)>,
    /// The History group a Remove from Library is recorded in (S51-S52).
    group: String,
    sizing: bool,
    resize: bool,
    /// Counts the reads of the list that brought something new (QML's `revision`).
    revision: i32,
    /// The `devices()` and `settings()` of the last read.
    last_read: Option<LastRead>,
    /// The next read counts even when its JSON is the same: the stick or the open profile may
    /// have changed.
    stale: bool,
    pub steps: Arc<Steps>,
    out: Vec<Effect>,
}

impl Default for Ops {
    fn default() -> Self {
        Self::new()
    }
}

impl Ops {
    pub fn new() -> Ops {
        Ops {
            lib: Library::new(),
            ticket: 0,
            busy_op: String::new(),
            busy_keys: Vec::new(),
            since: None,
            action: None,
            plans: Vec::new(),
            plan_running: HashSet::new(),
            timers: Vec::new(),
            group: String::new(),
            sizing: false,
            resize: false,
            revision: 0,
            last_read: None,
            stale: false,
            steps: Steps::new(),
            out: Vec::new(),
        }
    }

    /// The effects so far, in order; the host performs them.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.out)
    }

    fn emit(&mut self, effect: Effect) {
        self.out.push(effect);
    }

    fn result(&mut self, op: &str, value: &Value) {
        let res = result(op, value);
        self.emit(Effect::Result(res));
    }

    /// `changed` after a list or selection rule ran.
    pub fn out_changed(&mut self) {
        self.emit(Effect::Changed);
    }

    /// `result(_result(op, value))` for a refusal the shell decides (a wrong file type).
    pub fn out_result(&mut self, op: &str, value: Value) {
        self.result(op, &value);
    }

    // | Properties

    pub fn busy(&self) -> bool {
        self.lib.busy
    }

    pub fn revision(&self) -> i32 {
        self.revision
    }

    /// The next [`refresh`](Self::refresh) raises `revision` even when it reads the same
    /// lists (the stick, a module file or the open profile may have changed).
    pub fn mark_stale(&mut self) {
        self.stale = true;
    }

    /// `import_configuration` onto a stick that is not in the list any more: refused, never a
    /// separate device. True when it was refused (its Result went out).
    pub fn refuse_missing_stick(&mut self, stick_key: &str) -> bool {
        if stick_key.is_empty() || self.lib.device(stick_key).is_some() {
            return false;
        }
        self.result("import", &json!({"ok": false, "error": STICK_GONE_TEXT}));
        true
    }

    pub fn busy_keys(&self) -> &[String] {
        &self.busy_keys
    }

    pub fn busy_op(&self) -> &str {
        &self.busy_op
    }

    pub fn planning(&self) -> bool {
        !self.plans.is_empty() || !self.plan_running.is_empty()
    }

    pub fn group(&self) -> &str {
        &self.group
    }

    fn timer(&mut self, op: &str) -> &mut PlanTimer {
        if let Some(at) = self.timers.iter().position(|(o, _)| o == op) {
            return &mut self.timers[at].1;
        }
        self.timers.push((op.to_owned(), PlanTimer::default()));
        let last = self.timers.len() - 1;
        &mut self.timers[last].1
    }

    /// A plan for `op` waits and its timer has fired (`timer is not None and not
    /// timer.isActive()`).
    pub fn plan_waiting(&self, op: &str) -> bool {
        self.plans.iter().any(|(o, _)| o == op)
            && self.timers.iter().any(|(o, t)| o == op && !t.active)
    }

    // | Reading the Library

    /// `refresh`: reads the Library again; while a change runs it waits for it.
    pub fn refresh(&mut self, be: &dyn Backend) {
        if self.lib.busy {
            return;
        }
        let devices = match be.call("devices", vec![]) {
            Ok(Value::Array(list)) => Some(list),
            Ok(_) => {
                log::error!(target: "system", "Device Library: list failed");
                None
            }
            Err(f) => {
                f.log("Device Library: list failed");
                None
            }
        };
        let settings = match be.call("settings", vec![]) {
            Ok(Value::Object(map)) => Some(map),
            Ok(_) => {
                log::error!(target: "system", "Device Library: settings failed");
                None
            }
            Err(f) => {
                f.log("Device Library: settings failed");
                None
            }
        };
        let stale = std::mem::take(&mut self.stale);
        let read = (devices.clone().unwrap_or_default(), settings.clone());
        if !stale && self.last_read.as_ref() == Some(&read) {
            self.measure();
            return;
        }
        self.last_read = Some(read);
        self.lib.refresh(devices, settings, &mut BackendReads(be));
        self.revision += 1;
        self.emit(Effect::Changed);
        self.emit(Effect::RevisionChanged);
        self.emit(Effect::StatusChanged);
        self.measure();
    }

    /// `_measure`: the Library's size on disk, measured in the background (S4).
    fn measure(&mut self) {
        if self.sizing {
            self.resize = true;
            return;
        }
        self.sizing = true;
        self.resize = false;
        self.emit(Effect::Measure);
    }

    /// The size thread could not start.
    pub fn measure_failed(&mut self) {
        self.sizing = false;
    }

    /// `_take_size`.
    pub fn take_size(&mut self, value: i64) {
        self.sizing = false;
        self.lib.take_size(value);
        self.emit(Effect::StatusChanged);
        if self.resize {
            self.measure();
        }
    }
}
