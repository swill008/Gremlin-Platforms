// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Screen Saver Mode, the window's rules (12 S1-S43; moved from
//! `gremlin/ui/screen_saver_mode_model.py`, `ScreenSaverModeModel` and its module functions):
//! the saved settings and how a typed value is cleaned, the status texts and the status table,
//! the remembered Devices list (cleaning, merging after Refresh Devices, "Not found" texts, the
//! device key), the Wake PC list (cleaning, merging, ticking, the "in use now" highlight), the
//! Refresh Programs / Refresh System rows and the Ignore outcome, the helper messages and the
//! trace and log lines of each step. No Qt, no Windows calls, no settings store.
//!
//! What stays behind the window's backend (Python until the model moves): the settings store
//! (`config.Configuration` reads and writes, `signal.configChanged`), the core manager calls
//! (`status()`, `apply`, `start_test`, `set_wake_devices` ...), the device disabler and its
//! helper, `hid_report_scan.scan/present`, `power_requests.list_requests/split/set_ignored`,
//! the program threads and queued hand-back, the timers, and the Screen Saver Mode trace.
//! Every function here takes what it needs as arguments and returns the text, row, list or
//! decision, so the window can be driven by a fake in tests. Texts, key names and value forms
//! are the Python model's.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use fancy_regex::Regex;
use gremlin_core::pyfloat::{python_float, python_int};
use gremlin_core::pytext::casefold;
use gremlin_core::pytime::datetime_fromisoformat;
use gremlin_core::screen_saver::{LastAway, Status};
use serde_json::{json, Map, Value};

// Setting names (section "global", group "screen-saver-mode") ---------------------------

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
pub const WAITING_TEXT: &str = "Waiting: tick at least one keyboard or mouse on Wake PC.";
pub const HOW_KEY: &str = "key";
pub const HOW_CLICK: &str = "click";
pub const HOW_YOU: &str = "you";
pub const HOW_UNTICK: &str = "untick";
pub const NOT_CONNECTED: &str = "not connected";
const KINDS: [&str; 2] = ["keyboard", "mouse"];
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

/// S30: how a row was ticked, as its note says it ("" for an unknown word).
pub fn how_note(how: &str) -> &'static str {
    match how {
        HOW_KEY => "ticked when you pressed a key",
        HOW_CLICK => "ticked when you clicked",
        HOW_YOU => "ticked by you",
        HOW_UNTICK => "you unticked it",
        _ => "",
    }
}

fn kind_word(kind: &str) -> &'static str {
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
             only the ticked ones' input counts.",
            json!({}),
        ),
    ]
}

// Python value rules (the saved settings are JSON values) ---------------------------------

/// Python `str.strip()`: Unicode white space plus U+001C..U+001F.
pub fn py_strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

pub fn py_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `str(value)` (core's `py_repr`: floats print as Python's repr does).
fn py_str(v: &Value) -> String {
    gremlin_core::py_repr::value_str(v)
}

/// `str(row.get(key, "") or "")`.
fn text_of(row: &Map<String, Value>, key: &str) -> String {
    match row.get(key) {
        Some(v) if py_truthy(v) => py_str(v),
        _ => String::new(),
    }
}

/// Python `int(value)`; `None` where Python raises `TypeError` or `ValueError`.
fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            let f = n.as_f64()?;
            f.is_finite().then_some(f.trunc() as i64)
        }),
        Value::String(s) => python_int(s),
        _ => None,
    }
}

/// `_float`: `float(value or 0.0)`, 0.0 when it isn't a number.
fn py_float(v: &Value) -> f64 {
    if !py_truthy(v) {
        return 0.0;
    }
    match v {
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => python_float(s).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// `_saved_int`: a saved whole number, clamped; an unreadable one is the default.
pub fn saved_int(value: &Value, default: i64, low: i64, high: i64) -> i64 {
    let v = if py_truthy(value) {
        py_int(value)
    } else {
        Some(default)
    };
    match v {
        Some(n) => n.max(low).min(high),
        None => default,
    }
}

/// `saved_wait_s`: a timer's typed wait in seconds (0 = none).
pub fn saved_wait_s(value: &Value) -> i64 {
    let v = if py_truthy(value) {
        py_int(value)
    } else {
        Some(0)
    };
    v.map_or(0, |n| n.clamp(0, MAX_WAIT_S))
}

/// `saved_devices_wait_s`: 1-60 (default 10).
pub fn saved_devices_wait_s(value: &Value) -> i64 {
    saved_int(
        value,
        DEVICES_WAIT_DEFAULT,
        DEVICES_WAIT_MIN,
        DEVICES_WAIT_MAX,
    )
}

/// `saved_controller_movement_pct`: 1-50 (default 5).
pub fn saved_controller_movement_pct(value: &Value) -> i64 {
    saved_int(
        value,
        CONTROLLER_MOVEMENT_DEFAULT,
        CONTROLLER_MOVEMENT_MIN,
        CONTROLLER_MOVEMENT_MAX,
    )
}

/// `saved_controller_hold_min`: 1-60 (default 5).
pub fn saved_controller_hold_min(value: &Value) -> i64 {
    saved_int(
        value,
        CONTROLLER_HOLD_DEFAULT,
        CONTROLLER_HOLD_MIN,
        CONTROLLER_HOLD_MAX,
    )
}

// Texts of times -------------------------------------------------------------------------

/// `duration_text`: "45 s", "2 min 41 s", "5 min", "1 h 30 min".
pub fn duration_text(seconds: f64) -> String {
    let s = (seconds as i64).max(0);
    if s < 60 {
        return format!("{s} s");
    }
    if s < 3600 {
        let (m, rest) = (s / 60, s % 60);
        return if rest != 0 {
            format!("{m} min {rest} s")
        } else {
            format!("{m} min")
        };
    }
    let (h, rest) = (s / 3600, s % 3600);
    let m = rest / 60;
    if m != 0 {
        format!("{h} h {m} min")
    } else {
        format!("{h} h")
    }
}

fn trim_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text.to_owned()
    }
}

/// Python's `f"{x:g}"`.
pub fn fmt_g(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".into()
        } else if x > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    let sci = format!("{x:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trim_zeros(mantissa), exp.abs());
    }
    let decimals = (5 - exp).max(0) as usize;
    trim_zeros(&format!("{x:.decimals$}"))
}

/// `_minutes_text`: a typed wait as its box shows it, in minutes; "" when none.
pub fn minutes_text(seconds: i64) -> String {
    if seconds == 0 {
        return String::new();
    }
    if seconds % 60 == 0 {
        (seconds / 60).to_string()
    } else {
        fmt_g(seconds as f64 / 60.0)
    }
}

/// `_parse_minutes`: seconds for a typed time in minutes ("10", "10 min", "2.5"); 0 for ""
/// (cleared); `None` for text that isn't a time.
pub fn parse_minutes(text: &str) -> Option<i64> {
    let lowered = py_strip(text).to_lowercase();
    let raw = match lowered.strip_suffix("min") {
        Some(rest) => py_strip(rest),
        None => lowered.as_str(),
    };
    if raw.is_empty() {
        return Some(0);
    }
    let minutes = python_float(&raw.replace(',', "."))?;
    if !(minutes > 0.0 && minutes <= MAX_WAIT_MIN) {
        return None;
    }
    Some(((minutes * 60.0).round_ties_even() as i64).max(1))
}

/// A local date and time, as the window reads the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl LocalTime {
    /// `datetime.isoformat(timespec="seconds")`.
    pub fn iso(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

// The device key (12 S43; `gremlin/device_key.py`) -------------------------------------------

/// Maker, model, interface (MI) and collection (Col) of a Windows id, "" for each one absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceNumbers {
    pub maker: String,
    pub model: String,
    pub interface: String,
    pub collection: String,
}

