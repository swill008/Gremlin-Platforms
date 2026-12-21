// SPDX-License-Identifier: GPL-3.0-only

//! The error an action editor's backend call gives (the editors, the Sensitivity window's
//! backend): what went wrong, in the program's own words. It is written to the log as
//! `<what> raised: <error>`; no editor shows it on screen except Play Sound's "The sound
//! couldn't be kept: <detail>." ([`EditorError::detail`]).
//!
//! Replaced the Python-style `PyError` (a class name such as `KeyError` and its text) on
//! 2026-12-21 (user, question 19 a). The action rules' own error (`action_editors::SlotError`)
//! still names a Python class; [`From`] turns it into the variant for what happened.
//! `profile_qml::SlotError` is already plain.

use std::fmt;

use gremlin_core::error::GremlinError;

/// What went wrong in an editor's backend call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorError {
    /// No editors' backend is installed (before the program set it up, or after the end).
    NoBackend,
    /// No profile is open.
    NoProfile,
    /// A name, key, number or entry that is not there.
    NotFound(String),
    /// A value of the wrong kind (an argument, a stored setting).
    WrongType(String),
    /// A value of the right kind that can't be used (a bad id, number or name).
    BadValue(String),
    /// A place outside a list.
    OutOfRange(String),
    /// A part, setting or signal the object doesn't have.
    NoSuchPart(String),
    /// The program refused the step, with its own message.
    Refused(String),
    /// The profile's data can't be read as it should.
    ProfileData(String),
    /// A keyboard key that can't be used.
    Keyboard(String),
    /// An Xbox target that can't be used.
    Xbox(String),
    /// A curve's maths can't give a value.
    Maths(String),
    /// A step the editor can't take here (its object is not of that kind, a part is not set
    /// up).
    Internal(String),
}

impl EditorError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            EditorError::NoBackend => "no action editor backend",
            EditorError::NoProfile => "no profile is open",
            EditorError::NotFound(t)
            | EditorError::WrongType(t)
            | EditorError::BadValue(t)
            | EditorError::OutOfRange(t)
            | EditorError::NoSuchPart(t)
            | EditorError::Refused(t)
            | EditorError::ProfileData(t)
            | EditorError::Keyboard(t)
            | EditorError::Xbox(t)
            | EditorError::Maths(t)
            | EditorError::Internal(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> Option<&'static str> {
        Some(match self {
            EditorError::NoBackend | EditorError::NoProfile => return None,
            EditorError::NotFound(_) => "not found",
            EditorError::WrongType(_) => "wrong type",
            EditorError::BadValue(_) => "bad value",
            EditorError::OutOfRange(_) => "out of range",
            EditorError::NoSuchPart(_) => "no such part",
            EditorError::Refused(_) => "refused",
            EditorError::ProfileData(_) => "profile data",
            EditorError::Keyboard(_) => "keyboard",
            EditorError::Xbox(_) => "Xbox output",
            EditorError::Maths(_) => "maths",
            EditorError::Internal(_) => "internal",
        })
    }

    /// A rule's error by the Python class it still names.
    fn of_class(class: &str, text: String) -> Self {
        match class {
            "KeyError" => EditorError::NotFound(text),
            "TypeError" => EditorError::WrongType(text),
            "ValueError" => EditorError::BadValue(text),
            "IndexError" => EditorError::OutOfRange(text),
            "AttributeError" => EditorError::NoSuchPart(text),
            "ZeroDivisionError" => EditorError::Maths(text),
            "GremlinError" => EditorError::Refused(text),
            "ProfileError" => EditorError::ProfileData(text),
            "KeyboardError" => EditorError::Keyboard(text),
            _ => EditorError::Internal(text),
        }
    }

    /// A saved answer's error text read back (the golden transcripts' recorded answers).
    #[cfg(test)]
    pub(crate) fn from_text(text: &str) -> Self {
        let whole = |e: EditorError| (e.to_string() == text).then_some(e);
        if let Some(e) = whole(EditorError::NoBackend).or_else(|| whole(EditorError::NoProfile)) {
            return e;
        }
        let (what, detail) = text.split_once(": ").expect("<what>: <detail>");
        let detail = detail.to_owned();
        let all = [
            EditorError::NotFound(detail.clone()),
            EditorError::WrongType(detail.clone()),
            EditorError::BadValue(detail.clone()),
            EditorError::OutOfRange(detail.clone()),
            EditorError::NoSuchPart(detail.clone()),
            EditorError::Refused(detail.clone()),
            EditorError::ProfileData(detail.clone()),
            EditorError::Keyboard(detail.clone()),
            EditorError::Xbox(detail.clone()),
            EditorError::Maths(detail.clone()),
            EditorError::Internal(detail),
        ];
        all.into_iter()
            .find(|e| e.what() == Some(what))
            .unwrap_or_else(|| panic!("no error kind '{what}'"))
    }
}

impl fmt::Display for EditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.what() {
            Some(what) => write!(f, "{what}: {}", self.detail()),
            None => f.write_str(self.detail()),
        }
    }
}

impl From<crate::action_editors::SlotError> for EditorError {
    fn from(e: crate::action_editors::SlotError) -> Self {
        // A Gremlin error's text is Python's repr of its message; the message itself is kept.
        let text = e.logged.unwrap_or(e.text);
        EditorError::of_class(e.class, text)
    }
}

impl From<crate::profile_qml::SlotError> for EditorError {
    fn from(e: crate::profile_qml::SlotError) -> Self {
        use crate::profile_qml::SlotError as S;
        match e {
            S::NotFound(t) => EditorError::NotFound(t),
            S::OutOfRange(t) => EditorError::OutOfRange(t),
            S::NoSuchPart(t) => EditorError::NoSuchPart(t),
            S::ProfileData(t) => EditorError::ProfileData(t),
            S::Refused(t) => EditorError::Refused(t),
        }
    }
}

impl From<&GremlinError> for EditorError {
    fn from(e: &GremlinError) -> Self {
        match e {
            GremlinError::Profile(_) => EditorError::ProfileData(e.to_string()),
            _ => EditorError::Refused(e.to_string()),
        }
    }
}
