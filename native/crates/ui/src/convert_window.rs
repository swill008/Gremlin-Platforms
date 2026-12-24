// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the rules of the window **Update your files for the Binding Flow Editor**
//! (16 S277-S301, S303, S304; 01 S263-S266). No Qt here: [`ConvertFiles`] is the window's state
//! (phase, zip, progress, report, clean-up) and its texts; the files, the zip, the Recycle Bin and
//! File Explorer are the installed [`ConvertEnv`] (the program's `converter_host`). The Qt thread
//! never touches the disk: the scan, the run and the delete are jobs on a worker ([`start`]),
//! and what each did comes back to [`ConvertFiles::apply`]. Removed with the converter when the
//! user says so (`claude/todo.md`, OT-8).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::action_registry::shown_name;
use gremlin_core::converter::OLD_FOLDER;
use gremlin_core::converter::{ConvertPlan, KeptByHand, PlanItem, Progress, Report, Unused};
use serde_json::{json, Value};

use crate::trace_window::size_text;

#[cfg(test)]
mod tests;

/// The two sentences at the top (16 S278).
pub const INTRO: &str = "Bindings are now saved as connections between boxes. These files use \
the old layout and have to be converted before they can be opened; nothing changes until you \
choose Save Zip and Convert.";

/// The line above the zip's path box (16 S283).
pub const ZIP_PROMPT: &str =
    "Save the original files as a zip, in case you want to go back to an older version:";

/// The bold step 3 line of the list (picture 12, legend 3; 16 S292, S293).
pub const CHECK_STEP: &str =
    "Convert and check every file (each one is opened again and compared with the original).";

/// The first grey line under it.
pub const HISTORY_NOTE: &str =
    "History keeps its entries as they are; an old entry is converted when you restore it.";

/// The second grey line: shown in the start's window only (16 S303).
pub const ELSEWHERE_NOTE: &str =
    "A file elsewhere (a device file on your desktop) is converted when you open it, the same way.";

/// What each converted file says when nothing was kept by hand (16 S295).
pub const SAME: &str = "same controls, actions and outputs";

/// The clean-up question (16 S298).
pub const CLEANUP_QUESTION: &str =
    "The old files are no longer needed by this version. Delete them to clean up?";

/// Under the clean-up question (16 S298).
pub const CLEANUP_NOTE: &str =
    "They are in the zip above. Keeping them does no harm: this version never reads them again.";

/// The program's side of the window.
pub trait ConvertEnv: Send + Sync {
    /// The files to update: every old file of the folders the settings name (`only` None, 16 S277)
    /// or the one file a person opened (16 S303).
    fn plan(&self, only: Option<&Path>) -> ConvertPlan;
    /// `<Documents>\Gremlin Platforms old layout <date>.zip` (16 S283).
    fn suggested_zip(&self) -> String;
    /// Why **Save Zip and Convert** is greyed out for this zip, in one short line (16 S284,
    /// S285); None when the zip can be saved there.
    fn zip_problem(&self, plan: &ConvertPlan, zip: &Path) -> Option<String>;
    /// **Save Zip and Convert**: the zip, then every file (16 S286-S297). `progress` hears each
    /// file as it starts (16 S294).
    fn run(&self, plan: &ConvertPlan, zip: &Path, progress: &dyn Fn(Progress)) -> Report;
    /// **Delete**: the Old layout folder, and nothing else, to the Recycle Bin (16 S299, S301).
    fn delete_old(&self, report: &Report) -> Result<(), String>;
    /// File Explorer with the zip selected (16 S295).
    fn show(&self, path: &Path);
    /// The window closed; `ran` is true when a conversion ran in it (16 S282: otherwise Not Now),
    /// `one_file` when it was opened for one file a person opened (16 S303), not by the start.
    fn closed(&self, ran: bool, one_file: bool);
}

/// Where the window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The files, the zip and **Save Zip and Convert**.
    List,
    /// Progress; nothing is accepted until it is done (16 S294).
    Converting,
    /// The report (16 S295-S297); no clean-up is offered (a file converted in its own place).
    Report,
    /// The report with the clean-up question under it (16 S298).
    Cleanup,
}

