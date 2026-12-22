// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics (01 S132; the file list and privacy check, 01 S240, in [`preview`]) and red
//! debug mode (see `debug_mode`).
//!
//! No Qt. [`Diagnostics`] is the Save Diagnostics rules: one zip at a time (`saveAsync`
//! refuses while one is being written), the `.zip` ending, the collect on the calling thread,
//! the write on a worker, and the result delivered back on the model's thread as `saved(ok,
//! message)`. [`debug_mode_active`] is when the red frame shows (Diagnostic logs is ALL, the
//! Live log feed runs, or tracing is on), and [`normalize_level`] reads the saved level the
//! way the program's log level setting does.
//!
//! Behind [`DiagnosticsEnv`] (the program's owners implement it): what a diagnostics zip
//! holds, the threads and the log lines around a failed collect or start. Not here: adding the frame to every program window (the installer, a QQmlComponent
//! made per QML engine and parented to each window's content item) needs the QML shims of
//! stage H; see the contract in the H16 report.

use crate::trace_window::path_name;
use gremlin_core::pytext;
use std::sync::Arc;

/// A collected zip plan, kept until the worker writes it.
pub type Plan = Box<dyn std::any::Any + Send>;

/// The dialog's file list and privacy check, worked out on a worker
/// ([`DiagnosticsBackend::preview`]).
pub type PreviewJob = Box<dyn FnOnce() -> preview::Preview + Send>;

/// What Save Diagnostics needs from the program. Moved here from
/// `diagnostics_model.rs` so the Rust backend builds without Qt.
pub trait DiagnosticsBackend: Send + Sync {
    /// `str(to_local_path(url))`.
    fn to_local_path(&self, url: &str) -> String;
    /// `diagnostics.collect(include_profile)`; `None` when it raised (logged as
    /// "Diagnostics: collect failed"). The control API's `support.bundle` uses this one.
    fn collect(&self, include_profile: bool) -> Option<Plan>;
    /// Every part of the dialog's tick list with its label and default tick, sizes 0 (quick:
    /// the window shows "..." for the sizes until [`DiagnosticsBackend::sizes`] answers).
    fn parts(&self) -> Vec<choice::PartInfo>;
    /// What each part adds to the zip (`diagnostics::part_sizes`, 01 S212), as (part id,
    /// bytes). Slow (it builds the device exports to size them): call it off the window's
    /// thread.
    fn sizes(&self) -> Vec<(String, u64)>;
    /// The plan for the ticked parts only (`diagnostics::write_zip` writes them).
    fn collect_parts(&self, ticked: &[String]) -> Option<Plan>;
    /// The dialog's file list and privacy check for the ticked parts (01 S240), as a job: this
    /// call runs on the window's thread (it reads there what only that thread may read), the job
    /// off it (it reads the logs and builds the device exports). Nothing by default.
    fn preview(&self, _ticked: &[String]) -> PreviewJob {
        Box::new(preview::Preview::default)
    }
    /// The tracer, for the trace-first countdown (01 S213).
    fn trace(&self) -> Arc<dyn choice::TraceControl>;
    /// `diagnostics.failure_text(dest)`.
    fn failure_text(&self, dest: &str) -> String;
    /// `diagnostics.save(plan, dest)` (on the worker); `None` when it raised.
    fn save(&self, plan: Plan, dest: &str) -> Option<(bool, String)>;
    /// `diagnostics.desktop_folder()`.
    fn desktop_folder(&self) -> String;
    /// `str(diagnostics.desktop_folder() / diagnostics.default_name())`.
    fn default_file(&self) -> String;
    /// The worker could not start: logged as "Diagnostics: could not start".
    fn log_start_failed(&self, error: &str);
}

/// What happened, for the model layer to deliver in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    BusyChanged,
    Saved { ok: bool, message: String },
}

/// What Save Diagnostics needs from the program.
pub trait DiagnosticsEnv: Send + Sync {
    /// `to_local_path(url)` as text (an empty path is ".").
    fn to_local_path(&self, url: &str) -> String;
    /// `diagnostics.collect` for the ticked parts (ids as `DiagPart.id`) on the calling thread; false when it raised
    /// (the backend logs "Diagnostics: collect failed" with the traceback).
    fn collect(&self, ticked: &[String]) -> bool;
    /// `diagnostics.failure_text(dest)`.
    fn failure_text(&self, dest: &str) -> String;
    /// Starts the worker that writes the collected zip to `dest`; false when the thread could
    /// not start (the backend logs "Diagnostics: could not start"). The worker's result goes
    /// back through [`Diagnostics::finish`] on the model's thread.
    fn start_save(&self, dest: &str) -> bool;
    /// A slot that failed: logged, nothing else (RUST-H8-SLOT-RAISE).
    fn log_error(&self, text: &str);
}

