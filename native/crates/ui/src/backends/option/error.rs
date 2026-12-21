// SPDX-License-Identifier: GPL-3.0-only

//! The error an Options call gives (the small setting rows and the Options window's backend):
//! what went wrong, in the program's own words. It is written to the log as
//! `Options: <call> raised: <what>: <detail>`; nothing shows it on screen (the call reads as
//! nothing there).
//!
//! Replaced the old error class name the log line carried (`GremlinError`, `TypeError`,
//! `ValueError`) on 2026-12-21 (user, question 13 a).

use std::fmt;

use gremlin_core::error::GremlinError;

/// What went wrong in an Options call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionsError {
    /// The settings owner refused the step, with its own message.
    Refused(String),
    /// A stored value of the wrong kind (a list setting that is not a list).
    WrongType(String),
    /// A stored value of the right kind that does not fit (a row of a list setting).
    BadValue(String),
    /// A profile's data can't be read as it should.
    ProfileData(String),
    /// A file or folder could not be read or written.
    File(String),
}

impl OptionsError {
    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            OptionsError::Refused(_) => "refused",
            OptionsError::WrongType(_) => "wrong type",
            OptionsError::BadValue(_) => "bad value",
            OptionsError::ProfileData(_) => "profile data",
            OptionsError::File(_) => "file",
        }
    }

    /// The error's own text, without the words for what happened.
    fn detail(&self) -> &str {
        match self {
            OptionsError::Refused(t)
            | OptionsError::WrongType(t)
            | OptionsError::BadValue(t)
            | OptionsError::ProfileData(t)
            | OptionsError::File(t) => t,
        }
    }
}

impl fmt::Display for OptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}

impl From<&GremlinError> for OptionsError {
    fn from(e: &GremlinError) -> Self {
        match e {
            GremlinError::Profile(_) => OptionsError::ProfileData(e.to_string()),
            GremlinError::Io { .. } => OptionsError::File(e.to_string()),
            _ => OptionsError::Refused(e.to_string()),
        }
    }
}
