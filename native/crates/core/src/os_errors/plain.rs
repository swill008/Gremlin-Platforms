// SPDX-License-Identifier: GPL-3.0-only
//! Plain words for a Windows file error, for the messages the user reads ("another program has
//! it open"). The one owner; callers add their own "what failed" lead-in.

use std::borrow::Cow;
use std::io;
use std::path::Path;

use super::win_message;

/// Why a file call failed, in a few plain words, by Windows error code. A code with no plain
/// words here is Windows' own message, first letter lowercased and no closing full stop; an
/// error without a code is its own text.
pub fn plain_reason(e: &io::Error) -> Cow<'static, str> {
    let Some(code) = e.raw_os_error() else {
        return Cow::Owned(e.to_string());
    };
    let words = match code {
        2 | 3 => "it isn't there",
        5 | 1314 => "access was refused (read-only, or the program isn't allowed to write there)",
        32 | 33 => "another program has it open",
        39 | 112 => "the disk is full",
        19 => "the disk is write-protected",
        183 | 80 => "it already exists",
        145 => "the folder isn't empty",
        123 | 161 => "the name isn't valid",
        206 => "the path is too long",
        21 | 15 => "the drive isn't ready",
        _ => {
            let text = win_message(code);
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

/// "`what`: reason (file name)." The file's name only, never the whole path.
pub fn plain_file_problem(what: &str, e: &io::Error, path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy());
    format!("{what}: {} ({name}).", plain_reason(e))
}
