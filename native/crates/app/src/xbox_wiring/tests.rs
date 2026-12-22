// SPDX-License-Identifier: GPL-3.0-only

//! The program's side of the Xbox page, Xbox Setup and the Auto Mapping lists over fakes: the
//! page's world over a profile file and a fake Xbox bus (compared with the old program's
//! golden record), the pads question over the open profile, the module registry over a modules
//! folder, and Xbox Setup's whole path over the real module store (`StoreHost`) on a
//! temporary folder.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::activity_log::ActivityLog;
use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::module_store::NoModuleHistory;
use gremlin_core::modules::{
    Claim, Kind, OpenError, OutputModule, VJoyDevices, XboxPads, MODULE_FILE,
};
use gremlin_core::notices::{NoticeHub, Topic};
use gremlin_core::output::{VJoyWrite, XboxTarget, XboxValue};
use gremlin_core::owners::{FileOwner, HistoryOwner, ModuleStoreOwner};
use gremlin_core::run_scope::RunScope;
use gremlin_core::store_host::StoreHost;
use gremlin_core::sync::lock;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;
use gremlin_drivers::abi::XusbReport;
use gremlin_drivers::fakes::FakeXbox;
use gremlin_drivers::xbox_output::XboxOutput;
use gremlin_ui::backends::xbox_page::{RustXboxBackend, VIGEM_DOWNLOAD};
use gremlin_ui::backends::xbox_setup::RustPadBackend;
use gremlin_ui::xbox_device_window::XboxBackend;
use gremlin_ui::xbox_setup::PadBackend;
use serde_json::Value;

use super::*;
use crate::profile_host::tests::{world, TempDir, World};
use crate::store_env::AppStoreEnv;

const GOLDEN: &str =
    include_str!("../../../../../test/golden_files/xbox_page_backend_expected.json");
const PROFILE: &str = "test/golden_files/profile/actions_all.xml";

fn repo_file(relative: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", "..", "..", relative]
        .iter()
        .collect()
}

/// The program's facts with nothing in them: three Xbox pads, no vJoy, no OSC.
struct Quiet;

