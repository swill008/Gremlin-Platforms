// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics (01 S132; the file tree, 01 S251, in [`tree`]; the privacy check, 01 S240,
//! S252, in [`preview`]; the trace-first countdown, 01 S213, in [`choice`]) and red debug mode
//! (see `debug_mode`).
//!
//! No Qt. [`Diagnostics`] is the Save Diagnostics rules: one zip at a time (`saveAsync`
//! refuses while one is being written), the `.zip` ending, the window's thread taking only what
//! it alone may read, the gathering and the write on a worker (01 S212), and the result delivered
//! back on the model's thread as `saved(ok, message)`. [`debug_mode_active`] is when the red frame shows (Diagnostic logs is ALL, the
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

/// The dialog's file tree, worked out on a worker ([`DiagnosticsBackend::list`]).
pub type ListJob = Box<dyn FnOnce() -> tree::Listing + Send>;

/// Told how far a privacy check is: (bytes done, bytes in all, the file being read).
pub type CheckProgress<'a> = &'a (dyn Fn(u64, u64, &str) + Sync);

/// The dialog's privacy check of the selected files, worked out on a worker
/// ([`DiagnosticsBackend::check`]); it tells its progress as it goes.
pub type CheckJob = Box<dyn FnOnce(CheckProgress<'_>) -> preview::Preview + Send>;

/// What the person chose for the zip: (part id, file name) of every selected file besides the
/// report, and the text of "Please describe your issue here" (01 S251, S253). After a
/// trace-first countdown (01 S213), when it started: the trace written since then goes in too.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub files: Vec<(String, String)>,
    /// (file name, modified time) of each selected file on disk as the tree listed it: a copy a
    /// rotation renames before the save is found by its time (01 S213, S251).
    pub listed_at: Vec<(String, std::time::SystemTime)>,
    pub description: String,
    pub trace_since: Option<std::time::SystemTime>,
}

/// A dialog save's result ([`DiagnosticsBackend::save_selected`], on the worker): ok, the line
/// "Diagnostics saved to <path>." or why it failed, and the privacy check of the zip it wrote
/// (01 S213, S240); `None` for a save that checked nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    pub ok: bool,
    pub message: String,
    pub check: Option<preview::Preview>,
}

impl Saved {
    /// The dialog's result line: the message, and after a zip written whose check found
    /// something (or couldn't run) the check's own line, e.g. "Diagnostics saved to C:\x.zip.
    /// Privacy check: 2 lines may hold private details." The box shows the check in full.
    pub fn line(&self) -> String {
        match &self.check {
            Some(check) if self.ok && (check.lines > 0 || check.failure.is_some()) => {
                let title = check.check_title();
                let title = title.trim_end_matches('.');
                format!("{} {title}.", self.message)
            }
            _ => self.message.clone(),
        }
    }
}

/// What a dialog keeps for its life from its file list: the parts a change of selection can't
/// change (the device exports, the Event Log, the module files, History), so a check doesn't
/// make them again ([`DiagnosticsBackend::check`]). The backend makes it and reads it; dropped
/// with the dialog.
#[derive(Clone, Default)]
pub struct Held(Option<Arc<dyn std::any::Any + Send + Sync>>);

impl Held {
    pub fn new<T: std::any::Any + Send + Sync>(value: T) -> Held {
        Held(Some(Arc::new(value)))
    }

    /// What the backend kept, when it is a `T`.
    pub fn get<T: std::any::Any + Send + Sync>(&self) -> Option<&T> {
        self.0.as_ref()?.downcast_ref()
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Held(..)"
        } else {
            "Held(none)"
        })
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Held) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Eq for Held {}

impl Selection {
    /// What the zip holds now (01 S213, S251, S253): the tree's selected files with the times they
    /// were listed with, the description as it is, and, while a trace-first countdown runs, when
    /// it started (the trace written since then goes in). The model makes every save's and every
    /// check's selection here.
    pub fn of(tree: &tree::Tree, description: &str, choice: Option<&choice::Choice>) -> Selection {
        Selection {
            files: tree.selected(),
            listed_at: tree.selected_times(),
            description: description.to_owned(),
            trace_since: choice.and_then(choice::Choice::trace_since),
        }
    }

