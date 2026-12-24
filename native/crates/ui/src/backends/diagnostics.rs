// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics (01 S132), Rust backend: [`RustDiagnosticsBackend`] is
//! [`DiagnosticsBackend`] over the zip owner (`gremlin_os_win::diagnostics`: what a zip holds,
//! each part's files and the Suggested selection, the privacy check, writing it, the failure
//! texts), with the desktop folder, the default name and Show Zip File (01 S251-S253). The
//! dialog's save gathers every part on its worker ([`save`]; 01 S212).
//!
//! What stays a port: the running program's facts (`DiagSource`: logs folder, settings file,
//! devices, versions, the open profile, window state, recent events, the trace's state) and
//! this PC's user names and Desktop folder (`DiagHost`), because their owners are the app's.
//!
//! Failure logging: a failed collect is logged as the plain message
//! "Diagnostics: collect failed" (no traceback, accepted by the user 2026-12-12), then its
//! reason as a warning ("Diagnostics: the plan couldn't be made: <why>").

use std::path::Path;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::config::normalise_path;
use gremlin_os_win::diagnostics::{self, DiagSource, Plan as ZipPlan, PrivacyCache, RowSwitch};
use gremlin_os_win::process_paths::{self, LocalTime};

use gremlin_core::trace::{self as core_trace, Tracer};

use crate::backends::scripts::to_local_path;
use crate::backends::trace::TraceTargets;
use crate::diagnostics_window::choice::TraceControl;
use crate::diagnostics_window::tree::PartInfo;
use crate::diagnostics_window::{
    BundleSaved, CheckJob, CheckProgress, DiagnosticsBackend, Held, ListJob, Plan, Saved, Selection,
};

mod preview;
mod save;
mod show_file;

/// What `collect` asks the running program, which can be read from any thread.
pub trait ProgramFacts: DiagSource + Send + Sync {}
impl<T: DiagSource + Send + Sync> ProgramFacts for T {}

/// This PC: the user's names and Desktop (`os.environ`, Qt's `DesktopLocation`).
pub trait DiagHost: Send + Sync {
    /// `os.environ.get("USERNAME", "")`.
    fn username(&self) -> String;
    /// `os.environ.get("USERPROFILE", "")`.
    fn userprofile(&self) -> String;
    /// `QStandardPaths.writableLocation(DesktopLocation)`; empty when Qt knows none.
    fn desktop_location(&self) -> String;
    /// `Path.home()`, the fallback when `USERPROFILE` is empty.
    fn home(&self) -> String;
}

/// The real PC: the environment, with Qt's Desktop folder given by the app.
pub struct SystemHost {
    desktop: Arc<dyn Fn() -> String + Send + Sync>,
}

impl SystemHost {
    pub fn new(desktop: Arc<dyn Fn() -> String + Send + Sync>) -> Self {
        Self { desktop }
    }
}

impl DiagHost for SystemHost {
    fn username(&self) -> String {
        std::env::var("USERNAME").unwrap_or_default()
    }
    fn userprofile(&self) -> String {
        std::env::var("USERPROFILE").unwrap_or_default()
    }
    fn desktop_location(&self) -> String {
        (self.desktop)()
    }
    fn home(&self) -> String {
        std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_default()
    }
}

/// The dialog's trace-first countdown over the program's tracer and the Trace tab's device
/// list (01 S213): the same ticks the Trace tab shows.
pub struct TracerControl {
    tracer: Tracer,
    targets: Arc<dyn TraceTargets>,
}

impl TracerControl {
    pub fn new(tracer: Tracer, targets: Arc<dyn TraceTargets>) -> Self {
        Self { tracer, targets }
    }
}

impl TraceControl for TracerControl {
    fn enabled(&self) -> bool {
        self.tracer.enabled()
    }
    fn set_enabled(&self, on: bool) {
        self.tracer.set_enabled(on);
    }
    /// The ticked sticks that are plugged in: an unplugged stick keeps its ticks on the Trace
    /// tab but traces nothing, so a countdown whose only ticked stick is unplugged still traces
    /// every plugged-in one (01 S213, S146 (3)).
    fn ticked_devices(&self) -> Vec<String> {
        let plugged: Vec<_> = self
            .all_devices()
            .iter()
            .filter_map(|uid| core_trace::parse_uuid(uid))
            .collect();
        self.tracer
            .ticked_devices()
            .into_iter()
            .filter(|key| plugged.contains(key))
            .map(core_trace::uuid_text)
            .collect()
    }
    /// The plugged-in sticks only: the Trace tab's list also holds unplugged sticks that keep
    /// trace settings (01 S146 (3)), and the countdown must not select those (S213).
    fn all_devices(&self) -> Vec<String> {
        self.targets
            .connected_devices()
            .into_iter()
            .filter(|d| d.connected)
            .map(|d| d.uid)
            .collect()
    }
    fn tick_device(&self, id: &str, on: bool) {
        if let Some(key) = core_trace::parse_uuid(id) {
            self.tracer.set_device_all(key, on);
        }
    }
}

