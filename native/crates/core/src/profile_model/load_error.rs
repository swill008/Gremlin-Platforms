// SPDX-License-Identifier: GPL-3.0-only

//! Why a profile's text didn't load, in the program's own words. It is written to the log as
//! `<what>: <detail>`. The window shows only a plain sentence made from the detail
//! (`xml_error::plain_read_reason` reads the XML parser's reason, "no element found" and the
//! "This profile is of version N" text out of it), so those details keep their words.
//!
//! Replaced the `PyFailure` (a class name such as `ValueError` and its text) on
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

    /// ONE-TIME (OT-8): the file is in the old layout (16 S303-S305, 04 S25): the caller shows the
    /// sentence with **Update Files...**, and a last profile like that is no failed load (04 S22).
    pub fn is_old_layout(&self) -> bool {
        matches!(self, ProfileLoadError::Profile(text) if text == crate::error::OLD_LAYOUT_SENTENCE)
    }

    /// The words for what happened, put before the detail in the log.
    fn what(&self) -> &'static str {
        match self {
            ProfileLoadError::FileMissing(_) => "The profile file isn't there",
            ProfileLoadError::Disk(_) => "The profile file can't be read from the disk",
            ProfileLoadError::NotXml(_) => "The file can't be read as a profile",
            ProfileLoadError::Profile(_) => "The profile can't be used",
            ProfileLoadError::Refused(_) => "The program refused to read the profile",
            ProfileLoadError::MissingNumber(_) => "A setting that should be a number is empty",
            ProfileLoadError::BadNumber(_) => "A setting isn't a number",
            ProfileLoadError::Other(_) => "The profile couldn't be loaded",
        }
    }
}

impl fmt::Display for ProfileLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what(), self.detail())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_plain_sentences_without_the_old_labels() {
        let all = [
            ProfileLoadError::FileMissing("a".into()),
            ProfileLoadError::Disk("a".into()),
            ProfileLoadError::NotXml("a".into()),
            ProfileLoadError::Profile("a".into()),
            ProfileLoadError::Refused("a".into()),
            ProfileLoadError::MissingNumber("a".into()),
            ProfileLoadError::BadNumber("a".into()),
            ProfileLoadError::Other("a".into()),
        ];
        for e in &all {
            let text = e.to_string();
            assert!(text.ends_with(": a"), "{text}");
            for old in [
                "not XML",
                "profile data",
                "bad number",
                "missing number",
                "file missing",
            ] {
                assert!(!text.contains(old), "{text}");
            }
        }
        assert_eq!(
            ProfileLoadError::NotXml("mismatched tag".into()).to_string(),
            "The file can't be read as a profile: mismatched tag"
        );
    }
}
