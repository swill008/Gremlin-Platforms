// SPDX-License-Identifier: GPL-3.0-only

//! Refresh Programs, Refresh System and Ignore (S13, S14, S17): program rows, request results and
//! the lists.

use serde_json::{json, Value};

use super::options::{kind_word, KIND_PROCESS, PROGRAMS, SYSTEM};
use super::py_strip;
use super::typed::{message_shown, on_off};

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
    /// Building the rows raised ("<what>: <detail>"): Python did that on the Qt thread, in the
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
                "The change wasn't made. Try again.".to_owned()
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
