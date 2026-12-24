// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's file tree (01 S251) and privacy check (01 S240, S252) over the
//! zip owner. The tree: a plan of every part is made as for Save (the same names, folders and
//! scrub), without photographing the windows, and
//! [`gremlin_os_win::diagnostics::files_by_part`] gives each part's files (the screenshots part
//! as its one estimated row), [`gremlin_os_win::diagnostics::suggested`] the Suggested selection
//! and [`gremlin_os_win::diagnostics::entry_estimate`] each file's size in the zip; the listing's
//! plan is kept for the dialog's life ([`Held`]). The check: that plan narrowed to the selected
//! files and the description ([`ZipPlan::for_parts`]; the device exports, the Event Log, the
//! module files and History are not made again), checked by the zip owner's
//! [`PrivacyCache::check_plan`], which keeps each file's result so a change of selection only
//! reads and checks what is new. Both run on a worker; the one fact only the window's thread may
//! read (the window state, which reads the windows) is read before the worker starts
//! ([`HeldState`]).

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::doctor::Scope;
use gremlin_os_win::diagnostics::{
    self, CheckContext, DiagError, DiagSource, Folder, Item, Plan as ZipPlan, PrivacyCache,
    ProfileFacts, RunningSection,
};
use gremlin_os_win::event_extract::EventEntry;
use gremlin_os_win::privacy_check;
use serde_json::Value;

use super::{ProgramFacts, RustDiagnosticsBackend};
use crate::diagnostics_window::preview::Preview;
use crate::diagnostics_window::tree::{Listing, TreeFile, TreePart};
use crate::diagnostics_window::{CheckProgress, Held, Selection};

/// The program's facts with the window state already read (on the window's thread); every
/// other read goes to the program as it is asked. The window pictures are taken only for a save
/// (through the program's bounded hop to the window's thread), never for the list or its checks
/// (none: the zip owner lists the screenshots part as one estimated row).
pub(super) struct HeldState {
    source: Arc<dyn ProgramFacts>,
    window_state: Result<String, DiagError>,
    pictures: bool,
}

impl HeldState {
    /// Reads the window state now: call on the window's thread. `pictures`: a save, which takes
    /// the window pictures.
    pub(super) fn read(source: Arc<dyn ProgramFacts>, pictures: bool) -> HeldState {
        let window_state = source.window_state();
        HeldState {
            source,
            window_state,
            pictures,
        }
    }
}

impl DiagSource for HeldState {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        self.source.logs_dir()
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        self.source.settings_path()
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        self.source.tester_dir()
    }
    fn devices(&self) -> Value {
        self.source.devices()
    }
    fn versions(&self) -> Value {
        self.source.versions()
    }
    fn profile(&self) -> Option<ProfileFacts> {
        self.source.profile()
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.window_state.clone()
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        self.source.recent_lines()
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        self.source.snapshot_text()
    }
    fn log_exception(&self, text: &str) {
        self.source.log_exception(text);
    }
    fn doctor_text(&self, scope: Scope) -> Option<String> {
        self.source.doctor_text(scope)
    }
    fn folders(&self) -> Vec<Folder> {
        self.source.folders()
    }
    fn module_files(&self) -> Vec<(String, String)> {
        self.source.module_files()
    }
    fn device_exports(&self) -> Vec<Item> {
        self.source.device_exports()
    }
    fn history_files(&self) -> Vec<(String, String)> {
        self.source.history_files()
    }
    fn vjoy_report(&self) -> String {
        self.source.vjoy_report()
    }
    fn window_count(&self) -> Option<usize> {
        self.source.window_count()
    }
    fn window_screenshots(&self) -> Vec<Item> {
        if self.pictures {
            self.source.window_screenshots()
        } else {
            Vec::new()
        }
    }
    fn running_now(&self) -> Vec<RunningSection> {
        self.source.running_now()
    }
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        self.source.windows_errors(scrub)
    }
}

/// The tree's rows of the files `found` (the zip owner's parts), and the Suggested selection.
pub(super) fn tree_parts(
    backend: &RustDiagnosticsBackend,
    found: &[diagnostics::PartFiles],
) -> (Vec<TreePart>, Vec<(String, String)>) {
    let suggested = diagnostics::suggested(found, (backend.last_run_clean)())
        .into_iter()
        .map(|(part, file)| (part.to_owned(), file))
        .collect();
    let parts = found
        .iter()
        .map(|part| TreePart {
            id: part.id.to_owned(),
            label: part.label.to_owned(),
            fixed: part.fixed,
            open: false,
            note: part.problem.clone(),
            files: part
                .files
                .iter()
                .map(|row| TreeFile {
                    name: row.name.clone(),
                    kind: row.kind.to_owned(),
                    modified: row.modified.clone(),
                    bytes: row.bytes,
                    packed: diagnostics::entry_estimate(row),
                    older: row.older,
                    estimated: row.estimated,
                    capped: row.capped,
                    selected: false,
                    at: row.at,
                })
                .collect(),
        })
        .collect();
    (parts, suggested)
}

