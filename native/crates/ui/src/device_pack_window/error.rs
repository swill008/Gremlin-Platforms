// SPDX-License-Identifier: GPL-3.0-only

//! What went wrong in a Device Pack call (the Export / Import Device window's slots and the
//! owners they call), in the program's own words. It is written to the log as `<what>:
//! <detail>`; the Import window shows the detail alone ([`PackError::detail`]) inside "The
//! program can't read this file (...)".
//!
//! Replaced the Python-style error texts (`KeyError: 5`, `TypeError: ...`, `RuntimeError:
//! ...`, and `SlotRaise`, the exception's `str()`) on 2026-12-21 (user, question 13 a).

use std::fmt;

/// What went wrong in a Device Pack call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// A name, key or held plan that is not there.
    NotFound(String),
    /// A value of the wrong kind (a list that is not one, a plan used as a built pack).
    WrongType(String),
    /// A part the value doesn't have (a section that is not a set of named values).
    NoSuchPart(String),
    /// A value that can't be used (a path with no file URI).
    BadValue(String),
    /// The system refused a file step, with its own message.
    Os(String),
    /// An owner could not do the step (the backend is gone, no profile reachable).
    Refused(String),
    /// A program thread that could not start.
    Thread(String),
    /// A step that stopped unexpectedly.
    Internal(String),
}

impl PackError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            PackError::NotFound(t)
            | PackError::WrongType(t)
            | PackError::NoSuchPart(t)
            | PackError::BadValue(t)
            | PackError::Os(t)
            | PackError::Refused(t)
            | PackError::Thread(t)
            | PackError::Internal(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            PackError::NotFound(_) => "not found",
            PackError::WrongType(_) => "wrong type",
            PackError::NoSuchPart(_) => "no such part",
            PackError::BadValue(_) => "bad value",
            PackError::Os(_) => "system error",
            PackError::Refused(_) => "refused",
            PackError::Thread(_) => "could not start a thread",
            PackError::Internal(_) => "internal",
        }
    }
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
