// SPDX-License-Identifier: GPL-3.0-only

//! The History, Library, Export / Import Device, What's New and edit-lock installs over the
//! test-mode runtime (fake drivers, no window).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;

use super::*;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, TestInputs};
use crate::search_health;

/// The program over its fakes in a temporary folder.
pub(crate) struct World {
    pub(crate) dir: PathBuf,
    pub(crate) runtime: Runtime,
    pub(crate) config: Arc<Config>,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) folders: Arc<DataFolders>,
    pub(crate) clock: Arc<dyn Clock>,
}

pub(crate) fn world(tag: &str) -> World {
    let dir = std::env::temp_dir().join(format!("gremlin-j3-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let folders = Arc::new(DataFolders::new(dir.clone(), Some(Arc::clone(&config))));
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let runtime = Runtime::build_test_mode(
        TestInputs {
            clock: Arc::clone(&clock),
            config: Arc::clone(&config),
            notices: Arc::clone(&notices),
            main,
        },
        &Options {
            user_folder: dir.clone(),
            folders: Some(Arc::clone(&folders)),
            version: "test".to_owned(),
        },
    )
    .unwrap();
    World {
        dir,
        runtime,
        config,
        notices,
        folders,
        clock,
    }
}

impl World {
    pub(crate) fn finish(self) {
        self.runtime.shutdown(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    /// The history, library and pack installs over the program's one open profile.
    pub(crate) fn install(&self) -> ProgramLibrary {
        let profile = search_health::install_program(
            &self.runtime,
            &self.config,
            &self.notices,
            Some(&self.folders),
            &self.clock,
            &search_health::ProfileOwnersSlot::default(),
        )
        .expect("the open profile");
        let names = install_device_names(
            &self.runtime,
            &self.config,
            &self.notices,
            &profile,
            &self.dir,
        )
        .expect("the device names");
        let owners = install_owners(&self.runtime, &self.notices, &profile).expect("the owners");
        install_history_library(HistoryLibraryParts {
            runtime: &self.runtime,
            config: &self.config,
            notices: &self.notices,
            folders: &self.folders,
            clock: &self.clock,
            profile,
            aliases: names.aliases,
            owners,
            install_root: &self.dir,
            version: "1.2.3",
            modules: self.dir.join("modules"),
            test_mode: true,
        })
        .expect("the install")
    }
}

#[test]
fn history_the_library_and_the_pack_window_are_installed() {
    let w = world("install");
    let library = w.install();
    assert!(gremlin_ui::history_window::backend().is_some());
    assert!(gremlin_ui::device_pack_window::backend().is_some());
    // The Device Library's model is made over the owners; with no QML engine (address 0) the
    // context property cannot be set, and nothing else goes wrong.
    assert!(!install_library_model(0, &w.runtime, &w.notices, &library));
    // Models that do not run on a Qt loop here: a refresh and History's Clear reach none.
    gremlin_ui::device_library_model::refresh_all();
    gremlin_ui::device_library_model::history_cleared();
    // The Device Mapping Editor's pairing: the mapped-control models read the open profile.
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        &search_health::ProfileOwnersSlot::default(),
    )
    .expect("the open profile");
    install_device_map_pairing(&w.runtime, &profile, &library);
    assert!(gremlin_ui::mapped_model::pairing().is_some());
    // No QML engine: the model's context property cannot be set.
    assert!(install_updater_model(0).is_none());
    w.finish();
}

#[test]
fn a_module_file_written_through_the_store_is_kept_by_the_programs_history() {
    let w = world("module-history");
    let _library = w.install();
    let store = w.runtime.store().expect("the module store");
    let history = &w.runtime.history().expect("History").history;
    let dir = store
        .ensure_device_dir("Left stick", "00000000-0000-0000-0000-0000000000a1")
        .unwrap();
    let path = dir.join("module.json");
    let changed = store
        .update_path(
            &path,
            &mut |doc| {
                doc.insert("kind".into(), "control.hardware".into());
                doc.insert("device".into(), "Left stick".into());
                true
            },
            "test",
            false,
        )
        .unwrap();
    assert!(changed);
    // A deleted module file is kept (08 S12): the whole file is the entry.
    store.delete_path(&path, "test").unwrap();
    history.flush();
    assert!(
        !history.entries(Some("modules")).is_empty(),
        "the write is a History entry"
    );
    w.finish();
}

#[test]
fn the_edit_lock_follows_the_run() {
    let w = world("lock");
    install_edit_lock(&w.runtime);
    let backend = edit_lock::backend().expect("the lock");
    assert!(!backend.locked(), "nothing runs");
    // The lock follows the one owner's address. No made-up address is stored in it: another
    // test's read of the main window (Save Diagnostics' Running now) would call through it
    // (REVIEW-DIAG4 5).
    assert_eq!(backend.owner(), 0, "no main window backend yet");
    assert_eq!(backend.owner(), backend_owner().unwrap_or(0));
    w.finish();
}

#[test]
fn the_device_names_and_the_viewer_are_installed_over_the_programs_owners() {
    let w = world("names");
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        &search_health::ProfileOwnersSlot::default(),
    )
    .expect("the open profile");
    // The shipped database is read from the program's folder (the repository root here).
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = install_device_names(&w.runtime, &w.config, &w.notices, &profile, &root)
        .expect("the device names");
    assert!(device_names::program().is_some());
    // No alias: the shown name is the default; one set through the owner is read back.
    let key = "00000000-0000-0000-0000-0000000000a1";
    assert_eq!(names.aliases.display_name(key, "Stick").unwrap(), "Stick");
    assert_eq!(names.aliases.set_alias(key, "My stick").unwrap(), "");
    assert_eq!(
        names.aliases.display_name(key, "Stick").unwrap(),
        "My stick"
    );
    // The vJoy Viewer's lists read the same owners.
    let owners = install_owners(&w.runtime, &w.notices, &profile).expect("the owners");
    let before = w.runtime.engine().expect("engine").module_listener_count();
    assert!(install_viewer(
        &w.runtime,
        &w.notices,
        &profile,
        &names,
        &owners,
        &w.dir.join("modules")
    )
    .is_some());
    // The live device states and the Viewer's cards follow the input module feed (two listeners;
    // the Device Bindings rows tint from the first). Old code followed nothing.
    assert_eq!(
        w.runtime.engine().expect("engine").module_listener_count(),
        before + 2
    );
    w.finish();
}

/// An input module event reaches `DeviceLiveState` as the old program's `live_event_args` read it.
/// (Old code had no feed and no such mapping.)
#[test]
fn a_module_event_is_read_for_the_live_device_state_as_python_reads_it() {
    use gremlin_core::event::{Event, HatDirection, InputId, InputType, InputValue};
    let guid = "{12345678-ABCD-4ef0-9a1b-0123456789ab}";
    let make = |event_type, value| Event {
        event_type,
        identifier: InputId::Index(9),
        device_guid: guid.to_owned(),
        mode: String::new(),
        value,
        synthetic: false,
        t_rx: None,
    };
    let button = viewer_live_args(&make(InputType::JoystickButton, InputValue::Button(true)));
    assert_eq!(button.kind, "button");
    assert!(button.pressed);
    assert_eq!(button.identifier, Some(9));
    assert_eq!(button.device_uuid, "12345678-abcd-4ef0-9a1b-0123456789ab");
    assert_eq!(button.value, None);
    let axis = viewer_live_args(&make(InputType::JoystickAxis, InputValue::Axis(-0.5)));
    assert_eq!(
        (axis.kind, axis.value, axis.pressed),
        ("axis", Some(-0.5), false)
    );
    let hat = viewer_live_args(&make(
        InputType::JoystickHat,
        InputValue::Hat(HatDirection::NorthEast),
    ));
    assert_eq!((hat.kind, hat.hat), ("hat", (1, 1)));
    let other = viewer_live_args(&make(InputType::Keyboard, InputValue::Button(true)));
    assert_eq!((other.kind, other.pressed), ("other", false));
}

/// The vJoy Viewer's cards take an input module event as the old program's `viewer_event_args` reads it.
/// (Old code had no feed and no mapping.)
#[test]
fn a_module_event_is_read_for_the_viewer_cards_as_python_reads_it() {
    use gremlin_core::event::{Event, HatDirection, InputId, InputType, InputValue};
    let make = |event_type, value| Event {
        event_type,
        identifier: InputId::Index(3),
        device_guid: "{12345678-ABCD-4ef0-9a1b-0123456789ab}".to_owned(),
        mode: String::new(),
        value,
        synthetic: false,
        t_rx: None,
    };
    let button = viewer_card_args(&make(InputType::JoystickButton, InputValue::Button(false)));
    assert_eq!(
        (button.kind, button.pressed, button.identifier),
        ("button", Some(false), Some(3))
    );
    let axis = viewer_card_args(&make(InputType::JoystickAxis, InputValue::Axis(0.25)));
    assert_eq!(
        (axis.kind, axis.value, axis.pressed),
        ("axis", Some(0.25), None)
    );
    let hat = viewer_card_args(&make(
        InputType::JoystickHat,
        InputValue::Hat(HatDirection::South),
    ));
    assert_eq!((hat.hat, hat.hat_a, hat.hat_b), ("pair", 0.0, -1.0));
    assert_eq!(
        axis.device_key,
        gremlin_core::modules::guid_key("12345678-abcd-4ef0-9a1b-0123456789ab")
    );
}

/// The profile and input-item notices (and the bindings, config and device-name ones) reach the
/// Viewer's models as the old program's numbers 5, 6, 0, 1 and 2. (Old code followed none of them.)
#[test]
fn the_viewers_models_follow_the_hubs_notices_by_python_numbers() {
    use gremlin_core::notices::{Notice, Origin};
    let w = world("viewer-notices");
    let heard: Arc<std::sync::Mutex<Vec<i32>>> = Arc::default();
    let sink = Arc::clone(&heard);
    follow_viewer_notices(
        &w.notices,
        Arc::new(move |code| sink.lock().unwrap().push(code)),
    );
    for notice in [
        Notice::Plain(Topic::ProfileChanged),
        Notice::InputItemChanged(0),
        Notice::Plain(Topic::BindingsChanged),
        Notice::Plain(Topic::ConfigChanged),
        Notice::Plain(Topic::DeviceNamesChanged),
    ] {
        w.notices.send(notice, Origin::Rust);
    }
    assert_eq!(*heard.lock().unwrap(), [5, 6, 0, 1, 2]);
    w.finish();
}

/// The Device Mapping Editor's options host the program installs answers: a side panel's width
/// saved through it is read back (07 S128-S131). The old Rust program never installed the host
/// so the options model answered nothing and the panels were drawn ajar.
#[test]
fn the_editors_options_host_answers_in_the_program() {
    use gremlin_ui::device_map::options as opts;
    use gremlin_ui::device_map_options_model::OptionsHost;
    let w = world("options-host");
    install_device_map_options(&w.config, &w.notices);
    assert!(gremlin_ui::device_map_options_model::is_installed());
    // The same host over the same settings, as the model reaches it.
    let host = ProgramOptionsHost {
        config: Arc::clone(&w.config),
        notices: Arc::clone(&w.notices),
    };
    let fresh = opts::side_panel_state(host.settings(), "layers").unwrap();
    assert_eq!(fresh["width"], serde_json::json!(300));
    assert!(opts::set_side_panel_state(
        host.settings(),
        "layers",
        &serde_json::json!({"width": 345.0, "open": true})
    )
    .unwrap());
    let kept = opts::side_panel_state(host.settings(), "layers").unwrap();
    assert_eq!(kept["width"].as_f64(), Some(345.0));
    assert_eq!(kept["open"], serde_json::json!(true));
    // Options' own titles ("colours" -> "Colors" style capital), and configChanged is a notice.
    assert_eq!(host.group_title("general"), "General");
    assert_eq!(host.entry_title("ui-scale"), "UI scale");
    let heard: Arc<std::sync::atomic::AtomicUsize> = Arc::default();
    let count = Arc::clone(&heard);
    w.notices.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        }),
    );
    host.config_changed();
    assert_eq!(heard.load(Ordering::SeqCst), 1);
    w.finish();
}

