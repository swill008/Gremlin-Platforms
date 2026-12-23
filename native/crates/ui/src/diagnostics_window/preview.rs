// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's privacy check box (01 S240, S252; pictures
//! save-diagnostics-tree.png and save-diagnostics-scanning.png): while the check runs, a spinner
//! with "Checking the files for private details…", a progress bar, the file being checked with
//! "X of Y MB checked" and the line saying the list is ready; then "Privacy check: N lines may
//! hold private details", the count of each kind, the first lines found with their file and
//! line, and the hint. No Qt. The file list itself is the tree ([`super::tree`]).
//!
//! The check comes from the zip owner (`gremlin_os_win::diagnostics::PrivacyCache`, which keeps
//! each file's result, so a change of selection only checks what is new) through
//! [`crate::diagnostics_window::DiagnosticsBackend::check`], worked out off the window's thread.
//! [`Previews`] runs one at a time: an answer the selection has moved past is dropped and one
//! more is worked out for the selection as it is then. Every save checks the zip it writes, on
//! its worker; the box shows that check's progress and answer, unless the selection changed
//! since the save started. The check only warns; nothing here changes the zip (setting 18).

use gremlin_os_win::privacy_check::PrivacyReport;
use serde_json::{json, Value};

use super::tree::part_of_text;

/// How many found lines the box shows; the rest are counted ("and 1 more line").
pub const FIRST_LINES: usize = 3;
/// The box's last line (picture save-diagnostics-future).
pub const HINT: &str = "Clear the part that holds them, or save anyway.";

/// One line the check found: where it is (`devices.json:57`) and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundLine {
    pub place: String,
    pub text: String,
}

/// The box's first line while the check runs (picture save-diagnostics-scanning.png).
pub const CHECKING: &str = "Checking the files for private details…";
/// The box's last line while the check runs.
pub const READY_LINE: &str =
    "The list above is ready. You can change it or save now; the check only warns.";

/// The privacy check of the selected files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    /// (the kind's words, count), in the box's order.
    pub counts: Vec<(&'static str, usize)>,
    /// How many lines hold a finding (a line with two kinds counts once).
    pub lines: usize,
    /// The first [`FIRST_LINES`] of them.
    pub first: Vec<FoundLine>,
    /// Why the check couldn't run (nothing was checked); `None` when it ran.
    pub failure: Option<String>,
}

/// The box's line when the check couldn't run: never "0 lines", which would say the zip is
/// clean when nothing was checked.
pub fn failed_title(reason: &str) -> String {
    format!("The privacy check couldn't run: {reason}.")
}

impl Preview {
    /// The check's report over the selected files.
    pub fn new(report: &PrivacyReport) -> Preview {
        let counts = report
            .counts()
            .into_iter()
            .map(|(kind, n)| (kind.label(), n))
            .collect();
        let mut lines = 0;
        let mut first = Vec::new();
        let mut last: Option<(&str, usize)> = None;
        // The findings come in file, then line order: one line's kinds stand together.
        for found in &report.findings {
            let here = (found.file.as_str(), found.line);
            if last == Some(here) {
                continue;
            }
            last = Some(here);
            lines += 1;
            if first.len() < FIRST_LINES {
                first.push(FoundLine {
                    place: format!("{}:{}", found.file, found.line),
                    text: found.text.trim().to_owned(),
                });
            }
        }
        Preview {
            counts,
            lines,
            first,
            failure: None,
        }
    }

    /// The check couldn't run, and why ("the time cannot be shown").
    pub fn failed(reason: &str) -> Preview {
        Preview {
            failure: Some(reason.trim_end_matches('.').to_owned()),
            ..Preview::default()
        }
    }

    /// "Privacy check: 4 lines may hold private details"; [`failed_title`] when it couldn't run.
    pub fn check_title(&self) -> String {
        if let Some(reason) = &self.failure {
            return failed_title(reason);
        }
        match self.lines {
            1 => "Privacy check: 1 line may hold private details".to_owned(),
            n => format!("Privacy check: {n} lines may hold private details"),
        }
    }

    /// "and 1 more line" for the lines not shown; "" when all are shown.
    pub fn more_text(&self) -> String {
        match self.lines.saturating_sub(self.first.len()) {
            0 => String::new(),
            1 => "and 1 more line".to_owned(),
            n => format!("and {n} more lines"),
        }
    }

    fn to_json(&self) -> Value {
        let counts: Vec<Value> = self
            .counts
            .iter()
            .map(|(label, n)| json!({"label": label, "count": n}))
            .collect();
        let first: Vec<Value> = self
            .first
            .iter()
            .map(|f| json!({"place": f.place, "text": f.text}))
            .collect();
        json!({
            "ready": true,
            "failed": self.failure.is_some(),
            "checkTitle": self.check_title(),
            "found": self.lines,
            "counts": counts,
            "lines": first,
            "more": self.more_text(),
            "hint": if self.lines > 0 { HINT } else { "" },
        })
    }
}

