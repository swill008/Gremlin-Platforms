// SPDX-License-Identifier: GPL-3.0-only

//! The Output tab's Companion setup check (09 D-09-OSC-COMPANION; moved from
//! `gremlin/ui/osc_companion_model.py`, whose frozen copy is in `testdata/`): `run()` makes
//! the check's lines, writes them to Trace's Setup area and tells the page.
//!
//! No Qt. The check itself (`gremlin.osc_companion_check`: OSC's file, the runtime, the
//! port's holder) and the trace lines stay in Python until stage J; the model reaches them
//! through [`CompanionBackend`]. A line is `{label, ok, warn, fix}`.

use std::sync::{Arc, Mutex};

use serde_json::Value;

/// What the check needs from Python.
pub trait CompanionBackend: Send + Sync {
    /// `osc_companion_check.check()`: the lines (a JSON array of objects).
    fn check(&self) -> Vec<Value>;
    /// `osc_companion_check.trace_lines(lines)`.
    fn trace_lines(&self, lines: &[Value]);
}

static BACKEND: Mutex<Option<Arc<dyn CompanionBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn CompanionBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn CompanionBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `OscCompanionCheck`'s state: the lines of the last run.
#[derive(Debug, Clone, Default)]
pub struct Companion {
    lines: Vec<Value>,
}

impl Companion {
    pub fn lines(&self) -> &[Value] {
        &self.lines
    }

    /// `run`: the lines are the check's, traced; the page is told once.
    pub fn run(&mut self, be: &dyn CompanionBackend) {
        self.lines = be.check();
        be.trace_lines(&self.lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Fake {
        log: Mutex<Vec<String>>,
    }

    impl CompanionBackend for Fake {
        fn check(&self) -> Vec<Value> {
            self.log.lock().unwrap().push("check".into());
            vec![json!({"label": "OSC is on.", "ok": true, "warn": false, "fix": ""})]
        }
        fn trace_lines(&self, lines: &[Value]) {
            self.log
                .lock()
                .unwrap()
                .push(format!("trace {}", lines.len()));
        }
    }

    #[test]
    fn run_checks_then_traces_the_same_lines() {
        let be = Fake::default();
        let mut c = Companion::default();
        assert!(c.lines().is_empty());
        c.run(&be);
        assert_eq!(c.lines().len(), 1);
        assert_eq!(*be.log.lock().unwrap(), ["check", "trace 1"]);
        c.run(&be);
        assert_eq!(
            *be.log.lock().unwrap(),
            ["check", "trace 1", "check", "trace 1"]
        );
    }
}
