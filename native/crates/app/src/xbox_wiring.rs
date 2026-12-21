// SPDX-License-Identifier: GPL-3.0-only

//! BACKEND-WIRING group 3 (WIRE-3): the program's side of the Xbox page, Xbox Setup and the
//! Auto Mapping Tool lists. The three Rust backends (`gremlin_ui::backends::{xbox_page,
//! xbox_setup, auto_mapping}`) read the program through small ports; this file implements them
//! over the Rust owners and installs them:
//!
//! - [`AppXboxWorld`] (`XboxPageWorld`): the open profile ([`ProfileHost`]), the program's
//!   facts, the device names, the Xbox bus's pads (`output.xbox_*`, `XboxProxy.snapshot`), the
//!   ViGEmBus file checks and the two places the page opens ([`Desktop`]);
//! - [`AppPadUsages`] (`PadUsages`): the usages of the current profile, and
//!   `output._usage_device_name`;
//! - [`AppModules`] (`ModuleRegistry`): the module files in the modules folder, the store's
//!   folder rules and the output module's vJoy modules;
//! - [`XboxBusState`]: the program's kept answer to the ViGEmBus check, which the facts read
//!   (05, fix 2), and [`FollowDrivers`], Tools > Drivers reading it again.
//!
//! Xbox Setup needs no port of its own for the module files: its backend makes and deletes
//! them through the module store's owner (`ModuleStoreOwner`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::modules::{is_gremlin_xbox_name, read_modules, DeviceContext, Module};
use gremlin_core::profile_xml::Profile;
use gremlin_core::usages::{iter_usages, Ref, Usage, UsageFacts};
use gremlin_drivers::xbox_output::XboxOutput;
use gremlin_helper::drivers::VJoyDevice;
use gremlin_ui::backends::auto_mapping::ModuleRegistry;
use gremlin_ui::backends::xbox_page::{PadReport, XboxPageWorld, VIGEM_DOWNLOAD};
use gremlin_ui::backends::xbox_setup::{pad_name, PadUsages};
use gremlin_ui::drivers_window::{BackendError, DriversBackend, LaunchError, Process};

use crate::profile_host::ProfileHost;

#[cfg(feature = "qt")]
mod install;
#[cfg(feature = "qt")]
pub(crate) use install::install_program;
#[cfg(test)]
mod tests;

/// What to do when ViGEmBus is missing.
const VIGEM_INSTALL: &str = "Install ViGEmBus 1.22 from the Nefarius releases page, then \
restart the program. This program doesn't download or bundle that installer.";

/// Opening things on the desktop. Test mode opens nothing.
pub(crate) trait Desktop: Send + Sync {
    /// The user's browser opens `url` (`QDesktopServices.openUrl`).
    fn open_url(&self, url: &str);
    /// `rundll32.exe shell32.dll,Control_RunDLL joy.cpl`; the error text of a failed start.
    fn open_joy_cpl(&self) -> Result<(), String>;
}

/// The shipped program's desktop: the default browser through the shell, and Game Controllers.
pub(crate) struct RealDesktop;

impl Desktop for RealDesktop {
    fn open_url(&self, url: &str) {
        if let Err(why) = std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
        {
            log::warn!(target: "system", "Could not open {url}: {why}");
        }
    }

