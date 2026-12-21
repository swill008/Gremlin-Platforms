// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Drivers (06 S185-S188): the app's side of
//! `backends::drivers::RustDriversBackend`. Real parts: the machine's registry, the bounded
//! command runner for vJoyConfig, the elevated start of the Device Helper and the Windows
//! restart. Test mode installs and resets nothing: the registry is empty, and the fake driver
//! states answer first (all three installed from the test-mode start, `test.set_driver` changes them), commands are recorded fakes, the helper
//! never starts and Windows is never restarted. Those two answer a plain failure, not a
//! guard (a guard panics the window's model).

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::screen_saver::disabler::DisablerSeams;
use gremlin_helper::drivers::{Registry, WindowsRegistry};
use gremlin_helper::runner::fakes::FakeCommands;
use gremlin_helper::runner::{CommandRunner, RealCommands};
use gremlin_os_win::screen_saver_win::RealDisablerSeams;
use gremlin_ui::backends::drivers::{
    ElevatedLaunch, Folders, Launch, Restart, RustDriversBackend, ShutdownRestart, StartFn,
};
use gremlin_ui::drivers_window::{BackendError, LaunchError, Process};

use super::ToolEnv;

/// A machine with nothing installed (test mode).
pub(crate) struct EmptyRegistry;

impl Registry for EmptyRegistry {
    fn value(&self, _path: &str, _name: &str) -> Option<String> {
        None
    }
    fn subkeys(&self, _path: &str) -> Vec<String> {
        Vec::new()
    }
    fn file_version(&self, _path: &str) -> String {
        String::new()
    }
}

/// The helper never starts (test mode).
pub(crate) struct NoLaunch;

impl Launch for NoLaunch {
    fn launch(&self, _file: &str, _params: &str) -> Result<Box<dyn Process>, LaunchError> {
        Err(LaunchError::Failed(
            "test mode never starts the Device Helper".to_owned(),
        ))
    }
}

/// Windows never restarts (test mode).
pub(crate) struct NoRestart;

impl Restart for NoRestart {
    fn restart(&self) -> Result<(), BackendError> {
        Err(BackendError::new("test mode never restarts Windows"))
    }
}

/// The Drivers window's backend. `app` is the installed program's folder (`None` in test mode,
/// which means "running from source").
pub(crate) fn build(env: &ToolEnv, app: Option<PathBuf>) -> Arc<RustDriversBackend> {
    if env.test_mode {
        let folders = Folders::from_environment(None);
        return Arc::new(RustDriversBackend::new(
            folders,
            Arc::new(EmptyRegistry),
            Arc::new(FakeCommands::default()),
            Arc::new(NoLaunch),
            Arc::new(NoRestart),
        ));
    }
    let seams = RealDisablerSeams::new();
    let start: StartFn = Arc::new(move |file, params| seams.launch(file, params));
    let commands: Arc<dyn CommandRunner + Send + Sync> = Arc::new(RealCommands::default());
    Arc::new(RustDriversBackend::new(
        Folders::from_environment(app),
        Arc::new(WindowsRegistry),
        commands,
        Arc::new(ElevatedLaunch::new(start)),
        Arc::new(ShutdownRestart),
    ))
}