    /// The parts that have at least one selected file, in the order first met.
    pub fn part_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for (part, _) in &self.files {
            if !ids.contains(part) {
                ids.push(part.clone());
            }
        }
        ids
    }
}

/// What Save Diagnostics needs from the program. Moved here from
/// `diagnostics_model.rs` so the Rust backend builds without Qt.
pub trait DiagnosticsBackend: Send + Sync {
    /// `str(to_local_path(url))`.
    fn to_local_path(&self, url: &str) -> String;
    /// The window's thread's part of a `support.bundle` zip (01 S240, 13 S93): only what that
    /// thread alone may read (the window state), cheap and bounded, no file read; the caller then
    /// gathers the zip's plan off that thread with [`DiagnosticsBackend::gather_bundle`]. `None`
    /// when it can't be made.
    fn collect(&self, include_profile: bool) -> Option<Plan>;
    /// The plan of a [`DiagnosticsBackend::collect`] order, every default part (and the open
    /// profile when asked) read now, with Running now (01 S254), off the window's thread: the
    /// module files, History, the device exports and the doctor checks do file I/O and wait.
    /// `None` when the plan can't be made (logged as "Diagnostics: collect failed") or the order
    /// isn't one this backend made.
    fn gather_bundle(&self, order: Plan) -> Option<Plan>;
    /// Every part of the dialog's tree with its label (quick: the window shows the parts at
    /// once, with "..." for the sizes until [`DiagnosticsBackend::list`] answers).
    fn parts(&self) -> Vec<tree::PartInfo>;
    /// The window's thread's part of the dialog's save of the selected files, with the person's
    /// description (01 S212): only what that thread alone may read, cheap and bounded (no file or
    /// Event Log read); the save worker gathers every part from it
    /// ([`DiagnosticsBackend::save_selected`]). `None` when it can't be made.
    fn collect_parts(&self, selection: &Selection) -> Option<Plan>;
    /// The dialog's file tree and the Suggested selection (01 S251), as a job: this call runs
    /// on the window's thread (it reads there what only that thread may read), the job off it
    /// (it builds the device exports, which the listing keeps in [`tree::Listing::held`]).
    /// Nothing by default.
    fn list(&self) -> ListJob {
        Box::new(tree::Listing::default)
    }
    /// A quick first listing, made like [`Self::list`] and run before it (01 S252: the list shows
    /// at once, the slow reads fill in after): the parts that are cheap to read, the others as
    /// waiting parts ([`tree::Listing::pending`]). Blank by default (the complete listing only).
    fn list_first(&self) -> ListJob {
        Box::new(tree::Listing::default)
    }
    /// The privacy check of the selected files and the description (01 S240, S252), as a job
    /// made on the window's thread and run off it; `held` is what the listing kept (the parts a
    /// selection can't change are not made again). Nothing by default.
    fn check(&self, _selection: &Selection, _held: &Held) -> CheckJob {
        Box::new(|_| preview::Preview::default())
    }
    /// Show Zip File (01 S253): File Explorer opens with `path` selected. Nothing by default.
    fn show_file(&self, _path: &str) {}
    /// The tracer, for the trace-first countdown (01 S213).
    fn trace(&self) -> Arc<dyn choice::TraceControl>;
    /// `diagnostics.failure_text(dest)`.
    fn failure_text(&self, dest: &str) -> String;
    /// The control API's `support.bundle` save of a [`DiagnosticsBackend::collect`] plan, on the
    /// calling thread (01 S240, 13 S93): like the dialog's save, each text of the zip is read
    /// once, checked and written as checked, so the answer's counts describe what the zip holds.
    /// `None` when it raised or the plan isn't one this backend made.
    fn save_bundle(&self, plan: Plan, dest: &str) -> Option<BundleSaved>;
    /// The dialog's save of a [`DiagnosticsBackend::collect_parts`] order, on the worker (01 S212,
    /// S213, S240, S254): every selected part is gathered now (the device exports, History, the
    /// module files, the Windows Event Log, Running now), then `read` is called (a trace-first
    /// save's countdown puts tracing back then, so the file shows the countdown's tracing); each
    /// text of the zip is read once and privacy-checked, telling `progress` as it goes, then the
    /// zip writes those very texts (the save goes ahead and the check comes back with the result,
    /// so the box describes what the zip holds). `None` when it raised. Required: there is no
    /// default, because no unchecked zip may be written for the dialog (01 S240).
    fn save_selected(
        &self,
        plan: Plan,
        dest: &str,
        read: Box<dyn FnOnce() + Send>,
        progress: CheckProgress<'_>,
    ) -> Option<Saved>;
    /// `diagnostics.desktop_folder()`.
    fn desktop_folder(&self) -> String;
    /// `str(diagnostics.desktop_folder() / diagnostics.default_name())`.
    fn default_file(&self) -> String;
    /// The worker could not start: logged as "Diagnostics: could not start".
    fn log_start_failed(&self, error: &str);
}

