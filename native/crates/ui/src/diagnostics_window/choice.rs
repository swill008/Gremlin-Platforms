// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's "Trace for N minutes first, then save" countdown (01 S213):
//! the minutes box and tracing turned on while it counts down, with the Path, User actions and
//! System rows (S225) traced too, then everything put back as the person had it. No Qt. The
//! tracer sits behind [`TraceControl`] so the rules run against a fake. Which rows the
//! countdown adds, and putting back only those, is the zip owner's
//! ([`gremlin_os_win::diagnostics::CountdownRows`]). What the zip holds is the file tree
//! ([`super::tree`]).

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gremlin_os_win::diagnostics::{CountdownRows, RowSwitch};

/// Minutes the trace-first box shows the first time (01 S213).
pub const DEFAULT_MINUTES: u32 = 2;
/// The largest number of minutes the box accepts.
pub const MAX_MINUTES: u32 = 30;

/// What the tracer gives the dialog: the Trace tab's device ticks, its rows by their saved keys
/// ([`RowSwitch`]: `path`, `user-actions`, ...) and the on/off switch.
pub trait TraceControl: RowSwitch + Send + Sync {
    /// Tracing is on now.
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    /// Devices ticked on the Trace tab (device id texts).
    fn ticked_devices(&self) -> Vec<String>;
    /// Every device the Trace tab can tick.
    fn all_devices(&self) -> Vec<String>;
    /// A device's "all its controls" flag on or off (`Tracer::set_device_all`); the single
    /// controls selected on the Trace tab stay, so the countdown clears only what it set.
    fn tick_device(&self, id: &str, on: bool);
}

/// Tracing turned on for the countdown; puts everything back as it was on [`restore`].
struct TraceRun {
    control: Arc<dyn TraceControl>,
    was_enabled: bool,
    added: Vec<String>,
    /// The Path, User actions and System rows this countdown selected (S213, T16).
    rows: CountdownRows,
    remaining_s: u32,
    /// When tracing started (on the file system's clock, which the trace files are stamped
    /// with), a little early so a coarse file time still counts.
    since: SystemTime,
    done: bool,
}

/// How much earlier than the countdown's start a trace file may be stamped and still be its
/// (a file system can keep times to 2 seconds).
const STAMP_SLACK: Duration = Duration::from_secs(2);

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
        let rows = CountdownRows::start(control.as_ref());
        // The program's clock: the real time the trace files are stamped with.
        let now = gremlin_core::clock::program().now();
        control.set_enabled(true);
        TraceRun {
            control: control.clone(),
            was_enabled,
            added,
            rows,
            remaining_s: minutes * 60,
            since: now.checked_sub(STAMP_SLACK).unwrap_or(now),
            done: false,
        }
    }

    fn restore(&mut self) {
        if self.done {
            return;
        }
        self.done = true;
        // Only the "all" flag the countdown set: a control the person selected on the Trace
        // tab meanwhile stays selected.
        for id in std::mem::take(&mut self.added) {
            self.control.tick_device(&id, false);
        }
        self.rows.restore(self.control.as_ref());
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

    /// While counting: when tracing started. The zip written at the end takes the trace files
    /// written since then ([`super::Selection::trace_since`]).
    pub fn trace_since(&self) -> Option<SystemTime> {
        self.run.as_ref().map(|run| run.since)
    }

    /// One second passed. `Some(dest)` when the countdown reached zero: collect the zip
    /// now (with [`Choice::trace_since`]), then call [`Choice::hold_tracing`].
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

    /// The countdown reached zero and its zip is being saved: it stops counting, and tracing
    /// stays as the countdown set it until the hold is dropped, so the save reads Running now
    /// (the threads, whether tracing is on) as the countdown traced (01 S213, S254). The save
    /// worker drops it once Running now is read; dropped anywhere, it puts tracing back.
    /// `None` when no countdown runs.
    pub fn hold_tracing(&mut self) -> Option<TraceHold> {
        self.pending.clear();
        self.run.take().map(|run| TraceHold { _run: run })
    }
}

/// Tracing as a countdown that reached zero set it ([`Choice::hold_tracing`]); dropping it puts
/// tracing back as the person had it.
pub struct TraceHold {
    /// Kept only for its drop, which puts tracing back.
    _run: TraceRun,
}