/// `pathlib.PurePath.suffix` of a file name.
fn py_suffix(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

/// The Save Diagnostics model (`Diagnostics`).
pub struct Diagnostics {
    env: Arc<dyn DiagnosticsEnv>,
    busy: bool,
    message: String,
    events: Vec<Event>,
}

impl Diagnostics {
    pub fn new(env: Arc<dyn DiagnosticsEnv>) -> Diagnostics {
        Diagnostics {
            env,
            busy: false,
            message: String::new(),
            events: Vec::new(),
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// A zip is being written.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Where the last zip went, or why it failed ("" before one).
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Starts writing the zip at `url`; false, starting nothing, while one is being written.
    pub fn save_async(&mut self, url: &str, ticked: &[String]) -> bool {
        if self.busy {
            return false;
        }
        let mut dest = self.env.to_local_path(url);
        let name = path_name(&dest);
        if name.is_empty() {
            // An empty name is refused and the slot ends there.
            self.env
                .log_error("saveAsync raised: bad value: the file name is empty");
            return false;
        }
        if pytext::lower(py_suffix(&name)) != ".zip" {
            let at = dest.trim_end_matches(['/', '\\']).len() - name.len();
            dest = format!("{}{name}.zip", &dest[..at]);
        }
        if !self.env.collect(ticked) {
            let message = self.env.failure_text(&dest);
            self.finish(false, &message);
            return false;
        }
        self.busy = true;
        self.message.clear();
        if !self.env.start_save(&dest) {
            self.busy = false;
            self.events.push(Event::BusyChanged);
            return false;
        }
        self.events.push(Event::BusyChanged);
        true
    }

    /// The worker's result, on the model's thread.
    pub fn finish(&mut self, ok: bool, message: &str) {
        self.busy = false;
        self.message = message.to_string();
        self.events.push(Event::BusyChanged);
        self.events.push(Event::Saved {
            ok,
            message: message.to_string(),
        });
    }
}

/// `str.title()` for the letters a level name can hold.
fn title(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous_cased = false;
    for c in text.chars() {
        let cased = c.is_lowercase() || c.is_uppercase();
        if cased && previous_cased {
            out.push_str(&pytext::lower(&c.to_string()));
        } else if cased {
            out.push_str(&pytext::upper(&c.to_string()));
        } else {
            out.push(c);
        }
        previous_cased = cased;
    }
    out
}

/// The saved level normalised: "Off", "ALL", "Info", "Warning" or "Error"; anything
/// else (and nothing) is "Warning". `None` reads as false.
pub fn normalize_level(value: Option<&str>) -> String {
    let raw = pytext::strip(value.filter(|v| !v.is_empty()).unwrap_or("Warning"));
    if matches!(pytext::lower(raw).as_str(), "debug" | "all") {
        return "ALL".into();
    }
    let text = match title(raw).as_str() {
        "Warn" => "Warning".to_string(),
        other => other.to_string(),
    };
    if ["Off", "ALL", "Info", "Warning", "Error"].contains(&text.as_str()) {
        text
    } else {
        "Warning".into()
    }
}

/// What red debug mode reads.
pub trait DebugModeEnv: Send + Sync {
    /// `log_feed.active()`.
    fn feed_active(&self) -> bool;
    /// `trace.enabled()`.
    fn tracing(&self) -> bool;
    /// The saved Diagnostic logs value; `None` when it has not been saved.
    fn saved_level(&self) -> Option<String>;
}

/// Diagnostic logs is ALL, the Live log feed is running, or tracing is on.
pub fn debug_mode_active(env: &dyn DebugModeEnv) -> bool {
    if env.feed_active() || env.tracing() {
        return true;
    }
    normalize_level(env.saved_level().as_deref()) == "ALL"
}

pub mod choice;
pub mod preview;

#[cfg(test)]
mod choice_tests;

#[cfg(test)]
mod preview_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod parity_tests;
