// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's save (01 S212, S213, S240, S254). The window's thread takes only
//! [`SaveOrder`]: the selection, and the window state read there (the one fact only that thread
//! may read). The save worker gathers every selected part from it ([`SaveOrder::gather`]: the
//! device exports, History, the module files, the Windows Event Log, the open profile, the window
//! pictures through their bounded hop, the chosen files found by their time, a trace-first save's
//! trace, then Running now), so the window only shows progress and stays responsive. Then the
//! zip's texts are read once, checked and written as checked
//! ([`gremlin_os_win::diagnostics::save_checked`]); the save goes ahead whatever the check finds.

use std::path::Path;

use gremlin_os_win::diagnostics::{self, CheckContext, Plan as ZipPlan};
use gremlin_os_win::privacy_check;

use super::{preview, RustDiagnosticsBackend};
use crate::diagnostics_window::preview::Preview;
use crate::diagnostics_window::{CheckProgress, Plan, Saved, Selection};

/// What the window's thread takes for a save of the selected files: the selection, and a backend
/// whose window state was read there ([`RustDiagnosticsBackend::held`]). Nothing else is read
/// until the save worker gathers the plan.
pub(super) struct SaveOrder {
    backend: RustDiagnosticsBackend,
    selection: Selection,
}

impl SaveOrder {
    /// On the window's thread: the window state is read now; nothing else is.
    pub(super) fn take(backend: &RustDiagnosticsBackend, selection: &Selection) -> SaveOrder {
        SaveOrder {
            backend: backend.held(true),
            selection: selection.clone(),
        }
    }

    /// On the save worker: the plan for the selected files and the description, every part read
    /// now; the chosen files found by their time as well as their name (a copy a rotation renamed
    /// since the list, 01 S251); after a trace-first countdown, the trace it recorded (01 S213);
    /// then Running now (01 S254; its reads can wait: HidHide, a stack sample of every thread,
    /// OSC). `Err` when the plan can't be made (the clock can't be read).
    pub(super) fn gather(&self) -> Result<ZipPlan, String> {
        let (parts, files) = preview::zip_selection(&self.selection.files);
        let mut plan = self.backend.zip_plan(&parts)?;
        plan.only_files = Some(files);
        plan.description = self.selection.description.clone();
        plan.follow_renamed(&self.selection.listed_at);
        if let Some(since) = self.selection.trace_since {
            plan.take_trace_since(since);
        }
        plan.read_running_now(self.backend.source.as_ref());
        Ok(plan)
    }
}

/// The dialog's save of a [`SaveOrder`], on the save worker: the plan is gathered, then `read` is
/// told (a trace-first save puts tracing back then, after Running now is read); each text of the
/// zip is read once, checked through the program's cache (telling `progress`; a file whose kept
/// result was made from the same text is not checked again) and written as checked. `None` for
/// an order this backend didn't make, or a plan that couldn't be gathered (logged as
/// "Diagnostics: collect failed"); `read` is told either way, so a countdown always ends.
pub(super) fn save(
    backend: &RustDiagnosticsBackend,
    order: Plan,
    dest: &str,
    read: Box<dyn FnOnce() + Send>,
    progress: CheckProgress<'_>,
) -> Option<Saved> {
    let gathered = order
        .downcast::<SaveOrder>()
        .ok()
        .map(|order| order.gather());
    read();
    let plan = match gathered? {
        Ok(plan) => plan,
        Err(_) => {
            log::error!("Diagnostics: collect failed");
            return None;
        }
    };
    let stamp = backend.now()?;
    let allowed = privacy_check::allowed_folders();
    let context = CheckContext {
        names: &plan.names,
        computer: &plan.computer,
        allowed: &allowed,
    };
    let (ok, message, report) = diagnostics::save_checked(
        &plan,
        &backend.privacy,
        &context,
        progress,
        Path::new(dest),
        &stamp,
        &mut |line| log::warn!("{line}"),
    );
    let check = match report {
        Ok(report) => Preview::new(&report),
        Err(failure) => Preview::failed(&format!(
            "the logs folder couldn't be read ({})",
            failure.reason
        )),
    };
    Some(Saved {
        ok,
        message,
        check: Some(check),
    })
}