/// The mapped lists' watch is installed by the program's start, and `notify_bindings` reaches
/// the notice (no Qt application here: it reports not started, and logs nothing worse).
#[test]
fn the_bindings_notice_and_its_watch_are_installed_by_the_program() {
    let w = world("bindings-notice");
    install_bindings_notice(&w.notices);
    assert!(gremlin_ui::mapped_model::watch_is_installed());
    assert!(bindings().is_some());
    notify_bindings();
    w.finish();
}

/// Every host the editor's models need is installed by the program's own start wiring: after the installs `program.rs` makes, each model has its host.
#[test]
fn every_device_map_host_is_installed_by_the_programs_start_wiring() {
    let w = world("all-hosts");
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        &search_health::ProfileOwnersSlot::default(),
    )
    .expect("the open profile");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = install_device_names(&w.runtime, &w.config, &w.notices, &profile, &root)
        .expect("the device names");
    let owners = install_owners(&w.runtime, &w.notices, &profile).expect("the owners");
    install_device_map_options(&w.config, &w.notices);
    install_bindings_notice(&w.notices);
    install_edit_lock(&w.runtime);
    let _hardware = install_hardware(
        &w.runtime, &w.notices, &profile, &owners, &w.clock, &w.folders, &root, true,
    )
    .expect("the hardware host");
    let _ = &names;
    assert!(gremlin_ui::device_map_options_model::is_installed());
    assert!(gremlin_ui::hardware_profile_model::is_installed());
    assert!(gremlin_ui::mapped_model::watch_is_installed());
    assert!(edit_lock::backend().is_some());
    w.finish();
}

