// SPDX-License-Identifier: GPL-3.0-only

//! The error a profile-model slot gives (the mode lists, the binding model, the settings
//! models): what went wrong, in the program's own words. The Qt object writes it to the log
//! as `<slot> raised: <what>: <detail>`; none of it is shown on screen.
//!
//! Replaced the Python-style class-and-text error on 2026-12-21 (user, question 13 a).

use std::fmt;

use gremlin_core::error::GremlinError;

/// What went wrong in a slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotError {
    /// An entry that is not there (a row key).
    NotFound(String),
    /// A place outside a list.
    OutOfRange(String),
    /// A part the object doesn't have (a container's last action asked of the root).
    NoSuchPart(String),
    /// The profile's data can't be used as asked (the program's profile error).
    ProfileData(String),
    /// The program refused the step, with its own message.
    Refused(String),
}

impl SlotError {
    /// The program's own error, as the variant for what happened.
    pub fn gremlin(error: &GremlinError) -> Self {
        match error {
            GremlinError::Profile(_) => SlotError::ProfileData(error.to_string()),
            _ => SlotError::Refused(error.to_string()),
        }
    }

    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            SlotError::NotFound(t)
            | SlotError::OutOfRange(t)
            | SlotError::NoSuchPart(t)
            | SlotError::ProfileData(t)
            | SlotError::Refused(t) => t,
        }
    }

    fn what(&self) -> &'static str {
        match self {
            SlotError::NotFound(_) => "not found",
            SlotError::OutOfRange(_) => "out of range",
            SlotError::NoSuchPart(_) => "no such part",
            SlotError::ProfileData(_) => "profile data",
            SlotError::Refused(_) => "refused",
        }
    }
}

impl fmt::Display for SlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
