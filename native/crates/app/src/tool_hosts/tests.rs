// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the four windows' app-side parts over fakes. Nothing here resets a device,
//! installs a driver, reads HidHide, starts a program or opens a page; the only network is a
//! feed function. The real parts are built only by the program, never by these tests.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::Config;
use gremlin_core::updater::TransferEnd;
use gremlin_ui::backends::drivers::Launch;
use gremlin_ui::backends::hidhide::{DillDevices, ModulePhotos, Shell, TesterLink};
use gremlin_ui::backends::reset_devices::ProfileDevices;
use gremlin_ui::backends::update::RustUpdateBackend;
use gremlin_ui::drivers_window::DriversBackend;
use gremlin_ui::hidhide_window::HidHideBackend;
use gremlin_ui::reset_devices::{Device, ResetBackend};
use gremlin_ui::update::UpdateBackend;
use gremlin_ui::window_placement::PlacementBackend;

use super::drivers_tool::{NoLaunch, NoRestart};
use super::hidhide_tool::{AppDillDevices, AppModulePhotos, AppShell, AppTesterPort};
use super::placement::AppPlacement;
use super::reset::{AppProfileDevices, RefusedRunner};
use super::update_tool::{no_feed, NoNetUpdate};
use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "gremlin-tool-hosts-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stick(guid: &str, name: &str) -> DeviceInfo {
    DeviceInfo {
        guid: guid.to_owned(),
        name: name.to_owned(),
        vendor_id: 0x046D,
        product_id: 0xC216,
        axes: Vec::new(),
        button_count: 0,
        hat_count: 0,
        vjoy_id: -1,
        axis_lookup: Vec::new(),
    }
}

fn env_in(dir: &Path, test_mode: bool, sticks: Vec<DeviceInfo>) -> ToolEnv {
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let tester = crate::tester_wiring::tests::inert(dir, &config, &clock);
    ToolEnv {
        test_mode,
        folders: Arc::new(DataFolders::new(dir, Some(Arc::clone(&config)))),
        config,
        clock,
        joysticks: Arc::new(move || sticks.clone()),
        version: "1.2.3".to_owned(),
        exe_dir: dir.to_path_buf(),
        tester,
        hardware: None,
    }
}

struct Profile(OpenDevices);

impl OpenProfile for Profile {
    fn open_devices(&self) -> OpenDevices {
        self.0.clone()
    }
}

fn open_devices() -> OpenDevices {
    OpenDevices {
        inputs: vec![
            ("{AAAAAAAA-0000-0000-0000-000000000001}".to_owned(), true),
            ("{AAAAAAAA-0000-0000-0000-000000000001}".to_owned(), true),
            ("{AAAAAAAA-0000-0000-0000-000000000002}".to_owned(), false),
            ("{AAAAAAAA-0000-0000-0000-000000000003}".to_owned(), true),
        ],
        names: vec![
            (
                "AAAAAAAA-0000-0000-0000-000000000001".to_owned(),
                "Stick A".to_owned(),
            ),
            (
                "AAAAAAAA-0000-0000-0000-000000000002".to_owned(),
                "Stick B".to_owned(),
            ),
            (
                "AAAAAAAA-0000-0000-0000-000000000003".to_owned(),
                String::new(),
            ),
        ],
    }
}

// ---- Reset Devices -----------------------------------------------------------------------

/// The profile's device names: a device with actions and a name counts once; one with no
/// action or no name is left out; then the plugged-in sticks the profile uses.
#[test]
fn profile_device_names_are_the_ones_with_actions_then_the_sticks_in_use() {
    let sticks = Arc::new(|| {
        vec![
            (
                "aaaaaaaa-0000-0000-0000-000000000002".to_owned(),
                "Plugged B".to_owned(),
            ),
            (
                "BBBBBBBB-0000-0000-0000-000000000009".to_owned(),
                "Not used".to_owned(),
            ),
            (
                "AAAAAAAA-0000-0000-0000-000000000001".to_owned(),
                String::new(),
            ),
        ]
    });
    let devices = AppProfileDevices::new(Some(Arc::new(Profile(open_devices()))), sticks);
    assert_eq!(
        devices.names(),
        vec!["Stick A".to_owned(), "Plugged B".to_owned()]
    );
}

