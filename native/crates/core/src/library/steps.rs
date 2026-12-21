// SPDX-License-Identifier: GPL-3.0-only

//! Undo and Redo steps (S53; `library_undo.py`).

use super::*;

/// A History entry as the steps need it: its id and the kind that names it.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRef {
    pub id: String,
    pub kind: String,
    pub title: String,
    /// When it was recorded (clock seconds).
    pub at: f64,
}

/// History as the steps use it.
pub trait HistoryPort: Send + Sync {
    /// The entries recorded from `since` on, newest first.
    fn recorded_since(&self, since: f64) -> Vec<HistoryRef>;
    /// History's own Restore of one entry (`which` is "before" or "after");
    /// `Ok(note)` ("" for none) or `Err(message)`.
    fn restore(&self, id: &str, which: &str) -> Result<String, String>;
    /// Several entries put back are one History entry (`history.begin_group(
    /// history.restore_title({"title": title}, which), "modules", extra={"of": ids[0],
    /// "ofAll": ids, "restore": which})`): the group's token ("" for none).
    fn begin_group(&self, _title: &str, _which: &str, _ids: &[String]) -> String {
        String::new()
    }
    /// `history.end_group(token)`, after the last one (or the one that failed).
    fn end_group(&self, _token: &str) {}
}

/// A step's own Undo or Redo (Copy, Swap, Change vJoy Output, Restore).
pub type StepFn = Box<dyn Fn() -> LibResult + Send + Sync>;

struct Step {
    ids: Vec<String>,
    title: String,
    undo: Option<StepFn>,
    redo: Option<StepFn>,
}

/// Done steps and undone steps, newest last.
type StepLists = (Vec<Arc<Step>>, Vec<Arc<Step>>);

/// One session's Undo and Redo steps (`library_undo.Steps`).
pub struct Steps {
    history: Arc<dyn HistoryPort>,
    state: Mutex<StepLists>,
}

impl Steps {
    pub fn new(history: Arc<dyn HistoryPort>) -> Steps {
        Steps {
            history,
            state: Mutex::new((Vec::new(), Vec::new())),
        }
    }

    /// No Undo or Redo any more: History was cleared.
    pub fn clear(&self) {
        let mut s = lock(&self.state);
        s.0.clear();
        s.1.clear();
    }

    /// The action that started at `since` has ended. What History recorded
    /// since then is one step; `undo` / `redo` replace History's Restore
    /// (Copy, Swap, Change vJoy Output, Restore). Nothing recorded and no
    /// undo: no step. A step clears Redo.
    pub fn note(
        &self,
        since: f64,
        title: &str,
        undo: Option<StepFn>,
        redo: Option<StepFn>,
    ) -> bool {
        let found = self.history.recorded_since(since);
        if found.is_empty() && undo.is_none() {
            return false;
        }
        let mut title = title.to_owned();
        if title.is_empty() {
            if let Some(named) = found
                .iter()
                .find(|e| e.kind == "group" || e.kind == "library")
                .or_else(|| found.first())
            {
                title = named.title.clone();
            }
        }
        let step = Arc::new(Step {
            ids: found.iter().map(|e| e.id.clone()).collect(),
            title: clean(&title),
            undo,
            redo,
        });
        let mut s = lock(&self.state);
        s.0.push(step);
        s.1.clear();
        true
    }

    fn text(word: &str, steps: &[Arc<Step>]) -> String {
        match steps.last() {
            None => String::new(),
            Some(s) if s.title.is_empty() => word.to_owned(),
            Some(s) => format!("{word} {}", s.title),
        }
    }

    /// Edit › Undo: "Undo <title>" ("" when there is nothing).
    pub fn undo_text(&self) -> String {
        Self::text("Undo", &lock(&self.state).0)
    }

    /// Edit › Redo: "Redo <title>" ("" when there is nothing).
    pub fn redo_text(&self) -> String {
        Self::text("Redo", &lock(&self.state).1)
    }

    fn run(&self, step: &Step, which: &str) -> LibResult {
        let own = if which == "before" {
            &step.undo
        } else {
            &step.redo
        };
        if let Some(f) = own {
            return f();
        }
        if step.ids.is_empty() {
            return LibResult::bad("That change can't be put back.");
        }
        // "before": newest first as recorded; "after": oldest first.
        let order: Vec<&String> = if which == "before" {
            step.ids.iter().collect()
        } else {
            step.ids.iter().rev().collect()
        };
        let token = if order.len() > 1 {
            self.history.begin_group(&step.title, which, &step.ids)
        } else {
            String::new()
        };
        let mut notes = Vec::new();
        for id in order {
            match self.history.restore(id, which) {
                Ok(note) => {
                    if !note.is_empty() {
                        notes.push(note);
                    }
                }
                Err(message) => {
                    self.history.end_group(&token);
                    return LibResult::bad(message);
                }
            }
        }
        self.history.end_group(&token);
        LibResult {
            notes,
            ..LibResult::good()
        }
    }

    /// The newest step's "before"; it moves to Redo.
    pub fn undo(&self) -> LibResult {
        let step = lock(&self.state).0.last().cloned();
        let Some(step) = step else {
            return LibResult::bad("There's nothing to undo.");
        };
        let out = self.run(&step, "before");
        if out.ok {
            let mut s = lock(&self.state);
            if s.0.last().is_some_and(|l| Arc::ptr_eq(l, &step)) {
                if let Some(done) = s.0.pop() {
                    s.1.push(done);
                }
            }
        }
        out
    }

    /// The last undone step's "after"; it moves back to Undo.
    pub fn redo(&self) -> LibResult {
        let step = lock(&self.state).1.last().cloned();
        let Some(step) = step else {
            return LibResult::bad("There's nothing to redo.");
        };
        let out = self.run(&step, "after");
        if out.ok {
            let mut s = lock(&self.state);
            if s.1.last().is_some_and(|l| Arc::ptr_eq(l, &step)) {
                if let Some(undone) = s.1.pop() {
                    s.0.push(undone);
                }
            }
        }
        out
    }
}
