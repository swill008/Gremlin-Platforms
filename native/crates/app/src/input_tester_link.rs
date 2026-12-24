// SPDX-License-Identifier: GPL-3.0-only

//! The program's host of the Input Tester link (`gremlin_os_win::input_tester_link`): where the
//! tester exe is (beside the program, as the installed program finds it), the user and data
//! folders, the local time from the program clock, and the real launcher that starts the tester
//! and raises its window (it refuses under any test run). The three calls into other owners are
//! ports the program's assembly passes ([`HostPorts`]); the facts `expected.json` is built from
//! are a `Sources` the program's assembly builds over the HidHide setup, the device list, the
//! profile's targets and the Xbox pads.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gremlin_core::clock::Clock;
use gremlin_os_win::input_tester_link::real::RealLauncher;
use gremlin_os_win::input_tester_link::{Child, Host, Launcher, Sources, TesterLink, TESTER_EXE};
use gremlin_os_win::process_paths::{local_offset, unix_to_local, LocalTime};
use serde_json::Value;

/// The trace line's call (`hidhide_watch.tester_result`).
type ResultTraced = Box<dyn Fn(Option<&Value>) + Send + Sync>;

/// What the host asks of other owners.
pub(crate) struct HostPorts {
    /// `input_tester_link._setup_fingerprint`: the saved HidHide setup as text, "" when it
    /// can't be read.
    pub setup_fingerprint: Box<dyn Fn() -> String + Send + Sync>,
    /// Hooks (`true`) or unhooks the device change signal onto `TesterLink::device_changed`.
    pub device_change: Box<dyn Fn(bool) -> Result<(), String> + Send + Sync>,
    /// `hidhide_watch.tester_result`: the HidHide trace line for a new result.
    pub result_traced: ResultTraced,
}

/// The link's [`Host`] in the program.
pub(crate) struct AppHost {
    exe: PathBuf,
    user: PathBuf,
    data: PathBuf,
    clock: Arc<dyn Clock>,
    ports: HostPorts,
}

impl AppHost {
    /// `program_dir`: the folder the program runs from (the tester exe is beside it); `user`:
    /// the user folder, passed to the tester as `--gremlin-dir`; `data`: the data folder, whose
    /// `tester\` the program and the tester share, passed as `--tester-root`.
    pub(crate) fn new(
        program_dir: &Path,
        user: &Path,
        data: &Path,
        clock: Arc<dyn Clock>,
        ports: HostPorts,
    ) -> Self {
        Self {
            exe: program_dir.join(TESTER_EXE),
            user: user.to_path_buf(),
            data: data.to_path_buf(),
            clock,
            ports,
        }
    }
}

impl Host for AppHost {
    fn tester_exe(&self) -> String {
        self.exe.display().to_string()
    }

    fn user_folder(&self) -> String {
        self.user.display().to_string()
    }

    fn data_folder(&self) -> String {
        self.data.display().to_string()
    }

    /// `datetime.now()`: the program clock in the local zone.
    fn local_now(&self) -> LocalTime {
        let secs = self
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
        unix_to_local(secs, 0, &local_offset).unwrap_or(LocalTime {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            microsecond: 0,
        })
    }

    fn setup_fingerprint(&self) -> String {
        (self.ports.setup_fingerprint)()
    }

    fn connect_device_change(&self, on: bool) -> Result<(), String> {
        (self.ports.device_change)(on)
    }

    fn result_traced(&self, result: Option<&Value>) {
        (self.ports.result_traced)(result);
    }
}

/// Test mode's launcher (13 S32: nothing starts on the PC): it starts and raises nothing and
/// leaves a system log line, so the Input Tester menu command answers quietly instead of
/// through the real launcher's refusal (a blocking message).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TestLauncher;

impl Launcher for TestLauncher {
    fn start(&self, _exe: &str, _args: &[String]) -> Result<Option<Arc<dyn Child>>, String> {
        ::log::info!(target: "system", "Input Tester not started (test mode)");
        Ok(None)
    }

    fn raise(&self, _pid: u32) -> Result<(), String> {
        Ok(())
    }
}

/// The program's Input Tester link: the real launcher over `host` and `sources`, or in test
/// mode ([`TestLauncher`]) the one that starts nothing.
pub(crate) fn tester_link(
    host: AppHost,
    sources: Arc<dyn Sources>,
    clock: Arc<dyn Clock>,
    test_mode: bool,
) -> TesterLink {
    let launcher: Arc<dyn Launcher> = if test_mode {
        Arc::new(TestLauncher)
    } else {
        Arc::new(RealLauncher)
    };
    TesterLink::new(Arc::new(host), launcher, sources, clock)
}

#[cfg(test)]
mod tests;
