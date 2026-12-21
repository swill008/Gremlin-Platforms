// SPDX-License-Identifier: GPL-3.0-only

//! Remove from Library and Clear Setup: one History entry (S51-S52).

use serde_json::{json, Value};

use super::Ops;
use crate::device_library_ops::backend::{has, step_start, Backend, Failure};
use crate::device_library_ops::effects::Effect;
use crate::device_library_ops::work::Work;
use crate::device_library_window::{self as win, get, py_str, truthy};

impl Ops {
    /// `removalPlan`: what Remove from Library would remove.
    pub fn removal_plan(&self, be: &dyn Backend, key: &str) -> Value {
        match be.call("removal_plan", vec![json!(key)]) {
            Ok(Value::Object(map)) => Value::Object(map),
            Ok(v) if !truthy(Some(&v)) => json!({}),
            Ok(_) => {
                log::error!(target: "system", "Device Library: removal plan");
                win::removal_plan_fallback(self.lib.device(key))
            }
            Err(f) => {
                f.log("Device Library: removal plan");
                win::removal_plan_fallback(self.lib.device(key))
            }
        }
    }

    fn what(&self, be: &dyn Backend, key: &str) -> String {
        let plan = self.removal_plan(be, key);
        for name in ["shown", "name"] {
            if let Some(v) = get(&plan, name).filter(|v| truthy(Some(v))) {
                return py_str(v);
            }
        }
        "a device".to_owned()
    }

    /// `self._group = begin_group(title)`, `self._since = started()`, then the time limit.
    /// Python raised out of the slot when either raised (the group stays as far as it got).
    fn begin_group(&mut self, be: &dyn Backend, title: &str) -> Result<(), Failure> {
        let token = py_str(&be.call("begin_group", vec![json!(title)])?);
        self.group = token.clone();
        self.since = Some(step_start(be)?);
        // A window that never ends it doesn't hold History's records.
        self.emit(Effect::GroupTimer { token });
        Ok(())
    }

    /// `beginRemove`: everything recorded on the Qt thread from now joins one History entry
    /// until that removal's result, or [`end_remove`](Self::end_remove).
    pub fn begin_remove(&mut self, be: &dyn Backend, keys: &[Value]) -> Result<(), Failure> {
        if !has(be, "history") {
            return Ok(());
        }
        self.end_remove(be)?;
        let clean: Vec<String> = keys.iter().map(py_str).filter(|k| !k.is_empty()).collect();
        let what = if clean.len() == 1 {
            self.what(be, &clean[0])
        } else {
            format!("{} devices", clean.len())
        };
        self.begin_group(be, &format!("Removed {what} from the Device Library"))
    }

    /// `beginClearSetup` (S52): Clear Setup's autosave and module file delete are one entry.
    pub fn begin_clear_setup(&mut self, be: &dyn Backend, key: &str) -> Result<(), Failure> {
        if !has(be, "history") {
            return Ok(());
        }
        self.end_remove(be)?;
        let what = self.what(be, key);
        self.begin_group(be, &format!("Cleared the setup of {what}"))
    }

    pub fn end_remove(&mut self, be: &dyn Backend) -> Result<(), Failure> {
        let token = self.group.clone();
        self.end(be, &token)
    }

    /// `_end(token)`: the group's end (a stale token is ignored). Python let `end_group`'s
    /// raise escape (the group is already let go then, no step is taken).
    pub fn end(&mut self, be: &dyn Backend, token: &str) -> Result<(), Failure> {
        if token.is_empty() || token != self.group || !has(be, "history") {
            return Ok(());
        }
        self.group.clear();
        be.call("end_group", vec![json!(token)])?;
        if !self.lib.busy {
            // Clear Setup ends here, with no change of the model's own.
            let since = self.since.take();
            self.take_step(be, since, None);
        }
        Ok(())
    }

    /// `_removing(fn, *args)`'s targets: each key's (name, guid) now.
    pub fn removing(&self, inner: Work, keys: Vec<String>) -> Work {
        let targets = keys
            .iter()
            .map(|k| (k.clone(), self.lib.target(k)))
            .collect();
        Work::Removing {
            inner: Box::new(inner),
            keys,
            targets,
        }
    }
}