#[test]
fn no_open_profile_has_no_device_names() {
    let sticks = Arc::new(|| vec![("X".to_owned(), "Stick".to_owned())]);
    assert!(AppProfileDevices::new(None, sticks).names().is_empty());
}

fn window_device() -> Device {
    Device {
        usb_id: "USB\\VID_046D&PID_C216\\1".to_owned(),
        hid_ids: vec!["HID\\VID_046D&PID_C216\\2".to_owned()],
        name: "Stick".to_owned(),
        windows_name: "Stick".to_owned(),
        vid: 0x046D,
        pid: 0xC216,
        hidden: false,
        in_profile: false,
    }
}

/// Test mode: no devices listed, no game running, and a reset finds nothing to restart.
#[test]
fn test_mode_reset_lists_nothing_and_never_restarts_a_device() {
    let dir = Folder::new("reset");
    let env = env_in(&dir.0, true, Vec::new());
    let backend = reset::build(&env, None);
    let listed = backend.list_devices(&[], &std::collections::HashMap::new());
    assert_eq!(listed, Some(Vec::new()));
    assert_eq!(
        backend.running_games(&["game.exe".to_owned()]),
        Some(Vec::new())
    );
    // Nothing is plugged in, so the device is "not found" and no restart is ever asked for.
    let done = backend.reset(&[window_device()]).expect("answers");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].outcome, "not_found");
}

#[test]
fn the_refused_runner_blocks() {
    use gremlin_os_win::device_reset::{RunError, Runner};
    assert!(matches!(
        RefusedRunner.run(&["x".to_owned()]),
        Err(RunError::Blocked(_))
    ));
}

#[test]
fn the_report_wants_the_testers_expected_file_only_when_it_runs_or_has_one() {
    use gremlin_os_win::device_reset::report::ReportEnv;
    let dir = Folder::new("report-tester");
    let env = env_in(&dir.0, true, Vec::new());
    let report = reset::AppResetReport(env.tester.link.clone());
    // No tester runs and no `expected.json` is there: it is not asked for.
    assert_eq!(report.tester_wants_expected(), Ok(false));
    assert_eq!(report.write_expected(), Ok(()));
}

// ---- Drivers -------------------------------------------------------------------------------

fn versions_of(backend: &dyn DriversBackend) -> Vec<(String, String)> {
    backend.installed_versions().expect("versions")
}

/// Test mode: the three fake drivers read installed (D-AUDIT-Q6-13), no vJoyConfig answers a device, the helper never starts and
/// Windows never restarts; the last two fail plainly, not as a guard (a guard panics the model).
#[test]
fn test_mode_drivers_have_nothing_and_change_nothing() {
    let dir = Folder::new("drivers");
    let env = env_in(&dir.0, true, Vec::new());
    let backend = drivers_tool::build(&env, None);
    assert!(backend.app_dir().is_none());
    let versions = backend.installed_versions().expect("versions");
    assert!(!versions.is_empty());
    // (The fake driver state is process-wide: the test-mode start seeds all three installed
    // (13 S47, D-AUDIT-Q6-13) and `test.set_driver` changes one; the empty registry gives none.)
    gremlin_core::test_drivers::seed_installed();
    let version = |key: &str| {
        versions_of(backend.as_ref())
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap()
    };
    assert!(
        !version("vjoy").is_empty(),
        "vJoy reads installed at test-mode start"
    );
    assert!(!version("hidhide").is_empty(), "HidHide reads installed");
    assert!(!version("vigembus").is_empty(), "ViGEmBus reads installed");
    gremlin_core::test_drivers::set("vjoy", gremlin_core::test_drivers::State::Missing);
    assert_eq!(version("vjoy"), "", "test.set_driver still changes one");
    gremlin_core::test_drivers::set("vjoy", gremlin_core::test_drivers::State::Installed);
    assert_eq!(backend.vjoy_devices().expect("layout"), Vec::new());
    assert_eq!(backend.busy_ids().expect("busy"), Vec::<i64>::new());
    let launch = NoLaunch.launch("helper.exe", "--x");
    assert!(matches!(
        launch,
        Err(gremlin_ui::drivers_window::LaunchError::Failed(_))
    ));
    let restart = gremlin_ui::backends::drivers::Restart::restart(&NoRestart).expect_err("no");
    assert!(!restart.guard);
    assert!(backend.launch("helper.exe", "").is_err());
}

