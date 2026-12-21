// SPDX-License-Identifier: GPL-3.0-only

//! The error an action editor's rule gives: the editors' own [`EditorError`], named here
//! for what the rules call it. Variants say what happened; the log line is
//! `<slot> raised: <what>: <detail>`.
//!
//! Replaced the struct that carried an exception class name (`KeyError`, `ValueError`, ...) on
//! 2026-12-21 (user, question 13 a).

use crate::editor_error::EditorError;

/// What a slot's rule gave back when it could not go on.
pub type SlotError = EditorError;

impl EditorError {
    /// The program's own refusal with its message. It is logged at ERROR when the rule
    /// runs; the slot is pure, so the outcome carries that line as an
    /// [`Effect::Log`](super::Effect::Log) and the replay writes it once.
    pub fn gremlin(value: impl Into<String>) -> Self {
        EditorError::Refused(value.into())
    }

    /// A place outside a list.
    pub fn index() -> Self {
        EditorError::OutOfRange("index out of range".to_owned())
    }

    /// A place outside a list, with its own words.
    pub fn index_text(text: &str) -> Self {
        EditorError::OutOfRange(text.to_owned())
    }

    /// A division by zero in a curve's maths.
    pub fn zero_division() -> Self {
        EditorError::Maths("division by zero".to_owned())
    }

    /// The message a rule logs at ERROR when it makes this error (a refusal or a key the
    /// keyboard table can't resolve).
    pub fn logged(&self) -> Option<&str> {
        match self {
            EditorError::Refused(message) | EditorError::Keyboard(message) => Some(message),
            _ => None,
        }
    }
}
