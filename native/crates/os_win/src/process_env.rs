// SPDX-License-Identifier: GPL-3.0-only

//! Setting an environment variable that Qt (or any C or C++ code in the process) has to see.
//!
//! On Windows the process has two copies of its environment: the operating system's block
//! (`SetEnvironmentVariableW`, what Rust's `std::env::set_var` changes) and the C runtime's
//! own copy, made when the process starts. Qt reads its variables (`QT_QPA_PLATFORM`,
//! `QSG_*`, `QML_*`) through the C runtime, so a value put only in the operating system's
//! block is never seen by it (incident 2026-12-12; 13 S136: a test copy showed its windows on
//! the real screen). `_wputenv_s` updates both copies, so every in-process variable meant for
//! Qt is set through [`set`] (the one owner; the Qt shim has no setter of its own, and a source
//! scan test, `test/unit/test_qt_env_setter.py`, fails on a plain `set_var` of a Qt name).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

extern "C" {
    /// The C runtime's wide-character `setenv`: 0 when it took.
    fn _wputenv_s(name: *const u16, value: *const u16) -> i32;
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// Sets `name` to `value` in the operating system's environment and in the C runtime's, so
/// both Rust (`std::env::var`) and Qt read it. `Err` words a refusal (an empty name, a name
/// with `=`, an embedded NUL). Call it before the threads that read the environment start.
pub fn set(name: &str, value: &OsStr) -> Result<(), String> {
    if name.is_empty() || name.contains('=') || name.contains('\0') {
        return Err(format!("{name:?} is not a variable name"));
    }
    let (name_w, value_w) = (wide(OsStr::new(name)), wide(value));
    // SAFETY: both buffers are NUL-terminated UTF-16 that outlive the call; the C runtime
    // copies them.
    let code = unsafe { _wputenv_s(name_w.as_ptr(), value_w.as_ptr()) };
    if code == 0 {
        Ok(())
    } else {
        Err(format!("_wputenv_s({name}) failed with {code}"))
    }
}

/// [`set`] for a caller that can only go on: a refusal is logged as a warning.
pub fn set_or_warn(name: &str, value: &str) {
    if let Err(why) = set(name, OsStr::new(value)) {
        log::warn!("{why}");
    }
}

#[cfg(test)]
mod tests;
