// SPDX-License-Identifier: GPL-3.0-only
//! The errno the old program maps a Windows code to, that errno's `strerror` and the class
//! `OSError` takes.

use super::win_errno_high::WIN_TO_ERRNO_HIGH;
use super::win_errno_low::WIN_TO_ERRNO_LOW;

pub(super) static ERRNO_TEXT: [(i32, &str); 20] = [
    (2, "No such file or directory"),
    (4, "Interrupted function call"),
    (7, "Arg list too long"),
    (8, "Exec format error"),
    (9, "Bad file descriptor"),
    (10, "No child processes"),
    (11, "Resource temporarily unavailable"),
    (12, "Not enough space"),
    (13, "Permission denied"),
    (14, "Bad address"),
    (17, "File exists"),
    (18, "Improper link"),
    (20, "Not a directory"),
    (22, "Invalid argument"),
    (24, "Too many open files"),
    (28, "No space left on device"),
    (32, "Broken pipe"),
    (41, "Directory not empty"),
    (42, "Illegal byte sequence"),
    (138, "timed out"),
];

pub(super) static ERRNO_CLASS: [(i32, &str); 20] = [
    (1, "PermissionError"),
    (2, "FileNotFoundError"),
    (3, "ProcessLookupError"),
    (4, "InterruptedError"),
    (10, "ChildProcessError"),
    (11, "BlockingIOError"),
    (13, "PermissionError"),
    (17, "FileExistsError"),
    (20, "NotADirectoryError"),
    (21, "IsADirectoryError"),
    (32, "BrokenPipeError"),
    (138, "TimeoutError"),
    (10035, "BlockingIOError"),
    (10036, "BlockingIOError"),
    (10037, "BlockingIOError"),
    (10053, "ConnectionAbortedError"),
    (10054, "ConnectionResetError"),
    (10058, "BrokenPipeError"),
    (10060, "TimeoutError"),
    (10061, "ConnectionRefusedError"),
];

/// The errno the old program's `OSError(errno, strerror, filename, winerror)` takes for a
/// Windows code.
pub fn win_errno(code: i32) -> i32 {
    let table: &[(i32, i32)] = if code < 11000 {
        &WIN_TO_ERRNO_LOW
    } else {
        &WIN_TO_ERRNO_HIGH
    };
    match table.binary_search_by_key(&code, |r| r.0) {
        Ok(at) => table[at].1,
        Err(_) => 22,
    }
}

/// `os.strerror(errno)` (the C runtime's text), as the old program gives it ("Unknown error"
/// past its table).
pub fn errno_text(errno: i32) -> String {
    match ERRNO_TEXT.binary_search_by_key(&errno, |r| r.0) {
        Ok(at) => ERRNO_TEXT[at].1.to_owned(),
        Err(_) => "Unknown error".to_owned(),
    }
}

/// The class `OSError(errno, ...)` becomes (`FileNotFoundError`, ...), "OSError" for the rest.
pub fn errno_class(errno: i32) -> &'static str {
    match ERRNO_CLASS.binary_search_by_key(&errno, |r| r.0) {
        Ok(at) => ERRNO_CLASS[at].1,
        Err(_) => "OSError",
    }
}