/// How far a running check is: bytes done, bytes in all, and the file being read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    pub file: String,
}

impl Progress {
    /// "logs/system.log · 4.6 of 11.2 MB checked"; "" before the first file.
    pub fn text(&self) -> String {
        if self.total == 0 {
            return String::new();
        }
        let amount = format!("{} checked", part_of_text(self.done, self.total));
        if self.file.is_empty() {
            amount
        } else {
            format!("{} · {amount}", self.file)
        }
    }

    /// 0 to 1, for the bar.
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f64 / self.total as f64).clamp(0.0, 1.0)
        }
    }
}

/// One check at a time for the dialog, and a save's own check of the zip it writes.
#[derive(Debug, Default)]
pub struct Previews {
    /// A check of the selection is being worked out.
    running: bool,
    /// The selection changed while one was worked out: its answer is dropped, and one more
    /// starts.
    stale: bool,
    /// The running check started before a save that checks its own zip: its answer is dropped
    /// (the save's check shows instead).
    before_save: bool,
    /// A save is checking the zip it writes, for the selection the box shows: the box shows its
    /// progress, then its answer.
    saving: bool,
    shown: Option<Preview>,
    progress: Progress,
}

impl Previews {
    /// The selection changed (or the list arrived): what is shown goes, and a save's check no
    /// longer describes the selection; true when a check should start now, false when one is
    /// running (it is worked out again when it ends).
    pub fn request(&mut self) -> bool {
        self.shown = None;
        self.saving = false;
        self.before_save = false;
        if self.running {
            self.stale = true;
            return false;
        }
        self.running = true;
        self.progress = Progress::default();
        true
    }

    /// A running check read up to `done` of `total` bytes and is at `file`; dropped when the
    /// selection has moved past it or a save checks instead.
    pub fn progress(&mut self, progress: Progress) {
        if self.running && !self.stale && !self.before_save {
            self.progress = progress;
        }
    }

    /// A check's answer: shown, or dropped when the selection changed meanwhile (true: one
    /// more should start now) or when it started before a save that checks its own zip.
    pub fn arrived(&mut self, preview: Preview) -> bool {
        if self.stale {
            self.stale = false;
            self.progress = Progress::default();
            return true;
        }
        self.running = false;
        if std::mem::take(&mut self.before_save) {
            return false;
        }
        self.shown = Some(preview);
        false
    }

    /// A save started: it checks the zip it writes before writing it (01 S213, S240, S252), so
    /// the box shows that check's progress, then its answer ([`Previews::saved`]). A check of
    /// the selection still running started before the save: its answer is dropped.
    pub fn save_started(&mut self) {
        self.saving = true;
        self.before_save = self.running;
        self.stale = false;
        self.shown = None;
        self.progress = Progress::default();
    }

    /// The save's check read up to `done` of `total` bytes and is at `file`; dropped when the
    /// selection changed since the save started.
    pub fn save_progress(&mut self, progress: Progress) {
        if self.saving {
            self.progress = progress;
        }
    }

    /// The save's result: the check of the zip it wrote (the trace a countdown recorded and
    /// Running now as read for the zip included) is shown until the selection changes. Dropped
    /// when the selection changed since the save started (the box describes the newer
    /// selection). A save that checked nothing, or whose zip wasn't written (the check describes
    /// no zip), has the selection checked again: true when that check should start now.
    pub fn saved(&mut self, saved: &super::Saved) -> bool {
        if !std::mem::take(&mut self.saving) {
            return false;
        }
        self.progress = Progress::default();
        match &saved.check {
            Some(preview) if saved.ok => {
                self.shown = Some(preview.clone());
                false
            }
            _ => self.request(),
        }
    }

    /// The check could not run (its worker didn't start, or there was nothing to check
    /// with): the spinner stops and the box says why.
    pub fn failed(&mut self, reason: &str) {
        self.running = false;
        self.stale = false;
        self.before_save = false;
        self.progress = Progress::default();
        self.shown = Some(Preview::failed(reason));
    }

    /// The check box as JSON: the report when it is ready, else `ready: false` with the
    /// progress (picture save-diagnostics-scanning.png). While a save checks its zip, Save waits
    /// for it, so the box leaves out the line saying the person can save now.
    pub fn to_json(&self) -> String {
        match &self.shown {
            Some(preview) => preview.to_json(),
            None => json!({
                "ready": false,
                "checking": CHECKING,
                "fraction": self.progress.fraction(),
                "progress": self.progress.text(),
                "readyLine": if self.saving { "" } else { READY_LINE },
                "found": 0,
                "counts": [],
                "lines": [],
            }),
        }
        .to_string()
    }
}