/// What a `support.bundle` save did ([`DiagnosticsBackend::save_bundle`]).
#[derive(Clone, Debug, PartialEq)]
pub struct BundleSaved {
    pub ok: bool,
    pub message: String,
    /// The entries the zip was written with; empty when nothing was written.
    pub files: Vec<String>,
    /// The privacy check of those very entries: the counts and the places, never the matched
    /// text; null when the check couldn't run.
    pub privacy: serde_json::Value,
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
    /// The window's thread's part of a save of the selected files
    /// ([`DiagnosticsBackend::collect_parts`]: only what that thread alone may read); false when
    /// it failed (the program's backend always makes its order, so only another backend
    /// fails here). The save worker gathers the rest.
    fn collect(&self, selection: &Selection) -> bool;
    /// `diagnostics.failure_text(dest)`.
    fn failure_text(&self, dest: &str) -> String;
    /// Starts the worker that writes the collected zip to `dest`; false when the thread could
    /// not start (the backend logs "Diagnostics: could not start"). The worker's result goes
    /// back through [`Diagnostics::finish_saved`] on the model's thread.
    fn start_save(&self, dest: &str) -> bool;
    /// A slot that failed: logged, nothing else (RUST-H8-SLOT-RAISE).
    fn log_error(&self, text: &str);
}

/// The reason a list or a check gives when its worker ended by a panic (the thread owner logs
/// the panic): "The files couldn't be listed: an internal error (see the log)." and "The privacy
/// check couldn't run: an internal error (see the log)."
pub const WORKER_FAILED: &str = "an internal error (see the log)";

/// Tells a worker's result once: [`Told::tell`] with it, or, when the worker unwinds before it
/// told one, `failed`'s answer as it goes. The thread owner catches and logs a panic but can't
/// tell the dialog, so without this a panic would leave it waiting for good.
struct Told<T, D: FnOnce(T), F: FnOnce() -> T> {
    deliver: Option<(D, F)>,
    result: std::marker::PhantomData<fn(T)>,
}

impl<T, D: FnOnce(T), F: FnOnce() -> T> Told<T, D, F> {
    fn new(deliver: D, failed: F) -> Self {
        Told {
            deliver: Some((deliver, failed)),
            result: std::marker::PhantomData,
        }
    }

    fn tell(mut self, result: T) {
        if let Some((deliver, _)) = self.deliver.take() {
            deliver(result);
        }
    }
}

impl<T, D: FnOnce(T), F: FnOnce() -> T> Drop for Told<T, D, F> {
    fn drop(&mut self) {
        if let Some((deliver, failed)) = self.deliver.take() {
            deliver(failed());
        }
    }
}

