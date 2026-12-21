// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Screen Saver Mode, the window's rules (12 S1-S43): the saved settings and how a typed value is cleaned, the status texts and the status table,
//! the remembered Devices list (cleaning, merging after Refresh Devices, "Not found" texts, the
//! device key), the Wake PC list (cleaning, merging, ticking, the "in use now" highlight), the
//! Refresh Programs / Refresh System rows and the Ignore outcome, the helper messages and the
//! trace and log lines of each step. No Qt, no Windows calls, no settings store.
//!
//! What stays behind the window's backend (`backends/screen_saver.rs`, driven by `app/src/ssm`):
//! the settings store (the program's configuration reads and writes and its change notice), the
//! core manager calls (`status()`, `apply`, `start_test`, `set_wake_devices` ...), the device
//! disabler and its helper, the HID report scan, the power requests, the program threads and
//! queued hand-back, the timers, and the Screen Saver Mode trace. Every function here takes
//! what it needs as arguments and returns the text, row, list or decision, so the window can be
//! driven by a fake in tests. Texts, key names and value forms are those of the old Python
//! model, whose saved answers are in `testdata/golden.json`.

mod devices;
mod options;
mod parse;
mod programs;
mod snapshot;
mod status_texts;
mod status_view;
mod typed;
mod wake;

pub use devices::{
    automatic_rows, checked_text, device_key, device_numbers, device_row, device_view,
    devices_failed_text, devices_summary, found_text, has_numbers, is_virtual_device,
    merge_devices, remove_device, row_of, saved_devices, saved_pairs, set_device_choice,
    stored_devices, DeviceNumbers, DeviceRow, DevicesResult, DEVICES_NO_START_TEXT,
};
pub use gremlin_core::json_value::truthy as py_truthy;
pub use gremlin_core::pytext::strip as py_strip;
pub use options::{
    how_note, option_rows, OptionRow, AUTOMATIC, CONTROLLER_HOLD, CONTROLLER_HOLD_DEFAULT,
    CONTROLLER_HOLD_MAX, CONTROLLER_HOLD_MIN, CONTROLLER_MOVEMENT, CONTROLLER_MOVEMENT_DEFAULT,
    CONTROLLER_MOVEMENT_MAX, CONTROLLER_MOVEMENT_MIN, DEVICES, DEVICES_WAIT, DEVICES_WAIT_DEFAULT,
    DEVICES_WAIT_MAX, DEVICES_WAIT_MIN, ENABLED, GROUP, HELPER_MESSAGE, HOLD_CONTROLLER,
    HOLD_FULLSCREEN, HOLD_NO_WAKE_DEVICE, HOW_CLICK, HOW_KEY, HOW_UNTICK, HOW_YOU, IN_USE_S,
    KIND_PROCESS, MANUAL, MAX_WAIT_MIN, MAX_WAIT_S, NAMES, NOT_CONNECTED, OFF_ON, OFF_WAIT,
    POLL_MS, PROGRAMS, SAVER_ON, SAVER_WAIT, SCAN_SECONDS, SECTION, SNAPSHOT_SECTION, SYSTEM,
    TEST_COUNTDOWN_S, WAITING_TEXT, WAKES_HINT_AT, WAKE_PC,
};
pub use parse::{
    duration_text, minutes_text, parse_minutes, saved_controller_hold_min,
    saved_controller_movement_pct, saved_devices_wait_s, saved_int, saved_wait_s, LocalTime,
};
pub use programs::{
    ignore_busy_trace, ignore_pressed_trace, list_no_start_text, list_words, program_row,
    refresh_pressed_trace, refresh_running_trace, take_requests, ListWords, Lists, ProgramInfo,
    ProgramRow, RequestsResult, RequestsStep, IGNORE_NO_START_TEXT,
};
pub use snapshot::{hold_now_line, snapshot_lines, Snapshot};
pub use status_texts::{
    freeze_text, hold_text, last_away_text, last_reset_text, off_problem_text, problem_text,
    saver_problem_text,
};
pub use status_view::{StatusRow, View};
pub use typed::{
    helper_done_texts, helper_message, helper_wanted, hold_controller_trace, message_shown, on_off,
    set_clamped, set_wait, tray_trace, Typed, WaitTyped, TRACE_DEVICES_UNREADABLE,
    TRACE_DEVICES_WAIT, TRACE_HELPER_NOT_RUNNING, TRACE_HELPER_STARTING, TRACE_HOLD_FOR,
    TRACE_MOVEMENT, TRACE_NO_AUTOMATIC_CONNECTED, TRACE_REFRESH_DEVICES,
    TRACE_REFRESH_DEVICES_RUNNING, TRACE_RETRY_DEVICES, TRACE_SWITCHED_OFF_REENABLE,
    TRACE_TEST_CANCELLED, TRACE_TEST_NOW, TRACE_TRY_AGAIN, TRACE_TURN_OFF_NOW,
};
pub use wake::{
    kinds_of, merge_wake_rows, saved_wake_rows, stored_wake_rows, ticked_wake_ids,
    wake_found_trace, wake_row, wake_view, ActivityStep, InputDevice, WakeRow, WakeState, WakeStep,
    WAKE_NO_DETECTION_LOG, WAKE_TAB_CLOSED, WAKE_TAB_OPENED,
};

#[cfg(test)]
mod tests;
