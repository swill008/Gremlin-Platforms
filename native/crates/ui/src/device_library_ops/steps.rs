// SPDX-License-Identifier: GPL-3.0-only

//! Undo and Redo steps (`library_undo.Steps`, 10 S53).

use std::sync::{Arc, Mutex, Weak};

use serde_json::{json, Value};

use super::backend::{Backend, Failure};
use crate::device_library_window::{get, py_str, truthy};

/// A step's own Undo or Redo (Copy, Swap, Change vJoy Output, Make Active). The flag: the
/// user said yes to the Undo's question (10 S41: files saved again since the change).
pub type Own = Arc<dyn Fn(&dyn Backend, bool) -> Result<Value, Failure> + Send + Sync>;

struct Step {
    ids: Vec<String>,
    title: String,
    undo: Option<Own>,
    redo: Option<Own>,
}

#[derive(Default)]
struct StepLists {
    done: Vec<Arc<Step>>,
    undone: Vec<Arc<Step>>,
}

/// One session's Undo and Redo steps (`library_undo.Steps`, S53). History's Clear empties
/// every live one ([`history_cleared`]) and tells its listener.
#[derive(Default)]
pub struct Steps {
    lists: Mutex<StepLists>,
    on_cleared: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

static ALL_STEPS: Mutex<Vec<Weak<Steps>>> = Mutex::new(Vec::new());

/// History was cleared (`library_undo._history_cleared`): every live Steps empties and tells
/// its listener. Any thread.
pub fn history_cleared() {
    let live: Vec<Arc<Steps>> = {
        let mut all = ALL_STEPS.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|w| w.strong_count() > 0);
        all.iter().filter_map(Weak::upgrade).collect()
    };
    for steps in live {
        steps.clear();
    }
}

/// `" ".join(text.split())`.
fn clean_title(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Steps {
    pub fn new() -> Arc<Steps> {
        let steps = Arc::new(Steps::default());
        let mut all = ALL_STEPS.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|w| w.strong_count() > 0);
        all.push(Arc::downgrade(&steps));
        steps
    }

    fn lists(&self) -> std::sync::MutexGuard<'_, StepLists> {
        self.lists.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Who hears that History's Clear emptied the steps (the model's `stepsChanged`).
    #[cfg(test)]
    pub fn set_on_cleared(&self, listener: Box<dyn Fn() + Send + Sync>) {
        *self.on_cleared.lock().unwrap_or_else(|e| e.into_inner()) = Some(listener);
    }

    /// No Undo or Redo any more: History was cleared.
    pub fn clear(&self) {
        {
            let mut lists = self.lists();
            lists.done.clear();
            lists.undone.clear();
        }
        let listener = self.on_cleared.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tell) = listener.as_ref() {
            tell();
        }
    }

    /// `note`: the action that started at `since` has ended. What History recorded since then
    /// is one step; `undo`/`redo` put it back and do it again instead of History. Nothing
    /// recorded and no undo: no step. A step clears Redo.
    pub fn note(
        &self,
        be: &dyn Backend,
        since: f64,
        title: &str,
        undo: Option<Own>,
        redo: Option<Own>,
    ) -> Result<bool, Failure> {
        let found = match be.call("recorded_since", vec![json!(since)])? {
            Value::Array(list) => list,
            _ => Vec::new(),
        };
        if found.is_empty() && undo.is_none() {
            return Ok(false);
        }
        let mut title = title.to_owned();
        if title.is_empty() && !found.is_empty() {
            let named = found
                .iter()
                .find(|e| {
                    matches!(
                        get(e, "kind").and_then(Value::as_str),
                        Some("group" | "library")
                    )
                })
                .unwrap_or(&found[0]);
            title = match get(named, "title") {
                Some(t) if truthy(Some(t)) => py_str(t),
                _ => String::new(),
            };
        }
        let step = Arc::new(Step {
            ids: found
                .iter()
                .map(|e| py_str(get(e, "id").unwrap_or(&Value::Null)))
                .collect(),
            title: clean_title(&title),
            undo,
            redo,
        });
        let mut lists = self.lists();
        lists.done.push(step);
        lists.undone.clear();
        Ok(true)
    }

    fn text(word: &str, steps: &[Arc<Step>]) -> String {
        match steps.last() {
            None => String::new(),
            Some(step) if step.title.is_empty() => word.to_owned(),
            Some(step) => format!("{word} {}", step.title),
        }
    }

    /// Edit > Undo: "Undo <title>" ("" when there is nothing).
    pub fn undo_text(&self) -> String {
        Self::text("Undo", &self.lists().done)
    }

    /// Edit > Redo: "Redo <title>" ("" when there is nothing).
    pub fn redo_text(&self) -> String {
        Self::text("Redo", &self.lists().undone)
    }

    fn run(step: &Step, which: &str, be: &dyn Backend, anyway: bool) -> Result<Value, Failure> {
        let own = if which == "before" {
            &step.undo
        } else {
            &step.redo
        };
        if let Some(own) = own {
            let out = own(be, anyway)?;
            return Ok(if out.is_object() {
                out
            } else {
                json!({"ok": truthy(Some(&out))})
            });
        }
        if step.ids.is_empty() {
            return Ok(json!({"ok": false, "error": "That change can't be put back."}));
        }
        be.call(
            "put_back",
            vec![json!(step.ids), json!(which), json!(step.title)],
        )
    }

    /// The newest step's "before"; it moves to Redo. The lock is let go while it runs.
    /// `anyway`: the user said yes to its question; an answer that asks (`ask`) keeps the step.
    pub fn undo(&self, be: &dyn Backend, anyway: bool) -> Result<Value, Failure> {
        let Some(step) = self.lists().done.last().cloned() else {
            return Ok(json!({"ok": false, "error": "There's nothing to undo."}));
        };
        let out = Self::run(&step, "before", be, anyway)?;
        if truthy(get(&out, "ok")) {
            let mut lists = self.lists();
            if lists.done.last().is_some_and(|s| Arc::ptr_eq(s, &step)) {
                if let Some(s) = lists.done.pop() {
                    lists.undone.push(s);
                }
            }
        }
        Ok(out)
    }

    /// The last undone step's "after"; it moves back to Undo.
    pub fn redo(&self, be: &dyn Backend) -> Result<Value, Failure> {
        let Some(step) = self.lists().undone.last().cloned() else {
            return Ok(json!({"ok": false, "error": "There's nothing to redo."}));
        };
        let out = Self::run(&step, "after", be, false)?;
        if truthy(get(&out, "ok")) {
            let mut lists = self.lists();
            if lists.undone.last().is_some_and(|s| Arc::ptr_eq(s, &step)) {
                if let Some(s) = lists.undone.pop() {
                    lists.done.push(s);
                }
            }
        }
        Ok(out)
    }
}
