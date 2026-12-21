// SPDX-License-Identifier: GPL-3.0-only

//! Start with Windows (01 S194): the program's value in the user's own Windows sign-in list,
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Windows' list is the truth; nothing
//! else stores whether it is on. Python `gremlin/startup_entry.py`.
//!
//! * [`state`], [`is_enabled`] and [`set_enabled`] take the registry as a [`Store`] and an
//!   [`ApprovedStore`] (the read-only StartupApproved record), so tests pass fakes;
//!   [`RunStore`] and [`ApprovedRun`] are the real ones and refuse under any cargo test
//!   ([`Blocked`], Python `RealRegistryBlocked`): the real registry is never touched there.
//! * [`open_windows_startup_settings`] asks Windows' Startup Apps page to open through an
//!   [`Opener`]; [`ShellOpener`] is the real one and refuses under test as well.
//!
//! Differences from Python: [`command`] makes only the installed form
//! (`"<exe>" --start-minimized`); the run-from-source form (`pythonw` with
//! `joystick_gremlin.py`) has no Rust counterpart because the Rust program is always an exe.
//! A registry error whose code the program has no Windows text for is shown with Rust's text
//! of the error instead of Python's (the codes a Run key gives, such as 5, are all known).

use std::io;

use gremlin_core::os_errors::{os_error_text_paths, OsStyle};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const VALUE_NAME: &str = "Gremlin-Platforms";
/// Windows' own Startup Apps switch is recorded here (read, never written).
pub const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
pub const NOTE_OFF_IN_WINDOWS: &str = "Turned off in Windows' Startup Apps";
pub const SETTINGS_URI: &str = "ms-settings:startupapps";

/// The real registry or Windows settings used from a test (Python `RealRegistryBlocked`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked(pub String);

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Blocked {}

/// True unless the real program enabled real mode, and under any test: the real registry
/// and Windows settings are never touched.
fn under_test() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

/// What `state` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    /// The entry is there, switched off in Windows' Startup Apps.
    OffInWindows,
    On,
}

impl State {
    /// Python's text: "off", "off_in_windows", "on".
    pub fn text(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OffInWindows => "off_in_windows",
            Self::On => "on",
        }
    }
}

/// The Run key. An error is Python's `OSError`.
pub trait Store {
    fn get(&self, name: &str) -> io::Result<Option<String>>;
    fn set(&self, name: &str, value: &str) -> io::Result<()>;
    fn delete(&self, name: &str) -> io::Result<()>;
}

/// Read-only: the StartupApproved record, whose first byte is odd when the user turned the
/// entry off in Windows' Startup Apps.
pub trait ApprovedStore {
    fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>>;
}

/// `"<exe>" --start-minimized`: the sign-in command for the installed exe.
pub fn command(exe: &str) -> String {
    format!("\"{exe}\" --start-minimized")
}

/// "off" (no entry), "off_in_windows" (entry present, switched off in Windows' Startup Apps)
/// or "on". An unreadable record counts as absent. An error reading the Run key itself is
/// raised, as in Python.
pub fn state(store: &dyn Store, approved: &dyn ApprovedStore) -> io::Result<State> {
    if store.get(VALUE_NAME)?.is_none() {
        return Ok(State::Off);
    }
    let data = approved.get(VALUE_NAME).unwrap_or(None);
    match data {
        Some(bytes) if bytes.first().is_some_and(|b| b % 2 == 1) => Ok(State::OffInWindows),
        _ => Ok(State::On),
    }
}

/// True when the entry is there and Windows lets it run.
#[cfg(test)]
pub fn is_enabled(store: &dyn Store, approved: &dyn ApprovedStore) -> io::Result<bool> {
    Ok(state(store, approved)? == State::On)
}

/// Adds (`on`, with the sign-in `command`) or removes the value; true when done, false
/// (logged) when Windows refused.
pub fn set_enabled(on: bool, store: &dyn Store, command: &str) -> bool {
    set_enabled_to(on, store, command, &mut system_log)
}

/// One "system" log line: the level ("INFO", "WARNING") and the text.
pub type LogFn<'a> = &'a mut dyn FnMut(&str, String);

/// The program's own sink: the "system" log.
fn system_log(level: &str, text: String) {
    if level == "WARNING" {
        log::warn!(target: "system", "{text}");
    } else {
        log::info!(target: "system", "{text}");
    }
}

/// [`set_enabled`] with its log lines given to `log` (tests collect them).
pub fn set_enabled_to(on: bool, store: &dyn Store, command: &str, log: LogFn<'_>) -> bool {
    let done = if on {
        store.set(VALUE_NAME, command)
    } else {
        store.delete(VALUE_NAME)
    };
    if let Err(error) = done {
        let verb = if on { "added to" } else { "removed from" };
        log(
            "WARNING",
            format!(
                "Start with Windows: the entry could not be {verb} the Windows sign-in list: {}",
                os_error_text_paths(&error, &[], OsStyle::WinError)
            ),
        );
        return false;
    }
    log(
        "INFO",
        format!("Start with Windows: {}", if on { "on" } else { "off" }),
    );
    true
}

/// Opens a URI the way `os.startfile` does (ShellExecute "open").
pub trait Opener {
    fn open(&self, uri: &str) -> io::Result<()>;
}

/// Opens Windows' Startup Apps page; true when asked. A failure is logged and answers false.
pub fn open_windows_startup_settings(opener: &dyn Opener) -> bool {
    open_windows_startup_settings_to(opener, &mut system_log)
}