/// The first `PREFIX` + hex run after one of `separators` in `hardware` (a regex search for
/// `PREFIX[sep]([0-9A-F]+)`).
fn find_hex(hardware: &str, prefix: &str, separators: &[char]) -> String {
    let mut from = 0;
    while let Some(at) = hardware[from..].find(prefix) {
        let start = from + at + prefix.len();
        let mut rest = hardware[start..].chars();
        let skip = match prefix {
            "VID" | "PID" => match rest.next() {
                Some(c) if separators.contains(&c) => c.len_utf8(),
                _ => {
                    from += at + 1;
                    continue;
                }
            },
            _ => 0,
        };
        let run: String = hardware[start + skip..]
            .chars()
            .take_while(|c| matches!(c, '0'..='9' | 'A'..='F'))
            .collect();
        if !run.is_empty() {
            return run;
        }
        from += at + 1;
    }
    String::new()
}

fn last_four(text: String) -> String {
    let chars: Vec<char> = text.chars().collect();
    let from = chars.len().saturating_sub(4);
    chars[from..].iter().collect()
}

/// `device_numbers(instance_id)`.
pub fn device_numbers(instance_id: &str) -> DeviceNumbers {
    let upper = instance_id.to_uppercase();
    let parts: Vec<&str> = upper.split('\\').collect();
    let hardware = if parts.len() > 1 { parts[1] } else { parts[0] };
    DeviceNumbers {
        maker: last_four(find_hex(hardware, "VID", &['_', '&'])),
        model: last_four(find_hex(hardware, "PID", &['_', '&'])),
        interface: find_hex(hardware, "&MI_", &[]),
        collection: find_hex(hardware, "&COL", &[]),
    }
}

/// `has_numbers`.
pub fn has_numbers(n: &DeviceNumbers) -> bool {
    !n.maker.is_empty() && !n.model.is_empty()
}

/// `device_key(name, instance_id)` (S43).
pub fn device_key(name: &str, instance_id: &str) -> String {
    let numbers = device_numbers(instance_id);
    let full = py_strip(instance_id).to_uppercase();
    if !has_numbers(&numbers) {
        return full;
    }
    let mut shown = py_strip(name).to_owned();
    if shown.to_uppercase() == full {
        shown.clear();
    }
    [
        numbers.maker.as_str(),
        numbers.model.as_str(),
        numbers.interface.as_str(),
        numbers.collection.as_str(),
        shown.as_str(),
    ]
    .join("|")
}

// The remembered Devices list (S27, S35, S43) --------------------------------------------------

const VIRTUAL_NAMES: [&str; 4] = ["VJOY", "VIRTUAL JOYSTICK", "VIGEM", "VIRTUAL GAMEPAD"];
const VIRTUAL_IDS: [&str; 4] = [
    "VID_1234&PID_BEAD",
    "VIGEM",
    "ROOT\\",
    "HID_DEVICE_SYSTEM_VHF",
];

/// `is_virtual_device`: a software device Screen Saver Mode never switches off (S12).
pub fn is_virtual_device(name: &str, instance_id: &str) -> bool {
    let (n, i) = (name.to_uppercase(), instance_id.to_uppercase());
    VIRTUAL_NAMES.iter().any(|m| n.contains(m)) || VIRTUAL_IDS.iter().any(|m| i.contains(m))
}

/// A remembered device (a cleaned `_device_row`).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub key: String,
    pub name: String,
    pub instance_ids: Vec<String>,
    /// 0 = the last Refresh Devices didn't find it.
    pub rate: f64,
    pub choice: String,
    pub virtual_: bool,
    pub last_seen: String,
}

impl DeviceRow {
    /// The stored form: `{"key", "name", "instance_ids", "rate", "choice", "virtual",
    /// "last_seen"}`.
    pub fn to_json(&self) -> Value {
        json!({
            "key": self.key,
            "name": self.name,
            "instance_ids": self.instance_ids,
            "rate": self.rate,
            "choice": self.choice,
            "virtual": self.virtual_,
            "last_seen": self.last_seen,
        })
    }
}

/// `_device_row`: a saved row, cleaned; `None` when it isn't one (no key).
pub fn device_row(row: &Value) -> Option<DeviceRow> {
    let row = row.as_object()?;
    if !row.get("key").is_some_and(py_truthy) {
        return None;
    }
    let name = text_of(row, "name");
    let ids: Vec<String> = match row.get("instance_ids") {
        Some(Value::Array(items)) => items.iter().filter(|i| py_truthy(i)).map(py_str).collect(),
        _ => Vec::new(),
    };
    Some(clean_device(
        py_str(&row["key"]),
        name,
        ids,
        py_float(row.get("rate").unwrap_or(&Value::Null)),
        row.get("virtual").is_some_and(py_truthy),
        row.get("choice") == Some(&Value::String(MANUAL.into())),
        text_of(row, "last_seen"),
    ))
}

fn clean_device(
    key: String,
    name: String,
    ids: Vec<String>,
    rate: f64,
    virtual_flag: bool,
    manual_choice: bool,
    last_seen: String,
) -> DeviceRow {
    let virtual_ = virtual_flag
        || if ids.is_empty() {
            is_virtual_device(&name, "")
        } else {
            ids.iter().any(|i| is_virtual_device(&name, i))
        };
    let manual = virtual_ || manual_choice;
    DeviceRow {
        key,
        name,
        instance_ids: ids,
        rate,
        choice: if manual { MANUAL } else { AUTOMATIC }.into(),
        virtual_,
        last_seen,
    }
}

/// `saved_devices`: the remembered devices as stored; the first row of a key wins.
pub fn saved_devices(raw: &Value) -> Vec<DeviceRow> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if let Value::Array(items) = raw {
        for row in items.iter().filter_map(device_row) {
            if seen.insert(row.key.clone()) {
                out.push(row);
            }
        }
    }
    out
}

/// `save_devices`: the list as `save_devices` stores it (each row cleaned again).
pub fn stored_devices(rows: &[DeviceRow]) -> Vec<Value> {
    rows.iter()
        .filter_map(|r| device_row(&r.to_json()))
        .map(|r| r.to_json())
        .collect()
}

/// `merge_devices`: the remembered rows after a Refresh Devices that found `(name, instance
/// id, rate)` devices. New devices are Automatic; a row not found stays with its choice and
/// last seen, without a rate. Found rows first, highest rate first.
pub fn merge_devices(
    saved: &[DeviceRow],
    found: &[(String, String, f64)],
    now: &LocalTime,
) -> Vec<DeviceRow> {
    let seen = now.iso();
    let mut rows: Vec<DeviceRow> = saved
        .iter()
        .map(|r| DeviceRow {
            rate: 0.0,
            ..r.clone()
        })
        .collect();
    let mut index: HashMap<String, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.key.clone(), i))
        .collect();
    let mut fresh: HashSet<String> = HashSet::new();
    for (name, instance_id, rate) in found {
        if instance_id.is_empty() {
            continue;
        }
        let key = device_key(name, instance_id);
        let at = *index.entry(key.clone()).or_insert_with(|| {
            rows.push(DeviceRow {
                key: key.clone(),
                name: String::new(),
                instance_ids: Vec::new(),
                rate: 0.0,
                choice: AUTOMATIC.into(),
                virtual_: false,
                last_seen: String::new(),
            });
            rows.len() - 1
        });
        let row = &mut rows[at];
        if fresh.insert(key) {
            row.name = name.clone();
            row.instance_ids.clear();
            row.last_seen = seen.clone();
        }
        if !row.instance_ids.contains(instance_id) {
            row.instance_ids.push(instance_id.clone());
        }
        row.rate = row.rate.max(*rate);
    }
    let mut cleaned: Vec<DeviceRow> = rows
        .iter()
        .filter_map(|r| device_row(&r.to_json()))
        .collect();
    cleaned.sort_by(|a, b| (-a.rate).total_cmp(&(-b.rate)));
    cleaned
}

/// `found_text`: "" for a found device, else "Not found · last seen …".
pub fn found_text(row: &DeviceRow, now: &LocalTime) -> String {
    if row.rate > 0.0 {
        return String::new();
    }
    let Some(seen) = datetime_fromisoformat(&row.last_seen) else {
        return "Not found".into();
    };
    let (y, mo, d, h, mi) = (seen.year, seen.month, seen.day, seen.hour, seen.minute);
    if (y, mo, d) == (now.year, now.month, now.day) {
        format!("Not found \u{b7} last seen today {h:02}:{mi:02}")
    } else {
        format!("Not found \u{b7} last seen {y:04}-{mo:02}-{d:02}")
    }
}

