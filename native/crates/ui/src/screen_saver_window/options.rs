// SPDX-License-Identifier: GPL-3.0-only

//! Setting names (section "global", group "screen-saver-mode"), limits, fixed texts and the option
//! rows.

use serde_json::{json, Value};

pub const SECTION: &str = "global";
pub const GROUP: &str = "screen-saver-mode";
pub const ENABLED: &str = "enabled";
pub const SAVER_ON: &str = "screen-saver-on";
pub const SAVER_WAIT: &str = "screen-saver-wait-s";
pub const OFF_ON: &str = "power-off-on";
pub const OFF_WAIT: &str = "power-off-wait-s";
pub const HOLD_FULLSCREEN: &str = "hold-fullscreen";
pub const DEVICES_WAIT: &str = "devices-wait-s";
pub const DEVICES_WAIT_DEFAULT: i64 = 10;
pub const DEVICES_WAIT_MIN: i64 = 1;
pub const DEVICES_WAIT_MAX: i64 = 60;
pub const HOLD_CONTROLLER: &str = "hold-controller";
pub const CONTROLLER_MOVEMENT: &str = "controller-movement-pct";
pub const CONTROLLER_MOVEMENT_DEFAULT: i64 = 5;
pub const CONTROLLER_MOVEMENT_MIN: i64 = 1;
pub const CONTROLLER_MOVEMENT_MAX: i64 = 50;
pub const CONTROLLER_HOLD: &str = "controller-hold-min";
pub const CONTROLLER_HOLD_DEFAULT: i64 = 5;
pub const CONTROLLER_HOLD_MIN: i64 = 1;
pub const CONTROLLER_HOLD_MAX: i64 = 60;
pub const DEVICES: &str = "devices";
pub const WAKE_PC: &str = "wake-pc";
/// All twelve names, in registration order.
pub const NAMES: [&str; 12] = [
    ENABLED,
    SAVER_ON,
    SAVER_WAIT,
    OFF_ON,
    OFF_WAIT,
    HOLD_FULLSCREEN,
    HOLD_CONTROLLER,
    CONTROLLER_MOVEMENT,
    CONTROLLER_HOLD,
    DEVICES_WAIT,
    DEVICES,
    WAKE_PC,
];

pub const AUTOMATIC: &str = "automatic";
pub const MANUAL: &str = "manual";

pub const HOLD_NO_WAKE_DEVICE: &str = "no_wake_device";
pub const WAITING_TEXT: &str = "Waiting: select at least one keyboard or mouse on Wake PC.";
pub const HOW_KEY: &str = "key";
pub const HOW_CLICK: &str = "click";
pub const HOW_YOU: &str = "you";
pub const HOW_UNTICK: &str = "untick";
pub const NOT_CONNECTED: &str = "not connected";
pub(super) const KINDS: [&str; 2] = ["keyboard", "mouse"];
pub const HELPER_MESSAGE: &str = "Devices can't be disabled: the helper isn't running";
/// The longest wait that can be typed (minutes) and stored (seconds).
pub const MAX_WAIT_MIN: f64 = 999.0;
pub const MAX_WAIT_S: i64 = 86400;
pub const SCAN_SECONDS: f64 = 4.0;
/// S33: a row stays "in use now" this long after its device's last input.
pub const IN_USE_S: f64 = 2.0;
/// The wake count from which the Wake-ups row points at Automatic (S20).
pub const WAKES_HINT_AT: u64 = 3;
pub const KIND_PROCESS: &str = "PROCESS";
pub const PROGRAMS: &str = "programs";
pub const SYSTEM: &str = "system";
pub const SNAPSHOT_SECTION: &str = "Screen Saver Mode";
/// The "Test now" countdown the window starts (seconds).
pub const TEST_COUNTDOWN_S: f64 = 5.0;
/// The status poll while the window is open (milliseconds).
pub const POLL_MS: u64 = 1000;