    fn open_joy_cpl(&self) -> Result<(), String> {
        std::process::Command::new("rundll32.exe")
            .args(["shell32.dll,Control_RunDLL", "joy.cpl"])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// Test mode's desktop: nothing opens; each call is a debug line.
pub(crate) struct QuietDesktop;

impl Desktop for QuietDesktop {
    fn open_url(&self, url: &str) {
        log::debug!(target: "system", "Test mode: not opening {url}");
    }

    fn open_joy_cpl(&self) -> Result<(), String> {
        log::debug!(target: "system", "Test mode: not opening Game Controllers");
        Ok(())
    }
}

/// The device names the Xbox screens show (`pairing.device_label`,
/// `output._usage_device_name`): the one naming rule for the open profile (02 S151,
/// [`ProfileHost::device_name`]).
pub(crate) struct ProgramNames {
    profile: Arc<ProfileHost>,
}

impl ProgramNames {
    pub(crate) fn new(profile: Arc<ProfileHost>) -> Self {
        Self { profile }
    }

    /// The device's name by the one rule, from any spelling of its id.
    pub(crate) fn device_name(&self, guid: &str) -> String {
        self.profile.device_name(guid, "")
    }
}

/// The output modules that are Gremlin's own Xbox pads, by name (`registry.outputs()` kept to
/// Gremlin's Xbox names), read from the modules folder now.
fn xbox_module_names(folder: &Path) -> Vec<String> {
    read_modules(folder)
        .into_iter()
        .filter(|m| m.is_output() && is_gremlin_xbox_name(&m.name))
        .map(|m| m.name)
        .collect()
}

/// The pads of the output modules that are Gremlin's own Xbox pads (`output._xbox_modules`),
/// read from the modules folder now.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Input Tester's facts (feature qt)")
)]
pub(crate) fn xbox_module_pads(folder: &Path) -> Vec<i64> {
    xbox_module_names(folder)
        .iter()
        .map(|name| i64::from(gremlin_core::modules::xbox_pad_of(name)))
        .collect()
}

/// `output.xbox_pad_label(pad)`: the pad's output module's name, else its name to be.
fn pad_label(folder: &Path, pad: i64) -> String {
    let pad = i32::try_from(pad).unwrap_or(1);
    xbox_module_names(folder)
        .into_iter()
        .find(|name| i32::try_from(gremlin_core::modules::xbox_pad_of(name)).unwrap_or(1) == pad)
        .unwrap_or_else(|| pad_name(pad))
}

/// `output.xbox_driver_problem`: nothing when the bus answers; else what is wrong and what to
/// do (`driver_file`: ViGEmBus's driver file).
pub(crate) fn xbox_driver_problem(bus: &dyn XboxOutput, driver_file: &Path) -> (String, String) {
    if bus.available() {
        return (String::new(), String::new());
    }
    if driver_file.is_file() {
        return (
            "ViGEmBus is installed but isn't running.".to_owned(),
            "Restart Windows, or reinstall ViGEmBus 1.22 and then restart the program.".to_owned(),
        );
    }
    (
        "ViGEmBus isn't installed.".to_owned(),
        VIGEM_INSTALL.to_owned(),
    )
}

/// The program's last answer to the ViGEmBus check ([`xbox_driver_problem`], 06 S64), which
/// the facts read (05, fix 2): Map to Xbox shows "not Found" while ViGEmBus can't be used. The
/// check talks to the driver, so the facts never run it: it is read at start on a worker
/// thread ([`XboxBusState::check_in_background`]) and again by every Xbox Setup driver check
/// and every Tools > Drivers read. Until the first check ends it answers "available", as
/// before: the profile loads at start, and an unknown driver state must not list every Map to
/// Xbox as not found in the load notice.
pub(crate) struct XboxBusState {
    bus: Arc<dyn XboxOutput>,
    driver_file: PathBuf,
    available: AtomicBool,
}

impl XboxBusState {
    pub(crate) fn new(bus: Arc<dyn XboxOutput>, driver_file: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            bus,
            driver_file,
            available: AtomicBool::new(true),
        })
    }

    /// The last check's answer; never asks the driver.
    pub(crate) fn available(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }

    /// What the facts answer: test mode keeps its fake "available"; the real program the
    /// last check's answer.
    pub(crate) fn answer(&self, test_mode: bool) -> bool {
        test_mode || self.available()
    }

    /// A check that ran elsewhere (Xbox Setup's) gives its answer.
    pub(crate) fn note(&self, available: bool) {
        self.available.store(available, Ordering::SeqCst);
    }

    /// Runs the check now (it asks the driver: not on the UI thread) and keeps its answer.
    pub(crate) fn check(&self) -> (String, String) {
        let answer = xbox_driver_problem(&*self.bus, &self.driver_file);
        self.note(answer.0.is_empty());
        answer
    }

    /// Runs the check on a worker thread of the program's list; it ends by itself.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "started by the Qt program (feature qt)")
    )]
    pub(crate) fn check_in_background(self: &Arc<Self>) {
        let state = Arc::clone(self);
        if let Err(error) = gremlin_core::threads::start(
            "xbox driver check",
            move || {
                state.check();
            },
            None,
        ) {
            log::warn!(target: "system", "The ViGEmBus check could not start: {error}");
        }
    }
}