/// The quick first listing (01 S252: the list shows at once): every part but the slow ones
/// ([`diagnostics::DiagPart::slow`]: the device exports, the Windows Event Log) from a plan made
/// without them, and without Running now; the slow parts stay as waiting parts with no files
/// ([`Listing::pending`]) until [`listing`] arrives. Blank when that plan can't be made (the
/// complete listing then says why).
pub(super) fn listing_first(backend: &RustDiagnosticsBackend) -> Listing {
    let quick: Vec<String> = diagnostics::PARTS
        .iter()
        .filter(|p| !p.slow)
        .map(|p| p.id.to_owned())
        .collect();
    let Ok(plan) = backend.zip_plan(&quick) else {
        return Listing::default();
    };
    let found = diagnostics::files_by_part(&plan);
    let (mut parts, suggested) = tree_parts(backend, &found);
    let mut pending = Vec::new();
    for slow in diagnostics::PARTS.iter().filter(|p| p.slow) {
        pending.push(slow.id.to_owned());
        let waiting = TreePart {
            id: slow.id.to_owned(),
            label: slow.label.to_owned(),
            fixed: false,
            open: false,
            note: None,
            files: Vec::new(),
        };
        // In the dialog's order: before the first part that comes after it in PARTS.
        let rank = |id: &str| diagnostics::PARTS.iter().position(|p| p.id == id);
        let at = parts
            .iter()
            .position(|p| rank(&p.id) > rank(slow.id))
            .unwrap_or(parts.len());
        parts.insert(at, waiting);
    }
    Listing {
        parts,
        suggested,
        pending,
        ..Listing::default()
    }
}

/// Every part's files, with the Suggested selection (01 S251), and the plan they came from kept
/// for the dialog's checks. When the plan can't be made the listing says why
/// ([`Listing::failed`]; the dialog shows it where the tree is). The window pictures are not
/// taken: the zip owner lists their part as one estimated row, which Suggested selects (T19).
pub(super) fn listing(backend: &RustDiagnosticsBackend) -> Listing {
    let every: Vec<String> = diagnostics::PARTS.iter().map(|p| p.id.to_owned()).collect();
    let mut plan = match backend.zip_plan(&every) {
        Ok(plan) => plan,
        Err(why) => {
            log::error!("Diagnostics: list failed");
            return Listing::failure(&format!("The files couldn't be listed: {why}."));
        }
    };
    // On this worker, never on the window's thread.
    plan.read_running_now(backend.source.as_ref());
    let found = diagnostics::files_by_part(&plan);
    // A part whose folder can't be read (the logs) carries its reason as a note on that part
    // (A-DIAG-5, 23 a): the other parts stay selectable and can be saved.
    for (id, why) in found
        .iter()
        .filter_map(|p| Some((p.id, p.problem.as_deref()?)))
    {
        log::error!("Diagnostics: the {id} files couldn't be listed: {why}");
    }
    let (parts, suggested) = tree_parts(backend, &found);
    Listing {
        parts,
        suggested,
        held: Held::new(plan),
        ..Listing::default()
    }
}

/// The selection as the zip owner takes it: the parts to collect (those with a selected file),
/// and the zip names of the selected files (`Plan.only_files`; the screenshots' one row stands
/// for every picture).
pub(super) fn zip_selection(selected: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let selection = Selection {
        files: selected.to_vec(),
        ..Selection::default()
    };
    let files = selected.iter().map(|(_, name)| name.clone()).collect();
    (selection.part_ids(), files)
}

/// The privacy check of the selected files and the description (README.txt holds it; the
/// pictures are not text and are not taken), with its progress. The listing's kept plan is
/// narrowed to the selection; without one, the plan is made now (Running now read with it, on
/// this worker). When the plan can't be made or the logs folder can't be read, the box says the
/// check couldn't run, and why.
pub(super) fn check(
    backend: &RustDiagnosticsBackend,
    selection: &Selection,
    held: &Held,
    progress: CheckProgress<'_>,
) -> Preview {
    let (parts, files) = zip_selection(&selection.files);
    let plan = match held.get::<ZipPlan>() {
        Some(all) => {
            let ids: Vec<&str> = parts.iter().map(String::as_str).collect();
            let mut plan = all.for_parts(&ids);
            plan.doctor = backend.source.doctor_text(Scope {
                profile: plan.has("profile"),
                settings: plan.has("settings"),
            });
            Ok(plan)
        }
        None => backend.zip_plan(&parts).map(|mut plan| {
            // The chosen files first: Running now is read only when it is one of them.
            plan.only_files = Some(files.clone());
            plan.read_running_now(backend.source.as_ref());
            plan
        }),
    };
    let mut plan = match plan {
        Ok(plan) => plan,
        Err(why) => return Preview::failed(&why),
    };
    plan.only_files = Some(files);
    plan.description = selection.description.clone();
    check_zip(backend, &plan, progress)
}

/// The dialog's privacy check of the texts a zip of `plan` holds, through the program's cache (a
/// file whose result is kept is not read again; 01 S240, S252). A save checks the very texts it
/// writes instead ([`super::save`]).
fn check_zip(
    backend: &RustDiagnosticsBackend,
    plan: &ZipPlan,
    progress: CheckProgress<'_>,
) -> Preview {
    let allowed = privacy_check::allowed_folders();
    let context = CheckContext {
        names: &plan.names,
        computer: &plan.computer,
        allowed: &allowed,
    };
    let cache: &PrivacyCache = &backend.privacy;
    match cache.check_plan(plan, &context, progress) {
        Ok(report) => Preview::new(&report),
        Err(error) => Preview::failed(&format!(
            "the logs folder couldn't be read ({})",
            error.failure().reason
        )),
    }
}
