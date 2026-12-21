// SPDX-License-Identifier: GPL-3.0-only

//! The status table ([`StatusRow`], [`View`]): what each row says for the status.

use gremlin_core::screen_saver::Status;
use serde_json::{json, Value};

use super::options::WAKES_HINT_AT;
use super::parse::duration_text;
use super::status_texts::{
    hold_text, last_away_text, last_reset_text, off_problem_text, problem_text, saver_problem_text,
};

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
    pub(super) fn new(label: &str, value: &str, detail: &str, tone: &str) -> Self {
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
pub(super) enum Timer {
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

    pub(super) fn idle_s(&self) -> f64 {
        self.status.map_or(0.0, |s| s.idle_s)
    }

    pub(super) fn windows_idle_s(&self) -> f64 {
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
            "Windows turned the displays back on {times}, because of devices that never go quiet. See Refresh Devices."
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