// ---- HidHide -------------------------------------------------------------------------------

#[test]
fn dill_devices_carry_the_labels_python_gave() {
    let mut virtual_pad = stick("V", "vJoy Device");
    virtual_pad.vendor_id = VJOY_VID_REAL;
    virtual_pad.product_id = VJOY_PID_REAL;
    virtual_pad.vjoy_id = 3;
    let list = vec![stick("A", "Real Stick"), virtual_pad];
    let dill = AppDillDevices {
        joysticks: Arc::new(move || list.clone()),
    };
    let found = dill.devices();
    assert_eq!(found[0].label, "Real Stick");
    assert!(!found[0].is_virtual);
    assert_eq!(
        (found[0].vendor_id, found[0].product_id),
        (Some(0x046D), Some(0xC216))
    );
    assert_eq!(found[0].vjoy_id, None);
    assert_eq!(found[1].label, "vJoy 3");
    assert!(found[1].is_virtual);
    assert_eq!(found[1].vjoy_id, Some(3));
    assert_eq!((found[1].vendor_id, found[1].product_id), (None, None));
    assert_eq!(found[1].name, "vJoy Device");
}

const VJOY_VID_REAL: u32 = 0x1234;
const VJOY_PID_REAL: u32 = 0xBEAD;

#[test]
fn the_shell_in_test_mode_only_notes_what_it_was_asked() {
    let shell = AppShell::new(true);
    shell.open_url("https://example.invalid/page");
    assert_eq!(shell.open_game_controllers(), Ok(()));
    assert_eq!(
        shell.asked(),
        vec![
            "https://example.invalid/page".to_owned(),
            "joy.cpl".to_owned()
        ]
    );
}

#[test]
fn the_tester_port_is_the_shared_link() {
    let dir = Folder::new("tester-port");
    let env = env_in(&dir.0, true, Vec::new());
    let port = AppTesterPort(env.tester.link.clone());
    // The tester is not beside the test program; no result was written; no change is known.
    assert_eq!(port.tester_path(), Ok(None));
    assert_eq!(port.last_result(), Ok(None));
    assert_eq!(port.last_hidhide_change(), Ok(None));
    env.tester.link.hidhide_changed("test");
    assert!(port.last_hidhide_change().unwrap().is_some());
}

/// the old module photo: the host's picture for the name; a "vJoy N" module without one
/// takes the generic "vJoy" picture; an empty name or no host is "". The old stand-in answered ""
/// for every module.
#[test]
fn module_photos_follow_the_host_and_fall_back_to_the_vjoy_picture() {
    let photos = AppModulePhotos::over(Arc::new(|name: &str| match name {
        "Stick" => "file:///modules/Stick/device-photo.png?t=1".to_owned(),
        "vJoy" => "file:///modules/vJoy/device-photo.png?t=2".to_owned(),
        _ => String::new(),
    }));
    photos.begin();
    assert_eq!(
        photos.photo("Stick"),
        "file:///modules/Stick/device-photo.png?t=1"
    );
    assert_eq!(
        photos.photo("vJoy 3"),
        "file:///modules/vJoy/device-photo.png?t=2"
    );
    assert_eq!(
        photos.photo("VJOY 1"),
        "file:///modules/vJoy/device-photo.png?t=2"
    );
    assert_eq!(photos.photo("Other"), "");
    assert_eq!(photos.photo(""), "");
    // No host: nothing, as `hardware_profile()` failing.
    assert_eq!(AppModulePhotos::new(None).photo("Stick"), "");
}

