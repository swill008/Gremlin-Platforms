// SPDX-License-Identifier: GPL-3.0-only

//! The quick writes, done at once on the Qt thread (S7, S13, S49): rename, Reset Name and `_now`.

use serde_json::{json, Value};

use super::Ops;
use crate::device_library_ops::backend::{step_start, Backend, Failure};
use crate::device_library_ops::effects::{Effect, Now};
use crate::device_library_window::{self as win, get, result, truthy, BUSY_TEXT};

impl Ops {
    /// `rename`: a device's name can't be empty; a configuration's can (10 S73).
    pub fn rename(&mut self, be: &dyn Backend, key: &str, name: &str) -> Result<Now, Failure> {
        let name = win::python_strip(name);
        if name.is_empty() && self.lib.kind(key) == "device" {
            self.result(
                "rename",
                &json!({"ok": false, "error": "The name can't be empty. Type a name and try again."}),
            );
            return Ok(Now::Refused);
        }
        self.now(be, "rename", "rename", vec![json!(key), json!(name)])
    }

    /// Reset Name (10 S68): the same quick write as `rename`, with no name to give.
    pub fn reset_name(&mut self, be: &dyn Backend, key: &str) -> Result<Now, Failure> {
        self.now(be, "resetName", "reset_name", vec![json!(key)])
    }

    /// `_now`'s start: a quick write on the Qt thread, refused while a change runs. Its step,
    /// refresh and Result follow in [`crate::device_library_ops::now`] (each sends its signal before the next runs).
    pub fn now(
        &mut self,
        be: &dyn Backend,
        op: &str,
        method: &str,
        args: Vec<Value>,
    ) -> Result<Now, Failure> {
        if self.lib.busy {
            self.result(op, &json!({"ok": false, "error": BUSY_TEXT}));
            return Ok(Now::Refused);
        }
        let since = step_start(be)?;
        let res = match be.call(method, args) {
            Ok(v) => result(op, &v),
            Err(f) => {
                let text = f.text.clone();
                f.log(&format!("Device Library: {op} failed"));
                result(op, &json!({"ok": false, "error": text}))
            }
        };
        Ok(Now::Ran(since, res))
    }

    /// `_now`'s end: the Result; true when it is ok.
    pub fn now_end(&mut self, res: Value) -> bool {
        let ok = truthy(get(&res, "ok"));
        self.emit(Effect::Result(res));
        ok
    }
}
