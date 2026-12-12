// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-33): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-F: `gremlin.activity_log` over `core::activity_log::ActivityLog`. One `RustActivityLog`
//! per process (Python's module held one buffer). Python makes the path text
//! (`normcase(abspath(...))`) and schedules the write through `deferred_write`; the owner
//! holds the lines and writes the file's bytes.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use gremlin_core::activity_log::{line, ActivityLog};
use pyo3::exceptions::{PyFileNotFoundError, PyOSError, PyPermissionError};
use pyo3::prelude::*;

/// The Python `OSError` (or the subclass Python picks for the same failure) for `e`.
fn os_error(e: &std::io::Error) -> PyErr {
    let text = e.to_string();
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => PyPermissionError::new_err(text),
        std::io::ErrorKind::NotFound => PyFileNotFoundError::new_err(text),
        _ => PyOSError::new_err(text),
    }
}

/// The process's one activity log: Python's `RustActivityLog` and the History writer
/// (J1-F2) add lines to the same buffer, in the order they happen.
pub fn shared() -> Arc<ActivityLog> {
    static LOG: OnceLock<Arc<ActivityLog>> = OnceLock::new();
    Arc::clone(LOG.get_or_init(|| Arc::new(ActivityLog::new())))
}

#[pyclass(name = "RustActivityLog", module = "gremlin_ui")]
pub struct RustActivityLog {
    log: Arc<ActivityLog>,
}

#[pymethods]
impl RustActivityLog {
    #[new]
    fn new() -> Self {
        Self { log: shared() }
    }

    /// Adds the line of one read or save.
    fn push(&self, action: &str, window: &str, function: &str, path: &str, result: &str) {
        self.log.push(line(action, window, function, path, result));
    }

    fn clear(&self) {
        self.log.clear();
    }

    fn pending(&self) -> usize {
        self.log.pending()
    }

    /// Writes the waiting lines to `dest`; an `OSError` when it can't.
    fn write_to(&self, dest: &str) -> PyResult<()> {
        self.log.write_to(Path::new(dest)).map_err(|e| os_error(&e))
    }

    fn start(&self, dest: &str) -> PyResult<()> {
        self.log.start(Path::new(dest)).map_err(|e| os_error(&e))
    }

    fn empty(&self, dest: &str) -> PyResult<()> {
        self.log.empty(Path::new(dest)).map_err(|e| os_error(&e))
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustActivityLog>()
}
