// SPDX-License-Identifier: GPL-3.0-only

//! The error a Scripts page call gives: what went wrong, in the program's own words. The
//! Scripts window writes it to the log as `<what>: <detail>` and the control API passes it on;
//! none of it is shown on screen.
//!
//! Replaced the Python-style `PyFail` (a class name such as `KeyError` and its text) on
//! 2026-12-21 (user, question 13 a).

use std::fmt;

use crate::error::GremlinError;

/// What went wrong in a Scripts page call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// A name, key or entry that is not there.
    NotFound(String),
    /// A value of the wrong kind.
    WrongType(String),
    /// A value of the right kind that can't be used (an option that is not in the list).
    BadValue(String),
    /// A place outside a list, or a number too large.
    OutOfRange(String),
    /// A part or setting the variable (or an absent profile) doesn't have.
    NoSuchPart(String),
    /// The program refused the step, with its own message.
    Refused(String),
    /// The profile's data can't be read as it should.
    ProfileData(String),
    /// A keyboard key that can't be used.
    Keyboard(String),
}

impl ScriptError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            ScriptError::NotFound(t)
            | ScriptError::WrongType(t)
            | ScriptError::BadValue(t)
            | ScriptError::OutOfRange(t)
            | ScriptError::NoSuchPart(t)
            | ScriptError::Refused(t)
            | ScriptError::ProfileData(t)
            | ScriptError::Keyboard(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            ScriptError::NotFound(_) => "not found",
            ScriptError::WrongType(_) => "wrong type",
            ScriptError::BadValue(_) => "bad value",
            ScriptError::OutOfRange(_) => "out of range",
            ScriptError::NoSuchPart(_) => "no such part",
            ScriptError::Refused(_) => "refused",
            ScriptError::ProfileData(_) => "profile data",
            ScriptError::Keyboard(_) => "keyboard",
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}

impl From<&GremlinError> for ScriptError {
    fn from(error: &GremlinError) -> Self {
        match error {
            GremlinError::Profile(_) => ScriptError::ProfileData(error.to_string()),
            GremlinError::Keyboard(_) => ScriptError::Keyboard(error.to_string()),
            _ => ScriptError::Refused(error.to_string()),
        }
    }
}