/// The Drivers window's backend, which also reads the ViGEmBus check again each time the
/// window reads the drivers (on opening, and after an install or a removal).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
pub(crate) struct FollowDrivers {
    inner: Arc<dyn DriversBackend>,
    state: Arc<XboxBusState>,
}

impl FollowDrivers {
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "installed by the Qt program (feature qt)")
    )]
    pub(crate) fn new(inner: Arc<dyn DriversBackend>, state: Arc<XboxBusState>) -> Self {
        Self { inner, state }
    }
}

impl DriversBackend for FollowDrivers {
    fn installed_versions(&self) -> Result<Vec<(String, String)>, BackendError> {
        let versions = self.inner.installed_versions();
        self.state.check_in_background();
        versions
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.inner.app_dir()
    }
    fn temp_dir(&self) -> PathBuf {
        self.inner.temp_dir()
    }
    fn lost_path(&self) -> PathBuf {
        self.inner.lost_path()
    }
    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, BackendError> {
        self.inner.vjoy_devices()
    }
    fn busy_ids(&self) -> Result<Vec<i64>, BackendError> {
        self.inner.busy_ids()
    }
    fn launch(&self, file: &str, params: &str) -> Result<Box<dyn Process>, LaunchError> {
        self.inner.launch(file, params)
    }
    fn restart(&self) -> Result<(), BackendError> {
        self.inner.restart()
    }
}

/// ViGEmBus's version as Drivers shows it: the installer's number, the driver file's only
/// when there is none (the shared reader, `helper::drivers::installed_version`).
pub(crate) fn driver_version_of(
    reg: &dyn gremlin_helper::drivers::Registry,
    driver_file: &Path,
) -> String {
    gremlin_helper::drivers::installed_version("vigembus", reg, &driver_file.display().to_string())
}

/// The Xbox page's world.
pub(crate) struct AppXboxWorld {
    profile: Arc<ProfileHost>,
    facts: Arc<dyn UsageFacts + Send + Sync>,
    names: Arc<ProgramNames>,
    bus: Arc<dyn XboxOutput>,
    folder: PathBuf,
    desktop: Arc<dyn Desktop>,
    driver_file: PathBuf,
    /// The program's ViGEmBus answer, which each driver check here refreshes (none: a test's
    /// world, which keeps no answer).
    bus_state: Option<Arc<XboxBusState>>,
}

impl AppXboxWorld {
    pub(crate) fn new(
        profile: Arc<ProfileHost>,
        facts: Arc<dyn UsageFacts + Send + Sync>,
        names: Arc<ProgramNames>,
        bus: Arc<dyn XboxOutput>,
        folder: PathBuf,
        desktop: Arc<dyn Desktop>,
        driver_file: PathBuf,
    ) -> Self {
        Self {
            profile,
            facts,
            names,
            bus,
            folder,
            desktop,
            driver_file,
            bus_state: None,
        }
    }

    /// Each driver check of the page gives its answer to the program's (05, fix 2).
    #[must_use]
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "installed by the Qt program (feature qt)")
    )]
    pub(crate) fn with_bus_state(mut self, state: Arc<XboxBusState>) -> Self {
        self.bus_state = Some(state);
        self
    }

    /// The ViGEmBus driver file (`vigem.ids.driver_file`).
    pub(crate) fn default_driver_file() -> PathBuf {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
        PathBuf::from(root)
            .join("System32")
            .join("drivers")
            .join("ViGEmBus.sys")
    }
}

