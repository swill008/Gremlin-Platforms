// SPDX-License-Identifier: GPL-3.0-only

//! What went wrong in a Device Library call, in the program's own words. It is written to the
//! log as `<slot> raised: <what>: <detail>`; the detail alone is the text a failed plan gives
//! its window ([`LibraryError::detail`]).
//!
//! Replaced the Python-style `Failure { kind, message }` (a class name such as `ValueError`
//! and its text) on 2026-12-21 (user, question 13 a). The Library's owners still name a
//! Python class for a refused `setSettings`; [`LibraryError::of_class`] turns it into the
//! variant for what happened.

use std::fmt;

/// What went wrong in a Device Library call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryError {
    /// The call was refused, with the owner's own message.
    Refused(String),
    /// A value of the wrong kind (a number or text asked for, something else given).
    WrongType(String),
    /// A value of the right kind that can't be used (text that is not a whole number, a path
    /// with no file name).
    BadValue(String),
    /// A number too big or too small to use.
    OutOfRange(String),
    /// A call the owners don't have.
    NoSuchPart(String),
}

impl LibraryError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            LibraryError::Refused(t)
            | LibraryError::WrongType(t)
            | LibraryError::BadValue(t)
            | LibraryError::OutOfRange(t)
            | LibraryError::NoSuchPart(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            LibraryError::Refused(_) => "refused",
            LibraryError::WrongType(_) => "wrong type",
            LibraryError::BadValue(_) => "bad value",
            LibraryError::OutOfRange(_) => "out of range",
            LibraryError::NoSuchPart(_) => "no such part",
        }
    }

    /// An owner's refusal by the Python class it still names.
    pub fn of_class(class: &str, text: String) -> Self {
        match class {
            "TypeError" => LibraryError::WrongType(text),
            "ValueError" => LibraryError::BadValue(text),
            "OverflowError" => LibraryError::OutOfRange(text),
            "AttributeError" => LibraryError::NoSuchPart(text),
            _ => LibraryError::Refused(text),
        }
    }
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