/// The countdown's rows (01 S213, T16) through the one tracer, by their saved keys.
impl RowSwitch for TracerControl {
    fn row_on(&self, key: &str) -> bool {
        core_trace::Row::from_key(key).is_some_and(|row| self.tracer.row_ticked(row))
    }
    fn set_row(&self, key: &str, on: bool) {
        if let Some(row) = core_trace::Row::from_key(key) {
            self.tracer.set_row(row, on);
        }
    }
}

/// The plan, or `None` with the log line "Diagnostics: collect failed" and then the reason, as
/// the dialog's save logs them (`save::save`).
fn plan_or_log<T: std::any::Any + Send>(plan: Result<T, String>) -> Option<Plan> {
    match plan {
        Ok(plan) => Some(Box::new(plan)),
        Err(why) => {
            log::error!("Diagnostics: collect failed");
            log::warn!("Diagnostics: the plan couldn't be made: {why}");
            None
        }
    }
}

/// Save Diagnostics over the zip owner.
#[derive(Clone)]
pub struct RustDiagnosticsBackend {
    source: Arc<dyn ProgramFacts>,
    trace: Arc<dyn TraceControl>,
    host: Arc<dyn DiagHost>,
    clock: Arc<dyn Clock>,
    /// The local zone's offset at a Unix time (the real zone; a test names its own).
    offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>,
    /// The last run ended cleanly (01 S233): Suggested leaves the older log copies out.
    last_run_clean: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Each file's privacy check result, kept while the program runs (01 S252).
    privacy: Arc<PrivacyCache>,
}

impl RustDiagnosticsBackend {
    pub fn new(
        source: Arc<dyn ProgramFacts>,
        host: Arc<dyn DiagHost>,
        clock: Arc<dyn Clock>,
        trace: Arc<dyn TraceControl>,
    ) -> Self {
        Self {
            source,
            trace,
            host,
            clock,
            offset: Arc::new(process_paths::local_offset),
            last_run_clean: Arc::new(|| true),
            privacy: Arc::new(PrivacyCache::new()),
        }
    }

    /// The same backend asking `clean` whether the last run ended cleanly (01 S233; the app's
    /// previous-run record).
    pub fn with_last_run(mut self, clean: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        self.last_run_clean = clean;
        self
    }

    /// The same backend reading the local zone from `offset` (tests).
    pub fn with_offset(mut self, offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>) -> Self {
        self.offset = offset;
        self
    }

    /// `datetime.fromtimestamp(clock.now())`: the program clock's time as a local time
    /// (microseconds rounded to the nearest, halves to even).
    fn now(&self) -> Option<LocalTime> {
        let since = self
            .clock
            .now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .ok()?;
        let nanos = since.subsec_nanos();
        let (mut secs, mut micro) = (since.as_secs() as i64, nanos / 1000);
        let rest = nanos % 1000;
        if rest > 500 || (rest == 500 && micro % 2 == 1) {
            micro += 1;
        }
        if micro == 1_000_000 {
            micro = 0;
            secs += 1;
        }
        process_paths::unix_to_local(secs, micro, &*self.offset)
    }

    /// The zip's plan for the ticked parts: the user's names and folder from this PC, the time
    /// from the program clock.
    fn zip_plan(&self, ticked: &[String]) -> Result<ZipPlan, String> {
        let ids: Vec<&str> = ticked.iter().map(String::as_str).collect();
        let userprofile = self.host.userprofile();
        let names = diagnostics::user_names(&self.host.username(), &userprofile);
        self.now()
            .ok_or_else(|| "the time cannot be shown".to_owned())
            .and_then(|now| diagnostics::collect_parts(&ids, self.source.as_ref(), names, &now))
            .map(|mut plan| {
                plan.folders.extend(diagnostics::user_folders(&userprofile));
                plan
            })
    }