/// `_device_view`: a remembered device as the Devices tab shows it.
pub fn device_view(row: &DeviceRow, now: &LocalTime) -> Value {
    json!({
        "key": row.key,
        "name": row.name,
        "rate": row.rate,
        "choice": row.choice,
        "virtual": row.virtual_,
        "found": row.rate > 0.0,
        "foundText": found_text(row, now),
    })
}

fn counts(parts: &[(usize, &str)], join: &str) -> String {
    parts
        .iter()
        .filter(|(n, _)| *n != 0)
        .map(|(n, word)| format!("{n} {word}"))
        .collect::<Vec<_>>()
        .join(join)
}

/// `devices_summary` (S12): "4 automatic · 1 manual · 1 not found"; virtual ones don't count.
pub fn devices_summary(rows: &[DeviceRow]) -> String {
    let rows: Vec<&DeviceRow> = rows.iter().filter(|r| !r.virtual_).collect();
    if rows.is_empty() {
        return "No devices yet".into();
    }
    let automatic = rows.iter().filter(|r| r.choice == AUTOMATIC).count();
    let missing = rows.iter().filter(|r| r.rate <= 0.0).count();
    counts(
        &[
            (automatic, AUTOMATIC),
            (rows.len() - automatic, MANUAL),
            (missing, "not found"),
        ],
        " \u{b7} ",
    )
}

/// `checked_text` (S27): "Checked 16:27 · 4 found, 1 not found". `clock` is the "%H:%M" now.
pub fn checked_text(rows: &[DeviceRow], clock: &str) -> String {
    let found = rows.iter().filter(|r| r.rate > 0.0).count();
    let mut text = counts(&[(found, "found"), (rows.len() - found, "not found")], ", ");
    if text.is_empty() {
        text = "No device is sending reports all the time.".into();
    }
    format!("Checked {clock} \u{b7} {text}")
}

/// `_automatic_rows`: Automatic rows that aren't virtual.
pub fn automatic_rows(rows: &[DeviceRow]) -> Vec<&DeviceRow> {
    rows.iter()
        .filter(|r| r.choice == AUTOMATIC && !r.virtual_)
        .collect()
}

/// `_row_of`: the remembered row a connected device belongs to (S43). `name_of` reads the
/// device's name (called only when rows with different names share its numbers; "" when it
/// can't be read).
pub fn row_of<'a>(
    instance_id: &str,
    rows: &'a [DeviceRow],
    name_of: &dyn Fn(&str) -> String,
) -> Option<&'a DeviceRow> {
    let numbers = device_numbers(instance_id);
    if !has_numbers(&numbers) {
        let key = device_key("", instance_id);
        return rows.iter().find(|r| r.key == key);
    }
    let same: Vec<&DeviceRow> = rows
        .iter()
        .filter(|r| r.instance_ids.iter().any(|i| device_numbers(i) == numbers))
        .collect();
    if same.len() <= 1 {
        return same.first().copied();
    }
    let name = name_of(instance_id);
    if !name.is_empty() {
        let key = device_key(&name, instance_id);
        return same.into_iter().find(|r| r.key == key);
    }
    let upper = instance_id.to_uppercase();
    let known: Vec<&DeviceRow> = same
        .into_iter()
        .filter(|r| r.instance_ids.iter().any(|i| i.to_uppercase() == upper))
        .collect();
    if known.len() == 1 {
        Some(known[0])
    } else {
        None
    }
}

/// `_saved_pairs`: the connected devices of the Automatic rows as `(name, id)` for
/// `DeviceDisabler.disable`, never a virtual one (S21, S35, S43). `present` are the connected
/// HID devices' instance ids in order.
pub fn saved_pairs(
    rows: &[DeviceRow],
    present: &[String],
    name_of: &dyn Fn(&str) -> String,
) -> Vec<(String, String)> {
    if automatic_rows(rows).is_empty() {
        return Vec::new();
    }
    let mut pairs = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    for instance_id in present {
        if instance_id.is_empty() || taken.contains(&instance_id.to_uppercase()) {
            continue;
        }
        let Some(row) = row_of(instance_id, rows, name_of) else {
            continue;
        };
        if row.choice != AUTOMATIC || row.virtual_ {
            continue;
        }
        if is_virtual_device(&row.name, instance_id) {
            continue;
        }
        taken.insert(instance_id.to_uppercase());
        pairs.push((row.name.clone(), instance_id.clone()));
    }
    pairs
}

/// `setDeviceChoice` (S35): the row's new choice and the trace line, or `None` when nothing
/// changes (unknown key, a virtual device, an unknown choice, the same choice).
pub fn set_device_choice(rows: &mut [DeviceRow], key: &str, choice: &str) -> Option<String> {
    let hit = rows.iter_mut().find(|r| r.key == key)?;
    if hit.virtual_ || (choice != AUTOMATIC && choice != MANUAL) || hit.choice == choice {
        return None;
    }
    let trace = format!("Devices: {}, {choice}", hit.name);
    hit.choice = choice.to_owned();
    Some(trace)
}

/// `removeDevice` (S27): the trace line and the rows without the removed one.
pub fn remove_device(rows: &[DeviceRow], key: &str) -> Option<(String, Vec<DeviceRow>)> {
    let hit = rows.iter().find(|r| r.key == key)?;
    let trace = format!("Devices: {}, removed", hit.name);
    let left = rows.iter().filter(|r| r.key != key).cloned().collect();
    Some((trace, left))
}

/// The result of Refresh Devices' program thread.
#[derive(Debug, Clone, PartialEq)]
pub enum DevicesResult {
    /// A message (a failed check, "couldn't start").
    Message(String),
    /// Found `(name, instance id, reports per second)`.
    Found(Vec<(String, String, f64)>),
    /// Stopped early: nothing was checked, the list stays.
    Stopped,
}

/// `refreshDevices`'s failure texts.
pub fn devices_failed_text(error: &str) -> String {
    format!("The devices couldn't be checked: {error}")
}

pub const DEVICES_NO_START_TEXT: &str = "The devices check couldn't start.";

// The saved Wake PC list (S28-S33) ------------------------------------------------------------

/// A Wake PC row.
#[derive(Debug, Clone, PartialEq)]
pub struct WakeRow {
    pub id: String,
    pub name: String,
    pub kinds: Vec<String>,
    pub ticked: bool,
    pub how: String,
    pub connected: bool,
}

impl WakeRow {
    /// The row as a dict: `{"id", "name", "kinds", "ticked", "how"}` and, with
    /// `with_connected`, `"connected"` (merged rows have it, saved rows don't).
    pub fn to_json(&self, with_connected: bool) -> Value {
        let mut row = json!({
            "id": self.id,
            "name": self.name,
            "kinds": self.kinds,
            "ticked": self.ticked,
            "how": self.how,
        });
        if with_connected {
            row["connected"] = json!(self.connected);
        }
        row
    }
}

/// `_kinds_of`: keyboard and mouse, in that order, those the raw list holds.
pub fn kinds_of(raw: &Value) -> Vec<String> {
    let Value::Array(items) = raw else {
        return Vec::new();
    };
    KINDS
        .iter()
        .filter(|k| items.iter().any(|i| i.as_str() == Some(k)))
        .map(|k| (*k).to_owned())
        .collect()
}

/// `_wake_row`: a saved Wake PC row, cleaned; `None` when it isn't one.
pub fn wake_row(row: &Value) -> Option<WakeRow> {
    let row = row.as_object()?;
    let id = py_strip(&text_of(row, "id")).to_owned();
    if id.is_empty() {
        return None;
    }
    let how = text_of(row, "how");
    let known = !how_note(&how).is_empty();
    Some(WakeRow {
        id,
        name: text_of(row, "name"),
        kinds: kinds_of(row.get("kinds").unwrap_or(&Value::Null)),
        ticked: row.get("ticked").is_some_and(py_truthy),
        how: if known { how } else { String::new() },
        connected: true,
    })
}

/// `saved_wake_rows`: the saved list, a physical id once.
pub fn saved_wake_rows(raw: &Value) -> Vec<WakeRow> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if let Value::Array(items) = raw {
        for r in items.iter().filter_map(wake_row) {
            if seen.insert(r.id.clone()) {
                out.push(r);
            }
        }
    }
    out
}