impl XboxPageWorld for AppXboxWorld {
    /// The page asks for names while it reads the profile, and the names read the profile's
    /// own (`ProfileHost::profile_names`), so the owner's lock is not held across `read`: it
    /// gets a copy of the document.
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        let document = self.profile.with_open(|model| model.document().clone());
        read(Some(&document));
    }

    fn facts(&self) -> Arc<dyn UsageFacts> {
        let facts: Arc<dyn UsageFacts> = self.facts.clone();
        facts
    }

    fn device_label(&self, guid: &str) -> String {
        self.names.device_name(guid)
    }

    fn logical_label(&self, input_type: &str, number: i64) -> Option<String> {
        let kind = InputType::from_name(input_type).ok()?;
        let id = u32::try_from(number).ok()?;
        let logical = self.facts.logical();
        logical
            .exists(kind, id)
            .then(|| logical.choice_label(kind, id))
    }

    fn pads_on(&self) -> Vec<i64> {
        (1..=i64::from(self.facts.xbox_pad_count().max(1))).collect()
    }

    fn pad_label(&self, pad: i64) -> String {
        pad_label(&self.folder, pad)
    }

    /// Xbox output (03 S161), as pad 1's module file holds it now.
    fn output_on(&self) -> bool {
        gremlin_core::modules::xbox_output_enabled(&self.folder)
    }

    fn report(&self, pad: i64) -> Option<PadReport> {
        let report = self.bus.report(u32::try_from(pad).ok()?)?;
        Some(PadReport {
            buttons: report.w_buttons,
            left_trigger: report.b_left_trigger,
            right_trigger: report.b_right_trigger,
            left_x: report.s_thumb_lx,
            left_y: report.s_thumb_ly,
            right_x: report.s_thumb_rx,
            right_y: report.s_thumb_ry,
        })
    }

    fn driver_installed(&self) -> bool {
        self.driver_file.is_file()
    }

    fn driver_version(&self) -> String {
        driver_version_of(&gremlin_helper::drivers::WindowsRegistry, &self.driver_file)
    }

    /// `output.xbox_driver_problem`: nothing when the bus answers; else what is wrong. The
    /// client DLL's load error is the start's (the program does not start without it).
    fn driver_problem(&self) -> (String, String) {
        let answer = xbox_driver_problem(&*self.bus, &self.driver_file);
        if let Some(state) = &self.bus_state {
            state.note(answer.0.is_empty());
        }
        answer
    }

    fn open_url(&self, url: &str) {
        debug_assert_eq!(url, VIGEM_DOWNLOAD);
        self.desktop.open_url(url);
    }

    fn open_joy_cpl(&self) -> Result<(), String> {
        self.desktop.open_joy_cpl()
    }
}

/// Xbox Setup's question: the uses in the open profile.
pub(crate) struct AppPadUsages {
    profile: Arc<ProfileHost>,
    facts: Arc<dyn UsageFacts + Send + Sync>,
    names: Arc<ProgramNames>,
}

impl AppPadUsages {
    pub(crate) fn new(
        profile: Arc<ProfileHost>,
        facts: Arc<dyn UsageFacts + Send + Sync>,
        names: Arc<ProgramNames>,
    ) -> Self {
        Self {
            profile,
            facts,
            names,
        }
    }
}

impl PadUsages for AppPadUsages {
    /// The usages of the current profile.
    fn usages(&self) -> Vec<Ref> {
        self.profile
            .with_open(|model| iter_usages(model.document(), self.facts.as_ref()))
    }

    /// `output._usage_device_name`: the one naming rule's answer (02 S151).
    fn device_name(&self, usage: &Usage) -> String {
        self.names.device_name(&usage.device_guid)
    }
}

/// The Auto Mapping Tool's registry: the module files, the store's folder rules and the output
/// module's vJoy modules.
pub(crate) struct AppModules {
    folder: PathBuf,
    context: Arc<dyn Fn() -> DeviceContext + Send + Sync>,
    vjoy_modules: Arc<dyn Fn() -> Vec<(u32, Module)> + Send + Sync>,
}