/// A reload with R rows asks the host once per module, not once per row, and the next reload
/// (`begin`) reads again so it sees a changed picture. Fails on the old code: `begin` did
/// nothing and `photo` asked the host on every call (5 asks for the 5 rows below, not 2).
#[test]
fn a_reload_reads_each_module_photo_once_and_the_next_reload_reads_again() {
    use std::sync::atomic::AtomicUsize;
    let asked = Arc::new(AtomicUsize::new(0));
    let version = Arc::new(AtomicUsize::new(1));
    let (counter, current) = (Arc::clone(&asked), Arc::clone(&version));
    let photos = AppModulePhotos::over(Arc::new(move |name: &str| {
        counter.fetch_add(1, Ordering::SeqCst);
        format!(
            "file:///modules/{name}/device-photo.png?t={}",
            current.load(Ordering::SeqCst)
        )
    }));
    photos.begin();
    for module in ["Stick", "vJoy 1", "Stick", "vJoy 1", "Stick"] {
        photos.photo(module);
    }
    assert_eq!(asked.load(Ordering::SeqCst), 2, "5 rows, 2 modules");
    version.store(2, Ordering::SeqCst);
    photos.begin();
    assert_eq!(
        photos.photo("Stick"),
        "file:///modules/Stick/device-photo.png?t=2",
        "the next reload sees the change"
    );
    assert_eq!(asked.load(Ordering::SeqCst), 3);
}

/// Test mode: the window's backend answers over the fake driver and the real settings; the
/// divider is saved in the placement setting and read back.
#[test]
fn test_mode_hidhide_answers_over_the_fake_driver_and_saves_the_divider() {
    let dir = Folder::new("hidhide");
    let env = env_in(&dir.0, true, vec![stick("A", "Real Stick")]);
    let backend = hidhide_tool::build(&env);
    backend.ensure_options();
    assert!(!backend.hidhide_managed());
    assert!(backend.load_games().is_empty());
    backend.save_split_share(0.4321);
    assert!((backend.split_share() - 0.4321).abs() < 1e-9);
    backend.open_game_controllers();
}

// ---- window placement ------------------------------------------------------------------------

#[test]
fn placement_registers_its_twelve_settings_and_keeps_a_saved_value() {
    let dir = Folder::new("placement");
    let env = env_in(&dir.0, true, Vec::new());
    let placement = AppPlacement::new(Arc::clone(&env.config));
    placement.ensure();
    assert_eq!(placement.value("window-width"), "1400");
    assert_eq!(placement.value("pane-splits"), "\"{}\"");
    placement.set("window-width", "900");
    placement.set("pane-splits", "\"{\\\"a\\\": 0.5}\"");
    placement.ensure();
    assert_eq!(placement.value("window-width"), "900");
    assert_eq!(placement.value("pane-splits"), "\"{\\\"a\\\": 0.5}\"");
    assert_eq!(placement.value("window-maximized"), "false");
    assert_eq!(placement.main_window_address(), 0);
}

// ---- Update --------------------------------------------------------------------------------------

