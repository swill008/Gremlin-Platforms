// SPDX-License-Identifier: GPL-3.0-only

//! Why a profile's text didn't load, in the program's own words. It is written to the log as
//! `<what>: <detail>`. The window shows only a plain sentence made from the detail
//! (`xml_error::plain_read_reason` reads the XML parser's reason, "no element found" and the
//! "This profile is of version N" text out of it), so those details keep their words.
//!
//! Replaced the Python-style `PyFailure` (a class name such as `ValueError` and its text) on
//! 2026-12-21 (user, question 13 a).

use std::fmt;

/// What went wrong loading a profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileLoadError {
    /// The file isn't there.
    FileMissing(String),
    /// The file couldn't be read from the disk.
    Disk(String),
    /// The text is not well formed XML: the parser's own reason.
    NotXml(String),
    /// The profile's content is wrong or can't be read by this program.
    Profile(String),
    /// The program refused to read it, with its own message.
    Refused(String),
    /// A setting that should hold a number holds nothing.
    MissingNumber(String),
    /// A setting's text is not a number.
    BadNumber(String),
    /// Anything else the load stopped for.
    Other(String),
}

impl ProfileLoadError {
    /// The error's own text, without the words for what happened.
    pub fn detail(&self) -> &str {
        match self {
            ProfileLoadError::FileMissing(t)
            | ProfileLoadError::Disk(t)
            | ProfileLoadError::NotXml(t)
            | ProfileLoadError::Profile(t)
            | ProfileLoadError::Refused(t)
            | ProfileLoadError::MissingNumber(t)
            | ProfileLoadError::BadNumber(t)
            | ProfileLoadError::Other(t) => t,
        }
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            ProfileLoadError::FileMissing(_) => "file missing",
            ProfileLoadError::Disk(_) => "disk",
            ProfileLoadError::NotXml(_) => "not XML",
            ProfileLoadError::Profile(_) => "profile data",
            ProfileLoadError::Refused(_) => "refused",
            ProfileLoadError::MissingNumber(_) => "missing number",
            ProfileLoadError::BadNumber(_) => "bad number",
            ProfileLoadError::Other(_) => "failed",
        }
    }
}

impl fmt::Display for ProfileLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}
