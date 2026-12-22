// SPDX-License-Identifier: GPL-3.0-only

//! What the Save Diagnostics dialog shows before saving (01 S240; picture
//! save-diagnostics-future): "Files in the zip (N)" with each file's size, and the privacy
//! check's box: "Privacy check: N lines may hold private details", the count of each kind, the
//! first lines found with their file and line, and the hint. No Qt.
//!
//! The files and the check come from the zip owner (`gremlin_os_win::diagnostics::file_list`,
//! `gremlin_os_win::privacy_check::check`) through
//! [`crate::diagnostics_window::DiagnosticsBackend::preview`], worked out off the window's
//! thread. [`Previews`] runs one at a time: an answer the ticks have moved past is dropped and
//! one more is worked out for the ticks as they are then. The check only warns; nothing here
//! changes the zip (setting 18).

use gremlin_os_win::privacy_check::PrivacyReport;
use serde_json::{json, Value};

use super::choice::size_text;

/// How many found lines the box shows; the rest are counted ("and 1 more line").
pub const FIRST_LINES: usize = 3;
/// The box's last line (picture save-diagnostics-future).
pub const HINT: &str = "Untick the part that holds them, or save anyway.";

/// One line the check found: where it is (`devices.json:57`) and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundLine {
    pub place: String,
    pub text: String,
}

/// The files and the privacy check of the ticked parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    /// (zip entry name, bytes), README.txt first.
    pub files: Vec<(String, u64)>,
    /// (the kind's words, count), in the box's order.
    pub counts: Vec<(&'static str, usize)>,
    /// How many lines hold a finding (a line with two kinds counts once).
    pub lines: usize,
    /// The first [`FIRST_LINES`] of them.
    pub first: Vec<FoundLine>,
}

impl Preview {
    /// The files of the zip and the check's report over them.
    pub fn new(files: Vec<(String, u64)>, report: &PrivacyReport) -> Preview {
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
            files,
            counts,
            lines,
            first,
        }
    }

    /// "Files in the zip (45)".
    pub fn files_title(&self) -> String {
        format!("Files in the zip ({})", self.files.len())
    }

    /// "Privacy check: 4 lines may hold private details".
    pub fn check_title(&self) -> String {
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
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|(name, bytes)| {
                // The pictures are not taken for the list: their row is an estimate.
                let id = if name.starts_with("screenshots/*") {
                    "screenshots"
                } else {
                    ""
                };
                json!({"name": name, "size": size_text(id, *bytes)})
            })
            .collect();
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
            "filesTitle": self.files_title(),
            "files": files,
            "checkTitle": self.check_title(),
            "found": self.lines,
            "counts": counts,
            "lines": first,
            "more": self.more_text(),
            "hint": if self.lines > 0 { HINT } else { "" },
        })
    }
}

/// One preview at a time for the dialog.
#[derive(Debug, Default)]
pub struct Previews {
    running: bool,
    /// The ticks changed while one was worked out: its answer is dropped.
    stale: bool,
    shown: Option<Preview>,
}

impl Previews {
    /// The ticks changed (or the dialog opened): what is shown goes; true when a preview should
    /// start now, false when one is running (it is worked out again when it ends).
    pub fn request(&mut self) -> bool {
        self.shown = None;
        if self.running {
            self.stale = true;
            return false;
        }
        self.running = true;
        true
    }

    /// A preview's answer: shown, or dropped when the ticks changed meanwhile; true when one
    /// more should start now.
    pub fn arrived(&mut self, preview: Preview) -> bool {
        if self.stale {
            self.stale = false;
            return true;
        }
        self.running = false;
        self.shown = Some(preview);
        false
    }

    /// The worker could not start: nothing is running.
    pub fn failed(&mut self) {
        self.running = false;
        self.stale = false;
    }

    /// The dialog's file list and check box as JSON; `ready: false` (and the count "...")
    /// while it is worked out.
    pub fn to_json(&self) -> String {
        match &self.shown {
            Some(preview) => preview.to_json(),
            None => json!({
                "ready": false,
                "filesTitle": "Files in the zip (...)",
                "files": [],
                "found": 0,
                "counts": [],
                "lines": [],
            }),
        }
        .to_string()
    }
}