/// Test mode: the settings are the real ones, offline answers true, the feed is the only
/// answer, nothing starts and the page is only noted.
#[test]
fn test_mode_update_uses_the_feed_and_starts_nothing() {
    let dir = Folder::new("update");
    let env = env_in(&dir.0, true, Vec::new());
    // The program registers every setting at start (SET-REG), the Update window's four too.
    gremlin_core::settings_registry::register_all(&env.config, &env.folders).expect("registered");
    let update = update_tool::build(&env).expect("built");
    assert!(update.offline());
    assert_eq!(update.running_version(), "1.2.3");
    update.set_skipped_version("9.9.9");
    assert_eq!(update.skipped_version(), "9.9.9");
    update.set_pending("2.0.0", "setup.exe");
    assert_eq!(
        update.pending(),
        ("2.0.0".to_owned(), "setup.exe".to_owned())
    );
    let err = update
        .fetch("https://example.invalid/feed", Duration::from_secs(1))
        .expect_err("no network");
    assert_eq!(err, "test mode: no network");
    assert!(!update.start_detached(Path::new("setup.exe"), &[], &dir.0));
}

#[test]
fn the_feed_serves_a_fetch_and_a_download_and_the_asks_are_noted() {
    let dir = Folder::new("update-feed");
    let env = env_in(&dir.0, true, Vec::new());
    let real = RustUpdateBackend::new(
        Arc::clone(&env.config),
        Arc::clone(&env.folders),
        gremlin_ui::backends::update::UpdateFacts {
            running_version: "1.0.0".to_owned(),
            exe_dir: dir.0.clone(),
        },
        Arc::new(gremlin_os_win::http::SystemProxySource),
        Arc::new(gremlin_ui::backends::update::InstallerLauncher::new()),
        Arc::new(update_tool::BrowserOpener),
    )
    .expect("built");
    let update = NoNetUpdate::new(
        real,
        Arc::new(|url: &str| {
            if url.ends_with("/feed") {
                Ok(b"{\"tag\":1}".to_vec())
            } else if url.ends_with("/setup") {
                Ok(vec![7; 10])
            } else {
                Err("not found".to_owned())
            }
        }),
    );
    assert_eq!(
        update.fetch("http://127.0.0.1:1/feed", Duration::from_secs(1)),
        Ok(b"{\"tag\":1}".to_vec())
    );
    let part = dir.0.join("setup.part");
    let seen = Arc::new(Mutex::new(0u64));
    let seen_in = Arc::clone(&seen);
    let end = update.download(
        "http://127.0.0.1:1/setup",
        &part,
        Duration::from_secs(1),
        Arc::new(move |n| *seen_in.lock().expect("lock") = n),
        Arc::new(|| false),
    );
    assert_eq!(end, TransferEnd::Finished);
    assert_eq!(std::fs::read(&part).expect("file"), vec![7; 10]);
    assert_eq!(*seen.lock().expect("lock"), 10);
    let missing = update.download(
        "http://127.0.0.1:1/none",
        &part,
        Duration::from_secs(1),
        Arc::new(|_| {}),
        Arc::new(|| false),
    );
    assert_eq!(missing, TransferEnd::NetworkError("not found".to_owned()));
    let stopped = AtomicBool::new(true);
    let end = update.download(
        "http://127.0.0.1:1/setup",
        &part,
        Duration::from_secs(1),
        Arc::new(|_| {}),
        Arc::new(move || stopped.load(Ordering::SeqCst)),
    );
    assert_eq!(end, TransferEnd::Cancelled);
    update.open_url("https://example.invalid/release");
    assert_eq!(
        update.asked(),
        vec![
            "fetch http://127.0.0.1:1/feed".to_owned(),
            "download http://127.0.0.1:1/setup".to_owned(),
            "download http://127.0.0.1:1/none".to_owned(),
            "download http://127.0.0.1:1/setup".to_owned(),
            "open https://example.invalid/release".to_owned(),
        ]
    );
    // The default feed answers nothing.
    assert!(no_feed()("http://127.0.0.1:1/feed").is_err());
}

/// All four build over the fakes in test mode.
#[test]
fn the_four_backends_build_in_test_mode() {
    let dir = Folder::new("all");
    let env = env_in(&dir.0, true, Vec::new());
    let built = ToolBackends::build(&env, None);
    assert!(built.is_ok());
}