    /// This backend with the window state read now (call on the window's thread), for a job
    /// that runs off it; `pictures`: a save, which takes the window pictures (the list and its
    /// checks never do).
    fn held(&self, pictures: bool) -> RustDiagnosticsBackend {
        let mut backend = self.clone();
        backend.source = Arc::new(preview::HeldState::read(Arc::clone(&self.source), pictures));
        backend
    }

    /// `diagnostics.desktop_folder()`: Qt's Desktop, else `<USERPROFILE or home>\Desktop`.
    fn desktop(&self) -> String {
        let found = self.host.desktop_location();
        if !found.is_empty() {
            return normalise_path(&found);
        }
        let base = match self.host.userprofile() {
            profile if !profile.is_empty() => profile,
            _ => self.host.home(),
        };
        normalise_path(&format!("{base}\\Desktop"))
    }
}

impl DiagnosticsBackend for RustDiagnosticsBackend {
    fn to_local_path(&self, url: &str) -> String {
        to_local_path(url)
    }

    /// On the window's thread: the window state only (like [`Self::collect_parts`]).
    fn collect(&self, include_profile: bool) -> Option<Plan> {
        Some(Box::new(save::BundleOrder::take(self, include_profile)))
    }

    /// Off the window's thread: every default part and Running now.
    fn gather_bundle(&self, order: Plan) -> Option<Plan> {
        let order = order.downcast::<save::BundleOrder>().ok()?;
        plan_or_log(order.gather())
    }

    fn parts(&self) -> Vec<PartInfo> {
        let report = PartInfo {
            id: diagnostics::REPORT_ID.to_owned(),
            label: diagnostics::REPORT_LABEL.to_owned(),
            fixed: true,
        };
        std::iter::once(report)
            .chain(diagnostics::PARTS.iter().map(|p| PartInfo {
                id: p.id.to_owned(),
                label: p.label.to_owned(),
                fixed: false,
            }))
            .collect()
    }

    /// On the window's thread: the selection and the window state only (01 S212); the save
    /// worker gathers every part ([`Self::save_selected`], [`save::SaveOrder::gather`]).
    fn collect_parts(&self, selection: &Selection) -> Option<Plan> {
        Some(Box::new(save::SaveOrder::take(self, selection)))
    }

    fn list(&self) -> ListJob {
        let backend = self.held(false);
        Box::new(move || preview::listing(&backend))
    }

    fn list_first(&self) -> ListJob {
        let backend = self.held(false);
        Box::new(move || preview::listing_first(&backend))
    }

    fn check(&self, selection: &Selection, held: &Held) -> CheckJob {
        let backend = self.held(false);
        let (selection, held) = (selection.clone(), held.clone());
        Box::new(move |progress| preview::check(&backend, &selection, &held, progress))
    }

    fn show_file(&self, path: &str) {
        show_file::show(path);
    }

    fn trace(&self) -> Arc<dyn TraceControl> {
        Arc::clone(&self.trace)
    }

    fn failure_text(&self, dest: &str) -> String {
        diagnostics::failure_text(Path::new(dest), None)
    }

    /// support.bundle's save: the zip's texts are read once, checked and written as checked.
    fn save_bundle(&self, plan: Plan, dest: &str) -> Option<BundleSaved> {
        let plan = plan.downcast::<ZipPlan>().ok()?;
        save::save_bundle(self, &plan, dest)
    }

    /// On the save worker: every part is gathered (Running now last), then `read` is told; each
    /// text of the zip is read once, checked through the program's cache and written as checked;
    /// the save goes ahead whatever the check finds (01 S212, S213, S240, S254).
    fn save_selected(
        &self,
        plan: Plan,
        dest: &str,
        read: Box<dyn FnOnce() + Send>,
        progress: CheckProgress<'_>,
    ) -> Option<Saved> {
        save::save(self, plan, dest, read, progress)
    }

    fn desktop_folder(&self) -> String {
        self.desktop()
    }

    fn default_file(&self) -> String {
        let name = self
            .now()
            .map(|now| diagnostics::default_name(&now))
            .unwrap_or_default();
        normalise_path(&format!("{}\\{name}", self.desktop()))
    }

    fn log_start_failed(&self, error: &str) {
        // The log line `Diagnostics: could not start` when the worker can't start.
        let _ = error;
        log::error!("Diagnostics: could not start");
    }
}

/// The program's wiring: Save Diagnostics uses this backend from now on.
#[cfg(feature = "qt_base")]
pub fn install(backend: Arc<RustDiagnosticsBackend>) {
    crate::diagnostics_model::set_backend(backend);
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod preview_tests;

#[cfg(test)]
mod bundle_log_tests;
