// SPDX-License-Identifier: GPL-3.0-only

//! The host: who owns the state and performs the effects, and the steps that run a change,
//! a plan or a measure through it.

use std::sync::Arc;

use serde_json::{json, Value};

use super::backend::{raised, Backend, Failure};
use super::effects::{Effect, Now};
use super::ops::Ops;
use super::work::Job;
use crate::device_library_window::py_int;

/// Who owns the state and performs the effects: the cxx-qt model, or a test's driver.
pub trait Host {
    fn ops(&self) -> &std::cell::RefCell<Ops>;
    fn backend(&self) -> Arc<dyn Backend>;
    /// Performs the effects in order (signals, queued jobs, timers). Never called with the
    /// state borrowed.
    fn perform(&mut self, effects: Vec<Effect>);
    /// A refresh asked for while the state was borrowed (see [`refresh`]).
    fn refresh_later(&self) -> &std::cell::Cell<bool>;
}

/// Runs `step` on the state, then performs what it asked for; `None` when the state is
/// already borrowed (a call back from inside a backend call: logged and skipped). A refresh
/// asked for during the step runs at its end, before its signals go out.
pub fn with<T>(host: &mut dyn Host, step: impl FnOnce(&mut Ops, &dyn Backend) -> T) -> Option<T> {
    let be = host.backend();
    let (out, effects) = {
        let Ok(mut ops) = host.ops().try_borrow_mut() else {
            log::error!(target: "system", "Device Library: a call came back while the model was busy");
            return None;
        };
        let out = step(&mut ops, be.as_ref());
        while host.refresh_later().replace(false) {
            // Asked for by a notice (a name, a device): it counts as new.
            ops.mark_stale();
            ops.refresh(be.as_ref());
        }
        (out, ops.take_effects())
    };
    host.perform(effects);
    Some(out)
}

/// `refresh()` for a read that must count even when it finds the same lists: a change ended,
/// or the stick, a module file or the open profile may have changed.
pub fn refresh_stale(host: &mut dyn Host) {
    if let Ok(mut ops) = host.ops().try_borrow_mut() {
        ops.mark_stale();
    }
    refresh(host);
}

/// `refresh()`, called at once (a device's name changed, a device came or went), as Python
/// connected it. When it arrives from inside a step that has the state borrowed (an owner
/// that sends `deviceNamesChanged` while the model calls it, as a rename does), it can't run
/// there: the step holds the only `&mut` to the state, and a second one would alias it. It
/// runs at the end of that step instead, before the step's signals go out.
pub fn refresh(host: &mut dyn Host) {
    if host.ops().try_borrow_mut().is_err() {
        host.refresh_later().set(true);
        return;
    }
    with(host, |ops, be| ops.refresh(be));
}

/// `_now`: the quick write, then its step (stepsChanged), the refresh (changed) and the
/// Result, each sent before the next runs, as Python did. `slot` names it when Python raised.
pub fn now(
    host: &mut dyn Host,
    slot: &str,
    begin: impl FnOnce(&mut Ops, &dyn Backend) -> Result<Now, Failure>,
) -> bool {
    match with(host, begin) {
        Some(Ok(Now::Ran(since, res))) => {
            with(host, |ops, be| ops.take_step(be, Some(since), None));
            refresh(host);
            with(host, |ops, _| ops.now_end(res)).unwrap_or(false)
        }
        Some(Err(failure)) => {
            raised(slot, &failure);
            false
        }
        Some(Ok(Now::Refused)) | None => false,
    }
}

/// `on_main`: a change's work on the Qt thread inside `library_profiles.responsive()`, then
/// its end. Nothing is borrowed while it runs. Python's scope raising stopped `on_main` there
/// (the change stays busy, as it did).
pub fn run_main(host: &mut dyn Host, job: Job) {
    let be = host.backend();
    if let Err(failure) = be.call("responsive_enter", vec![]) {
        raised("on_main", &failure);
        return;
    }
    let value = job.execute(be.as_ref());
    finish(host, &job.op, job.ticket, &value, job.change);
    if let Err(failure) = be.call("responsive_exit", vec![]) {
        raised("on_main", &failure);
    }
}

/// `_finish`: a change's value is back (on the Qt thread). Busy goes off (busyChanged), the
/// step is taken (stepsChanged), the list is read again (changed), the Result goes out, each
/// sent before the next runs as Python did; then the plans asked for meanwhile run.
pub fn finish(host: &mut dyn Host, op: &str, ticket: i64, value: &Value, change: bool) {
    let res = match with(host, |ops, be| {
        ops.finish_begin(be, op, ticket, value, change)
    }) {
        Some(Ok(res)) => res,
        Some(Err(failure)) => {
            raised("_finish", &failure);
            return;
        }
        None => return,
    };
    if change {
        with(host, |ops, be| ops.finish_step(be, op, &res));
        refresh_stale(host);
    }
    let waiting = with(host, |ops, _| ops.finish_end(res, change)).unwrap_or_default();
    for plan_op in waiting {
        let ready = host
            .ops()
            .try_borrow()
            .is_ok_and(|ops| ops.plan_waiting(&plan_op));
        if ready {
            run_plan(host, &plan_op);
        }
    }
}

/// A plan's settle timer fired.
pub fn plan_timeout(host: &mut dyn Host, op: &str, generation: u64) {
    if with(host, |ops, _| ops.plan_fired(op, generation)) == Some(true) {
        run_plan(host, op);
    }
}

/// `_run_plan` and `_take_plan`: the plan runs on the Qt thread inside responsive(), with
/// nothing borrowed; its Result goes out; a newer plan of the op whose timer is done runs.
/// The scope raising is the plan's failure, as Python's `try` around it caught it.
pub fn run_plan(host: &mut dyn Host, op: &str) {
    let Some(Some(job)) = with(host, |ops, _| ops.begin_plan(op)) else {
        return;
    };
    let be = host.backend();
    let failed = |failure: Failure| {
        let text = failure.text.clone();
        failure.log(&format!("Device Library: {op} failed"));
        json!({"ok": false, "error": text})
    };
    let value = match be.call("responsive_enter", vec![]) {
        Err(failure) => failed(failure),
        Ok(_) => {
            let value = job.execute(be.as_ref());
            match be.call("responsive_exit", vec![]) {
                Ok(_) => value,
                Err(failure) => failed(failure),
            }
        }
    };
    let again = with(host, |ops, _| ops.take_plan(op, job.ticket, &value));
    if again == Some(true) {
        run_plan(host, op);
    }
    with(host, |ops, _| ops.plans_settled());
}

/// The Remove from Library group's time limit ran out (Python's single shot `_end`).
pub fn group_timeout(host: &mut dyn Host, token: &str) {
    if let Some(Err(failure)) = with(host, |ops, be| ops.end(be, token)) {
        raised("_end", &failure);
    }
}

/// The size measure's value is back.
pub fn take_size(host: &mut dyn Host, value: i64) {
    with(host, |ops, _| ops.take_size(value));
}

/// The size measure (on a program thread): `int(size_bytes())`, -1 when unknown.
pub fn measure(be: &dyn Backend) -> i64 {
    match be.call("size_bytes", vec![]) {
        Ok(v) => py_int(&v).unwrap_or(-1),
        Err(_) => -1,
    }
}
