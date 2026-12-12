// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-33): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-F: the Python log handlers' file writer (`gremlin.log_file`) over
//! `core::log_file::LogFile`. Python's `Formatter` still makes the line; this appends it.

use gremlin_core::log_file::{FileMode, LogFile};
use pyo3::exceptions::{PyFileNotFoundError, PyOSError, PyPermissionError, PyValueError};
use pyo3::prelude::*;

fn os_error(e: &std::io::Error) -> PyErr {
    let text = e.to_string();
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => PyPermissionError::new_err(text),
        std::io::ErrorKind::NotFound => PyFileNotFoundError::new_err(text),
        _ => PyOSError::new_err(text),
    }
}

/// One open log file. `mode` is `"append"`, `"session"` or `"rotate"` (then `max_bytes` and
/// `backups` are used).
#[pyclass(name = "RustLogFile", module = "gremlin_ui")]
pub struct RustLogFile {
    file: LogFile,
}

#[pymethods]
impl RustLogFile {
    #[new]
    #[pyo3(signature = (path, mode, max_bytes = 0, backups = 0))]
    fn new(path: &str, mode: &str, max_bytes: u64, backups: u32) -> PyResult<Self> {
        let mode = match mode {
            "append" => FileMode::Append,
            "session" => FileMode::Session,
            "rotate" => FileMode::Rotate { max_bytes, backups },
            other => return Err(PyValueError::new_err(format!("unknown log mode: {other}"))),
        };
        LogFile::open(path, mode)
            .map(|file| Self { file })
            .map_err(|e| os_error(&e))
    }

    /// Appends one formatted line (the newline is added here).
    fn emit(&self, py: Python<'_>, text: &str) -> PyResult<()> {
        py.detach(|| self.file.emit(text)).map_err(|e| os_error(&e))
    }

    /// Changes the rotation size from the next line on (`RotatingFileHandler.maxBytes = n`).
    fn set_max_bytes(&self, max_bytes: u64) {
        self.file.set_max_bytes(max_bytes);
    }

    fn close(&self) {
        self.file.close();
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustLogFile>()
}
