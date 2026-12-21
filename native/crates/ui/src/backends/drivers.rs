// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of Tools > Drivers (06 S185-S188): [`RustDriversBackend`] is
//! [`DriversBackend`] over the helper crate's owners (`gremlin_helper::drivers` for the driver
//! facts, `gremlin_helper::jobs` for the vJoyConfig reads), as
//! `gremlin.ui.rust_install._DriversBackend` was over `gremlin.drivers`,
//! `gremlin.driver_jobs` and `gremlin.device_disable`.
//!
//! The window's rules are `drivers_window.rs`; this file does what the Python class did:
//! the installed version of each driver, the program's, the temp and the data folders, the
//! vJoy layout and the ids another program holds (vJoyConfig through a bounded command
//! runner), starting the helper elevated, and restarting Windows.
//!
//! Every action that changes the machine goes through a port, and the real ones refuse under
//! any test run, as Python's did (`RealCallBlocked`, `RealRunnerBlocked`): [`ElevatedLaunch`]
//! and [`ShutdownRestart`] answer a guard error, and the real command runner
//! (`gremlin_helper::runner::RealCommands`) panics. No test here installs, resets, elevates
//! or restarts anything.

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::screen_saver::disabler::{HelperProcess, LaunchError as OwnerLaunchError};
use gremlin_helper::drivers::{self as hd, FileChecks, Registry, VJoyDevice, LOST_FILE};
use gremlin_helper::jobs::{self, JobEnv};
use gremlin_helper::runner::{under_test, CommandRunner};

use crate::drivers_window::{BackendError, DriversBackend, LaunchError, Process};

/// The folders the window uses (`drivers.app_dir()`, `tempfile.gettempdir()`, the data
/// folder and the two Windows folders vJoyConfig and the ViGEmBus driver file are under).
#[derive(Clone, Debug)]
pub struct Folders {
    /// The installed program's folder; `None` when running from source.
    pub app: Option<PathBuf>,
    pub temp: PathBuf,
    /// `%USERPROFILE%\Gremlin Platforms` (`vjoy_lost.json` lives there).
    pub data: PathBuf,
    /// `%ProgramFiles%` (vJoyConfig's folder).
    pub program_files: String,
    /// `%SystemRoot%`.
    pub system_root: String,
}

impl Folders {
    /// The folders as the running program has them; `app` is the program's own.
    pub fn from_environment(app: Option<PathBuf>) -> Self {
        Self {
            app,
            temp: std::env::temp_dir(),
            data: hd::data_dir(),
            program_files: std::env::var("ProgramFiles")
                .unwrap_or_else(|_| r"C:\Program Files".to_owned()),
            system_root: std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned()),
        }
    }
}

/// Starts the helper elevated (`device_disable._real_launcher`).
pub trait Launch: Send + Sync {
    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError>;
}

/// Restarts Windows (`shutdown.exe /r /t 0`).
pub trait Restart: Send + Sync {
    fn restart(&self) -> Result<(), BackendError>;
}

/// What a real elevated start is: `(file, parameters)` to the helper process, or why not.
pub type StartFn =
    Arc<dyn Fn(&str, &str) -> Result<Arc<dyn HelperProcess>, OwnerLaunchError> + Send + Sync>;

/// The started helper as the window sees it.
struct Started(Arc<dyn HelperProcess>);

impl Process for Started {
    fn running(&mut self) -> bool {
        self.0.running()
    }
    fn close(&mut self) {
        self.0.close();
    }
}

/// [`Launch`] over the program's elevated start (the disabler's `launch`); under any test
/// run it answers a guard error and never starts a process (Python's `RealCallBlocked`).
pub struct ElevatedLaunch {
    start: StartFn,
}

impl ElevatedLaunch {
    pub fn new(start: StartFn) -> Self {
        Self { start }
    }
}

impl Launch for ElevatedLaunch {
    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError> {
        if under_test() {
            return Err(LaunchError::Guard(
                "device_disable elevation called from a test".to_owned(),
            ));
        }
        started(&self.start, file, params)
    }
}