/// Gripe 36 (10 S2): a Device Library left open follows a Delete Device from Home. It read the
/// Library again only for a changed device name, so the deleted device stayed on screen; a
/// module file's change (what the delete writes) now reads it again too.
#[test]
fn an_open_library_reads_again_when_a_module_file_changes() {
    use gremlin_core::notices::{Notice, Origin, Topic};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let w = world("lib-follows");
    let reads = Arc::new(AtomicUsize::new(0));
    let forgets = Arc::new(AtomicUsize::new(0));
    let (counted, forgot) = (Arc::clone(&reads), Arc::clone(&forgets));
    follow_library_changes(
        &w.notices,
        Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }),
        Arc::new(move || {
            forgot.fetch_add(1, Ordering::SeqCst);
        }),
    );
    w.notices
        .send(Notice::Plain(Topic::DeviceNamesChanged), Origin::Rust);
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    w.notices
        .send(Notice::Plain(Topic::ModuleFilesChanged), Origin::Rust);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "a module file change reads the Library again"
    );
    // 10 S78: the readings worded with live facts are read again; old code kept them.
    w.notices
        .send(Notice::Plain(Topic::XboxPadsChanged), Origin::Rust);
    assert_eq!(
        (reads.load(Ordering::SeqCst), forgets.load(Ordering::SeqCst)),
        (3, 3),
        "each notice forgets the readings and reads the Library again"
    );
    w.finish();
}
