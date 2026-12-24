// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's save (01 S212, S213, S240, S254). The window's thread takes only
//! [`SaveOrder`]: the selection, and the window state read there (the one fact only that thread
//! may read). The save worker gathers every selected part from it ([`SaveOrder::gather`]: the
//! device exports, History, the module files, the Windows Event Log, the open profile, the window
//! pictures through their bounded hop, the chosen files found by their time, a trace-first save's
//! trace, then Running now), so the window only shows progress and stays responsive. Then the
//! zip's texts are read once, checked and written as checked
//! ([`gremlin_os_win::diagnostics::save_checked_files`]); the save goes ahead whatever the check finds.

use std::path::Path;

use gremlin_os_win::diagnostics::{self, CheckContext, Plan as ZipPlan};
use gremlin_os_win::privacy_check;

use super::{preview, RustDiagnosticsBackend};
use crate::diagnostics_window::preview::Preview;
use crate::diagnostics_window::{BundleSaved, CheckProgress, Plan, Saved, Selection};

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

/// What the window's thread takes for `support.bundle` (01 S240, 13 S93): the same as for the
/// dialog's save, a backend whose window state was read there and the choice of the open
/// profile. The control thread gathers the rest ([`BundleOrder::gather`]).
pub(super) struct BundleOrder {
    backend: RustDiagnosticsBackend,
    include_profile: bool,
}

impl BundleOrder {
    /// On the window's thread: the window state is read now; no file is.
    pub(super) fn take(backend: &RustDiagnosticsBackend, include_profile: bool) -> BundleOrder {
        BundleOrder {
            backend: backend.held(false),
            include_profile,
        }
    }

    /// Off the window's thread: the plan for the default parts (and the open profile), every part
    /// read now, then Running now (01 S254). `Err` when the plan can't be made.
    pub(super) fn gather(&self) -> Result<ZipPlan, String> {
        let mut ticked: Vec<String> = diagnostics::default_ticked()
            .into_iter()
            .map(str::to_owned)
            .collect();
        if self.include_profile {
            ticked.push("profile".to_owned());
        }
        let mut plan = self.backend.zip_plan(&ticked)?;
        plan.read_running_now(self.backend.source.as_ref());
        Ok(plan)
    }
}

/// The zip of `plan` read once, checked and written as checked (01 S240), for both the dialog's
/// save and `support.bundle`'s. `None` when the clock can't be read.
fn checked(
    backend: &RustDiagnosticsBackend,
    plan: &ZipPlan,
    dest: &str,
    progress: CheckProgress<'_>,
) -> Option<diagnostics::CheckedSave> {
    let stamp = backend.now()?;
    // trace.log is written on the tracer's own thread: every line queued before the save is on
    // disk before the zip reads it (a bounded wait, on the save worker or the control thread).
    gremlin_core::trace::global().file_sync();
    let allowed = privacy_check::allowed_folders();
    let context = CheckContext {
        names: &plan.names,
        computer: &plan.computer,
        allowed: &allowed,
    };
    Some(diagnostics::save_checked_files(
        plan,
        &backend.privacy,
        &context,
        progress,
        Path::new(dest),
        &stamp,
        &mut |line| log::warn!("{line}"),
    ))
}

/// `support.bundle`'s save of a plan (01 S240, 13 S93): the same checked save as the dialog's,
/// answered as the counts and places of the zip it wrote and the entries it holds.
pub(super) fn save_bundle(
    backend: &RustDiagnosticsBackend,
    plan: &ZipPlan,
    dest: &str,
) -> Option<BundleSaved> {
    let saved = checked(backend, plan, dest, &|_, _, _| {})?;
    Some(BundleSaved {
        ok: saved.ok,
        message: saved.message,
        files: saved.files,
        privacy: saved
            .report
            .map_or(serde_json::Value::Null, |report| report.to_json()),
    })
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
        Err(why) => {
            log::error!("Diagnostics: collect failed");
            log::warn!("Diagnostics: the plan couldn't be made: {why}");
            return None;
        }
    };
    let saved = checked(backend, &plan, dest, progress)?;
    let (ok, message, report) = (saved.ok, saved.message, saved.report);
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
