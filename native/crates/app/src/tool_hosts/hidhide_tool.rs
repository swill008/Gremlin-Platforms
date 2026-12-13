// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Setup > HidHide (02 S60-S124): the app's side of
//! `backends::hidhide::RustHidHideBackend`. Real parts: the HidHide driver client, the device
//! walk, the process list, the saved setup in the program's settings, the window placement
//! settings and the shell. Test mode never touches HidHide: the driver is the fake one (state in
//! memory), the walk and the process list are empty, and the shell only notes what it was asked
//! to open.

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_drivers::hidhide::{self, win::WinHid, FakeHidHide, HidHide, HidSystem};
use gremlin_os_win::process_paths::{LocalTime, ProcessSource, WinProcesses};
use gremlin_os_win::startup_entry::{Opener, ShellOpener};
use gremlin_ui::backends::hidhide::{
    DillDevices, HidHideParts, ModulePhotos, PlacementSplits, RustHidHideBackend, Shell,
    TesterFile, TesterLink,
};
use gremlin_ui::hidhide_window::DillDevice;
use gremlin_ui::window_placement::BackendStore;

use super::placement::AppPlacement;
use super::reset::{NoHidSystem, NoProcesses};
use super::ToolEnv;
use crate::runtime::device_env::HidHideLog;

/// The Input Tester link has no Rust owner yet: the window shows the Input Tester as not
/// there (`SetupEnv::tester_link` answers false, so these are never asked).
// TEMP (TMP-94): removed at the Input Tester link's Rust owner (tester lines, expected.json)
pub(crate) struct NoTesterLink;

impl TesterLink for NoTesterLink {
    fn tester_path(&self) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn last_result(&self) -> Result<Option<TesterFile>, String> {
        Ok(None)
    }
    fn last_hidhide_change(&self) -> Result<Option<LocalTime>, String> {
        Ok(None)
    }
    fn launch(&self, _fresh: bool) -> Result<String, String> {
        Ok("The Input Tester is not part of this program yet.".to_owned())
    }
    fn watch(&self) -> Result<(), String> {
        Ok(())
    }
}

/// No module picture: the module store's photo owner is not in the program yet.
// TEMP (TMP-95): removed at MAIN-HOSTS (the module store's map owner: HardwareRules over RustMapStore)
pub(crate) struct NoPhotos;

impl ModulePhotos for NoPhotos {
    fn begin(&self) {}
    fn photo(&self, _module: &str) -> String {
        String::new()
    }
}

/// The controllers Gremlin knows (`_dill_matches` reads `joystick_devices()`).
pub(crate) struct AppDillDevices {
    pub(super) joysticks: Arc<dyn Fn() -> Vec<crate::runtime::devices::DeviceInfo> + Send + Sync>,
}

impl DillDevices for AppDillDevices {
    fn devices(&self) -> Vec<DillDevice> {
        (self.joysticks)()
            .into_iter()
            .map(|d| {
                let virt = d.is_virtual();
                DillDevice {
                    // `_module_label`: "vJoy N" for a virtual device, else its name.
                    label: if virt {
                        format!("vJoy {}", d.vjoy_id)
                    } else {
                        d.name.clone()
                    },
                    is_virtual: virt,
                    vjoy_id: virt.then_some(i64::from(d.vjoy_id)),
                    vendor_id: (!virt).then_some(i64::from(d.vendor_id)),
                    product_id: (!virt).then_some(i64::from(d.product_id)),
                    name: d.name,
                }
            })
            .collect()
    }
}

/// The browser and the Game Controllers panel. Under test mode (and any test run) nothing is
/// started; the asks are noted.
pub(crate) struct AppShell {
    test_mode: bool,
    asked: Mutex<Vec<String>>,
}

impl AppShell {
    pub(crate) fn new(test_mode: bool) -> Self {
        Self {
            test_mode,
            asked: Mutex::default(),
        }
    }

    /// What was asked so far (the URLs, and "joy.cpl").
    #[cfg(test)]
    pub(crate) fn asked(&self) -> Vec<String> {
        lock(&self.asked).clone()
    }

    fn blocked(&self) -> bool {
        self.test_mode || gremlin_helper::runner::under_test()
    }
}

impl Shell for AppShell {
    fn open_url(&self, url: &str) {
        lock(&self.asked).push(url.to_owned());
        if self.blocked() {
            return;
        }
        if let Err(error) = ShellOpener.open(url) {
            log::warn!(target: "system", "HidHide: could not open {url}: {error}");
        }
    }

    /// `subprocess.Popen(["rundll32.exe", "shell32.dll,Control_RunDLL", "joy.cpl"])`.
    fn open_game_controllers(&self) -> Result<(), String> {
        lock(&self.asked).push("joy.cpl".to_owned());
        if self.blocked() {
            return Ok(());
        }
        std::process::Command::new("rundll32.exe")
            .args(["shell32.dll,Control_RunDLL", "joy.cpl"])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// The HidHide window's backend.
pub(crate) fn build(env: &ToolEnv) -> Arc<RustHidHideBackend> {
    let (driver, system, processes): (
        Arc<dyn HidHide>,
        Arc<dyn HidSystem>,
        Arc<dyn ProcessSource + Send + Sync>,
    ) = if env.test_mode {
        (
            Arc::new(FakeHidHide::default()),
            Arc::new(NoHidSystem),
            Arc::new(NoProcesses),
        )
    } else {
        (
            Arc::new(hidhide::real()),
            Arc::new(WinHid),
            Arc::new(WinProcesses),
        )
    };
    let placement = Arc::new(BackendStore(Arc::new(AppPlacement::new(Arc::clone(
        &env.config,
    )))));
    Arc::new(RustHidHideBackend::new(HidHideParts {
        settings: Arc::clone(&env.config) as _,
        driver,
        env: Arc::new(HidHideLog),
        system,
        processes,
        tester: Arc::new(NoTesterLink),
        devices: Arc::new(AppDillDevices {
            joysticks: Arc::clone(&env.joysticks),
        }),
        photos: Arc::new(NoPhotos),
        splits: Arc::new(PlacementSplits(placement)),
        shell: Arc::new(AppShell::new(env.test_mode)),
        local_file: Arc::new(file_url_to_local),
    }))
}

/// `QUrl(url).toLocalFile()` for the program without Qt in its test builds: "" for anything
/// but a `file:` URL (the Live Log's and HidHide's file ports share it).
pub(crate) fn file_url_to_local(url: &str) -> String {
    if url
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
    {
        gremlin_ui::device_library_window::url_to_local_file(url)
    } else {
        String::new()
    }
}