impl Facts for Quiet {
    fn plugged(&self, _: &str, _: &str) -> bool {
        true
    }
    fn device_name(&self, _: &str, _: &str) -> String {
        String::new()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        true
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        3
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        format!("pad {pad}")
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        true
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        true
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::default()
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for Quiet {}

/// A desktop that remembers what it was asked to open.
#[derive(Default)]
struct Opened {
    urls: Mutex<Vec<String>>,
    joy: Mutex<u32>,
}

impl Desktop for Opened {
    fn open_url(&self, url: &str) {
        lock(&self.urls).push(url.to_owned());
    }
    fn open_joy_cpl(&self) -> Result<(), String> {
        *lock(&self.joy) += 1;
        Ok(())
    }
}

/// A bus that is not there.
struct DownBus;

impl XboxOutput for DownBus {
    fn available(&self) -> bool {
        false
    }
    fn add_pad(&self, _: u32) -> gremlin_core::Result<()> {
        Ok(())
    }
    fn remove_pad(&self, _: u32) {}
    fn update(&self, _: u32, _: XusbReport) -> gremlin_core::Result<()> {
        Ok(())
    }
    fn report(&self, _: u32) -> Option<XusbReport> {
        None
    }
    fn user_index(&self, _: u32) -> Option<u32> {
        None
    }
}

struct Page {
    world: World,
    bus: Arc<FakeXbox>,
    desktop: Arc<Opened>,
    modules: TempDir,
    driver: PathBuf,
}

fn open_profile(tag: &str) -> Page {
    let world = world(tag, 0);
    world.host.load(&repo_file(PROFILE)).expect("profile loads");
    Page {
        bus: Arc::new(FakeXbox::new()),
        desktop: Arc::new(Opened::default()),
        modules: TempDir::new(&format!("{tag}-modules")),
        driver: std::env::temp_dir().join("gremlin-wire3-no-such-vigem-driver.sys"),
        world,
    }
}

impl Page {
    fn names(&self) -> Arc<ProgramNames> {
        Arc::new(ProgramNames::new(Arc::clone(&self.world.host)))
    }

    fn app_world(&self, bus: Arc<dyn XboxOutput>) -> AppXboxWorld {
        AppXboxWorld::new(
            Arc::clone(&self.world.host),
            Arc::new(Quiet),
            self.names(),
            bus,
            self.modules.0.clone(),
            Arc::clone(&self.desktop) as Arc<dyn Desktop>,
            self.driver.clone(),
        )
    }

    fn backend(&self) -> RustXboxBackend {
        RustXboxBackend::new(Arc::new(self.app_world(Arc::clone(&self.bus) as Arc<_>)))
    }
}

#[test]
fn the_page_reads_the_open_profile_as_the_python_backend() {
    let page = open_profile("page-bound");
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let run = golden["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["profile"] == PROFILE)
        .expect("a run over this profile");
    let bound = page.backend().bound();
    let expect: Vec<(i64, String, String)> = run["bound"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            (
                b[0].as_i64().unwrap(),
                b[1].as_str().unwrap().to_owned(),
                b[3].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let got: Vec<(i64, String, String)> = bound
        .iter()
        .map(|(pad, guid, _, control)| (*pad, guid.clone(), control.clone()))
        .collect();
    assert_eq!(got, expect);
    assert!(!bound.is_empty());
    // The devices list the same inputs and their controls.
    let devices = page.backend().devices();
    let rows: Vec<(String, String)> = devices[0]
        .items
        .iter()
        .map(|i| (i.text.clone(), format!("{:?}", i.maps)))
        .collect();
    let expect_rows: Vec<String> = run["devices"][0][2]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i[2].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        rows.iter().map(|r| r.0.clone()).collect::<Vec<_>>(),
        expect_rows
    );
}

#[test]
fn a_new_profile_has_nothing_bound() {
    let world = world("page-empty", 0);
    let page = Page {
        modules: TempDir::new("page-empty-modules"),
        bus: Arc::new(FakeXbox::new()),
        desktop: Arc::new(Opened::default()),
        driver: PathBuf::new(),
        world,
    };
    assert!(page.backend().bound().is_empty());
    assert!(page.backend().devices().is_empty());
}

#[test]
fn a_pads_last_report_is_what_the_page_shows() {
    let page = open_profile("page-report");
    let backend = page.backend();
    // A pad that is not plugged in has nothing; the page never plugs one in.
    assert!(backend.state(1).is_empty());
    assert!(page.bus.report(1).is_none());
    page.bus
        .update(
            1,
            XusbReport {
                w_buttons: 0x1000,
                b_left_trigger: 255,
                s_thumb_lx: 32767,
                ..XusbReport::default()
            },
        )
        .unwrap();
    let state = backend.state(1);
    assert_eq!(state["a"], 1.0);
    assert_eq!(state["b"], 0.0);
    assert_eq!(state["left_trigger"], 1.0);
    assert_eq!(state["left_stick_x"], 1.0);
    // The pads that are on come from the facts (three), their labels from the modules folder.
    assert_eq!(backend.pads_on(), [1, 2, 3]);
    assert_eq!(backend.pad_label(2), "Xbox 360 2");
}

#[test]
fn a_pad_is_named_by_its_module_when_it_has_one() {
    let dir = TempDir::new("pad-label");
    let doc = |name: &str| serde_json::json!({"kind": "control.hardware", "device": name, "direction": "dest"});
    for name in ["Xbox 360 Controller", "Xbox 360 3", "vJoy Device 1"] {
        let folder = dir.0.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MODULE_FILE), doc(name).to_string()).unwrap();
    }
    assert_eq!(pad_label(&dir.0, 1), "Xbox 360 Controller");
    assert_eq!(pad_label(&dir.0, 2), "Xbox 360 2");
    assert_eq!(pad_label(&dir.0, 3), "Xbox 360 3");
    assert_eq!(xbox_module_names(&dir.0).len(), 2);
}

#[test]
fn the_driver_line_says_what_is_wrong_and_the_links_open_through_the_desktop() {
    let page = open_profile("page-driver");
    // The bus answers: no problem, whatever the driver file.
    let world = page.app_world(Arc::clone(&page.bus) as Arc<_>);
    assert_eq!(world.driver_problem(), (String::new(), String::new()));
    // The bus is down and the driver file is not there: not installed.
    let down = page.app_world(Arc::new(DownBus));
    let (problem, hint) = down.driver_problem();
    assert_eq!(problem, "ViGEmBus isn't installed.");
    assert!(hint.starts_with("Install ViGEmBus 1.22"));
    assert!(!down.driver_installed());
    // The bus is down and the driver file is there: installed but not running.
    let file = page.modules.0.join("ViGEmBus.sys");
    std::fs::write(&file, b"x").unwrap();
    let installed = AppXboxWorld::new(
        Arc::clone(&page.world.host),
        Arc::new(Quiet),
        page.names(),
        Arc::new(DownBus),
        page.modules.0.clone(),
        Arc::clone(&page.desktop) as Arc<dyn Desktop>,
        file,
    );
    assert_eq!(
        installed.driver_problem().0,
        "ViGEmBus is installed but isn't running."
    );
    // The download link and Game Controllers go to the desktop.
    RustXboxBackend::new(Arc::new(installed)).open_download();
    assert_eq!(*lock(&page.desktop.urls), [VIGEM_DOWNLOAD]);
    page.backend().open_game_controllers();
    assert_eq!(*lock(&page.desktop.joy), 1);
}

#[test]
fn test_mode_opens_nothing() {
    let quiet = QuietDesktop;
    quiet.open_url(VIGEM_DOWNLOAD);
    assert!(quiet.open_joy_cpl().is_ok());
}

#[test]
fn device_names_follow_the_one_rule() {
    let page = open_profile("names");
    let names = page.names();
    assert_eq!(
        names.device_name("6f1d2b61-d5a0-11cf-bfc7-444553540000"),
        "Keyboard"
    );
    assert_eq!(
        names.device_name("{A7C3E91B-4D2F-4E18-9B06-2F8C1D5A6E70}"),
        "OSC"
    );
    // A plugged-in device: the connected device's name (02 S151 step 3) beats the name the
    // profile stored for it.
    let stored = page.world.host.profile_names();
    let stick = "11111111-1111-4111-8111-111111111111".to_uppercase();
    assert_eq!(stored[&stick], "Stick é & <1>");
    assert_eq!(names.device_name(&stick), "Test Stick");
    // A device that is not plugged in: the name its profile stored, in any spelling
    // of its id; a text that is no id is shown as it is.
    let throttle = "22222222-2222-4222-8222-222222222222".to_uppercase();
    assert_eq!(stored[&throttle], "Throttle");
    assert_eq!(names.device_name(&throttle), "Throttle");
    let bare = throttle.to_lowercase().replace('-', "");
    assert_eq!(names.device_name(&bare), "Throttle");
    assert_eq!(names.device_name("not-an-id"), "not-an-id");
}

#[test]
fn xbox_setups_question_lists_the_open_profiles_sends_to_those_pads() {
    let page = open_profile("setup-question");
    let usages = AppPadUsages::new(Arc::clone(&page.world.host), Arc::new(Quiet), page.names());
    let all = usages.usages();
    assert!(all
        .iter()
        .any(|r| matches!(r.target, gremlin_core::references::Target::Xbox(1, _))));
    // The used device is named by the one rule: the name the profile stored, not "".
    let used = usages.device_name(&all[0].usage);
    assert!(!used.is_empty());
    assert_eq!(
        used,
        page.world.host.device_name(&all[0].usage.device_guid, "")
    );
}

#[test]
fn the_registry_reads_the_modules_folder() {
    let dir = TempDir::new("registry");
    let make = |name: &str, doc: serde_json::Value| {
        let folder = dir.0.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MODULE_FILE), doc.to_string()).unwrap();
    };
    make(
        "Test Stick",
        serde_json::json!({"device": "Test Stick", "direction": "source",
                           "claim": {"axes": [1], "buttons": [], "hats": []}}),
    );
    make(
        "vJoy Device 1",
        serde_json::json!({"device": "vJoy Device 1", "direction": "dest"}),
    );
    let asked = Arc::new(Mutex::new(0u32));
    let counted = Arc::clone(&asked);
    let registry = AppModules::new(
        dir.0.clone(),
        Arc::new(gremlin_core::modules::DeviceContext::default),
        Arc::new(move || {
            *lock(&counted) += 1;
            Vec::new()
        }),
    );
    let inputs = registry.inputs().unwrap();
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].name, "Test Stick");
    // A device with no folder yet: the folder it would get, inside the modules folder.
    let place = registry.device_dir("Other Stick", "");
    assert_eq!(place.parent(), Some(dir.0.as_path()));
    assert_eq!(registry.vjoy_modules().unwrap().len(), 0);
    assert_eq!(*lock(&asked), 1);
}

