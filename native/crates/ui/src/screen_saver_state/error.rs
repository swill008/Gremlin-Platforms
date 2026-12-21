// SPDX-License-Identifier: GPL-3.0-only

//! The error a Screen Saver Mode call gives (the model, its state and its backend): what went
//! wrong, in the program's own words. It is written to the log as `<slot> raised: <what>:
//! <detail>` (and, from the tray, "the setting could not be saved: <what>: <detail>"); the
//! window shows nothing of it.
//!
//! Replaced the Python class name the text carried (`GremlinError`, `RuntimeError`,
//! `OSError`) on 2026-12-21 (user, question 13 a). The backend's calls still hand it on as
//! its text.

use std::fmt;

use gremlin_core::error::GremlinError;

/// What went wrong in a Screen Saver Mode call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenSaverError {
    /// The settings owner refused the step, with its own message.
    Refused(String),
    /// A file could not be read or written.
    File(String),
    /// A worker thread could not be started.
    CouldNotStart(String),
}

impl ScreenSaverError {
    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            ScreenSaverError::Refused(_) => "refused",
            ScreenSaverError::File(_) => "file",
            ScreenSaverError::CouldNotStart(_) => "could not start",
        }
    }

    /// The error's own text, without the words for what happened.
    fn detail(&self) -> &str {
        match self {
            ScreenSaverError::Refused(t)
            | ScreenSaverError::File(t)
            | ScreenSaverError::CouldNotStart(t) => t,
        }
    }
}

impl fmt::Display for ScreenSaverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}

impl From<&GremlinError> for ScreenSaverError {
    fn from(e: &GremlinError) -> Self {
        match e {
            GremlinError::Io { .. } => ScreenSaverError::File(e.to_string()),
            _ => ScreenSaverError::Refused(e.to_string()),
        }
    }
}