impl AppModules {
    pub(crate) fn new(
        folder: PathBuf,
        context: Arc<dyn Fn() -> DeviceContext + Send + Sync>,
        vjoy_modules: Arc<dyn Fn() -> Vec<(u32, Module)> + Send + Sync>,
    ) -> Self {
        Self {
            folder,
            context,
            vjoy_modules,
        }
    }
}

impl ModuleRegistry for AppModules {
    /// `registry.inputs()`.
    fn inputs(&self) -> Result<Vec<Module>, String> {
        Ok(read_modules(&self.folder)
            .into_iter()
            .filter(|m| !m.is_output())
            .collect())
    }

    /// `store.device_dir(name, guid)`.
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        gremlin_core::module_folders::device_dir(&self.folder, &(self.context)(), name, guid)
    }

    /// `output.vjoy_modules()`.
    fn vjoy_modules(&self) -> Result<Vec<(u32, Module)>, String> {
        Ok((self.vjoy_modules)())
    }

    /// The vJoy devices of the live device list (03 S119).
    fn listed_vjoy(&self) -> Vec<(u32, String)> {
        (self.context)()
            .vjoys
            .into_iter()
            .map(|d| (d.vjoy_id, d.guid))
            .collect()
    }

    /// The module's id (bound or folder) is in the live device list; no id: built in.
    fn connected(&self, module: &Module) -> bool {
        let keys: Vec<String> = [&module.bound_guid, &module.folder_id]
            .into_iter()
            .map(|id| gremlin_core::modules::guid_key(id))
            .filter(|key| !key.is_empty())
            .collect();
        if keys.is_empty() {
            return true;
        }
        let context = (self.context)();
        context
            .sticks
            .iter()
            .map(|d| &d.guid)
            .chain(context.vjoys.iter().map(|d| &d.guid))
            .any(|guid| keys.contains(&gremlin_core::modules::guid_key(guid)))
    }
}

/// 05 fix 2: the real program's Map to Xbox answer is ViGEmBus's (06 S64), read by a driver
/// check and kept; test mode keeps its fake "available".
#[cfg(test)]
mod bus_state_tests {
    use super::*;
    use gremlin_drivers::abi::XusbReport;

    /// A ViGEm bus whose answer the test sets: missing, then installed.
    #[derive(Default)]
    struct SetBus(AtomicBool);

    impl XboxOutput for SetBus {
        fn available(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
        fn add_pad(&self, _pad_id: u32) -> gremlin_core::Result<()> {
            Ok(())
        }
        fn remove_pad(&self, _pad_id: u32) {}
        fn update(&self, _pad_id: u32, _report: XusbReport) -> gremlin_core::Result<()> {
            Ok(())
        }
        fn report(&self, _pad_id: u32) -> Option<XusbReport> {
            None
        }
        fn user_index(&self, _pad_id: u32) -> Option<u32> {
            None
        }
    }

    /// Fails on the old code: the program's facts answered "available" whatever the driver
    /// said, so Map to Xbox never showed "not Found" without ViGEmBus.
    #[test]
    fn the_real_program_says_xbox_is_unavailable_without_vigembus() {
        let bus = Arc::new(SetBus::default());
        let missing = std::env::temp_dir().join("gremlin-xo-c-no-such-vigem-driver.sys");
        let state = XboxBusState::new(Arc::clone(&bus) as Arc<dyn XboxOutput>, missing);
        assert!(
            state.answer(false),
            "nothing checked yet: available, so the start-up load notice lists nothing"
        );
        assert_eq!(state.check().0, "ViGEmBus isn't installed.");
        assert!(!state.answer(false), "the real program: not available");
        assert!(state.answer(true), "test mode keeps its fake 'available'");
        // ViGEmBus installed: the answer changes only at the next driver check.
        bus.0.store(true, Ordering::SeqCst);
        assert!(
            !state.answer(false),
            "the facts never ask the driver themselves"
        );
        assert_eq!(state.check(), (String::new(), String::new()));
        assert!(state.answer(false));
        // Xbox Setup's check gives its answer too.
        state.note(false);
        assert!(!state.answer(false));
    }
}