/// What the save worker does for one dialog save (01 S212): the backend's
/// [`DiagnosticsBackend::save_selected`], then `deliver` is told the result, on the worker (the
/// model queues it to its thread). `deliver` is told exactly once: a save that raised, and one
/// that panicked, are told as the failure text, so the dialog is never left busy.
pub fn run_save(
    backend: &dyn DiagnosticsBackend,
    plan: Plan,
    dest: &str,
    read: Box<dyn FnOnce() + Send>,
    progress: CheckProgress<'_>,
    deliver: impl FnOnce(Saved),
) {
    let failed = || Saved {
        ok: false,
        message: backend.failure_text(dest),
        check: None,
    };
    let told = Told::new(deliver, failed);
    told.tell(
        backend
            .save_selected(plan, dest, read, progress)
            .unwrap_or_else(failed),
    );
}

/// What the list worker does when the dialog opens (01 S252): the quick listing, told at once
/// unless it is blank, then the complete one with the slow reads. `deliver` runs on the worker
/// (the model queues each listing to its thread) and is told the complete listing exactly once:
/// a job that panicked is told as a failed listing ([`WORKER_FAILED`]), so the tree is never
/// left waiting and the result line says why.
pub fn run_listing(first: ListJob, job: ListJob, deliver: impl Fn(tree::Listing)) {
    let told = Told::new(&deliver, || {
        tree::Listing::failure(&format!("The files couldn't be listed: {WORKER_FAILED}."))
    });
    let quick = first();
    if !quick.is_blank() {
        deliver(quick);
    }
    told.tell(job());
}

/// What the check worker does (01 S240, S252): the privacy check, telling `progress` as it goes,
/// then `deliver` is told its answer, on the worker. `deliver` is told exactly once: a check that
/// panicked is told as a check that couldn't run ([`WORKER_FAILED`]), so the box's spinner stops
/// and the next change of selection starts a check again.
pub fn run_check(
    job: CheckJob,
    progress: CheckProgress<'_>,
    deliver: impl FnOnce(preview::Preview),
) {
    let told = Told::new(deliver, || preview::Preview::failed(WORKER_FAILED));
    told.tell(job(progress));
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
    /// The zip being written, then the zip written (Show Zip File, 01 S253); "" otherwise.
    dest: String,
    saved: bool,
    events: Vec<Event>,
}

impl Diagnostics {
    pub fn new(env: Arc<dyn DiagnosticsEnv>) -> Diagnostics {
        Diagnostics {
            env,
            busy: false,
            message: String::new(),
            dest: String::new(),
            saved: false,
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

    /// The zip the last save wrote (Show Zip File shows it); `None` before one, while one is
    /// written, and after a failed one.
    pub fn saved_path(&self) -> Option<&str> {
        (self.saved && !self.busy).then_some(self.dest.as_str())
    }

    /// Starts writing the zip at `url`; false, starting nothing, while one is being written.
    pub fn save_async(&mut self, url: &str, selection: &Selection) -> bool {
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
        if !self.env.collect(selection) {
            let message = self.env.failure_text(&dest);
            self.finish(false, &message);
            return false;
        }
        self.busy = true;
        self.saved = false;
        self.message.clear();
        self.dest = dest.clone();
        if !self.env.start_save(&dest) {
            self.busy = false;
            self.events.push(Event::BusyChanged);
            return false;
        }
        self.events.push(Event::BusyChanged);
        true
    }

    /// A problem that isn't a save's (the files couldn't be listed): the dialog's result line
    /// says it, red as a failed save's is.
    pub fn note_problem(&mut self, message: &str) {
        self.message = message.to_string();
        self.events.push(Event::BusyChanged);
        self.events.push(Event::Saved {
            ok: false,
            message: message.to_string(),
        });
    }

    /// The save worker's result ([`run_save`]), on the model's thread: the save ends and the
    /// result line is the save's ([`Saved::line`], 01 S253).
    pub fn finish_saved(&mut self, saved: &Saved) {
        self.finish(saved.ok, &saved.line());
    }

    /// The worker's result, on the model's thread.
    pub fn finish(&mut self, ok: bool, message: &str) {
        self.busy = false;
        self.saved = ok && !self.dest.is_empty();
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
pub mod description;
pub mod preview;
pub mod tree;

#[cfg(test)]
mod choice_tests;

#[cfg(test)]
mod description_tests;

#[cfg(test)]
mod preview_tests;

#[cfg(test)]
mod tree_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod parity_tests;
