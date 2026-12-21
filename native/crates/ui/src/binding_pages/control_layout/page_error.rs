// SPDX-License-Identifier: GPL-3.0-only

//! The error a binding page's slot gives (Logical Device, Device Bindings, Keyboard, OSC
//! pages and the backends behind them): what went wrong, in the program's own words. The
//! model logs it as `<slot> raised: <error>`; the texts that reach the screen are read with
//! [`PageError::detail`] (Rename Group's notification, the Undo warning).
//!
//! Replaced the Python-style `Raise` (a class name such as `KeyError` and `str(exception)`) on
//! 2026-12-21 (user, question 13 a). One type serves every binding page, because the pages
//! share the engine ([`ControlLayout`](super::ControlLayout)), whose slots all return
//! [`Res`](super::Res).

use std::fmt;

/// What went wrong in a binding page's slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageError {
    /// A name, key or entry that is not there.
    NotFound(String),
    /// A value of the right kind that can't be used (a bad number, id or type).
    BadValue(String),
    /// A place outside a list.
    OutOfRange(String),
    /// The program refused the step, with its own message.
    Refused(String),
    /// The profile's data can't be read or used as it should.
    ProfileData(String),
    /// A step the program's own code failed (a keyboard, mouse, vJoy or plug-in error): logged
    /// as a failed step, never shown to the user.
    Failed(String),
    /// The action editor's copy was made out of date by a change to its input.
    Outdated(String),
    /// A file that can't be read or written.
    File(String),
}

impl PageError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            PageError::NotFound(t)
            | PageError::BadValue(t)
            | PageError::OutOfRange(t)
            | PageError::Refused(t)
            | PageError::ProfileData(t)
            | PageError::Failed(t)
            | PageError::Outdated(t)
            | PageError::File(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            PageError::NotFound(_) => "not found",
            PageError::BadValue(_) => "bad value",
            PageError::OutOfRange(_) => "out of range",
            PageError::Refused(_) => "refused",
            PageError::ProfileData(_) => "profile data",
            PageError::Failed(_) => "failed",
            PageError::Outdated(_) => "outdated",
            PageError::File(_) => "file",
        }
    }

    /// The log line the model writes for a slot that failed.
    pub fn slot_line(&self, slot: &str) -> String {
        format!("{slot} raised: {self}")
    }
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