/// `ticked_wake_ids`.
pub fn ticked_wake_ids(rows: &[WakeRow]) -> Vec<String> {
    rows.iter()
        .filter(|r| r.ticked)
        .map(|r| r.id.clone())
        .collect()
}

/// `save_wake_rows`: what is stored (rows ticked or with a how; the others are left out).
pub fn stored_wake_rows(rows: &[WakeRow]) -> Vec<Value> {
    rows.iter()
        .filter_map(|r| {
            wake_row(&json!({
                "id": r.id, "name": r.name, "kinds": r.kinds, "ticked": r.ticked, "how": r.how,
            }))
        })
        .filter(|r| r.ticked || !r.how.is_empty())
        .map(|r| {
            json!({
                "id": r.id,
                "name": r.name,
                "kinds": r.kinds,
                "ticked": r.ticked,
                "how": r.how,
            })
        })
        .collect()
}

/// A keyboard or mouse Windows reports (`screen_saver_mode.InputDevice`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputDevice {
    pub physical_id: String,
    pub name: String,
    pub kinds: Vec<String>,
}

/// `merge_wake_rows`: the saved rows with the devices Windows reports (`None` before the
/// first read). A device not seen before is unticked; a saved one not reported stays, not
/// connected. Connected rows first, then by name.
pub fn merge_wake_rows(saved: &[WakeRow], found: Option<&[InputDevice]>) -> Vec<WakeRow> {
    let mut rows: Vec<WakeRow> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for r in saved {
        match index.get(&r.id) {
            Some(&i) => rows[i] = r.clone(),
            None => {
                index.insert(r.id.clone(), rows.len());
                rows.push(r.clone());
            }
        }
    }
    let mut connected: HashSet<String> = HashSet::new();
    for dev in found.unwrap_or(&[]) {
        let physical_id = py_strip(&dev.physical_id).to_owned();
        if physical_id.is_empty() {
            continue;
        }
        connected.insert(physical_id.clone());
        let kinds: Vec<String> = KINDS
            .iter()
            .filter(|k| dev.kinds.iter().any(|d| d == *k))
            .map(|k| (*k).to_owned())
            .collect();
        let at = *index.entry(physical_id.clone()).or_insert_with(|| {
            rows.push(WakeRow {
                id: physical_id.clone(),
                name: String::new(),
                kinds: Vec::new(),
                ticked: false,
                how: String::new(),
                connected: true,
            });
            rows.len() - 1
        });
        if !dev.name.is_empty() {
            rows[at].name = dev.name.clone();
        }
        if !kinds.is_empty() {
            rows[at].kinds = kinds;
        }
    }
    for r in &mut rows {
        r.connected = found.is_none() || connected.contains(&r.id);
    }
    rows.sort_by_cached_key(|r| {
        (
            !r.connected,
            casefold(if r.name.is_empty() { &r.id } else { &r.name }),
        )
    });
    rows
}

/// `_wake_view`: a Wake PC row as the tab shows it.
pub fn wake_view(row: &WakeRow, in_use: bool) -> Value {
    json!({
        "id": row.id,
        "name": if row.name.is_empty() { &row.id } else { &row.name },
        "kinds": row.kinds.join(", "),
        "ticked": row.ticked,
        "note": how_note(&row.how),
        "connected": row.connected,
        "inUse": in_use,
    })
}

/// What a step of the Wake PC tab asks the window to do next.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WakeStep {
    /// Trace line (the Screen Saver Mode trace), if any.
    pub trace: Option<String>,
    /// The rows changed in a way that must be saved (`_save_wake`).
    pub save: bool,
    /// Read the keyboards and mice again (`_read_input_devices`).
    pub read_devices: bool,
}

/// The Wake PC tab's state: its rows, whether it is open and the "in use now" highlights.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WakeState {
    pub open: bool,
    pub rows: Vec<WakeRow>,
    /// Physical id -> when its highlight ends (`clock.monotonic`).
    pub in_use: Vec<(String, f64)>,
}

/// What `_on_activity` asks of the window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivityStep {
    /// `wakeRowsChanged` is emitted.
    pub changed: bool,
    /// The timer was idle: arm it (see [`WakeState::arm_ms`]).
    pub arm: bool,
}

impl WakeState {
    pub fn find(&self, physical_id: &str) -> Option<&WakeRow> {
        self.rows.iter().find(|r| r.id == physical_id)
    }

    /// `wakeRows`: the rows as shown.
    pub fn views(&self) -> Vec<Value> {
        self.rows
            .iter()
            .map(|r| wake_view(r, self.in_use.iter().any(|(id, _)| *id == r.id)))
            .collect()
    }

    /// `setWakeTicked` (S30): a tick set or cleared by hand; the trace line, and the caller
    /// saves. `None` for an unknown row.
    pub fn set_ticked(&mut self, physical_id: &str, ticked: bool) -> Option<WakeStep> {
        let row = self.rows.iter_mut().find(|r| r.id == physical_id)?;
        let trace = format!(
            "Wake PC: {} {} by hand",
            if row.name.is_empty() {
                &row.id
            } else {
                &row.name
            },
            if ticked { "ticked" } else { "unticked" }
        );
        row.ticked = ticked;
        row.how = if ticked { HOW_YOU } else { HOW_UNTICK }.into();
        Some(WakeStep {
            trace: Some(trace),
            save: true,
            read_devices: false,
        })
    }

    /// `_on_activity` (S33): any input from a device while the tab is open lights its row
    /// for [`IN_USE_S`] after the last one. Never ticks. `timer_active`: the one timer runs.
    pub fn on_activity(&mut self, physical_id: &str, now: f64, timer_active: bool) -> ActivityStep {
        if !self.open {
            return ActivityStep::default();
        }
        let id = py_strip(physical_id);
        if id.is_empty() || self.find(id).is_none() {
            return ActivityStep::default();
        }
        let until = now + IN_USE_S;
        let was = match self.in_use.iter_mut().find(|(i, _)| i == id) {
            Some(entry) => {
                entry.1 = until;
                true
            }
            None => {
                self.in_use.push((id.to_owned(), until));
                false
            }
        };
        ActivityStep {
            changed: !was,
            arm: !timer_active,
        }
    }

    /// `_arm_in_use`: the timer's interval in milliseconds for the first highlight to end,
    /// `None` = stop the timer.
    pub fn arm_ms(&self, now: f64) -> Option<i64> {
        let first = self.in_use.iter().map(|(_, u)| *u).reduce(f64::min)?;
        Some((((first - now) * 1000.0) as i64 + 1).max(50))
    }

    /// `_expire_in_use`: drops the ended highlights; true when any ended.
    pub fn expire(&mut self, now: f64) -> bool {
        let before = self.in_use.len();
        self.in_use.retain(|(_, until)| *until > now);
        self.in_use.len() != before
    }

    /// `_clear_in_use`: true when there was a highlight to clear (the timer stops either way).
    pub fn clear_in_use(&mut self) -> bool {
        let had = !self.in_use.is_empty();
        self.in_use.clear();
        had
    }

    /// `_on_press` (S30): a key or button pressed on a device while the tab is open ticks it.
    /// A device unticked by hand stays unticked. `kind` is "keyboard" or "mouse".
    pub fn on_press(
        &mut self,
        physical_id: &str,
        kind: &str,
        now: f64,
        timer_active: bool,
    ) -> (WakeStep, ActivityStep) {
        let none = (WakeStep::default(), ActivityStep::default());
        if !self.open {
            return none;
        }
        let id = py_strip(physical_id).to_owned();
        if id.is_empty() {
            return none;
        }
        let mut activity = ActivityStep::default();
        let mut step = WakeStep::default();
        if self.find(&id).is_some() {
            activity = self.on_activity(&id, now, timer_active);
        } else {
            self.rows.push(WakeRow {
                id: id.clone(),
                name: String::new(),
                kinds: kinds_of(&json!([kind])),
                ticked: false,
                how: String::new(),
                connected: true,
            });
            step.read_devices = true;
        }
        let Some(row) = self.rows.iter_mut().find(|r| r.id == id) else {
            return (step, activity);
        };
        if row.ticked || row.how == HOW_UNTICK {
            return (step, activity);
        }
        row.ticked = true;
        row.how = if kind == "keyboard" {
            HOW_KEY
        } else {
            HOW_CLICK
        }
        .into();
        step.trace = Some(format!(
            "Wake PC: {} ticked by a {kind} press",
            if row.name.is_empty() {
                &row.id
            } else {
                &row.name
            }
        ));
        step.save = true;
        (step, activity)
    }

