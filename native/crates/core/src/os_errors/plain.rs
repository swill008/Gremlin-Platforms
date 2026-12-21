// SPDX-License-Identifier: GPL-3.0-only
//! Plain words for a Windows file error, for the messages the user reads ("another program has
//! it open"). The one owner; callers add their own "what failed" lead-in.

use std::borrow::Cow;
use std::io;
use std::path::Path;

use super::win_message;
use crate::error::GremlinError;

/// Why a file call failed, in a few plain words, by Windows error code. A code with no plain
/// words here is Windows' own message, first letter lowercased and no closing full stop; an
/// error without a code is its own text.
pub fn plain_reason(e: &io::Error) -> Cow<'static, str> {
    let Some(code) = e.raw_os_error() else {
        return Cow::Owned(e.to_string());
    };
    let words = match code {
        2 | 3 => "it isn't there",
        5 => {
            "access was refused, because it's read-only or the program isn't allowed to write there"
        }
        1314 => "the program doesn't have the right to do that",
        32 | 33 => "another program has it open",
        39 | 112 => "the disk is full",
        19 => "the disk is write-protected",
        183 | 80 => "it already exists",
        145 => "the folder isn't empty",
        123 | 161 => "the name isn't valid",
        206 => "the path is too long",
        21 => "the drive isn't ready",
        15 => "the drive isn't there",
        _ => {
            let text = win_message(code);
            if text.starts_with("Windows Error 0x") {
                return Cow::Owned(text);
            }
            let text = text.trim_end_matches('.');
            let mut chars = text.chars();
            return Cow::Owned(match chars.next() {
                Some(first) => first.to_lowercase().chain(chars).collect(),
                None => String::new(),
            });
        }
    };
    Cow::Borrowed(words)
}

/// A failed file call carried in a [`GremlinError`], as the user reads it: an OS error is its
/// [`plain_reason`] (Windows' full text goes to the log, question 22 a), anything else its own
/// text. The one rule every "couldn't be written" line uses; callers add their lead-in.
pub fn plain_error_reason(error: &GremlinError) -> String {
    match error {
        GremlinError::Io { source, .. } => {
            ::log::info!(target: "system", "A file call failed: {error}");
            plain_reason(source).into_owned()
        }
        other => other.to_string(),
    }
}

/// [`plain_reason`] for a Windows code as the system returned it: an HRESULT above `i32::MAX`
/// (such as 0x800704C7) is bit-cast, so Windows' own words for it appear, never "success".
pub fn plain_reason_code(code: u32) -> Cow<'static, str> {
    plain_reason(&io::Error::from_raw_os_error(code as i32))
}

/// "reason (file name)": [`plain_reason`] with the file's name only, never the whole path.
pub fn plain_reason_named(e: &io::Error, path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy());
    format!("{} ({name})", plain_reason(e))
}

/// "`what`: reason (file name)."
pub fn plain_file_problem(what: &str, e: &io::Error, path: &Path) -> String {
    format!("{what}: {}.", plain_reason_named(e, path))
}
