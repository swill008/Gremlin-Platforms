// SPDX-License-Identifier: GPL-3.0-only

//! The error a Scripts window backend call gives: what went wrong, in the program's own words.
//! It is only ever written to the log as `<what> raised: <error>`; no text of it reaches the
//! screen (the `loadError` role is a script's own load error text, not one of these).
//!
//! Replaced the Python-style `PyError` (a class name such as `KeyError` and its text) on
//! 2026-12-21 (user, question 13 a). The scripts owner's own errors still name a Python class
//! (`PyFail`); [`ScriptsError::of_class`] turns one into the variant for what happened.

use std::fmt;

use gremlin_core::error::GremlinError;
use gremlin_core::profile_model::EDIT_REFUSED_TEXT;

/// What went wrong in a Scripts window backend call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptsError {
    /// A name, key, row or entry that is not there.
    NotFound(String),
    /// A value of the wrong kind.
    WrongType(String),
    /// A value of the right kind that can't be used (a bad id, number or option).
    BadValue(String),
    /// A place outside a list.
    OutOfRange(String),
    /// A part or setting the variable doesn't have.
    NoSuchPart(String),
    /// The program refused the step, with its own message.
    Refused(String),
    /// The profile's data can't be read as it should.
    ProfileData(String),
    /// A keyboard key that can't be used.
    Keyboard(String),
    /// Anything else (a step the variable can't take, a call that failed inside).
    Internal(String),
}

impl ScriptsError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            ScriptsError::NotFound(t)
            | ScriptsError::WrongType(t)
            | ScriptsError::BadValue(t)
            | ScriptsError::OutOfRange(t)
            | ScriptsError::NoSuchPart(t)
            | ScriptsError::Refused(t)
            | ScriptsError::ProfileData(t)
            | ScriptsError::Keyboard(t)
            | ScriptsError::Internal(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            ScriptsError::NotFound(_) => "not found",
            ScriptsError::WrongType(_) => "wrong type",
            ScriptsError::BadValue(_) => "bad value",
            ScriptsError::OutOfRange(_) => "out of range",
            ScriptsError::NoSuchPart(_) => "no such part",
            ScriptsError::Refused(_) => "refused",
            ScriptsError::ProfileData(_) => "profile data",
            ScriptsError::Keyboard(_) => "keyboard",
            ScriptsError::Internal(_) => "internal",
        }
    }

    /// The scripts owner's error by the Python class it still names.
    pub(crate) fn of_class(class: &str, text: String) -> Self {
        match class {
            "KeyError" => ScriptsError::NotFound(text),
            "TypeError" => ScriptsError::WrongType(text),
            "ValueError" => ScriptsError::BadValue(text),
            "IndexError" => ScriptsError::OutOfRange(text),
            "AttributeError" => ScriptsError::NoSuchPart(text),
            "GremlinError" => ScriptsError::Refused(text),
            "ProfileError" => ScriptsError::ProfileData(text),
            "KeyboardError" => ScriptsError::Keyboard(text),
            _ => ScriptsError::Internal(text),
        }
    }

    /// The refusal of a script variable edit during a Run (`script_list.rs` `edit()`, 04 S49,
    /// D-04-NO-PROFILE-EDITS-RUNNING): the owner already wrote the INFO line, so it is not an
    /// error to log.
    pub fn is_edit_refusal(&self) -> bool {
        matches!(self, ScriptsError::Refused(t) if t == EDIT_REFUSED_TEXT)
    }
}

impl fmt::Display for ScriptsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}

impl From<&GremlinError> for ScriptsError {
    fn from(e: &GremlinError) -> Self {
        match e {
            GremlinError::Profile(_) => ScriptsError::ProfileData(e.to_string()),
            GremlinError::Keyboard(_) => ScriptsError::Keyboard(e.to_string()),
            _ => ScriptsError::Refused(e.to_string()),
        }
    }
}

/// What a failed backend call reads as: logged as `<what> raised: ...` at ERROR, except the
/// refusal of an edit during a Run, which is only the owner's INFO line (04 S49).
pub fn log_raise(what: &str, error: &ScriptsError) {
    if !error.is_edit_refusal() {
        log::error!("{what} raised: {error}");
    }
}