/// [`open_windows_startup_settings`] with its log line given to `log`.
pub fn open_windows_startup_settings_to(opener: &dyn Opener, log: LogFn<'_>) -> bool {
    if let Err(error) = opener.open(SETTINGS_URI) {
        log(
            "WARNING",
            format!(
                "Start with Windows: could not open Windows settings: {}",
                os_error_text_paths(&error, &[SETTINGS_URI], OsStyle::WinError)
            ),
        );
        return false;
    }
    true
}

/// The real opener: `ShellExecuteW(NULL, "open", uri)`; refuses under test.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShellOpener;

impl Opener for ShellOpener {
    fn open(&self, uri: &str) -> io::Result<()> {
        if under_test() {
            return Err(io::Error::other(Blocked(
                "startup_entry opened Windows settings from a test".to_owned(),
            )));
        }
        // SAFETY: plain strings that outlive the call; no window, no parameters.
        let result = unsafe {
            ShellExecuteW(
                None,
                &HSTRING::from("open"),
                &HSTRING::from(uri),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // Greater than 32 is success; a smaller value is the error code (as `os.startfile`).
        let code = result.0 as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32))
        }
    }
}

// ---------------------------------------------------------------- the real registry

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key is owned by this value and closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn os_error(code: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(code.0 as i32)
}

fn open_key(
    path: &str,
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> io::Result<Key> {
    let mut hkey = HKEY::default();
    // SAFETY: `hkey` is a valid out pointer; the path string lives for the call.
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            access,
            &mut hkey,
        )
    };
    if rc == ERROR_SUCCESS {
        Ok(Key(hkey))
    } else {
        Err(os_error(rc))
    }
}

/// The value's type and bytes; `Err` with the Windows error (2 when missing).
fn query(key: &Key, name: &str) -> io::Result<(REG_VALUE_TYPE, Vec<u8>)> {
    let wname = HSTRING::from(name);
    let mut kind = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: asks for the type and size only; the out pointers are valid.
    let rc =
        unsafe { RegQueryValueExW(key.0, &wname, None, Some(&mut kind), None, Some(&mut size)) };
    if rc != ERROR_SUCCESS {
        return Err(os_error(rc));
    }
    let mut data = vec![0u8; size as usize + 2];
    let mut got = size;
    // SAFETY: `data` has `size` + 2 bytes; `got` says how many may be written.
    let rc = unsafe {
        RegQueryValueExW(
            key.0,
            &wname,
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut got),
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(os_error(rc));
    }
    data.truncate(got as usize);
    Ok((kind, data))
}

fn not_found(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND.0 as i32)
}

/// The HKCU Run key (no administrator permission needed). Refuses under test.
#[derive(Debug)]
pub struct RunStore(());

impl RunStore {
    pub fn new() -> Result<Self, Blocked> {
        if under_test() {
            return Err(Blocked(
                "startup_entry used the real registry from a test".to_owned(),
            ));
        }
        Ok(Self(()))
    }
}

impl Store for RunStore {
    fn get(&self, name: &str) -> io::Result<Option<String>> {
        let key = match open_key(RUN_KEY, KEY_READ) {
            Ok(key) => key,
            Err(e) if not_found(&e) => return Ok(None),
            Err(e) => return Err(e),
        };
        match query(&key, name) {
            // Python's `str(winreg.QueryValueEx(...)[0])`, whatever the type.
            Ok((kind, data)) => Ok(Some(gremlin_core::py_repr::winreg_text(kind.0, &data).0)),
            Err(e) if not_found(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn set(&self, name: &str, value: &str) -> io::Result<()> {
        let mut hkey = HKEY::default();
        // SAFETY: `hkey` is a valid out pointer; the strings live for the call.
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN_KEY),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(os_error(rc));
        }
        let key = Key(hkey);
        let bytes: Vec<u8> = value
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        // SAFETY: the key is open; `bytes` is the UTF-16 text with its end NUL.
        let rc = unsafe { RegSetValueExW(key.0, &HSTRING::from(name), None, REG_SZ, Some(&bytes)) };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(os_error(rc))
        }
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        let key = match open_key(RUN_KEY, KEY_SET_VALUE) {
            Ok(key) => key,
            Err(e) if not_found(&e) => return Ok(()),
            Err(e) => return Err(e),
        };
        // SAFETY: the key is open; the name string lives for the call.
        let rc = unsafe { RegDeleteValueW(key.0, &HSTRING::from(name)) };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            let error = os_error(rc);
            if not_found(&error) {
                Ok(())
            } else {
                Err(error)
            }
        }
    }
}

/// The real StartupApproved record (read only). Refuses under test.
#[derive(Debug)]
pub struct ApprovedRun(());

impl ApprovedRun {
    pub fn new() -> Result<Self, Blocked> {
        if under_test() {
            return Err(Blocked(
                "startup_entry used the real registry from a test".to_owned(),
            ));
        }
        Ok(Self(()))
    }
}

impl ApprovedStore for ApprovedRun {
    /// Any error reads as "no record" (Python catches `OSError`); a value that is not binary
    /// is no record either.
    fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let Ok(key) = open_key(APPROVED_KEY, KEY_READ) else {
            return Ok(None);
        };
        const REG_BINARY: u32 = 3;
        match query(&key, name) {
            Ok((kind, data)) if kind.0 == REG_BINARY => Ok(Some(data)),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests;
