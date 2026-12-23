// SPDX-License-Identifier: GPL-3.0-only

//! The state snapshot the trace registers (01 trace).

use super::devices::DeviceRow;
use super::parse::duration_text;
use super::typed::on_off;
use super::wake::WakeRow;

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

/// The hold-now line (01 S185).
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
/// choice, the selected Wake PC devices and the Ignore lists.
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
    let selected: Vec<&str> = s
        .wake_rows
        .iter()
        .filter(|r| r.selected)
        .map(|r| {
            if r.name.is_empty() {
                r.id.as_str()
            } else {
                r.name.as_str()
            }
        })
        .collect();
    lines.push(format!(
        "Wake PC selected: {}",
        if selected.is_empty() {
            "none".into()
        } else {
            selected.join(", ")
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
