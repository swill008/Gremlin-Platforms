// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's file list and privacy check (01 S240) over the zip owner: the
//! plan of the ticked parts is made as for Save (the same names, folders and scrub), without
//! photographing the windows, and [`gremlin_os_win::diagnostics::file_list`] and
//! [`gremlin_os_win::privacy_check::check`] read its texts. It runs on a worker; the one fact
//! only the window's thread may read (the window state, which reads the windows) is read before
//! the worker starts ([`HeldState`]).

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::doctor::Scope;
use gremlin_os_win::diagnostics::{self, DiagError, DiagSource, Folder, Item, ProfileFacts};
use gremlin_os_win::event_extract::EventEntry;
use gremlin_os_win::privacy_check;
use serde_json::Value;

use super::{ProgramFacts, RustDiagnosticsBackend};
use crate::diagnostics_window::preview::Preview;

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

/// The files a zip of the ticked parts would hold and the privacy check over them; empty when
/// the plan can't be made (the save then says why).
pub(super) fn preview(backend: &RustDiagnosticsBackend, ticked: &[String]) -> Preview {
    let reading: Vec<String> = ticked
        .iter()
        .filter(|id| *id != "screenshots")
        .cloned()
        .collect();
    let Ok(plan) = backend.zip_plan(&reading) else {
        return Preview::default();
    };
    let Ok(texts) = diagnostics::entries(&plan, diagnostics::MAX_LOG_BYTES) else {
        return Preview::default();
    };
    let shots = ticked
        .iter()
        .any(|id| id == "screenshots")
        .then(|| backend.source.window_count());
    let report = privacy_check::check(
        &texts,
        &plan.names,
        &plan.computer,
        &privacy_check::allowed_folders(),
    );
    Preview::new(diagnostics::file_list(&plan, &texts, shots), &report)
}