// ---- Xbox Setup over the real module store ---------------------------------------------------

struct NoHistory;

impl FileOwner for NoHistory {
    fn owner_name(&self) -> &'static str {
        "history"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl HistoryOwner for NoHistory {
    fn entries(&self, _: Option<&str>) -> Vec<gremlin_core::history::Entry> {
        Vec::new()
    }
    fn summary(&self) -> (u64, u64) {
        (0, 0)
    }
    fn clear_all(&self) -> (bool, String, u64, u64) {
        (true, String::new(), 0, 0)
    }
    fn begin_group(&self, _: &str, _: &str, _: Option<gremlin_core::history::Entry>) -> String {
        String::new()
    }
    fn end_group(&self, _: &str) {}
    fn add_written_listener(&self, _: Box<dyn Fn() + Send>) {}
    fn add_cleared_listener(&self, _: Box<dyn Fn() + Send>) {}
    fn close(&self) {}
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = gremlin_core::modules::read_modules(folder)
        .into_iter()
        .map(|m| m.name)
        .collect();
    found.sort();
    found
}

#[test]
fn xbox_setup_makes_and_deletes_modules_through_the_real_store() {
    let page = open_profile("setup-store");
    let folder = page.modules.0.clone();
    let main = Arc::new(crate::runtime::main_jobs::MainJobs::default());
    let hub: Arc<dyn NoticeHub> = Arc::new(gremlin_core::notices::hub::Hub::new(
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>
    ));
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let env = AppStoreEnv::new(
        Arc::new(gremlin_core::modules::DeviceContext::default),
        Arc::new(ActivityLog::new()),
        Arc::clone(&hub),
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>,
        Arc::new(|| Ok(())),
    );
    let store: Arc<dyn ModuleStoreOwner> = Arc::new(StoreHost::new(
        folder.clone(),
        Arc::new(NoModuleHistory),
        clock,
        Arc::new(env),
    ));
    let refreshed = Arc::new(Mutex::new(0u32));
    let counted = Arc::clone(&refreshed);
    let heard = Arc::new(Mutex::new(0u32));
    let told = Arc::clone(&heard);
    hub.subscribe(
        Topic::XboxPadsChanged,
        gremlin_core::notices::Delivery::Auto,
        Arc::new(move |_| *lock(&told) += 1),
    );
    let pads = RustPadBackend::new(
        store,
        folder.clone(),
        Arc::new(move || *lock(&counted) += 1),
        Arc::new(AppPadUsages::new(
            Arc::clone(&page.world.host),
            Arc::new(Quiet),
            page.names(),
        )),
        Arc::new(NoHistory),
        Arc::clone(&hub),
    );
    assert_eq!(pads.pad_count(), 1);
    pads.apply_setup(3, true);
    assert_eq!(names_in(&folder), ["Xbox 360 2", "Xbox 360 3"]);
    assert_eq!(pads.pad_count(), 3);
    // What the store wrote is a module file the output module reads as an Xbox output.
    let text = std::fs::read_to_string(folder.join("Xbox 360 2").join(MODULE_FILE)).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["device"], "Xbox 360 2");
    assert_eq!(doc["direction"], "dest");
    assert_eq!(doc["kind"], "control.hardware");
    assert_eq!(*lock(&refreshed), 2);
    // Turning pads off deletes the modules above, folders and all.
    pads.apply_setup(1, true);
    assert!(names_in(&folder).is_empty());
    assert!(!folder.join("Xbox 360 3").exists());
    assert_eq!(pads.pad_count(), 1);
    main.run_pending();
    assert_eq!(*lock(&heard), 2);
}