/// The start's answer as the window reads it.
fn started(start: &StartFn, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError> {
    match start(file, params) {
        Ok(process) => Ok(Box::new(Started(process))),
        Err(OwnerLaunchError::Refused) => Err(LaunchError::Refused),
        Err(OwnerLaunchError::Failed(text)) => Err(LaunchError::Failed(text)),
    }
}

/// [`Restart`] with `shutdown.exe`; under any test run it answers a guard error.
pub struct ShutdownRestart;

impl Restart for ShutdownRestart {
    fn restart(&self) -> Result<(), BackendError> {
        if under_test() {
            return Err(BackendError::guard("Windows restart called from a test"));
        }
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("shutdown.exe")
            .args(["/r", "/t", "0"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| {
                log::info!(target: "system", "The restart command couldn't start: {e}");
                BackendError::new(gremlin_core::os_errors::plain_reason(&e).into_owned())
            })
    }
}

/// `current_vjoy_devices` and `busy_vjoy_devices` read no files: no file checks.
struct NoChecks;

impl FileChecks for NoChecks {
    fn bundled(&self, _path: &str, _info: &hd::DriverInfo) -> String {
        String::new()
    }
    fn download(&self, _path: &str, _info: &hd::DriverInfo) -> String {
        String::new()
    }
}

/// [`DriversBackend`] over the driver owners and their ports.
pub struct RustDriversBackend {
    folders: Folders,
    registry: Arc<dyn Registry + Send + Sync>,
    commands: Arc<dyn CommandRunner + Send + Sync>,
    launcher: Arc<dyn Launch>,
    restarter: Arc<dyn Restart>,
}

impl RustDriversBackend {
    pub fn new(
        folders: Folders,
        registry: Arc<dyn Registry + Send + Sync>,
        commands: Arc<dyn CommandRunner + Send + Sync>,
        launcher: Arc<dyn Launch>,
        restarter: Arc<dyn Restart>,
    ) -> Self {
        Self {
            folders,
            registry,
            commands,
            launcher,
            restarter,
        }
    }

    fn with_env<T>(&self, f: impl FnOnce(&JobEnv) -> T) -> T {
        let env = JobEnv {
            commands: self.commands.as_ref(),
            checks: &NoChecks,
            registry: self.registry.as_ref(),
            log_dir: None,
            data_dir: self.folders.data.clone(),
            program_files: self.folders.program_files.clone(),
            system_root: self.folders.system_root.clone(),
        };
        f(&env)
    }
}

impl DriversBackend for RustDriversBackend {
    fn installed_versions(&self) -> Result<Vec<(String, String)>, BackendError> {
        let sys = PathBuf::from(&self.folders.system_root)
            .join("System32")
            .join("drivers")
            .join("ViGEmBus.sys")
            .to_string_lossy()
            .into_owned();
        Ok(hd::DRIVERS
            .iter()
            .map(|d| {
                (
                    d.key.to_owned(),
                    hd::installed_version(d.key, self.registry.as_ref(), &sys),
                )
            })
            .collect())
    }

    fn app_dir(&self) -> Option<PathBuf> {
        self.folders.app.clone()
    }

    fn temp_dir(&self) -> PathBuf {
        self.folders.temp.clone()
    }

    fn lost_path(&self) -> PathBuf {
        self.folders.data.join(LOST_FILE)
    }

    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, BackendError> {
        Ok(self.with_env(jobs::current_vjoy_devices))
    }

    fn busy_ids(&self) -> Result<Vec<i64>, BackendError> {
        Ok(self.with_env(jobs::busy_vjoy_devices))
    }

    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError> {
        self.launcher.launch(file, params)
    }

    fn restart(&self) -> Result<(), BackendError> {
        self.restarter.restart()
    }
}

/// The program's wiring: installs `backend` as the Drivers window's backend.
#[cfg(feature = "qt_base")]
pub fn install(backend: &Arc<RustDriversBackend>) {
    crate::drivers_window::set_backend(backend.clone());
}

#[cfg(test)]
mod tests;
