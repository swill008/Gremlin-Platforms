// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's "Trace for N minutes first, then save" countdown (01 S213):
//! the minutes box and tracing turned on while it counts down, with the Path, User actions and
//! System rows (S225) traced too, then everything put back as the person had it. No Qt. The
//! tracer sits behind [`TraceControl`] so the rules run against a fake. What the zip holds is
//! the file tree ([`super::tree`]).

use std::sync::Arc;

/// Minutes the trace-first box shows the first time (01 S213).
pub const DEFAULT_MINUTES: u32 = 2;
/// The largest number of minutes the box accepts.
pub const MAX_MINUTES: u32 = 30;

/// The Trace rows (S225, by their saved keys) traced during the countdown besides the devices,
/// so the trace shows what was pressed and clicked and why each binding ran or didn't (S213,
/// D-TOUR-2026-12-23 T16).
pub const COUNTDOWN_ROWS: [&str; 3] = ["path", "user-actions", "system"];

/// What the tracer gives the dialog (the Trace tab's ticks and the on/off switch).
pub trait TraceControl: Send + Sync {
    /// Tracing is on now.
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    /// Devices ticked on the Trace tab (device id texts).
    fn ticked_devices(&self) -> Vec<String>;
    /// Every device the Trace tab can tick.
    fn all_devices(&self) -> Vec<String>;
    fn tick_device(&self, id: &str, on: bool);
    /// The Trace row with this saved key (`path`, `user-actions`, ...) is selected.
    fn row_on(&self, key: &str) -> bool;
    /// Selects or clears a Trace row by its saved key.
    fn set_row(&self, key: &str, on: bool);
}

/// Tracing turned on for the countdown; puts everything back as it was on [`restore`].
struct TraceRun {
    control: Arc<dyn TraceControl>,
    was_enabled: bool,
    added: Vec<String>,
    /// The rows of [`COUNTDOWN_ROWS`] this countdown selected (the others were on already).
    rows_added: Vec<&'static str>,
    remaining_s: u32,
    done: bool,
}

impl TraceRun {
    fn start(control: &Arc<dyn TraceControl>, minutes: u32) -> TraceRun {
        let was_enabled = control.enabled();
        let mut added = Vec::new();
        // Nothing ticked on the Trace tab: every device, for now only.
        if control.ticked_devices().is_empty() {
            for id in control.all_devices() {
                control.tick_device(&id, true);
                added.push(id);
            }
        }
        let mut rows_added = Vec::new();
        for key in COUNTDOWN_ROWS {
            if !control.row_on(key) {
                control.set_row(key, true);
                rows_added.push(key);
            }
        }
        control.set_enabled(true);
        TraceRun {
            control: control.clone(),
            was_enabled,
            added,
            rows_added,
            remaining_s: minutes * 60,
            done: false,
        }
    }

    fn restore(&mut self) {
        if self.done {
            return;
        }
        self.done = true;
        for id in std::mem::take(&mut self.added) {
            self.control.tick_device(&id, false);
        }
        for key in std::mem::take(&mut self.rows_added) {
            self.control.set_row(key, false);
        }
        if !self.was_enabled {
            self.control.set_enabled(false);
        }
    }
}

impl Drop for TraceRun {
    fn drop(&mut self) {
        // The dialog went away mid-countdown: tracing goes back as it was.
        self.restore();
    }
}

/// The dialog's trace-first box and its countdown.
pub struct Choice {
    trace_first: bool,
    minutes: u32,
    run: Option<TraceRun>,
    pending: String,
}

impl Default for Choice {
    fn default() -> Self {
        Choice::new()
    }
}

impl Choice {
    pub fn new() -> Choice {
        Choice {
            trace_first: false,
            minutes: DEFAULT_MINUTES,
            run: None,
            pending: String::new(),
        }
    }

    pub fn trace_first(&self) -> bool {
        self.trace_first
    }

    pub fn set_trace_first(&mut self, on: bool) {
        self.trace_first = on;
    }

    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    /// The minutes box: whole minutes 1 to [`MAX_MINUTES`]; text that is not a number (or
    /// 0) leaves the number as it was. Returns the number now held.
    pub fn set_minutes(&mut self, text: &str) -> u32 {
        if let Ok(n) = text.trim().parse::<u32>() {
            if n >= 1 {
                self.minutes = n.min(MAX_MINUTES);
            }
        }
        self.minutes
    }

    /// A countdown is running.
    pub fn counting(&self) -> bool {
        self.run.is_some()
    }

    /// "Tracing: 1:59 left. Do the steps now." while counting, else "".
    pub fn countdown_text(&self) -> String {
        match &self.run {
            Some(run) => format!(
                "Tracing: {}:{:02} left. Do the steps now.",
                run.remaining_s / 60,
                run.remaining_s % 60
            ),
            None => String::new(),
        }
    }

    /// Starts tracing and the countdown for `dest` (the file the person chose). No-op while
    /// one runs.
    pub fn begin_countdown(&mut self, control: &Arc<dyn TraceControl>, dest: &str) {
        if self.run.is_some() {
            return;
        }
        self.run = Some(TraceRun::start(control, self.minutes));
        self.pending = dest.to_string();
    }

    /// One second passed. `Some(dest)` when the countdown reached zero: collect the zip
    /// now, then call [`Choice::end_countdown`].
    pub fn tick(&mut self) -> Option<String> {
        let run = self.run.as_mut()?;
        run.remaining_s = run.remaining_s.saturating_sub(1);
        (run.remaining_s == 0).then(|| self.pending.clone())
    }

    /// Stops the countdown (end or Close) and puts tracing back as it was.
    pub fn end_countdown(&mut self) {
        self.run = None; // Drop restores the tracer
        self.pending.clear();
    }
}