    /// `_remerge`: the rows merged from the saved list and what Windows reported; true when
    /// the rows changed.
    pub fn remerge(&mut self, saved: &[WakeRow], input: Option<&[InputDevice]>) -> bool {
        let rows = merge_wake_rows(saved, input);
        if rows != self.rows {
            self.rows = rows;
            return true;
        }
        false
    }
}

/// `_take_input_devices`'s trace line.
pub fn wake_found_trace(count: usize) -> String {
    format!("Wake PC: {count} keyboards and mice found")
}

pub const WAKE_TAB_OPENED: &str = "Wake PC tab opened";
pub const WAKE_TAB_CLOSED: &str = "Wake PC tab closed";
pub const WAKE_NO_DETECTION_LOG: &str =
    "Screen Saver Mode: key and button presses can't be detected for Wake PC";

// Status texts ---------------------------------------------------------------------------------

/// `_hold_text`: the On hold sentence for the status's hold ("" for none).
pub fn hold_text(status: &Status) -> String {
    match status.hold.as_str() {
        "display_request" => {
            let who = &status.hold_program;
            format!(
                "On hold: a program is keeping the display on{}. The countdown starts again when it stops.",
                if who.is_empty() { String::new() } else { format!(" ({who})") }
            )
        }
        "fullscreen" => {
            let who = &status.hold_program;
            format!(
                "On hold: a full-screen program is in front{}. The countdown starts again when it ends.",
                if who.is_empty() { String::new() } else { format!(" ({who})") }
            )
        }
        "controller" => {
            let who = &status.hold_device;
            format!(
                "On hold: a game controller is in use{}",
                if who.is_empty() {
                    String::new()
                } else {
                    format!(" ({who})")
                }
            )
        }
        "locked" => {
            "On hold: the PC is locked. Windows looks after the screens while it is locked.".into()
        }
        HOLD_NO_WAKE_DEVICE => WAITING_TEXT.into(),
        _ => String::new(),
    }
}

fn ago(status: &Status) -> String {
    let age = status.last_reset_age_s;
    if age < 2.0 {
        "just now".into()
    } else {
        format!("{} ago", duration_text(age))
    }
}

/// `_last_reset_text` (S18): what last reset Gremlin's idle time; "" before the first input.
pub fn last_reset_text(status: &Status) -> String {
    match status.last_reset_kind.as_str() {
        "program" => {
            let rate = status.program_input_per_min;
            if rate > 0 {
                let times = if rate == 1 {
                    "once a minute".to_owned()
                } else {
                    format!("{rate} times a minute")
                };
                format!("last reset by: input sent by a program, {times}")
            } else {
                format!("last reset by: input sent by a program, {}", ago(status))
            }
        }
        kind @ ("keyboard" | "mouse") => {
            let name = py_strip(&status.last_reset_by);
            let who = if name.is_empty() {
                format!("a {kind}")
            } else {
                format!("{name} ({kind})")
            };
            format!("last reset by: {who}, {}", ago(status))
        }
        _ => String::new(),
    }
}

/// `_problem_text` (S9): the problem that stops both timers.
pub fn problem_text(problem: &str) -> &'static str {
    if problem == "not_listening" {
        "The keyboard and mouse can't be listened to, so Screen Saver Mode does nothing."
    } else {
        ""
    }
}

/// `_saver_problem_text` (S5, S8).
pub fn saver_problem_text(problem: &str) -> &'static str {
    match problem {
        "no_screen_saver" => "No screen saver is chosen in Windows.",
        "windows_never" => "Windows never starts the screen saver: type a time to use this timer.",
        _ => "",
    }
}

/// `_off_problem_text` (S5).
pub fn off_problem_text(problem: &str) -> &'static str {
    if problem == "windows_never" {
        "Windows never turns the display off: type a time to use this timer."
    } else {
        ""
    }
}

fn pattern(re: &str) -> Regex {
    #[allow(clippy::expect_used)] // constant patterns, each compiled by the unit tests
    Regex::new(re).expect("constant pattern compiles")
}

fn stall_ended() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| pattern(r"stall ended after (\d+) s"))
}

fn ring_time() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| pattern(r"^(\d\d):(\d\d):(\d\d)\.\d+\s"))
}

/// `_freeze_text`: "no freeze" or "window not responding N s": the watchdog's stall lines in
/// the trace between the away's start and end. `lines` reads `trace.recent_lines()` (`None`
/// when it can't be read: ""), once per call as Python did; `second_of_day` turns a time into
/// its local second of the day (read for the start, then the end).
pub fn freeze_text(
    start: f64,
    end: f64,
    lines: &dyn Fn() -> Option<Vec<String>>,
    second_of_day: &dyn Fn(f64) -> i64,
) -> String {
    let Some(lines) = lines() else {
        return String::new();
    };
    let (lo, hi) = (second_of_day(start) - 1, second_of_day(end) + 2);
    let (mut longest, mut began) = (-1_i64, false);
    for line in &lines {
        let Ok(Some(m)) = ring_time().captures(line) else {
            continue;
        };
        let part = |i: usize| {
            m.get(i)
                .map_or(0, |g| g.as_str().parse::<i64>().unwrap_or(0))
        };
        let at = part(1) * 3600 + part(2) * 60 + part(3);
        let inside = if lo <= hi {
            lo <= at && at <= hi
        } else {
            at >= lo || at <= hi
        };
        if !inside {
            continue;
        }
        if let Ok(Some(ended)) = stall_ended().captures(line) {
            longest = longest.max(
                ended
                    .get(1)
                    .map_or(0, |g| g.as_str().parse::<i64>().unwrap_or(0)),
            );
        } else if line.contains("stall began") {
            began = true;
        }
    }
    if longest >= 0 {
        format!("window not responding {longest} s")
    } else if began {
        "window not responding".into()
    } else {
        "no freeze".into()
    }
}

/// `_last_away_text`: `(value, detail)` for Last time away from the core's `last_away`.
pub fn last_away_text(
    away: &LastAway,
    lines: &dyn Fn() -> Option<Vec<String>>,
    second_of_day: &dyn Fn(f64) -> i64,
) -> (String, String) {
    let value = format!("Displays off {}", duration_text(away.off_s));
    let mut parts: Vec<String> = Vec::new();
    let wakes = away.wakes;
    parts.push(format!(
        "{wakes} wake-up{}",
        if wakes == 1 { "" } else { "s" }
    ));
    let (off, back) = (away.devices_off, away.devices_back);
    if off != 0 {
        let word = if off == 1 { "device" } else { "devices" };
        parts.push(if back >= off {
            format!("{off} {word} switched off and back on")
        } else {
            format!("{off} {word} switched off, {back} back on")
        });
    }
    let freeze = freeze_text(away.start, away.end, lines, second_of_day);
    if !freeze.is_empty() {
        parts.push(freeze);
    }
    (value, parts.join(" \u{b7} "))
}

/// One row of the window's status table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusRow {
    pub label: String,
    pub value: String,
    pub detail: String,
    /// "", "ok" or "warn".
    pub tone: String,
}

impl StatusRow {
    fn new(label: &str, value: &str, detail: &str, tone: &str) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            detail: detail.into(),
            tone: tone.into(),
        }
    }

    /// `{"label", "value", "detail", "tone"}`.
    pub fn to_json(&self) -> Value {
        json!({
            "label": self.label,
            "value": self.value,
            "detail": self.detail,
            "tone": self.tone,
        })
    }
}

/// What the window reads to word its status: the settings it shows, the last status and the
/// extras. `status` is `None` when `manager().status()` failed.
pub struct View<'a> {
    pub enabled: bool,
    pub saver_on: bool,
    pub off_on: bool,
    /// The typed waits in seconds (0 = none).
    pub saver_wait_s: i64,
    pub off_wait_s: i64,
    pub status: Option<&'a Status>,
    /// The devices the journal lists as still to be enabled, by name.
    pub pending_devices: &'a [String],
    /// `trace.recent_lines()` (`None` when it can't be read), read each time Last time away
    /// is built, as Python read it.
    pub trace_lines: &'a dyn Fn() -> Option<Vec<String>>,
    pub second_of_day: &'a dyn Fn(f64) -> i64,
}

