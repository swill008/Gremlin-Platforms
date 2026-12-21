// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Setup > HidHide (02 S60-S124): the app's side of
//! `backends::hidhide::RustHidHideBackend`. Real parts: the HidHide driver client, the device
//! walk, the process list, the saved setup in the program's settings, the window placement
//! settings and the shell. Test mode never touches HidHide: the driver is the fake one (state in
//! memory), the walk and the process list are empty, and the shell only notes what it was asked
//! to open.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_drivers::hidhide::{win::WinHid, HidHide, HidSystem};
use gremlin_os_win::process_paths::{LocalTime, ProcessSource};
use gremlin_os_win::startup_entry::{Opener, ShellOpener};
use gremlin_ui::backends::hardware_host::RustHardwareHost;
use gremlin_ui::backends::hidhide::{
    DillDevices, HidHideParts, ModulePhotos, PlacementSplits, RustHidHideBackend, Shell,
    TesterFile, TesterLink,
};
use gremlin_ui::hidhide_window::DillDevice;
use gremlin_ui::window_placement::BackendStore;

use super::placement::AppPlacement;
use super::reset::NoHidSystem;
use super::ToolEnv;
use crate::runtime::device_env::HidHideLog;

/// The HidHide window's port to the Input Tester link: the program's one link.
pub(crate) struct AppTesterPort(pub(crate) gremlin_os_win::input_tester_link::TesterLink);

impl TesterLink for AppTesterPort {
    fn tester_path(&self) -> Result<Option<String>, String> {
        Ok(self.0.tester_path())
    }
    fn last_result(&self) -> Result<Option<TesterFile>, String> {
        let text = |value: &serde_json::Value, key: &str| {
            value
                .get(key)
                .map(gremlin_core::py_repr::value_str)
                .unwrap_or_default()
        };
        Ok(self
            .0
            .last_result()
            .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
            .map(|v| TesterFile {
                verdict: text(&v, "verdict"),
                written: text(&v, "written"),
                summary: text(&v, "summary"),
            }))
    }
    fn last_hidhide_change(&self) -> Result<Option<LocalTime>, String> {
        Ok(self.0.last_hidhide_change().map(|(when, _)| when))
    }
    fn launch(&self, fresh: bool) -> Result<String, String> {
        Ok(self.0.launch(fresh))
    }
    /// Connects the result watcher to `hidhide_model::result_changed`, once (the link keeps
    /// one hook: the same `Arc` registers once).
    fn watch(&self) -> Result<(), String> {
        self.0.on_result_changed(Arc::clone(result_hook()));
        Ok(())
    }
}

/// The one hook the window's models hear the result file's change through.
fn result_hook() -> &'static Arc<dyn Fn() + Send + Sync> {
    static HOOK: std::sync::OnceLock<Arc<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();
    HOOK.get_or_init(|| Arc::new(gremlin_ui::hidhide_model::result_changed))
}

/// A picture lookup by module name.
type PhotoUrl = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// The HidHide rows' module pictures (the module photo): the picture the Device
/// Mapping Editor's host gives the module's name, and for a "vJoy N" module without its own the
/// generic "vJoy" one. "" when the program has no host.
pub(crate) struct AppModulePhotos {
    /// `HardwareProfile.profilePhotoUrl(name)`; `None` while the program has no host
    /// (`hardware_profile()` failing).
    url: Option<PhotoUrl>,
    /// This pass's answers by module name: filled as the rows ask, cleared by `begin` (a
    /// reload), so a module shared by several rows is looked up once and the next reload reads
    /// again.
    pass: Mutex<HashMap<String, String>>,
}

impl AppModulePhotos {
    pub(crate) fn new(hardware: Option<Arc<RustHardwareHost>>) -> Self {
        Self {
            url: hardware.map(|host| {
                Arc::new(move |name: &str| crate::modules_world::device_photo(&host, name, ""))
                    as PhotoUrl
            }),
            pass: Mutex::new(HashMap::new()),
        }
    }

    #[cfg(test)]
    pub(crate) fn over(url: PhotoUrl) -> Self {
        Self {
            url: Some(url),
            pass: Mutex::new(HashMap::new()),
        }
    }
}

impl ModulePhotos for AppModulePhotos {
    fn begin(&self) {
        lock(&self.pass).clear();
    }

    fn photo(&self, module: &str) -> String {
        if let Some(known) = lock(&self.pass).get(module) {
            return known.clone();
        }
        let found = self.look_up(module);
        lock(&self.pass).insert(module.to_owned(), found.clone());
        found
    }
}

impl AppModulePhotos {
    fn look_up(&self, module: &str) -> String {
        let Some(url) = &self.url else {
            return String::new();
        };
        if module.is_empty() {
            return String::new();
        }
        let own = url(module);
        if !own.is_empty() {
            return own;
        }
        if module.to_lowercase().starts_with("vjoy") {
            return url("vJoy");
        }
        String::new()
    }
}

/// The controllers Gremlin knows (the device match reads the joystick devices).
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
                    // The module label: "vJoy N" for a virtual device, else its name.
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
    // The program's one driver and process source (the watch reads the same ones).
    let driver: Arc<dyn HidHide> = Arc::clone(&env.tester.driver);
    let processes: Arc<dyn ProcessSource + Send + Sync> = Arc::clone(&env.tester.processes);
    let system: Arc<dyn HidSystem> = if env.test_mode {
        Arc::new(NoHidSystem)
    } else {
        Arc::new(WinHid)
    };
    let placement = Arc::new(BackendStore(Arc::new(AppPlacement::new(Arc::clone(
        &env.config,
    )))));
    Arc::new(RustHidHideBackend::new(HidHideParts {
        settings: Arc::clone(&env.config) as _,
        driver,
        env: Arc::new(HidHideLog::with_link(env.tester.link.clone())),
        system,
        processes,
        tester: Arc::new(AppTesterPort(env.tester.link.clone())),
        devices: Arc::new(AppDillDevices {
            joysticks: Arc::clone(&env.joysticks),
        }),
        photos: Arc::new(AppModulePhotos::new(env.hardware.clone())),
        splits: Arc::new(PlacementSplits(placement)),
        shell: Arc::new(AppShell::new(env.test_mode)),
        local_file: Arc::new(gremlin_ui::backends::hidhide::qt_local_file),
        installed_version: Arc::new(|| {
            gremlin_helper::drivers::installed_version(
                "hidhide",
                &gremlin_helper::drivers::WindowsRegistry,
                "",
            )
        }),
    }))
}
