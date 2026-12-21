// SPDX-License-Identifier: GPL-3.0-only

//! Typed settings: what a typed whole number or wait does to a clamped setting, the helper messages
//! and the trace and log lines of each step.

use super::devices::{automatic_rows, DeviceRow};
use super::options::HELPER_MESSAGE;
use super::parse::parse_minutes;

/// What a typed whole number does to a clamped setting (`setDevicesWaitS` and the like).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    /// The clamped value differs from the saved one: trace it, save it, `_changed()`.
    Save { value: i64, trace: String },
    /// Nothing to save: the window shows the saved value again (`settingsChanged`).
    Reshow,
}

/// `trace` has one `{}` for the value ("Movement needed: {} %").
pub fn set_clamped(typed: i64, low: i64, high: i64, saved: i64, trace: &str) -> Typed {
    let value = typed.max(low).min(high);
    if value != saved {
        Typed::Save {
            value,
            trace: trace.replacen("{}", &value.to_string(), 1),
        }
    } else {
        Typed::Reshow
    }
}

/// The trace formats of the three clamped settings.
pub const TRACE_MOVEMENT: &str = "Movement needed: {} %";
pub const TRACE_HOLD_FOR: &str = "Hold for: {} min";
pub const TRACE_DEVICES_WAIT: &str = "Wait for devices to switch off: {} s";

/// `setHoldController`'s trace line.
pub fn hold_controller_trace(on: bool) -> String {
    format!("Hold off while a game controller is in use: {}", on_off(on))
}

/// What a typed wait does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitTyped {
    /// Not a time: nothing changes, the setter returns false.
    Invalid,
    /// A time equal to the saved one: returns true.
    Unchanged,
    /// Save these seconds, `_changed()`, return true.
    Save(i64),
}

/// Reads the typed wait in minutes: invalid, save a new value, or unchanged.
pub fn set_wait(text: &str, saved_s: i64) -> WaitTyped {
    match parse_minutes(text) {
        None => WaitTyped::Invalid,
        Some(s) if s != saved_s => WaitTyped::Save(s),
        Some(_) => WaitTyped::Unchanged,
    }
}

pub fn on_off(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

// The helper (S25, S26) --------------------------------------------------------------------------

/// `helper_wanted` (S25): the mode on, Power off displays on, at least one Automatic device.
pub fn helper_wanted(enabled: bool, off_on: bool, rows: &[DeviceRow]) -> bool {
    enabled && off_on && !automatic_rows(rows).is_empty()
}

/// `helper_message` (S26): the window's text when the helper should run and doesn't. `status`
/// is `disabler.status_text()`, `running` is `disabler.helper_running()`; `state` is `Err`
/// when reading them failed.
pub fn helper_message(starting: bool, wanted: bool, state: Result<(&str, bool), ()>) -> String {
    if starting || !wanted {
        return String::new();
    }
    match state {
        Ok((status, running)) => {
            if status.is_empty() && !running {
                HELPER_MESSAGE.into()
            } else {
                status.into()
            }
        }
        Err(()) => HELPER_MESSAGE.into(),
    }
}

/// `(log level, log text, trace text)`; a refusal stops further starts until
/// Try again. `ok` true is logged at info.
pub fn helper_done_texts(ok: bool, error: &str) -> (&'static str, String, String) {
    if ok {
        (
            "info",
            "Screen Saver Mode: the device helper is running".into(),
            "device helper started".into(),
        )
    } else {
        let why = if error.is_empty() {
            "it could not start"
        } else {
            error
        };
        (
            "warning",
            format!("Screen Saver Mode: the device helper isn't running: {why}"),
            format!("device helper not started: {why}"),
        )
    }
}

pub const TRACE_HELPER_STARTING: &str = "device helper: starting";
pub const TRACE_TRY_AGAIN: &str = "Try again pressed";
pub const TRACE_HELPER_NOT_RUNNING: &str = "devices not disabled: the helper isn't running";
pub const TRACE_DEVICES_UNREADABLE: &str =
    "devices not disabled: the connected devices couldn't be read";
pub const TRACE_NO_AUTOMATIC_CONNECTED: &str =
    "devices not disabled: no Automatic device is connected";
pub const TRACE_SWITCHED_OFF_REENABLE: &str = "mode or power off switched off: re-enabling devices";
pub const TRACE_TEST_NOW: &str = "Test now pressed";
pub const TRACE_TEST_CANCELLED: &str = "Test now cancelled";
pub const TRACE_RETRY_DEVICES: &str = "Devices back on: Try again pressed";
pub const TRACE_TURN_OFF_NOW: &str = "Turn displays off now (tray)";
pub const TRACE_REFRESH_DEVICES: &str = "Refresh Devices pressed";
pub const TRACE_REFRESH_DEVICES_RUNNING: &str =
    "Refresh Devices pressed: a check is already running";

/// `set_ssm_enabled`'s trace line (the tray).
pub fn tray_trace(on: bool) -> String {
    format!("Screen Saver Mode {} (tray)", on_off(on))
}

/// `_trace("Message shown: ...")`.
pub fn message_shown(text: &str) -> String {
    format!("Message shown: {text}")
}