/// A timer's countdown text, which of the two.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Timer {
    Saver,
    Off,
}

impl View<'_> {
    fn windows_s(&self, saver: bool) -> i64 {
        self.status.map_or(0, |s| {
            if saver {
                s.saver_windows_wait_s
            } else {
                s.off_windows_wait_s
            }
        })
    }

    fn idle_s(&self) -> f64 {
        self.status.map_or(0.0, |s| s.idle_s)
    }

    fn windows_idle_s(&self) -> f64 {
        self.status.map_or(0.0, |s| s.windows_idle_s)
    }

    /// `listening`.
    pub fn listening(&self) -> bool {
        self.status.is_some_and(|s| s.listening)
    }

    /// `listeningText`.
    pub fn listening_text(&self) -> String {
        if !self.enabled {
            "Screen Saver Mode is off."
        } else if self.listening() {
            "Listening to the keyboard and mouse"
        } else {
            "Not listening to the keyboard and mouse"
        }
        .into()
    }

    /// `idleText`.
    pub fn idle_text(&self) -> String {
        format!("Your idle time: {}", duration_text(self.idle_s()))
    }

    /// `lastResetText` (S18).
    pub fn last_reset_text(&self) -> String {
        self.status.map_or_else(String::new, last_reset_text)
    }

    /// `windowsIdleText`.
    pub fn windows_idle_text(&self) -> String {
        let (win, own) = (self.windows_idle_s(), self.idle_s());
        let mut text = format!("Windows' idle time: {}", duration_text(win));
        if self.enabled && own >= 10.0 && win < 2.0 {
            text.push_str(" \u{b7} devices are keeping Windows awake");
        }
        text
    }

    /// `holdText` (S7, S11, S15).
    pub fn hold_text(&self) -> String {
        match self.status {
            Some(s) if self.enabled => hold_text(s),
            _ => String::new(),
        }
    }

    /// `onHold`.
    pub fn on_hold(&self) -> bool {
        self.enabled && self.status.is_some_and(|s| !s.hold.is_empty())
    }

    /// `problemText` (S9).
    pub fn problem_text(&self) -> String {
        match self.status {
            Some(s) if self.enabled => problem_text(&s.problem).into(),
            _ => String::new(),
        }
    }

    /// `saverProblemText`.
    pub fn saver_problem_text(&self) -> String {
        if !(self.enabled && self.saver_on) {
            return String::new();
        }
        self.status
            .map_or("", |s| saver_problem_text(&s.saver_problem))
            .into()
    }

    /// `offProblemText`.
    pub fn off_problem_text(&self) -> String {
        if !(self.enabled && self.off_on) {
            return String::new();
        }
        self.status
            .map_or("", |s| off_problem_text(&s.off_problem))
            .into()
    }

    /// `saverWindowsWaitText`: "10 min" or "Never".
    pub fn saver_windows_wait_text(&self) -> String {
        windows_wait_text(self.windows_s(true))
    }

    /// `saverWindowsWaitLabel`.
    pub fn saver_windows_wait_label(&self) -> String {
        let s = self.windows_s(true);
        format!(
            "Windows' screen saver wait ({})",
            if s > 0 {
                duration_text(s as f64)
            } else {
                "never".into()
            }
        )
    }

    /// `offWindowsWaitText`.
    pub fn off_windows_wait_text(&self) -> String {
        windows_wait_text(self.windows_s(false))
    }

    /// `offWindowsWaitLabel`.
    pub fn off_windows_wait_label(&self) -> String {
        let s = self.windows_s(false);
        format!(
            "Windows' display-off time ({})",
            if s > 0 {
                duration_text(s as f64)
            } else {
                "never".into()
            }
        )
    }

    /// `orderWarning`: both timers on and power off not later than the screen saver.
    pub fn order_warning(&self) -> String {
        if !(self.saver_on && self.off_on) {
            return String::new();
        }
        let in_use = |typed: i64, windows: i64| if typed != 0 { typed } else { windows };
        let saver = in_use(self.saver_wait_s, self.windows_s(true));
        let off = in_use(self.off_wait_s, self.windows_s(false));
        if saver > 0 && 0 < off && off <= saver {
            "Power off comes at or before the screen saver: the screen saver won't show.".into()
        } else {
            String::new()
        }
    }

    fn countdown(&self, timer: Timer) -> String {
        let (what, on, problem) = match timer {
            Timer::Saver => ("Screen saver", self.saver_on, self.saver_problem_text()),
            Timer::Off => ("Power off displays", self.off_on, self.off_problem_text()),
        };
        let Some(s) = self.status else {
            return String::new();
        };
        if !(self.enabled && on) {
            return String::new();
        }
        if !self.hold_text().is_empty() || !self.problem_text().is_empty() || !problem.is_empty() {
            return String::new();
        }
        let (fired, left) = match timer {
            Timer::Saver => (s.saver_fired, s.saver_remaining_s),
            Timer::Off => (s.off_fired, s.off_remaining_s),
        };
        if fired {
            return format!("{what} done. Nothing more until the keyboard or mouse is used.");
        }
        if left > 0.0 {
            return format!("{what} in {}", duration_text(left));
        }
        String::new()
    }

    /// `saverCountdownText` (S6).
    pub fn saver_countdown_text(&self) -> String {
        self.countdown(Timer::Saver)
    }

    /// `offCountdownText`.
    pub fn off_countdown_text(&self) -> String {
        self.countdown(Timer::Off)
    }

    /// `wakeText` (S20).
    pub fn wake_text(&self) -> String {
        if !self.enabled {
            return String::new();
        }
        let wakes = self.status.map_or(0, |s| s.wakes);
        if wakes == 0 {
            return String::new();
        }
        let times = if wakes == 1 {
            "once".to_owned()
        } else {
            format!("{wakes} times")
        };
        format!(
            "Windows turned the displays back on {times}: devices that never go quiet (see Refresh Devices)."
        )
    }

    /// `devicesBackRetry`: show Try again on the Devices back on row.
    pub fn devices_back_retry(&self) -> bool {
        !self.pending_devices.is_empty()
    }

    /// `statusRows`: Listener, Your idle time, Windows' idle time, Screen saver, Power off
    /// displays, Wake-ups, Hold, Last time away, Devices back on.
    pub fn status_rows(&self) -> Vec<StatusRow> {
        let mut rows = vec![
            self.listener_row(),
            self.idle_row(),
            self.windows_idle_row(),
            self.timer_row(Timer::Saver),
            self.off_row(),
            self.wakes_row(),
            self.hold_row(),
            self.away_row(),
            self.devices_back_row(),
        ];
        if !self.enabled {
            // A device still switched off matters whether or not the mode is on.
            let last = rows.len() - 1;
            for r in &mut rows[..last] {
                r.tone.clear();
            }
        }
        rows
    }

    fn listener_row(&self) -> StatusRow {
        if !self.enabled {
            return StatusRow::new("Listener", "off", "", "");
        }
        if self.listening() {
            return StatusRow::new("Listener", "listening to the keyboard and mouse", "", "ok");
        }
        StatusRow::new(
            "Listener",
            "not listening to the keyboard and mouse",
            &self.problem_text(),
            "warn",
        )
    }

    fn idle_row(&self) -> StatusRow {
        let detail = self.last_reset_text();
        let mut chars = detail.chars();
        let detail = match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        };
        StatusRow::new("Your idle time", &duration_text(self.idle_s()), &detail, "")
    }

    fn windows_idle_row(&self) -> StatusRow {
        let (win, own) = (self.windows_idle_s(), self.idle_s());
        let detail = if self.enabled && own >= 10.0 && win < 2.0 {
            "devices are keeping Windows awake"
        } else {
            ""
        };
        StatusRow::new("Windows' idle time", &duration_text(win), detail, "")
    }

    fn timer_row(&self, timer: Timer) -> StatusRow {
        let (what, on, problem) = match timer {
            Timer::Saver => ("Screen saver", self.saver_on, self.saver_problem_text()),
            Timer::Off => ("Power off displays", self.off_on, self.off_problem_text()),
        };
        if !(self.enabled && on) {
            return StatusRow::new(what, "off", "", "");
        }
        let general = self.problem_text();
        if !general.is_empty() || !problem.is_empty() {
            let shown = if general.is_empty() {
                &problem
            } else {
                &general
            };
            return StatusRow::new(what, shown, "", "warn");
        }
        if !self.hold_text().is_empty() {
            return StatusRow::new(what, "on hold", "", "");
        }
        let text = self.countdown(timer);
        let prefix = format!("{what} ");
        let text = text.strip_prefix(&prefix).unwrap_or(&text);
        StatusRow::new(
            what,
            if text.is_empty() {
                "waiting for the idle time"
            } else {
                text
            },
            "",
            "",
        )
    }

    fn off_row(&self) -> StatusRow {
        if self.enabled && self.off_on && self.status.is_some_and(|s| s.waiting_for_devices) {
            return StatusRow::new(
                "Power off displays",
                "switching devices off\u{2026}",
                "",
                "",
            );
        }
        self.timer_row(Timer::Off)
    }

    fn wakes_row(&self) -> StatusRow {
        let wakes = self.status.map_or(0, |s| s.wakes);
        if !self.enabled || wakes == 0 {
            return StatusRow::new("Wake-ups", "none this time", "", "");
        }
        let times = if wakes == 1 {
            "once".to_owned()
        } else {
            format!("{wakes} times")
        };
        let value = format!("Windows turned the displays back on {times}");
        if wakes >= WAKES_HINT_AT {
            return StatusRow::new(
                "Wake-ups",
                &value,
                "a device may need to be Automatic (see Devices)",
                "warn",
            );
        }
        StatusRow::new("Wake-ups", &value, "", "")
    }

    fn hold_row(&self) -> StatusRow {
        let text = self.hold_text();
        if text.is_empty() {
            StatusRow::new("Hold", "none", "", "")
        } else {
            StatusRow::new("Hold", &text, "", "warn")
        }
    }

    fn away_row(&self) -> StatusRow {
        match self.status.and_then(|s| s.last_away.as_ref()) {
            None => StatusRow::new("Last time away", "none yet", "", ""),
            Some(away) => {
                let (value, detail) = last_away_text(away, self.trace_lines, self.second_of_day);
                StatusRow::new("Last time away", &value, &detail, "")
            }
        }
    }

    fn devices_back_row(&self) -> StatusRow {
        let names = self.pending_devices;
        if names.is_empty() {
            return StatusRow::new("Devices back on", "all back on", "", "ok");
        }
        let who = if names.len() == 1 {
            names[0].clone()
        } else {
            format!("{} devices", names.len())
        };
        StatusRow::new(
            "Devices back on",
            &format!("{who} is still switched off"),
            "",
            "warn",
        )
    }

    /// The messages `refreshStatus` traces when they appear: those of the shown problems not
    /// in `previous`; the second value is the new tuple to keep.
    pub fn new_problem_traces(
        &self,
        helper_message: &str,
        previous: &[String],
    ) -> (Vec<String>, Vec<String>) {
        let shown: Vec<String> = [
            self.problem_text(),
            self.saver_problem_text(),
            self.off_problem_text(),
            self.order_warning(),
            self.wake_text(),
            helper_message.to_owned(),
        ]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect();
        let traces = shown
            .iter()
            .filter(|t| !previous.contains(t))
            .map(|t| format!("Message shown: {t}"))
            .collect();
        (traces, shown)
    }
}

