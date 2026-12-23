// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's file tree (01 S251) and privacy check (01 S240, S252) over the
//! zip owner. The tree: a plan of every part is made as for Save (the same names, folders and
//! scrub), without photographing the windows, and
//! [`gremlin_os_win::diagnostics::files_by_part`] gives each part's files,
//! [`gremlin_os_win::diagnostics::suggested`] the Suggested selection and
//! [`gremlin_os_win::diagnostics::zip_estimate`] each file's size in the zip. The check: a plan
//! of the selected files only, read by the zip owner's [`PrivacyCache`], which keeps each
//! file's result so a change of selection only checks what is new. Both run on a worker; the
//! one fact only the window's thread may read (the window state, which reads the windows) is
//! read before the worker starts ([`HeldState`]).

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::doctor::Scope;
use gremlin_os_win::diagnostics::{
    self, DiagError, DiagSource, Folder, Item, PrivacyCache, ProfileFacts, SHOT_ESTIMATE_BYTES,
};
use gremlin_os_win::event_extract::EventEntry;
use gremlin_os_win::privacy_check;
use serde_json::Value;

use super::{ProgramFacts, RustDiagnosticsBackend};
use crate::diagnostics_window::preview::Preview;
use crate::diagnostics_window::tree::{Listing, TreeFile, TreePart};
use crate::diagnostics_window::{CheckProgress, Selection};

/// The part whose files are pictures taken only when the zip is written.
pub(super) const SHOTS: &str = "screenshots";
/// The one row the screenshots part shows until then: its size is a guess.
pub(super) const SHOTS_ROW: &str = "every open window";

/// The program's facts with the window state already read (on the window's thread); every
/// other read goes to the program as it is asked, except the window pictures, which are never
/// taken for the list (the trait's default: none; the screenshots part is one estimated row).
pub(super) struct HeldState {
    source: Arc<dyn ProgramFacts>,
    window_state: Result<String, DiagError>,
}

impl HeldState {
    /// Reads the window state now: call on the window's thread.
    pub(super) fn read(source: Arc<dyn ProgramFacts>) -> HeldState {
        let window_state = source.window_state();
        HeldState {
            source,
            window_state,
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
    fn window_count(&self) -> usize {
        self.source.window_count()
    }
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        self.source.windows_errors(scrub)
    }
}

/// Every part's files, with the Suggested selection (01 S251); empty when the plan can't be made
/// (the save then says why). The window pictures are not taken: their part is one row,
/// [`SHOTS_ROW`], of [`SHOT_ESTIMATE_BYTES`] for each open window.
pub(super) fn listing(backend: &RustDiagnosticsBackend) -> Listing {
    let every: Vec<String> = diagnostics::PARTS
        .iter()
        .map(|p| p.id.to_owned())
        .filter(|id| id != SHOTS)
        .collect();
    let Ok(plan) = backend.zip_plan(&every) else {
        return Listing::default();
    };
    let found = diagnostics::files_by_part(&plan);
    let suggested = diagnostics::suggested(&found, (backend.last_run_clean)());
    let mut parts: Vec<TreePart> = found
        .iter()
        .map(|part| TreePart {
            id: part.id.to_string(),
            label: part.label.to_string(),
            fixed: part.fixed,
            open: false,
            files: part
                .files
                .iter()
                .map(|row| TreeFile {
                    name: row.name.to_string(),
                    kind: row.kind.to_string(),
                    modified: row.modified.to_string(),
                    bytes: row.bytes,
                    packed: diagnostics::zip_estimate(std::slice::from_ref(row)),
                    older: row.older,
                    estimated: false,
                    selected: false,
                })
                .collect(),
        })
        .collect();
    let mut suggested: Vec<(String, String)> = suggested
        .into_iter()
        .map(|(part, file)| (part.to_string(), file.to_string()))
        .collect();
    if let Some(shots) = parts.iter_mut().find(|p| p.id == SHOTS) {
        if shots.files.is_empty() {
            let bytes = backend.source.window_count() as u64 * SHOT_ESTIMATE_BYTES;
            shots.files.push(TreeFile {
                name: SHOTS_ROW.to_owned(),
                kind: "Picture".to_owned(),
                modified: String::new(),
                bytes,
                // Pictures don't shrink in a zip.
                packed: bytes,
                older: false,
                estimated: true,
                selected: false,
            });
            // Suggested takes the window screenshots (01 S251, T19).
            suggested.push((SHOTS.to_owned(), SHOTS_ROW.to_owned()));
        }
    }
    Listing { parts, suggested }
}

/// The selection as the zip owner takes it: the parts to collect, and the files to keep of them.
/// The screenshots row stands for pictures not yet taken, so it names no file: a collected part
/// none of whose files are named goes in whole.
pub(super) fn zip_selection(selected: &[(String, String)]) -> (Vec<String>, Vec<(String, String)>) {
    let selection = Selection {
        files: selected.to_vec(),
        description: String::new(),
    };
    let files = selected
        .iter()
        .filter(|(part, name)| !(part == SHOTS && name == SHOTS_ROW))
        .cloned()
        .collect();
    (selection.part_ids(), files)
}

/// The privacy check of the selected files (the pictures are not text and are not taken), with
/// its progress; an empty report when the plan can't be made.
pub(super) fn check(
    backend: &RustDiagnosticsBackend,
    selected: &[(String, String)],
    progress: CheckProgress<'_>,
) -> Preview {
    let (parts, files) = zip_selection(selected);
    let reading: Vec<String> = parts.into_iter().filter(|id| id != SHOTS).collect();
    let Ok(mut plan) = backend.zip_plan(&reading) else {
        return Preview::default();
    };
    plan.only_files = Some(files);
    let Ok(texts) = diagnostics::entries(&plan, diagnostics::MAX_LOG_BYTES) else {
        return Preview::default();
    };
    let mut cache = backend
        .privacy
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let cache = cache.get_or_insert_with(|| {
        PrivacyCache::new(
            plan.names.clone(),
            plan.computer.clone(),
            privacy_check::allowed_folders(),
        )
    });
    Preview::new(&cache.check(&texts, progress))
}
