// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics (01 S132), Rust backend (J2-W5): [`RustDiagnosticsBackend`] is
//! [`DiagnosticsBackend`] over the zip owner (`gremlin_os_win::diagnostics`: what a zip holds,
//! writing it, the failure texts). Python: `rust_install._DiagnosticsBackend`, which called
//! `gremlin.diagnostics` (`collect`, `save`, `failure_text`, `desktop_folder`, `default_name`).
//!
//! What stays a port: the running program's facts (`DiagSource`: logs folder, settings file,
//! devices, versions, the open profile, window state, recent events, the trace's state) and
//! this PC's user names and Desktop folder (`DiagHost`), because their owners are the app's.
//!
//! Differences from Python: a failed collect is logged as the plain message
//! "Diagnostics: collect failed" (no Python traceback, accepted by the user 2026-12-12).

use std::path::Path;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::config::normalise_path;
use gremlin_os_win::diagnostics::{self, DiagSource, Plan as ZipPlan};
use gremlin_os_win::process_paths::{self, LocalTime};

use crate::backends::scripts::to_local_path;
use crate::diagnostics_window::{DiagnosticsBackend, Plan};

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

/// Save Diagnostics over the zip owner.
pub struct RustDiagnosticsBackend {
    source: Arc<dyn ProgramFacts>,
    host: Arc<dyn DiagHost>,
    clock: Arc<dyn Clock>,
    /// The local zone's offset at a Unix time (the real zone; a test names its own).
    offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>,
}

impl RustDiagnosticsBackend {
    pub fn new(
        source: Arc<dyn ProgramFacts>,
        host: Arc<dyn DiagHost>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            source,
            host,
            clock,
            offset: Arc::new(process_paths::local_offset),
        }
    }

    /// The same backend reading the local zone from `offset` (tests).
    pub fn with_offset(mut self, offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>) -> Self {
        self.offset = offset;
        self
    }

    /// `datetime.fromtimestamp(clock.now())`: the program clock's time as a local time
    /// (microseconds rounded to the nearest, halves to even, as Python does).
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

    fn collect(&self, include_profile: bool) -> Option<Plan> {
        let names = diagnostics::user_names(&self.host.username(), &self.host.userprofile());
        let collected = self
            .now()
            .ok_or_else(|| "the time cannot be shown".to_owned())
            .and_then(|now| {
                diagnostics::collect(include_profile, self.source.as_ref(), names, &now)
            });
        match collected {
            Ok(plan) => Some(Box::new(plan)),
            Err(_) => {
                // Python: `syslog.exception("Diagnostics: collect failed")`.
                log::error!("Diagnostics: collect failed");
                None
            }
        }
    }

    fn failure_text(&self, dest: &str) -> String {
        diagnostics::failure_text(Path::new(dest), None)
    }

    fn save(&self, plan: Plan, dest: &str) -> Option<(bool, String)> {
        let plan = plan.downcast::<ZipPlan>().ok()?;
        let stamp = self.now()?;
        Some(diagnostics::save(
            &plan,
            Path::new(dest),
            &stamp,
            &mut |line| log::warn!("{line}"),
        ))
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
        // Python: `syslog.exception("Diagnostics: could not start")` for a `RuntimeError`.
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