impl Phase {
    /// The word QML reads.
    pub fn word(self) -> &'static str {
        match self {
            Phase::List => "list",
            Phase::Converting => "converting",
            Phase::Report => "report",
            Phase::Cleanup => "cleanup",
        }
    }
}

/// The window's file work, done on a worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// Lists the old files: all of them, or the one a person opened.
    Plan(Option<PathBuf>),
    /// Saves the zip and converts.
    Convert { plan: ConvertPlan, zip: PathBuf },
    /// Sends the Old layout folder to the Recycle Bin.
    Delete(Report),
}

/// What a job did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Planned { plan: ConvertPlan, zip: String },
    Converted(Report),
    Deleted(Result<(), String>),
}

/// Does `job` (on the worker).
pub fn run(env: &dyn ConvertEnv, job: Job, progress: &dyn Fn(Progress)) -> Done {
    match job {
        Job::Plan(only) => Done::Planned {
            plan: env.plan(only.as_deref()),
            zip: env.suggested_zip(),
        },
        Job::Convert { plan, zip } => Done::Converted(env.run(&plan, &zip, progress)),
        Job::Delete(report) => Done::Deleted(env.delete_old(&report)),
    }
}

/// Starts `job` on a worker thread: `progress` hears each file as it starts and `deliver` what
/// the job did, both there (the caller hands them back to the window's thread). Err: the worker
/// didn't start, and nothing was done.
pub fn start(
    env: Arc<dyn ConvertEnv>,
    job: Job,
    progress: impl Fn(Progress) + Send + Sync + 'static,
    deliver: impl FnOnce(Done) + Send + 'static,
) -> Result<(), String> {
    gremlin_core::threads::start(
        "Update files",
        move || deliver(run(&*env, job, &progress)),
        None,
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// The window's state.
pub struct ConvertFiles {
    env: Arc<dyn ConvertEnv>,
    plan: ConvertPlan,
    /// The one file a person opened (16 S303); None for the start's window.
    only: Option<PathBuf>,
    phase: Phase,
    zip: String,
    /// The line saying why the zip can't be used (16 S284, S285); "" when it can. It greys the
    /// button.
    problem: String,
    /// Why the last run couldn't save or read back the zip (16 S287, S288): said with the zip
    /// line, but the button stays as it was. Gone with the next path or try.
    run_problem: String,
    progress: Option<Progress>,
    report: Option<Report>,
    /// A job is out.
    busy: bool,
    /// The second question was shown: **Delete** is refused until it is (16 S299).
    asked: bool,
    /// What the last **Delete** failed with, shown under the clean-up.
    delete_error: String,
    /// The window should close now (Not Now, Keep Them, a finished Delete).
    closing: bool,
}

impl ConvertFiles {
    /// An empty window; [`Self::open_for`] lists the files.
    pub fn new(env: Arc<dyn ConvertEnv>) -> Self {
        Self {
            env,
            plan: ConvertPlan::default(),
            only: None,
            phase: Phase::List,
            zip: String::new(),
            problem: String::new(),
            run_problem: String::new(),
            progress: None,
            report: None,
            busy: false,
            asked: false,
            delete_error: String::new(),
            closing: false,
        }
    }

    pub fn env(&self) -> Arc<dyn ConvertEnv> {
        Arc::clone(&self.env)
    }

    /// Lists the files: every old file (`only` None) or the one a person opened (16 S303).
    pub fn open_for(&mut self, only: Option<PathBuf>) -> Option<Job> {
        if self.busy {
            return None;
        }
        self.busy = true;
        self.only = only.clone();
        Some(Job::Plan(only))
    }

    /// The grey line about a file elsewhere: empty in the window of the one file a person opened
    /// (16 S303), where that file is the file elsewhere.
    pub fn elsewhere_note(&self) -> &'static str {
        if self.only.is_some() {
            ""
        } else {
            ELSEWHERE_NOTE
        }
    }

    /// A worker that didn't start: nothing was done.
    pub fn not_started(&mut self, why: &str) {
        self.busy = false;
        if self.phase == Phase::Converting {
            self.phase = Phase::List;
        }
        self.run_problem = format!("The work couldn't be started: {why}");
    }

    /// What a job did.
    pub fn apply(&mut self, done: Done) {
        self.busy = false;
        match done {
            Done::Planned { plan, zip } => {
                self.plan = plan;
                if self.zip.is_empty() {
                    self.zip = zip;
                }
                self.recheck();
            }
            Done::Converted(report) => self.converted(report),
            Done::Deleted(Ok(())) => {
                self.delete_error.clear();
                self.closing = true;
            }
            Done::Deleted(Err(why)) => self.delete_error = why,
        }
    }

    fn converted(&mut self, report: Report) {
        self.progress = None;
        if let Some(why) = report.zip_problem.clone() {
            // The zip couldn't be saved or read back: nothing moved, the buttons as they were
            // (16 S287, S288).
            self.phase = Phase::List;
            self.run_problem = why;
            self.report = None;
            return;
        }
        self.phase = if Self::offers_cleanup(&report) {
            Phase::Cleanup
        } else {
            Phase::Report
        };
        self.problem.clear();
        self.run_problem.clear();
        self.report = Some(report);
    }

    /// Files whose originals are in the Old layout folder: the clean-up is for them (16 S301); a
    /// file converted in its own place has none (16 S303).
    fn old_items(report: &Report) -> Vec<&PlanItem> {
        report
            .converted
            .iter()
            .map(|(item, _)| item)
            .filter(|item| !item.in_place)
            .collect()
    }

    fn offers_cleanup(report: &Report) -> bool {
        report.old_folder.is_some() && !Self::old_items(report).is_empty()
    }

    /// A file began (16 S294).
    pub fn progress(&mut self, progress: Progress) {
        if self.phase == Phase::Converting {
            self.progress = Some(progress);
        }
    }

    fn recheck(&mut self) {
        self.problem = self
            .env
            .zip_problem(&self.plan, Path::new(&self.zip))
            .unwrap_or_default();
    }

    /// The path box changed, or **Choose…** gave a path (16 S283, S284).
    pub fn choose_zip(&mut self, path: &str) {
        if self.phase != Phase::List || self.busy {
            return;
        }
        self.zip = path.trim().to_owned();
        self.run_problem.clear();
        self.recheck();
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn zip(&self) -> &str {
        &self.zip
    }

    /// The line under the zip box: why the path can't be used, else why the last run couldn't
    /// save the zip.
    pub fn zip_problem(&self) -> &str {
        if self.problem.is_empty() {
            &self.run_problem
        } else {
            &self.problem
        }
    }

    /// **Save Zip and Convert** can be chosen (16 S284).
    pub fn can_convert(&self) -> bool {
        self.phase == Phase::List
            && !self.busy
            && !self.plan.is_empty()
            && !self.zip.is_empty()
            && self.problem.is_empty()
    }

    /// **Save Zip and Convert**: the job, or the window's own line when it can't be chosen.
    pub fn save_zip_and_convert(&mut self) -> Result<Job, String> {
        if self.phase == Phase::Converting {
            return Err("The files are being converted.".to_owned());
        }
        if !self.can_convert() {
            return Err(if self.problem.is_empty() {
                "There is nothing to convert.".to_owned()
            } else {
                self.problem.clone()
            });
        }
        self.phase = Phase::Converting;
        self.busy = true;
        self.progress = None;
        self.run_problem.clear();
        Ok(Job::Convert {
            plan: self.plan.clone(),
            zip: PathBuf::from(&self.zip),
        })
    }

    /// "<file>, n of m" while converting (16 S294).
    pub fn progress_text(&self) -> String {
        match &self.progress {
            Some(p) => format!("{}, {} of {}", p.file, p.n, p.of),
            None if self.phase == Phase::Converting => "Saving the zip...".to_owned(),
            None => String::new(),
        }
    }

    /// The window may close: not while it converts (16 S294).
    pub fn can_close(&self) -> bool {
        self.phase != Phase::Converting
    }

    /// **Not Now** (16 S282, S304): false while converting. The window closes; no file changed.
    pub fn not_now(&mut self) -> bool {
        if !self.can_close() {
            return false;
        }
        self.closing = true;
        true
    }

    /// **Keep Them** (16 S300): the window closes and the folder stays.
    pub fn keep_them(&mut self) -> bool {
        if self.phase != Phase::Cleanup {
            return false;
        }
        self.closing = true;
        true
    }

    /// The window should close now.
    pub fn closing(&self) -> bool {
        self.closing
    }

    /// A conversion ran in this window (the report or the clean-up is up).
    pub fn ran(&self) -> bool {
        self.report.is_some()
    }

    /// Every file passed (a run happened and none failed): what a file opened by hand needs to go
    /// on (16 S303).
    pub fn converted_all(&self) -> bool {
        self.report.as_ref().is_some_and(|r| r.failed.is_empty())
    }

    /// **Show Zip File** (16 S295).
    pub fn show_zip_file(&self) -> bool {
        match &self.report {
            Some(report) => {
                self.env.show(&report.zip);
                true
            }
            None => false,
        }
    }

    /// The window closed.
    pub fn closed(&self) {
        self.env.closed(self.ran(), self.only.is_some());
    }

    // ---- Texts -------------------------------------------------------------------------------

    /// The headings with their files (16 S277): `[{heading, files: [{shown, size}]}]`. A heading
    /// with no files is left out.
    pub fn files_json(&self) -> Value {
        let size = |i: &PlanItem| json!({"shown": i.shown, "size": size_text(i.bytes)});
        let mut out = Vec::new();
        let mut group = |title: &str, items: Vec<&PlanItem>| {
            if !items.is_empty() {
                out.push(json!({
                    "heading": format!("{title} ({})", items.len()),
                    "files": items.into_iter().map(size).collect::<Vec<_>>(),
                }));
            }
        };
        group("Profiles", self.plan.profiles.iter().collect());
        group(
            "Device Library configurations",
            self.plan.configurations.iter().collect(),
        );
        group("Recovery copies", self.plan.recovery.iter().collect());
        group("OSC", self.plan.osc.iter().collect());
        Value::Array(out)
    }

    /// "All 9 files were converted and checked." or "7 of 9 files were converted and checked."
    fn summary(report: &Report) -> String {
        let (done, total) = (
            report.converted.len(),
            report.converted.len() + report.failed.len(),
        );
        if report.failed.is_empty() {
            if total == 1 {
                "The file was converted and checked.".to_owned()
            } else {
                format!("All {total} files were converted and checked.")
            }
        } else {
            format!("{done} of {total} files were converted and checked.")
        }
    }

    /// The amber lines of a converted file (16 S297, box review E-4, E-5).
    fn notes(kept: &[KeptByHand], unused: Option<&Unused>) -> Vec<String> {
        let mut out = Vec::new();
        let mut groups: Vec<(String, u32, usize)> = Vec::new();
        for k in kept {
            match groups.iter_mut().find(|g| g.0 == k.kind && g.1 == k.places) {
                Some(g) => g.2 += 1,
                None => groups.push((k.kind.clone(), k.places, 1)),
            }
        }
        for (kind, places, count) in groups {
            let name = shown_name(&kind);
            out.push(if count == 1 {
                format!(
                    "1 shared {name} kept as {places} boxes (each keeps its own memory, as before)"
                )
            } else {
                format!(
                    "{count} shared {name} actions, each kept as {places} boxes (each keeps its own memory, as before)"
                )
            });
        }
        let Some(unused) = unused else {
            return out;
        };
        let mut kinds: Vec<(String, usize)> = Vec::new();
        for kind in &unused.kept {
            match kinds.iter_mut().find(|k| &k.0 == kind) {
                Some(k) => k.1 += 1,
                None => kinds.push((kind.clone(), 1)),
            }
        }
        for (kind, count) in kinds {
            let name = shown_name(&kind);
            out.push(if count == 1 {
                format!("1 {name} that no binding used is kept as a box nothing reaches (it never runs)")
            } else {
                format!("{count} {name} actions that no binding used are kept as boxes nothing reaches (they never run)")
            });
        }
        for (kind, why) in &unused.left_out {
            out.push(format!("{} not carried over: {why}", shown_name(kind)));
        }
        for input in &unused.inputs {
            out.push(input.clone());
        }
        // H9: what the program's reader noted when it opened the converted file, as it says it.
        out.extend(unused.notes.iter().cloned());
        out
    }

    /// The report (16 S295-S297): `{ok, summary, zip_text, rows: [{shown, ok, text, notes}]}`;
    /// `null` before a run.
    pub fn report_json(&self) -> Value {
        let Some(report) = &self.report else {
            return Value::Null;
        };
        let mut rows = Vec::new();
        let mut take = |item: &PlanItem| {
            if let Some((_, kept)) = report.converted.iter().find(|(i, _)| i.path == item.path) {
                let unused = report
                    .unused
                    .iter()
                    .find(|(i, _)| i.path == item.path)
                    .map(|(_, u)| u);
                rows.push(json!({
                    "shown": item.shown, "ok": true, "text": SAME,
                    "notes": Self::notes(kept, unused),
                }));
                true
            } else if let Some((_, why)) = report.failed.iter().find(|(i, _)| i.path == item.path) {
                rows.push(json!({"shown": item.shown, "ok": false, "text": why, "notes": []}));
                true
            } else {
                false
            }
        };
        for item in self.plan.items() {
            take(item);
        }
        json!({
            "ok": report.failed.is_empty(),
            "summary": Self::summary(report),
            "zip_text": format!(
                "The originals are saved in {} ({}).",
                report.zip.display(),
                size_text(report.zip_bytes)
            ),
            "rows": rows,
        })
    }

    /// "n files · size · in your Gremlin Platforms data folder".
    fn old_detail(report: &Report) -> String {
        let items = Self::old_items(report);
        format!(
            "{} · {} · in your Gremlin Platforms data folder",
            plural(items.len(), "file", "files"),
            size_text(items.iter().map(|i| i.bytes).sum())
        )
    }

    /// The clean-up under the report (16 S298, S301); `null` when none is offered.
    pub fn cleanup_json(&self) -> Value {
        let Some(report) = &self.report else {
            return Value::Null;
        };
        if self.phase != Phase::Cleanup {
            return Value::Null;
        }
        let failed_note = if report.failed.is_empty() {
            String::new()
        } else {
            format!(
                "{} that failed stays where it is: Delete Old Files… removes only the originals \
                 of the files that were converted and checked.",
                plural(report.failed.len(), "file", "files")
            )
        };
        json!({
            "question": CLEANUP_QUESTION,
            "note": CLEANUP_NOTE,
            "folder": format!("{OLD_FOLDER}\\"),
            "detail": Self::old_detail(report),
            "failed_note": failed_note,
            "error": self.delete_error,
        })
    }

    /// **Delete Old Files…**'s second question (16 S299): `{title, text, action}`; None when no
    /// clean-up is offered. Asking it is what lets [`Self::delete_old_files`] go ahead.
    pub fn delete_question(&mut self) -> Option<Value> {
        let report = self.report.as_ref()?;
        if self.phase != Phase::Cleanup || self.busy {
            return None;
        }
        let items = Self::old_items(report);
        let detail = format!(
            "{} ({})",
            plural(items.len(), "file", "files"),
            size_text(items.iter().map(|i| i.bytes).sum())
        );
        let question = json!({
            "title": "Delete the old files?",
            "text": format!(
                "{detail} in {OLD_FOLDER} go to the Recycle Bin. They also stay in the zip at {}.",
                report.zip.display()
            ),
            "action": "Delete",
        });
        self.asked = true;
        Some(question)
    }

    /// **Cancel** at the second question: the window is as it was and Delete must be asked again.
    pub fn cancel_delete(&mut self) {
        self.asked = false;
    }

    /// **Delete**, after the second question: the job. Err: no clean-up is offered, the question
    /// was not asked, or a job is out.
    pub fn delete_old_files(&mut self) -> Result<Job, String> {
        if self.phase != Phase::Cleanup || self.busy {
            return Err("There is nothing to delete now.".to_owned());
        }
        if !std::mem::take(&mut self.asked) {
            return Err("Delete Old Files… asks first.".to_owned());
        }
        let report = self
            .report
            .clone()
            .ok_or("There is nothing to delete now.")?;
        self.delete_error.clear();
        self.busy = true;
        Ok(Job::Delete(report))
    }
}
