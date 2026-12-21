// SPDX-License-Identifier: GPL-3.0-only

//! Plans: only the newest asked for each op runs, once its ticks have settled.

use serde_json::{json, Value};

use super::{Ops, Plan};
use crate::device_library_ops::effects::Effect;
use crate::device_library_ops::work::PlanJob;
use crate::device_library_window::{result, PLAN_SETTLE_MS};

impl Ops {
    /// `_plan`: only the newest asked for each op runs, [`PLAN_SETTLE_MS`] after the last ask.
    pub fn plan(&mut self, op: &str, method: &str, args: Vec<Value>) -> i64 {
        self.plan_after(op, method, args, PLAN_SETTLE_MS)
    }

    /// A read the window waits for (what a configuration holds, its map, a comparison, what a
    /// file holds): the plan rule with nothing to settle, so it runs at the next turn of the
    /// event loop. Only the newest ticket of each op answers.
    pub fn read(&mut self, op: &str, method: &str, args: Vec<Value>) -> i64 {
        self.plan_after(op, method, args, 0)
    }

    fn plan_after(&mut self, op: &str, method: &str, args: Vec<Value>, delay_ms: u64) -> i64 {
        let was = self.planning();
        self.ticket += 1;
        let ticket = self.ticket;
        let plan = Plan {
            ticket,
            method: method.to_owned(),
            args,
        };
        match self.plans.iter_mut().find(|(o, _)| o == op) {
            Some(slot) => slot.1 = plan,
            None => self.plans.push((op.to_owned(), plan)),
        }
        let timer = self.timer(op);
        timer.generation += 1;
        timer.active = true;
        let generation = timer.generation;
        self.emit(Effect::PlanTimer {
            op: op.to_owned(),
            generation,
            delay_ms,
        });
        if !was {
            self.emit(Effect::PlanningChanged);
        }
        ticket
    }

    /// The settle timer fired; true when it is the op's current timer (then the plan runs).
    pub fn plan_fired(&mut self, op: &str, generation: u64) -> bool {
        let timer = self.timer(op);
        if !timer.active || timer.generation != generation {
            return false;
        }
        timer.active = false;
        true
    }

    /// `_run_plan`'s start: none while one of this op runs or a change does (the newest runs
    /// when that is back). The plan leaves the waiting ones and is marked running.
    pub fn begin_plan(&mut self, op: &str) -> Option<PlanJob> {
        if self.plan_running.contains(op) || self.lib.busy {
            return None;
        }
        let at = self.plans.iter().position(|(o, _)| o == op)?;
        let (_, plan) = self.plans.remove(at);
        self.plan_running.insert(op.to_owned());
        Some(PlanJob {
            op: op.to_owned(),
            ticket: plan.ticket,
            method: plan.method,
            args: plan.args,
        })
    }

    /// `_take_plan`'s first part: the Result. True when a newer plan of this op waits with its
    /// timer done (it runs now).
    pub fn take_plan(&mut self, op: &str, ticket: i64, value: &Value) -> bool {
        self.plan_running.remove(op);
        let mut res = result(op, value);
        if let Value::Object(map) = &mut res {
            map.insert("ticket".to_owned(), json!(ticket));
        }
        self.emit(Effect::Result(res));
        self.plan_waiting(op)
    }

    /// `_take_plan`'s end: `planningChanged` when nothing is planned any more.
    pub fn plans_settled(&mut self) {
        if !self.planning() {
            self.emit(Effect::PlanningChanged);
        }
    }
}