fn windows_wait_text(s: i64) -> String {
    if s > 0 {
        duration_text(s as f64)
    } else {
        "Never".into()
    }
}

// Typed settings -------------------------------------------------------------------------------

/// What a typed whole number does to a clamped setting (`_set_clamped`, `setDevicesWaitS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    /// The clamped value differs from the saved one: trace it, save it, `_changed()`.
    Save { value: i64, trace: String },
    /// Nothing to save: the window shows the saved value again (`settingsChanged`).
    Reshow,
}

/// `_set_clamped`: `trace` has one `{}` for the value ("Movement needed: {} %").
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

/// What a typed wait does (`_set_wait`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitTyped {
    /// Not a time: nothing changes, the setter returns false.
    Invalid,
    /// A time equal to the saved one: returns true.
    Unchanged,
    /// Save these seconds, `_changed()`, return true.
    Save(i64),
}

/// `_set_wait`.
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

/// `_helper_done`: `(log level, log text, trace text)`; a refusal stops further starts until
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
    "devices not disabled: the connected devices could not be read";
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

// Refresh Programs, Refresh System, Ignore (S13, S14, S17) -------------------------------------

/// What `power_requests` gives for a request (`ProgramRequest`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramInfo {
    pub name: String,
    pub path: String,
    pub kinds: Vec<String>,
    pub ignored: bool,
    pub kind: String,
    pub detail: String,
    pub also_awake: bool,
}

/// A Refresh Programs / Refresh System row as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramRow {
    pub name: String,
    pub path: String,
    pub kinds: String,
    pub ignored: bool,
    pub kind: String,
    pub kind_word: String,
    pub detail: String,
    pub also_awake: bool,
}

impl ProgramRow {
    /// `{"name", "path", "kinds", "ignored", "kind", "kindWord", "detail", "alsoAwake"}`.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "path": self.path,
            "kinds": self.kinds,
            "ignored": self.ignored,
            "kind": self.kind,
            "kindWord": self.kind_word,
            "detail": self.detail,
            "alsoAwake": self.also_awake,
        })
    }
}

/// `_program_row`.
pub fn program_row(p: &ProgramInfo) -> ProgramRow {
    let kind = if p.kind.is_empty() {
        KIND_PROCESS.to_owned()
    } else {
        p.kind.to_uppercase()
    };
    ProgramRow {
        name: p.name.clone(),
        path: p.path.clone(),
        kinds: p.kinds.join(", "),
        ignored: p.ignored,
        kind_word: kind_word(&kind).into(),
        kind,
        detail: py_strip(&p.detail).to_owned(),
        also_awake: p.also_awake,
    }
}

/// The words of one elevated list (`_LISTS`).
pub struct ListWords {
    /// Which half of `power_requests.split()` it keeps.
    pub half: usize,
    pub button: &'static str,
    pub what: &'static str,
    pub kept: &'static str,
    pub none: &'static str,
    pub ignored: &'static str,
}

/// `_LISTS[which]` for "programs" or "system".
pub fn list_words(which: &str) -> &'static ListWords {
    static PROGRAMS_WORDS: ListWords = ListWords {
        half: 0,
        button: "Refresh Programs",
        what: "programs",
        kept: "ignored programs no longer keep the display on.",
        none: "No program is asking Windows to keep the display on.",
        ignored: "it no longer keeps the display on.",
    };
    static SYSTEM_WORDS: ListWords = ListWords {
        half: 1,
        button: "Refresh System",
        what: "system",
        kept: "ignored ones no longer keep the PC awake.",
        none: "Nothing is asking Windows to keep the PC awake.",
        ignored: "it no longer keeps the PC awake.",
    };
    if which == SYSTEM {
        &SYSTEM_WORDS
    } else {
        &PROGRAMS_WORDS
    }
}

/// `_refresh`'s failure texts.
pub fn list_failed_text(which: &str, error: &str) -> String {
    format!("The {} couldn't be listed: {error}", list_words(which).what)
}

pub fn list_no_start_text(which: &str) -> String {
    format!("The {} check couldn't start.", list_words(which).what)
}

/// The result of a Refresh Programs / Refresh System thread.
#[derive(Debug, Clone, PartialEq)]
pub enum RequestsResult {
    /// A failure text.
    Message(String),
    /// The elevated check worked: this list's half of `split()`.
    Rows(Vec<ProgramInfo>),
    /// The check was refused (`result.error`, "" when none).
    Refused(String),
    /// Building the rows raised ("Type: message"): Python did that on the Qt thread, in the
    /// result slot, and the slot raised.
    Raised(String),
}