/// 20: Xbox Setup shows ViGEmBus's installer number (as Drivers does), not the .sys file's;
/// the file's only when there is no installer entry. The old code read the file always.
#[test]
fn xbox_setup_shows_the_installer_version_like_drivers() {
    use gremlin_helper::drivers::{registry_version, MemoryRegistry};
    // Not `driver_version_of`: test mode's fake state is process-wide, and another test sets it.
    const ENTRY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\vigem";
    let file = r"C:\Windows\System32\drivers\ViGEmBus.sys";
    let mut reg = MemoryRegistry::default();
    reg.files.push((file.to_owned(), "1.21.442.0".to_owned()));
    // No installer entry: the file's version.
    assert_eq!(registry_version("vigembus", &reg, file), "1.21.442.0");
    reg.set(ENTRY, "DisplayName", "ViGEm Bus Driver");
    reg.set(ENTRY, "DisplayVersion", "1.22.0");
    assert_eq!(registry_version("vigembus", &reg, file), "1.22.0");
}

// ---- The Xbox output switch over the real store and the real output module ---------------------

/// Xbox pads as the output module drives them: plugged in at the first write, unplugged by
/// `remove` / `remove_all`; every unplug is remembered.
#[derive(Default)]
struct PadsFake {
    plugged: Mutex<BTreeSet<u32>>,
    sent: Mutex<Vec<u32>>,
    removed: Mutex<Vec<u32>>,
}

