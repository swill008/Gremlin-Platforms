// SPDX-License-Identifier: GPL-3.0-only

//! Reset Devices (02, D-02-RESET-DEVICES): the app's side of
//! `backends::reset_devices::RustResetBackend`. Real parts: the HidHide driver's device walk
//! (`HidWalkRows`), the process list, the elevated `pnputil` restart and the presence check
//! of `os_win::device_reset`. Test mode never resets a device: the walk is the fake driver's
//! (no devices), the restart refuses, nothing is present, no program runs.

use std::collections::HashSet;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::trace;
use gremlin_drivers::hidhide::{self, win::WinHid, FakeHidHide, HidSystem};
use gremlin_os_win::device_reset::report::ReportEnv;
use gremlin_os_win::device_reset::{self, ElevatedRunner, RunError, Runner};
use gremlin_os_win::process_paths::{ProcessSource, Program, WinProcesses};
use gremlin_ui::backends::reset_devices::{
    HidRows, HidWalkRows, Presence, ProfileDevices, RustResetBackend,
};

use super::{OpenProfile, ToolEnv};

/// The system log, the trace and the Input Tester's `expected.json` as the reset's report
/// writes them (`device_reset_log`); the Input Tester is the program's one link.
pub(crate) struct AppResetReport(pub(crate) gremlin_os_win::input_tester_link::TesterLink);

impl ReportEnv for AppResetReport {
    fn info(&self, text: &str) {
        log::info!(target: "system", "{text}");
    }

    fn warning(&self, text: &str) {
        log::warn!(target: "system", "{text}");
    }

    fn tracing(&self) -> bool {
        let tracer = trace::global();
        tracer.enabled() && tracer.hidhide_ticked()
    }

    fn trace_hidhide(&self, text: &str, warning: bool) {
        trace::global().hidhide(text, warning);
    }

    /// `input_tester_link.running() or expected_file().exists()`.
    fn tester_wants_expected(&self) -> Result<bool, String> {
        Ok(self.0.running() || self.0.expected_file().exists())
    }

    fn write_expected(&self) -> Result<(), String> {
        self.0.write_expected();
        Ok(())
    }
}

/// `_profile_device_names`: the names of the devices the open profile has actions on, then
/// the plugged-in sticks whose id the profile uses.
pub(crate) struct AppProfileDevices {
    profile: Option<Arc<dyn OpenProfile>>,
    sticks: Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync>,
}

impl AppProfileDevices {
    /// `sticks` gives (guid, name) of each joystick the driver lists now.
    pub(crate) fn new(
        profile: Option<Arc<dyn OpenProfile>>,
        sticks: Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync>,
    ) -> Self {
        Self { profile, sticks }
    }
}

fn key_of(id: &str) -> String {
    normalize_uuid(id).to_uppercase()
}

impl ProfileDevices for AppProfileDevices {
    fn names(&self) -> Vec<String> {
        // No profile, no names (`shared_state.current_profile is None`).
        let Some(profile) = &self.profile else {
            return Vec::new();
        };
        let open = profile.open_devices();
        let mut names = Vec::new();
        let mut used = HashSet::new();
        let mut seen = HashSet::new();
        for (id, has_actions) in &open.inputs {
            let key = key_of(id);
            used.insert(key.clone());
            if *has_actions && seen.insert(key.clone()) {
                if let Some(name) = open.names.iter().find(|(d, _)| key_of(d) == key) {
                    if !name.1.is_empty() {
                        names.push(name.1.clone());
                    }
                }
            }
        }
        for (guid, name) in (self.sticks)() {
            if used.contains(&key_of(&guid)) && !name.is_empty() {
                names.push(name);
            }
        }
        names
    }
}

/// No process is running (test mode).
pub(crate) struct NoProcesses;

impl ProcessSource for NoProcesses {
    fn processes(&self, _wanted: Option<&HashSet<String>>) -> Vec<Program> {
        Vec::new()
    }
}

/// The HID walk with no device (test mode).
pub(crate) struct NoHidSystem;

impl HidSystem for NoHidSystem {
    fn class_instances(&self) -> Vec<String> {
        Vec::new()
    }
    fn probe(&self, _instance: &str) -> Option<hidhide::HidProbe> {
        None
    }
    fn description(&self, _instance: &str) -> String {
        String::new()
    }
    fn container_id(&self, _instance: &str) -> String {
        hidhide::GUID_NULL.to_owned()
    }
    fn parent_instance(&self, _instance: &str) -> String {
        String::new()
    }
}

/// The restart test mode answers: never runs (`RunError::Blocked`, as the real runner does
/// under a test run).
pub(crate) struct RefusedRunner;

impl Runner for RefusedRunner {
    fn run(&self, _ids: &[String]) -> Result<Option<Vec<(String, i64)>>, RunError> {
        Err(RunError::Blocked(
            "Reset Devices: test mode never restarts a device".to_owned(),
        ))
    }
}

/// The rows, the process list, the restart and the presence check.
type Parts = (
    Arc<dyn HidRows>,
    Arc<dyn ProcessSource + Send + Sync>,
    Arc<dyn Runner + Send + Sync>,
    Presence,
);

/// The Reset Devices window's backend over the real parts, or over the fakes in test mode.
pub(crate) fn build(env: &ToolEnv, profile: Option<Arc<dyn OpenProfile>>) -> Arc<RustResetBackend> {
    let joysticks = Arc::clone(&env.joysticks);
    let sticks: Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync> =
        Arc::new(move || joysticks().into_iter().map(|d| (d.guid, d.name)).collect());
    let devices = Arc::new(AppProfileDevices::new(profile, sticks));
    let clock: Arc<dyn Clock> = Arc::clone(&env.clock);
    let (rows, processes, runner, present): Parts = if env.test_mode {
        (
            Arc::new(HidWalkRows {
                driver: Arc::new(FakeHidHide::default()),
                system: Arc::new(NoHidSystem),
            }),
            Arc::new(NoProcesses),
            Arc::new(RefusedRunner),
            Arc::new(|_: &str| false),
        )
    } else {
        (
            Arc::new(HidWalkRows {
                driver: Arc::new(hidhide::real()),
                system: Arc::new(WinHid),
            }),
            Arc::new(WinProcesses),
            Arc::new(ElevatedRunner),
            Arc::new(device_reset::real_present),
        )
    };
    Arc::new(RustResetBackend::new(
        rows,
        devices,
        processes,
        runner,
        present,
        clock,
        Arc::new(AppResetReport(env.tester.link.clone())),
    ))
}
