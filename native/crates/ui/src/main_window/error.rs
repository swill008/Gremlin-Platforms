// SPDX-License-Identifier: GPL-3.0-only

//! The error the main window's rules give (the Backend, the device lists, the input
//! identifiers, the UI state): what went wrong, in the program's own words. The Qt models log
//! it as `<what>: <detail>` and give QML no value; a Backend call answers it as
//! `{"error": {"what", "message", "code"}}` ([`MainError::from_answer`] reads it back).
//!
//! Replaced the old-style `PyError` (a class name such as `ValueError` and its text) on
//! 2026-12-21 (user, question 13 a).

use std::fmt;

/// The control API's error codes; any other counts as "failed".
const CODES: [&str; 9] = [
    "bad_args",
    "unknown_call",
    "not_found",
    "not_ready",
    "refused",
    "busy",
    "timeout",
    "too_large",
    "failed",
];

/// What went wrong in a main-window call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MainError {
    /// A name, key, device or entry that is not there.
    NotFound(String),
    /// A value of the wrong kind.
    WrongType(String),
    /// A value of the right kind that can't be used (a bad device id, number or name).
    BadValue(String),
    /// A place outside a list.
    OutOfRange(String),
    /// A part, call or setting the object doesn't have.
    NoSuchPart(String),
    /// The program refused the step, with its own message.
    Refused(String),
    /// The profile's data can't be read or written as it should.
    ProfileData(String),
    /// A file that isn't XML at all (a profile that can't be parsed).
    NotXml(String),
    /// A step the program can't take here (no host yet, the wrong thread).
    Internal(String),
    /// A control API call's own answer: its text and error code.
    Call { text: String, code: &'static str },
}

impl MainError {
    /// A control API call's error; an unknown code counts as "failed".
    pub fn call(text: &str, code: &str) -> Self {
        let code = CODES
            .iter()
            .copied()
            .find(|c| *c == code)
            .unwrap_or("failed");
        MainError::Call {
            text: text.to_owned(),
            code,
        }
    }

    /// No entry at that place in a list.
    pub fn no_row() -> Self {
        MainError::OutOfRange("no such row".to_owned())
    }

    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            MainError::NotFound(t)
            | MainError::WrongType(t)
            | MainError::BadValue(t)
            | MainError::OutOfRange(t)
            | MainError::NoSuchPart(t)
            | MainError::Refused(t)
            | MainError::ProfileData(t)
            | MainError::NotXml(t)
            | MainError::Internal(t)
            | MainError::Call { text: t, .. } => t,
        }
    }

    /// The words for what happened, put before the detail (a call's error code).
    pub fn what(&self) -> &'static str {
        match self {
            MainError::NotFound(_) => "not found",
            MainError::WrongType(_) => "wrong type",
            MainError::BadValue(_) => "bad value",
            MainError::OutOfRange(_) => "out of range",
            MainError::NoSuchPart(_) => "no such part",
            MainError::Refused(_) => "refused",
            MainError::ProfileData(_) => "profile data",
            MainError::NotXml(_) => "not XML",
            MainError::Internal(_) => "internal",
            MainError::Call { code, .. } => code,
        }
    }

    /// The control API's error code, for a call's own answer.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            MainError::Call { code, .. } => Some(code),
            _ => None,
        }
    }

    /// A Backend call's answer read back: `what` and `message` as [`MainError::what`] and
    /// [`MainError::detail`] gave them, and the `code` of a control API call's own answer (an
    /// unknown `what` reads as internal). A set code always reads back as a [`MainError::Call`],
    /// since "refused" is both a `what` word and a control API code.
    pub fn from_answer(what: &str, message: &str, code: Option<&str>) -> Self {
        if let Some(code) = code {
            return MainError::call(message, code);
        }
        let text = message.to_owned();
        match what {
            "not found" => MainError::NotFound(text),
            "wrong type" => MainError::WrongType(text),
            "bad value" => MainError::BadValue(text),
            "out of range" => MainError::OutOfRange(text),
            "no such part" => MainError::NoSuchPart(text),
            "refused" => MainError::Refused(text),
            "profile data" => MainError::ProfileData(text),
            "not XML" => MainError::NotXml(text),
            code if CODES.contains(&code) => MainError::call(message, code),
            _ => MainError::Internal(text),
        }
    }
}

impl fmt::Display for MainError {
    /// `<what>: <detail>`; only the words for what happened when there is no detail.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail().is_empty() {
            f.write_str(self.what())
        } else {
            write!(f, "{}: {}", self.what(), self.detail())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_reads_back_as_the_same_error() {
        for e in [
            MainError::NotFound("a".into()),
            MainError::BadValue("not a valid device id".into()),
            MainError::NotXml("mismatched tag".into()),
            MainError::Internal("no host".into()),
            MainError::call("not yet", "not_ready"),
        ] {
            assert_eq!(MainError::from_answer(e.what(), e.detail(), e.code()), e);
        }
        assert_eq!(MainError::call("x", "odd").code(), Some("failed"));
        assert_eq!(MainError::BadValue("x".into()).to_string(), "bad value: x");
    }

    /// Fails on the old code: an empty detail left a bare "internal: ".
    #[test]
    fn an_empty_detail_shows_only_what_happened() {
        assert_eq!(MainError::Internal(String::new()).to_string(), "internal");
    }

    #[test]
    fn a_call_answer_with_code_refused_reads_back_as_a_call() {
        let e = MainError::call("not now", "refused");
        let back = MainError::from_answer(e.what(), e.detail(), e.code());
        assert_eq!(back.code(), Some("refused"));
        assert_eq!(back, e);
        // Without a code the same word is the program's own refusal.
        assert_eq!(
            MainError::from_answer("refused", "no", None),
            MainError::Refused("no".into())
        );
    }
}
