// SPDX-License-Identifier: GPL-3.0-only
//! Python's `OSError` words for a Windows error code (D78 OS-ERROR-TABLE): the errno Python
//! maps every Windows code to (`winerror_to_errno`, CPython's `PC/errmap.h`), that errno's
//! `strerror`, and the class `OSError` becomes for it. The tables are saved answers
//! kept by hand in `tests/testdata`, taken from a running Python; the winerror text itself is
//! never stored: Python asks `FormatMessageW` at run time and so does [`win_message`] (through
//! the standard library's `io::Error`, the same call). It also words `str(OSError)` for an
//! `io::Error` ([`os_error_text`], `[WinError n]`, `getaddrinfo`); every module imports them from here.

mod errno;
mod plain;
mod text;
mod win_errno_high;
mod win_errno_low;

pub use errno::{errno_class, errno_text, win_errno};
pub use plain::{plain_file_problem, plain_reason, plain_reason_code, plain_reason_named};
pub use text::{
    getaddrinfo_text, os_error_class, os_error_text, os_error_text_paths, os_strerror, win_message,
    winerror_strerror, winerror_text, OsStyle,
};

#[cfg(test)]
mod tests;
