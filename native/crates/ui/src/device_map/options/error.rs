// SPDX-License-Identifier: GPL-3.0-only

//! What went wrong in a Device Mapping Editor option call, in the program's own words. The
//! model logs it as `<slot> raised: <what>: <detail>`; no window shows it.
//!
//! Replaced the Python-style `Raise` (`KeyError` / `GremlinError` and the text Python's
//! `repr` gave it) on 2026-12-21 (user, question 13 a).

use std::fmt;

/// What a failed setting call went wrong with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionError {
    /// An option name the table doesn't have.
    NotFound(String),
    /// The settings refused, with their own text.
    Refused(String),
}

impl fmt::Display for OptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OptionError::NotFound(key) => write!(f, "not found: '{key}'"),
            OptionError::Refused(text) => write!(f, "refused: {text}"),
        }
    }
}
