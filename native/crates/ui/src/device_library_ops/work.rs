// SPDX-License-Identifier: GPL-3.0-only

//! What a change, a plan or a step runs: [`Work`] (Python's `fn(*args)` and its wrappers),
//! the [`Job`] and [`PlanJob`] that carry it to a thread, and the Redo rule that follows
//! the profiles an Undo changed.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use super::backend::{has, Backend, Failure};
use super::steps::Steps;
use crate::device_library_window::{self as win, get, py_str, truthy};

/// `self.api.library.last_change()`, `None` (null) when it fails.
pub(super) fn last_change(be: &dyn Backend) -> Value {
    be.call("last_change", vec![]).unwrap_or_else(|f| {
        f.log("Device Library: no last change");
        Value::Null
    })
}

/// What an Undo put back: the profiles it changed, and the change as it recorded itself.
pub(super) type PutBack = Option<(Value, Value)>;

/// A Copy, Make Active, Swap or Change vJoy Output run again (Redo, 10 S41): in the profiles
/// its Undo changed, under the names they have now. A file the change was never in stays as
/// it is.
pub(super) fn followed(be: &dyn Backend, work: Work, undone: &PutBack) -> Work {
    let Work::Call { method, mut args } = work else {
        return work;
    };
    let at = match method.as_str() {
        "copy" | "change_output" => 4,
        "swap" => 3,
        "make_active" => 1,
        _ => return Work::Call { method, args },
    };
    if let (Some((changed, last)), true) = (undone, args.len() > at) {
        let now = match be.call("follow_profiles", vec![changed.clone(), last.clone()]) {
            Ok(now @ Value::Array(_)) => now,
            Ok(_) => changed.clone(),
            Err(f) => {
                f.log("Device Library: the profiles' new names");
                changed.clone()
            }
        };
        // Make Active finds its profiles itself: they are one of its choices.
        match args[at].as_object_mut() {
            Some(choices) => {
                choices.insert("profiles".to_owned(), now);
            }
            None => args[at] = now,
        }
    }
    Work::Call { method, args }
}

/// What a change, a plan or a step runs (Python's `fn(*args)` and its wrappers).
#[derive(Clone)]
pub enum Work {
    /// `backend.method(*args)`.
    Call {
        method: String,
        args: Vec<Value>,
    },
    /// `_grouped(title, fn)`: one History entry named `title`.
    Grouped {
        title: String,
        inner: Box<Work>,
    },
    /// `_removing(fn, *args)`: then each removed device forgotten. `targets`: each key's
    /// (name, guid), read when the change was asked for.
    Removing {
        inner: Box<Work>,
        keys: Vec<String>,
        targets: Vec<(String, (String, String))>,
    },
    /// `setSettings`'s `apply`.
    Settings(Map<String, Value>),
    /// The flag: the user said yes to the Undo's question (10 S41).
    Undo(Arc<Steps>, bool),
    Redo(Arc<Steps>),
    /// `profilesUsing`'s background work.
    Profiles {
        guids: Vec<String>,
        open_path: String,
        row: Option<Value>,
    },
}

impl std::fmt::Debug for Work {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Work::Call { method, .. } => write!(f, "Call({method})"),
            Work::Grouped { title, inner } => write!(f, "Grouped({title}, {inner:?})"),
            Work::Removing { inner, .. } => write!(f, "Removing({inner:?})"),
            Work::Settings(_) => write!(f, "Settings"),
            Work::Undo(..) => write!(f, "Undo"),
            Work::Redo(_) => write!(f, "Redo"),
            Work::Profiles { .. } => write!(f, "Profiles"),
        }
    }
}

pub fn call(method: &str, args: Vec<Value>) -> Work {
    Work::Call {
        method: method.to_owned(),
        args,
    }
}

/// `_grouped(title, fn)`: `fn` itself when the owners have no History.
pub fn grouped(be: &dyn Backend, title: &str, work: Work) -> Work {
    if !has(be, "history") {
        return work;
    }
    Work::Grouped {
        title: title.to_owned(),
        inner: Box::new(work),
    }
}

impl Work {
    /// Runs it; a raise ends it there (the caller logs it once, as Python's `work()` did).
    pub fn run(&self, be: &dyn Backend) -> Result<Value, Failure> {
        match self {
            Work::Call { method, args } => be.call(method, args.clone()),
            Work::Grouped { title, inner } => {
                let token = be.call("begin_group", vec![json!(title)])?;
                let out = inner.run(be);
                be.call("end_group", vec![token])?;
                out
            }
            Work::Removing {
                inner,
                keys,
                targets,
            } => {
                let out = inner.run(be)?;
                if !has(be, "forget") || !out.is_object() || !truthy(get(&out, "ok")) {
                    return Ok(out);
                }
                let gone: Vec<String> = match get(&out, "removed") {
                    Some(Value::Array(list)) => list.iter().map(py_str).collect(),
                    _ => keys.clone(),
                };
                for key in gone {
                    let (name, guid) = targets
                        .iter()
                        .find(|(k, _)| *k == key)
                        .map(|(_, t)| t.clone())
                        .unwrap_or_default();
                    if !name.is_empty() || !guid.is_empty() {
                        be.call("forget", vec![json!(name), json!(guid)])?;
                    }
                }
                Ok(out)
            }
            Work::Settings(clean) => {
                be.call("set_settings", vec![Value::Object(clean.clone())])?;
                Ok(json!({"ok": true}))
            }
            Work::Undo(steps, anyway) => steps.undo(be, *anyway),
            Work::Redo(steps) => steps.redo(be),
            Work::Profiles {
                guids,
                open_path,
                row,
            } => {
                let found = if guids.is_empty() {
                    Vec::new()
                } else {
                    match be.call("saved_profiles_using", vec![json!(guids), json!(open_path)])? {
                        Value::Array(list) => list,
                        _ => Vec::new(),
                    }
                };
                Ok(win::profiles_result(row.as_ref(), &found))
            }
        }
    }
}

/// A change to run: `_start`'s `work()`.
#[derive(Debug, Clone)]
pub struct Job {
    pub op: String,
    pub ticket: i64,
    pub work: Work,
    /// A change (`busy` while it runs); `profilesUsing` is not.
    pub change: bool,
}

impl Job {
    /// `work()`: the value, or the error map after logging "Device Library: <op> failed".
    pub fn execute(&self, be: &dyn Backend) -> Value {
        match self.work.run(be) {
            Ok(value) => value,
            Err(f) => {
                let text = f.text.clone();
                f.log(&format!("Device Library: {} failed", self.op));
                json!({"ok": false, "error": text})
            }
        }
    }
}

/// A plan to run: `_run_plan`'s `fn(*args(paths))`.
#[derive(Debug, Clone)]
pub struct PlanJob {
    pub op: String,
    pub ticket: i64,
    pub method: String,
    pub args: Vec<Value>,
}

impl PlanJob {
    pub fn execute(&self, be: &dyn Backend) -> Value {
        let value = match be.call(&self.method, self.args.clone()) {
            Ok(v) => v,
            Err(f) => {
                let text = f.text.clone();
                f.log(&format!("Device Library: {} failed", self.op));
                json!({"ok": false, "error": text})
            }
        };
        if value.is_object() {
            value
        } else {
            json!({"ok": truthy(Some(&value))})
        }
    }
}
