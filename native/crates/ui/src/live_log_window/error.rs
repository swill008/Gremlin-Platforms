// SPDX-License-Identifier: GPL-3.0-only

//! The error a Live Log call gives (the Live Log window's model and its backend): what went
//! wrong, in the program's own words. It is written to the log as
//! `<call> raised: <what>: <detail>`; the window shows nothing of it.
//!
//! Replaced the Python class name the log line carried (`GremlinError`, `UnicodeDecodeError`,
//! `RuntimeError`) on 2026-12-21 (user, question 13 a).

use std::fmt;

use gremlin_core::error::GremlinError;

/// What went wrong in a Live Log call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveLogError {
    /// The settings owner refused the step, with its own message.
    Refused(String),
    /// A file's content that can't be used (the log file is not valid text).
    BadValue(String),
    /// The log view was already deleted by Qt.
    Gone(String),
}

impl LiveLogError {
    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            LiveLogError::Refused(_) => "refused",
            LiveLogError::BadValue(_) => "bad value",
            LiveLogError::Gone(_) => "gone",
        }
    }

    /// The error's own text, without the words for what happened.
    fn detail(&self) -> &str {
        match self {
            LiveLogError::Refused(t) | LiveLogError::BadValue(t) | LiveLogError::Gone(t) => t,
        }
    }
}

impl fmt::Display for LiveLogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}

impl From<&GremlinError> for LiveLogError {
    fn from(e: &GremlinError) -> Self {
        LiveLogError::Refused(e.to_string())
    }
}
