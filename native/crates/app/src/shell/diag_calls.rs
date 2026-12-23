// SPDX-License-Identifier: GPL-3.0-only

//! The control API's diagnostics calls (control API batch 2, `claude/plans/2026-12-19-control-api`
//! CONTRACT-2, study2-diag; spec page 13): `trace.read`, `trace.set`, `trace.controls`,
//! `perf.response`, `perf.latency`, `threads.list`, `program.ping`, `support.bundle`,
//! `updates.status`, `whatsnew.list` and `whatsnew.get`.
//!
//! Every call reads or changes through the owner that already has the job (the tracer, the
//! thread list, the input thread's and the window thread's beats, Save Diagnostics' backend,
//! the update state, the shipped release notes); this file only shapes the JSON. The owners that
//! are not plain data sit behind small ports ([`HealthPort`], [`UpdatesPort`]) so the tests use
//! fakes.
//!
//! Safety classes: all reads are plain. `trace.set` changes the saved Trace tab selections and
//! numbers only, writes no History entry (13a) and never switches tracing on or off
//! (`trace.on` / `trace.off` stay the owners of that). `perf.latency` presses a made-up input
//! several times, so outside test mode it needs `confirm: true`. `support.bundle` writes one zip
//! into `<data folder>/diagnostics`, never over an existing file, with no profile unless
//! `include_profile` and `confirm: true` (10a). `updates.status` never checks, downloads or
//! installs. `trace.set` and `trace.controls` run on the main thread (the selection hooks reach Qt).

mod bundle;
mod latency;
mod ports;
mod register;
mod threads;
mod trace_controls;
mod trace_read;
mod updates;
mod whatsnew;

use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;
use crate::watchdog::Watchdog;
use gremlin_core::control::{CallError, Code};
use gremlin_core::threads::Registry;
use gremlin_core::trace::{self, Tracer};
use gremlin_ui::backends::trace::TraceTargets;
use gremlin_ui::diagnostics_window::DiagnosticsBackend;
use gremlin_ui::whats_new;
use ports::{HealthPort, ProgramHealth, ProgramUpdates, UpdatesPort};
pub(crate) use register::register;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// `trace.read`'s default and largest page.
const READ_DEFAULT: usize = 500;
/// The same as the Trace tab's ring.
const READ_MAX: usize = trace::MAX_LINES;
/// How long `program.ping` waits for the main thread when it is not told.
const PING_DEFAULT_S: f64 = 2.0;
/// How many Window-event lines `program.ping` shows.
const STALL_LINES: usize = 20;
/// `perf.latency`: rounds by default, at most, and how long one round waits for an output.
const ROUNDS_DEFAULT: u64 = 5;
const ROUNDS_MAX: u64 = 20;
const ROUND_LIMIT: Duration = Duration::from_millis(500);
/// How long the input thread gets to finish what a simulated input started.
const SETTLE_LIMIT: Duration = Duration::from_secs(2);
/// `whatsnew.list`'s default and largest page.
const NOTES_DEFAULT: usize = 20;
const NOTES_MAX: usize = 200;

/// The trace points `trace.read` can filter on (its help lists them): today's rows, then the
/// seven rows of 01 S225.
const POINTS: [&str; 20] = [
    trace::RAW,
    trace::WIRING,
    trace::OUTPUT,
    trace::BLOCKED,
    trace::EVENT,
    trace::HIDHIDE,
    trace::SCREEN_SAVER,
    trace::OSC,
    trace::WINDOW,
    trace::TIMING,
    trace::RESPONSE,
    trace::OUT_OF_STEP,
    trace::MEMORY,
    trace::API,
    trace::FRAMES,
    trace::PATH,
    trace::USER,
    trace::SYSTEM,
    trace::PLUGIN,
    trace::FILE,
];

/// The Save Diagnostics backend, looked up when a call runs (the program installs it at start).
pub(crate) type BundleSource = Arc<dyn Fn() -> Option<Arc<dyn DiagnosticsBackend>> + Send + Sync>;

/// What the calls read from the program. A part that is `None` answers `not_ready`.
pub(crate) struct Parts {
    pub tracer: Tracer,
    pub targets: Option<Arc<dyn TraceTargets>>,
    pub health: Option<Arc<dyn HealthPort>>,
    pub engine: Option<Arc<Engine>>,
    pub threads: &'static Registry,
    pub bundle: BundleSource,
    pub updates: Arc<dyn UpdatesPort>,
    /// The shipped `release-notes` folder.
    pub notes_dir: PathBuf,
    /// The running version.
    pub version: String,
    /// The versions the "Updated" banner covered at start-up (`None`: not decided yet).
    pub banner: Arc<dyn Fn() -> Option<Vec<String>> + Send + Sync>,
    /// The program's data folder (`support.bundle` writes in its `diagnostics` folder).
    pub data_dir: PathBuf,
    /// The user's home (the test home in test mode): test mode writes only below it.
    pub home: PathBuf,
    pub test_mode: bool,
}

impl Parts {
    /// The program's pieces.
    #[allow(
        clippy::too_many_arguments,
        reason = "the program's own pieces, each from a different owner"
    )]
    pub(crate) fn program(
        engine: Arc<Engine>,
        devices: Option<Arc<DeviceList>>,
        watchdog: Option<Arc<Watchdog>>,
        root: &Path,
        version: &str,
        data_dir: PathBuf,
        home: PathBuf,
        test_mode: bool,
    ) -> Self {
        let targets = devices.map(|devices| {
            Arc::new(crate::trace_targets::ProgramTraceTargets::new(
                devices,
                &engine,
                trace::global().clone(),
            )) as Arc<dyn TraceTargets>
        });
        Self {
            tracer: trace::global().clone(),
            targets,
            health: Some(Arc::new(ProgramHealth {
                engine: Arc::clone(&engine),
                watchdog,
            })),
            engine: Some(engine),
            threads: gremlin_core::threads::global(),
            bundle: Arc::new(gremlin_ui::diagnostics_model::installed_backend),
            updates: Arc::new(ProgramUpdates),
            notes_dir: root.join("release-notes"),
            version: version.to_owned(),
            banner: Arc::new(whats_new::banner_snapshot),
            data_dir,
            home,
            test_mode,
        }
    }
}

fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn not_ready(what: &str) -> CallError {
    CallError::new(
        format!("{what} isn't ready yet. Wait a moment, then try again."),
        Code::NotReady,
    )
}

fn flag(args: &Map<String, Value>, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool) == Some(true)
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
