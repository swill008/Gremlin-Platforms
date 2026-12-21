// SPDX-License-Identifier: GPL-3.0-only
//! `str(OSError)` and its parts: the Windows message, the styles and the texts of an `io::Error`.

use std::io;

use super::errno::{errno_class, errno_text, win_errno};

/// A Windows code's message as `PyErr_SetExcFromWindowsErr` words it: `FormatMessageW`, then
/// trailing control characters, spaces and dots cut; "Windows Error 0x<code>" when Windows
/// has no text for it.
pub fn win_message(code: i32) -> String {
    let shown = io::Error::from_raw_os_error(code).to_string();
    match shown.strip_suffix(&format!("(os error {code})")) {
        Some(text) if !text.starts_with("OS Error ") => text
            .trim_end_matches(|c: char| c <= ' ' || c == '.')
            .to_owned(),
        _ => format!("Windows Error 0x{code:x}"),
    }
}

// ---- `str(OSError)` and its parts ---------------------------------------------------------

/// Which way the old program raised the error: a C-runtime call such as `open()` (`[Errno 13]
/// Permission denied: 'p'`) or a Windows call such as `os.unlink` (`[WinError 5] Access
/// is denied: 'p'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsStyle {
    Errno,
    WinError,
}

/// An error's `strerror` as the old program gives it (no path): for a Windows call the message
/// Windows has for the code, for a C-runtime call the text of the errno the old program maps it
/// to (`os_errors`: every code).
pub fn os_strerror(e: &io::Error, style: OsStyle) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    match style {
        OsStyle::WinError => win_message(code),
        OsStyle::Errno => errno_text(win_errno(code)),
    }
}

/// The Windows text of a socket error without its code or final period: the old program's
/// `OSError.strerror` for a `WinError` (`Only one usage of each socket address ...`). Rust's
/// own text is `<text>. (os error N)`; an error without an OS code keeps its own text.
pub fn winerror_strerror(e: &io::Error) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    let shown = e.to_string();
    let text = shown
        .strip_suffix(&format!("(os error {code})"))
        .unwrap_or(&shown);
    text.trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .to_owned()
}

/// `str(OSError)` for a socket error: `[WinError 10048] Only one usage ...` (no path).
pub fn winerror_text(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(code) => format!("[WinError {code}] {}", winerror_strerror(e)),
        None => e.to_string(),
    }
}

/// `str(socket.gaierror)` for a name that did not resolve: `[Errno 11001] getaddrinfo failed`.
pub fn getaddrinfo_text(e: &io::Error) -> String {
    format!(
        "[Errno {}] getaddrinfo failed",
        e.raw_os_error().unwrap_or(11001)
    )
}

/// The class the old program raises for an error (`OSError` picks its subclass by errno):
/// `FileNotFoundError`, `PermissionError`, `FileExistsError`, ... or plain `OSError`.
pub fn os_error_class(e: &io::Error) -> &'static str {
    match e.raw_os_error() {
        Some(code) => errno_class(win_errno(code)),
        None => "OSError",
    }
}

/// `str(OSError)` for an error on `path`.
pub fn os_error_text(e: &io::Error, path: &str, style: OsStyle) -> String {
    os_error_text_paths(e, &[path], style)
}

/// `str(OSError)` for an error on no path (`[Errno 13] Permission denied`, as `os.fsync`
/// raises it), one path, or two (`os.replace`: `'a' -> 'b'`).
pub fn os_error_text_paths(e: &io::Error, paths: &[&str], style: OsStyle) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    let errno = win_errno(code);
    let shown: Vec<String> = paths
        .iter()
        .map(|path| crate::py_repr::str_repr(path))
        .collect();
    let head = match style {
        OsStyle::WinError => format!("[WinError {code}] {}", win_message(code)),
        OsStyle::Errno => format!("[Errno {errno}] {}", errno_text(errno)),
    };
    if shown.is_empty() {
        head
    } else {
        format!("{head}: {}", shown.join(" -> "))
    }
}
