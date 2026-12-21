// SPDX-License-Identifier: GPL-3.0-only

//! The status texts: the hold sentence, last reset, problems, freeze and last away.

use fancy_regex::Regex;
use gremlin_core::screen_saver::{LastAway, Status};
use std::sync::OnceLock;

use super::options::{HOLD_NO_WAKE_DEVICE, WAITING_TEXT};
use super::parse::duration_text;
use super::py_strip;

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
            "On hold: the PC is locked. Windows looks after the screens while it's locked.".into()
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
        "Screen Saver Mode can't listen to the keyboard and mouse, so it does nothing."
    } else {
        ""
    }
}

/// `_saver_problem_text` (S5, S8).
pub fn saver_problem_text(problem: &str) -> &'static str {
    match problem {
        "no_screen_saver" => "No screen saver is chosen in Windows.",
        "windows_never" => "Windows never starts the screen saver. Type a time to use this timer.",
        _ => "",
    }
}

/// `_off_problem_text` (S5).
pub fn off_problem_text(problem: &str) -> &'static str {
    if problem == "windows_never" {
        "Windows never turns the display off. Type a time to use this timer."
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