/// S30: how a row was selected, as its note says it ("" for an unknown word).
pub fn how_note(how: &str) -> &'static str {
    match how {
        HOW_KEY => "selected when you pressed a key",
        HOW_CLICK => "selected when you clicked",
        HOW_YOU => "selected by you",
        HOW_UNTICK => "you cleared it",
        _ => "",
    }
}

pub(super) fn kind_word(kind: &str) -> &'static str {
    match kind {
        "DRIVER" => "driver",
        "SERVICE" => "service",
        _ => "",
    }
}

// The twelve registered settings ------------------------------------------------------

/// One `register_options` row: name, `PropertyType` name, default, description, extra
/// (`{"min", "max"}` or empty).
#[derive(Debug, Clone, PartialEq)]
pub struct OptionRow {
    pub name: &'static str,
    pub kind: &'static str,
    pub default: Value,
    pub description: &'static str,
    pub extra: Value,
}

/// `register_options()`: the rows in order (01 S6).
pub fn option_rows() -> Vec<OptionRow> {
    let row = |name, kind, default: Value, description, extra: Value| OptionRow {
        name,
        kind,
        default,
        description,
        extra,
    };
    let range = |min: i64, max: i64| json!({"min": min, "max": max});
    vec![
        row(
            ENABLED,
            "Bool",
            json!(false),
            "Screen Saver Mode: keep the program's own idle time from the \
             keyboard and mouse only, and start the screen saver and power off \
             the displays when their waits run out.",
            json!({}),
        ),
        row(
            SAVER_ON,
            "Bool",
            json!(true),
            "Screen Saver Mode: start the screen saver chosen in Windows.",
            json!({}),
        ),
        row(
            SAVER_WAIT,
            "Int",
            json!(0),
            "Screen Saver Mode's screen saver wait in seconds; 0 uses Windows' \
             screen saver wait.",
            range(0, MAX_WAIT_S),
        ),
        row(
            OFF_ON,
            "Bool",
            json!(true),
            "Screen Saver Mode: power off the displays.",
            json!({}),
        ),
        row(
            OFF_WAIT,
            "Int",
            json!(0),
            "Screen Saver Mode's power off wait in seconds; 0 uses Windows' \
             display-off time.",
            range(0, MAX_WAIT_S),
        ),
        row(
            HOLD_FULLSCREEN,
            "Bool",
            json!(true),
            "Screen Saver Mode: hold off during full-screen programs.",
            json!({}),
        ),
        row(
            HOLD_CONTROLLER,
            "Bool",
            json!(true),
            "Screen Saver Mode: hold off while a game controller is in use.",
            json!({}),
        ),
        row(
            CONTROLLER_MOVEMENT,
            "Int",
            json!(CONTROLLER_MOVEMENT_DEFAULT),
            "Screen Saver Mode: how far an axis must move within 1 second, \
             in percent of its range, to count as game controller use.",
            range(CONTROLLER_MOVEMENT_MIN, CONTROLLER_MOVEMENT_MAX),
        ),
        row(
            CONTROLLER_HOLD,
            "Int",
            json!(CONTROLLER_HOLD_DEFAULT),
            "Screen Saver Mode: how many minutes the hold lasts after the \
             last game controller button press or movement.",
            range(CONTROLLER_HOLD_MIN, CONTROLLER_HOLD_MAX),
        ),
        row(
            DEVICES_WAIT,
            "Int",
            json!(DEVICES_WAIT_DEFAULT),
            "Screen Saver Mode: at most how many seconds the displays wait \
             for the devices to switch off before they power off.",
            range(DEVICES_WAIT_MIN, DEVICES_WAIT_MAX),
        ),
        row(
            DEVICES,
            "List",
            json!([]),
            "Screen Saver Mode: the devices Refresh Devices found; the Automatic \
             ones are disabled while the displays are off.",
            json!({}),
        ),
        row(
            WAKE_PC,
            "List",
            json!([]),
            "Screen Saver Mode: the keyboards and mice on the Wake PC tab; \
             only the selected ones' input counts.",
            json!({}),
        ),
    ]
}