impl XboxPads for PadsFake {
    fn apply(&self, pad_id: u32, _: XboxTarget, _: XboxValue) -> Result<(), String> {
        lock(&self.plugged).insert(pad_id);
        lock(&self.sent).push(pad_id);
        Ok(())
    }
    fn plugged(&self) -> Vec<u32> {
        lock(&self.plugged).iter().copied().collect()
    }
    fn user_index(&self, _: u32) -> Option<u32> {
        None
    }
    fn remove_all(&self) {
        let gone = std::mem::take(&mut *lock(&self.plugged));
        lock(&self.removed).extend(gone);
    }
    fn remove(&self, pad: u8) {
        if lock(&self.plugged).remove(&u32::from(pad)) {
            lock(&self.removed).push(u32::from(pad));
        }
    }
}

/// No vJoy at all: these tests only send to Xbox pads.
struct NoVJoy;

impl VJoyDevices for NoVJoy {
    fn listed(&self, _: u32) -> bool {
        false
    }
    fn vjoy_of_guid(&self, _: &str) -> Option<u32> {
        None
    }
    fn listed_ids(&self) -> Vec<u32> {
        Vec::new()
    }
    fn vjoy_of_guid_in(&self, _: &[u32], _: &str) -> Option<u32> {
        None
    }
    fn acquire(&self, _: u32) -> Result<(), OpenError> {
        Err(OpenError::Failed("no vJoy here".into()))
    }
    fn relinquish(&self, _: u32) {}
    fn has(&self, _: u32, _: Kind, _: u32) -> bool {
        false
    }
    fn write(&self, _: u32, _: VJoyWrite) -> Result<(), String> {
        Err("no vJoy here".into())
    }
    fn value(&self, _: u32, _: Kind, _: u32) -> Option<gremlin_core::event::InputValue> {
        None
    }
    fn refresh(&self, _: u32) -> Result<(), String> {
        Ok(())
    }
}

/// A History that remembers the title of every group begun.
#[derive(Default)]
struct TitledHistory {
    groups: Mutex<Vec<String>>,
}

impl FileOwner for TitledHistory {
    fn owner_name(&self) -> &'static str {
        "history"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl HistoryOwner for TitledHistory {
    fn entries(&self, _: Option<&str>) -> Vec<gremlin_core::history::Entry> {
        Vec::new()
    }
    fn summary(&self) -> (u64, u64) {
        (0, 0)
    }
    fn clear_all(&self) -> (bool, String, u64, u64) {
        (true, String::new(), 0, 0)
    }
    fn begin_group(&self, title: &str, _: &str, _: Option<gremlin_core::history::Entry>) -> String {
        lock(&self.groups).push(title.to_owned());
        title.to_owned()
    }
    fn end_group(&self, _: &str) {}
    fn add_written_listener(&self, _: Box<dyn Fn() + Send>) {}
    fn add_cleared_listener(&self, _: Box<dyn Fn() + Send>) {}
    fn close(&self) {}
}

/// Xbox Setup's backend over the real module store, and the real output module reading the
/// same folder, as the program wires them (the backend's refresh is the output module's).
struct Switch {
    _page: Page,
    folder: PathBuf,
    backend: RustPadBackend,
    output: Arc<OutputModule>,
    fake: Arc<PadsFake>,
    history: Arc<TitledHistory>,
}

fn switch_rig(tag: &str) -> Switch {
    let page = open_profile(tag);
    let folder = page.modules.0.clone();
    let main = Arc::new(crate::runtime::main_jobs::MainJobs::default());
    let hub: Arc<dyn NoticeHub> = Arc::new(gremlin_core::notices::hub::Hub::new(
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>
    ));
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let env = AppStoreEnv::new(
        Arc::new(gremlin_core::modules::DeviceContext::default),
        Arc::new(ActivityLog::new()),
        Arc::clone(&hub),
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>,
        Arc::new(|| Ok(())),
    );
    let store: Arc<dyn ModuleStoreOwner> = Arc::new(StoreHost::new(
        folder.clone(),
        Arc::new(NoModuleHistory),
        Arc::clone(&clock),
        Arc::new(env),
    ));
    let fake = Arc::new(PadsFake::default());
    let output = Arc::new(OutputModule::new(
        Arc::new(NoVJoy),
        Arc::clone(&fake) as Arc<dyn XboxPads>,
        clock,
        &folder,
    ));
    let history = Arc::new(TitledHistory::default());
    let refresh = Arc::clone(&output);
    let backend = RustPadBackend::new(
        store,
        folder.clone(),
        Arc::new(move || refresh.refresh()),
        Arc::new(AppPadUsages::new(
            Arc::clone(&page.world.host),
            Arc::new(Quiet),
            page.names(),
        )),
        Arc::clone(&history) as Arc<dyn HistoryOwner>,
        hub,
    );
    Switch {
        _page: page,
        folder,
        backend,
        output,
        fake,
        history,
    }
}

impl Switch {
    /// A Map to Xbox write of pad `pad`'s A button during the Run.
    fn write(&self, pad: u32) -> bool {
        self.output
            .write_xbox_value(pad, XboxTarget::A, XboxValue::Button(true))
    }