/// What `_take_requests` decides.
#[derive(Debug, Clone, PartialEq)]
pub struct RequestsStep {
    /// The new rows of the list; `None` keeps them.
    pub rows: Option<Vec<ProgramRow>>,
    pub message: String,
    /// A warning for the normal log.
    pub log_warning: Option<String>,
    /// The Screen Saver Mode trace line.
    pub trace: String,
}

/// `_take_requests`: `clock` is the "%H:%M" now.
pub fn take_requests(which: &str, result: &RequestsResult, clock: &str) -> RequestsStep {
    let words = list_words(which);
    let (rows, message, log_warning) = match result {
        RequestsResult::Message(text) => (
            None,
            text.clone(),
            Some(format!("Screen Saver Mode: {text}")),
        ),
        RequestsResult::Rows(list) => {
            let rows: Vec<ProgramRow> = list.iter().map(program_row).collect();
            let tail = if rows.is_empty() {
                words.none
            } else {
                words.kept
            };
            (Some(rows), format!("Checked {clock} \u{b7} {tail}"), None)
        }
        RequestsResult::Refused(error) => {
            let message = if error.is_empty() {
                format!("The {} couldn't be listed.", words.what)
            } else {
                error.clone()
            };
            let warn = format!("Screen Saver Mode: {}: {message}", words.button);
            (None, message, Some(warn))
        }
        // The state takes this before it gets here (the slot raised: nothing is shown).
        RequestsResult::Raised(_) => (None, String::new(), None),
    };
    RequestsStep {
        rows,
        trace: message_shown(&message),
        message,
        log_warning,
    }
}

/// The two lists' rows and their ignore state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lists {
    pub programs: Vec<ProgramRow>,
    pub system: Vec<ProgramRow>,
}

fn row_matches(row: &ProgramRow, name: &str, kind: &str) -> bool {
    row.name == name && (kind.is_empty() || row.kind == kind)
}

impl Lists {
    pub fn rows(&self, which: &str) -> &Vec<ProgramRow> {
        if which == SYSTEM {
            &self.system
        } else {
            &self.programs
        }
    }

    pub fn rows_mut(&mut self, which: &str) -> &mut Vec<ProgramRow> {
        if which == SYSTEM {
            &mut self.system
        } else {
            &mut self.programs
        }
    }

    /// `_list_of`: which list holds the row (Programs when neither does).
    pub fn list_of(&self, name: &str, kind: &str) -> &'static str {
        for which in [PROGRAMS, SYSTEM] {
            if self.rows(which).iter().any(|r| row_matches(r, name, kind)) {
                return which;
            }
        }
        PROGRAMS
    }

    /// `isIgnored`: whether Windows has the row ignored (kind "" matches any kind).
    pub fn is_ignored(&self, name: &str, kind: &str) -> bool {
        self.programs
            .iter()
            .chain(self.system.iter())
            .any(|r| row_matches(r, name, kind) && r.ignored)
    }

    /// `_changed_list`'s names for the snapshot: the ignored rows of a list.
    pub fn ignored_names(&self, which: &str) -> Vec<String> {
        self.rows(which)
            .iter()
            .filter(|r| r.ignored)
            .map(|r| r.name.clone())
            .collect()
    }

    /// `_take_ignore`: applies Windows' answer; returns the list it touched, the message,
    /// and the warning for the log.
    pub fn take_ignore(
        &mut self,
        name: &str,
        kind: &str,
        ignored: bool,
        ok: bool,
        error: &str,
    ) -> (&'static str, String, Option<String>) {
        let which = self.list_of(name, kind);
        if ok {
            for row in self.rows_mut(which) {
                if row_matches(row, name, kind) {
                    row.ignored = ignored;
                }
            }
            let message = if ignored {
                format!("{name} is ignored: {}", list_words(which).ignored)
            } else {
                format!("{name} is no longer ignored.")
            };
            (which, message, None)
        } else {
            let message = if error.is_empty() {
                "The change wasn't made.".to_owned()
            } else {
                error.to_owned()
            };
            let warn = format!(
                "Screen Saver Mode: Ignore {} for {name} ({kind}) failed: {message}",
                on_off(ignored)
            );
            (which, message, Some(warn))
        }
    }
}

/// `setIgnored`'s first trace line.
pub fn ignore_pressed_trace(name: &str, ignored: bool, kind: &str) -> String {
    format!(
        "Ignore {} pressed: {name} ({kind})",
        if ignored { "on" } else { "off" }
    )
}

/// `setIgnored`'s trace line when another change is running.
pub fn ignore_busy_trace(name: &str, kind: &str) -> String {
    format!("Ignore for {name} ({kind}) not sent: another change is running")
}

pub const IGNORE_NO_START_TEXT: &str = "The change couldn't start.";

/// `_refresh`'s trace lines: the press, and the press while a check runs.
pub fn refresh_pressed_trace(which: &str) -> String {
    format!("{} pressed", list_words(which).button)
}

pub fn refresh_running_trace(which: &str) -> String {
    format!(
        "{} pressed: a check is already running",
        list_words(which).button
    )
}

// The state snapshot (trace.register_snapshot, 01 trace) -------------------------------------

/// What `snapshot_lines` reads.
pub struct Snapshot<'a> {
    pub enabled: bool,
    pub saver_on: bool,
    pub saver_wait_s: i64,
    pub off_on: bool,
    pub off_wait_s: i64,
    pub hold_fullscreen: bool,
    /// `hold_now()`: the hold in effect and its program ("" for none).
    pub hold_now: (&'a str, &'a str),
    pub hold_controller: bool,
    pub movement_pct: i64,
    pub hold_min: i64,
    pub devices_wait_s: i64,
    pub devices: &'a [DeviceRow],
    pub wake_rows: &'a [WakeRow],
    pub ignored_programs: &'a [String],
    pub ignored_system: &'a [String],
}

/// `_hold_now_line` (01 S185).
pub fn hold_now_line(hold: &str, program: &str) -> String {
    if hold.is_empty() {
        return "Hold now: none".into();
    }
    if program.is_empty() {
        format!("Hold now: {hold}")
    } else {
        format!("Hold now: {hold} ({program})")
    }
}

/// `snapshot_lines`: every setting, the hold in effect, the Devices by name with each one's
/// choice, the ticked Wake PC devices and the Ignore lists.
pub fn snapshot_lines(s: &Snapshot<'_>) -> Vec<String> {
    let wait = |seconds: i64| {
        if seconds != 0 {
            duration_text(seconds as f64)
        } else {
            "Windows' wait".into()
        }
    };
    let mut lines = vec![
        format!("Screen Saver Mode: {}", on_off(s.enabled)),
        format!(
            "Screen saver: {}, wait {}",
            on_off(s.saver_on),
            wait(s.saver_wait_s)
        ),
        format!(
            "Power off displays: {}, wait {}",
            on_off(s.off_on),
            wait(s.off_wait_s)
        ),
        format!(
            "Hold during full-screen programs: {}",
            on_off(s.hold_fullscreen)
        ),
        hold_now_line(s.hold_now.0, s.hold_now.1),
        format!(
            "Hold while a game controller is in use: {}, movement {}%, hold {} min",
            on_off(s.hold_controller),
            s.movement_pct,
            s.hold_min
        ),
        format!("Wait for devices to switch off: {} s", s.devices_wait_s),
    ];
    for row in s.devices {
        let virtual_ = if row.virtual_ { " (virtual)" } else { "" };
        lines.push(format!("Devices: {}{virtual_}, {}", row.name, row.choice));
    }
    let ticked: Vec<&str> = s
        .wake_rows
        .iter()
        .filter(|r| r.ticked)
        .map(|r| {
            if r.name.is_empty() {
                r.id.as_str()
            } else {
                r.name.as_str()
            }
        })
        .collect();
    lines.push(format!(
        "Wake PC ticked: {}",
        if ticked.is_empty() {
            "none".into()
        } else {
            ticked.join(", ")
        }
    ));
    for (label, names) in [
        ("Programs", s.ignored_programs),
        ("System", s.ignored_system),
    ] {
        lines.push(format!(
            "Ignore {label}: {}",
            if names.is_empty() {
                "none".into()
            } else {
                names.join(", ")
            }
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
