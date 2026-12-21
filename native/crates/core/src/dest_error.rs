// SPDX-License-Identifier: GPL-3.0-only

//! What goes wrong reading a wire's destination (`dest_text`, `pairing`): a claim list that is
//! a bare number, an id that is infinite, a vJoy target whose type isn't an input type. It is
//! written to the log as `<what>: <detail>`; nothing shows it on screen.
//!
//! Replaced the Python-style `PyRaise { class, text }` (a class name such as `TypeError` and
//! its text) on 2026-12-21 (user, question 13 a).

use std::fmt;

/// What went wrong reading a destination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DestError {
    /// A claim's list of ids is a number or a yes/no value, not a list; says what was found.
    NotAList(&'static str),
    /// An id that is an infinite number.
    InfiniteId,
    /// A vJoy target's type is not one of the input types; says what was there.
    NotAnInputType(String),
}

impl DestError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> String {
        match self {
            DestError::NotAList(found) => {
                format!("a list of ids was expected, found {found}")
            }
            DestError::InfiniteId => "an infinite number can't be an id".to_owned(),
            DestError::NotAnInputType(shown) => format!("{shown} is not an input type"),
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            DestError::NotAList(_) => "wrong type",
            DestError::InfiniteId => "out of range",
            DestError::NotAnInputType(_) => "bad value",
        }
    }
}

impl fmt::Display for DestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