    /// pad 1's module file, as the switch is kept in it.
    fn pad_one_file(&self) -> Value {
        let path = self.folder.join("Xbox 360 Controller").join(MODULE_FILE);
        serde_json::from_str(&std::fs::read_to_string(path).expect("pad 1's module file")).unwrap()
    }

    fn history_titles(&self) -> Vec<String> {
        lock(&self.history.groups).clone()
    }
}

/// 03 S161, S142; 06 S99. Off at one OK is one History entry; the module file keeps
/// `output_enabled: false`; a plugged pad is unplugged at once, during the Run; and a Map to
/// Xbox write after that sends nothing. The old code had no switch: the file kept no key, the
/// pad stayed plugged and the write went through.
#[test]
fn xbox_output_off_through_the_real_store_blocks_writes_and_unplugs() {
    let r = switch_rig("xbox-off");
    r.output.run_started(RunScope::new());
    assert!(r.write(1), "on by default: the write is sent");
    assert_eq!(r.fake.plugged(), [1]);
    r.backend.apply_setup(1, false);
    assert_eq!(r.history_titles(), ["Xbox output: Off"]);
    assert_eq!(
        r.pad_one_file()[gremlin_core::modules::XBOX_OUTPUT_KEY],
        false
    );
    assert!(r.fake.plugged().is_empty(), "unplugged at once");
    let sent = lock(&r.fake.sent).len();
    assert!(!r.write(1), "off: the write is blocked");
    assert_eq!(lock(&r.fake.sent).len(), sent, "nothing reached the pad");
    assert!(
        r.fake.plugged().is_empty(),
        "and no pad was plugged in again"
    );
}

/// 03 S161: on again, each pad is plugged in at its next write; the count was kept. The old
/// code never wrote the key, so the Off step of this test already fails on it.
#[test]
fn turning_xbox_output_on_again_sends_at_the_next_write() {
    let r = switch_rig("xbox-on-again");
    r.backend.apply_setup(2, true);
    r.output.run_started(RunScope::new());
    r.backend.apply_setup(2, false);
    assert_eq!(r.backend.pad_count(), 2, "the count is kept while off");
    assert!(!r.write(1));
    assert!(!r.write(2));
    r.backend.apply_setup(2, true);
    assert_eq!(
        r.history_titles(),
        ["Xbox pads: 2", "Xbox output: Off", "Xbox output: On"]
    );
    assert_eq!(
        r.pad_one_file()[gremlin_core::modules::XBOX_OUTPUT_KEY],
        true
    );
    assert!(
        r.fake.plugged().is_empty(),
        "nothing is plugged before the write"
    );
    assert!(r.write(1));
    assert!(r.write(2));
    assert_eq!(r.fake.plugged(), [1, 2]);
}

/// 03 S142 fix 1: lowering the count during a Run unplugs the pads above it at once. The old
/// code left pad 2 plugged in with its last report until Stop.
#[test]
fn lowering_the_count_during_a_run_unplugs_pad_2() {
    let r = switch_rig("xbox-lower");
    r.backend.apply_setup(2, true);
    r.output.run_started(RunScope::new());
    assert!(r.write(1));
    assert!(r.write(2));
    assert_eq!(r.fake.plugged(), [1, 2]);
    r.backend.apply_setup(1, true);
    assert_eq!(
        r.fake.plugged(),
        [1],
        "pad 2 is unplugged at once; pad 1 stays"
    );
    assert_eq!(*lock(&r.fake.removed), [2]);
    assert!(!r.write(2), "pad 2 is off in Xbox Setup now");
}
