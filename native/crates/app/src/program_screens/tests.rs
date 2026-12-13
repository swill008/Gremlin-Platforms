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
        )
        .expect("the open profile");
        let history = self.runtime.history().expect("History");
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
            record: search_health::program_recorder(&history.history),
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
    assert_eq!(backend.owner(), 0, "no main window backend yet");
    set_backend_owner(7);
    assert_eq!(backend.owner(), 7);
    set_backend_owner(0);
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

/// An input module event reaches `DeviceLiveState` as Python's `live_event_args` read it.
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

/// The vJoy Viewer's cards take an input module event as Python's `viewer_event_args` reads it.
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
/// Viewer's models as Python's numbers 5, 6, 0, 1 and 2. (Old code followed none of them.)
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
/// (only `python.rs` did), so the options model answered nothing and the panels were drawn ajar.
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

/// Every host the editor's models need is installed by the program's own start wiring (not only
/// by the hybrid's `python.rs`): after the installs `program.rs` makes, each model has its host.
#[test]
fn every_device_map_host_is_installed_by_the_programs_start_wiring() {
    let w = world("all-hosts");
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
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

/// What `ui/src/python.rs` sets up for the screens, and where the Rust program does the same:
/// (the call in `python.rs`, a text that must occur in the program's own source under
/// `native/crates/app/src`).
const WIRED: &[(&str, &str)] = &[
    ("binding_catalog::set_backend", "edit_lock::set_backend"),
    (
        "device_map_options_model::set_host",
        "device_map_options_model::set_host",
    ),
    ("mapped_model::set_pairing", "device_map_pairing::install"),
    ("mapped_model::set_watch", "mapped_model::set_watch"),
    ("hardware_profile_model::set_host", "hardware_host::install"),
    ("device_photo_model::set_host", "install_photo"),
    ("xbox_setup::set_backend", "xbox_setup::install"),
    ("option_models::set_backend", "option::install"),
    ("update::set_backend", "update::set_backend"),
    ("calibration::set_backend", "calibration::install"),
    ("reset_devices::set_backend", "reset_devices::install"),
    ("options_window::set_backend", "options_window::set_backend"),
    ("drivers_window::set_backend", "drivers::install"),
    ("hidhide_window::set_backend", "hidhide::install"),
    ("history_window::set_backend", "history::install"),
    (
        "screen_saver_state::set_backend",
        "backend::install(Arc::clone(&backend))",
    ),
    (
        "auto_mapping_tool_window::set_backend",
        "auto_mapping::install",
    ),
    ("scripts_window::set_backend", "scripts::install"),
    ("live_debug_model::set_log_backend", "live_log::install"),
    ("live_debug_model::set_monitor_backend", "live_log::install"),
    ("trace_model::set_backend", "trace::install"),
    ("diagnostics_model::set_backend", "diagnostics::install"),
    ("debug_mode_model::set_backend", "debug_mode::install"),
    ("xbox_device_window::set_backend", "xbox_page::install"),
    ("device_pack_window::set_backend", "device_pack::install"),
    (
        "osc_monitor_window::set_monitor_backend",
        "osc_monitor::install",
    ),
    ("osc_monitor_window::set_card_backend", "osc_card::install"),
    ("osc_server_window::set_backend", "osc_server::install"),
    (
        "osc_companion_window::set_backend",
        "osc_companion::install",
    ),
    ("osc_feedback_window::set_backend", "osc_feedback::install"),
    (
        "input_viewer_window::set_backend",
        "backends::viewer::{install",
    ),
    ("main_window::hosts::install_facts", "main_backend::install"),
    (
        "input_listener_python::set_factory",
        "listener_host::install",
    ),
];

/// What only the hybrid's Python bridge needs (it goes with `python.rs`): the call and why.
const HYBRID_ONLY: &[(&str, &str)] = &[
    (
        "diagnostics_model::set_worker_starter",
        "lists the worker in Python's thread list (TMP-61)",
    ),
    (
        "drivers_window::set_test_hooks",
        "the Python-driven test's poll hooks",
    ),
    (
        "py_log::install",
        "routes the Rust log into Python's logging",
    ),
];

/// Every program source file under `dir` that is not a test file.
fn program_sources(dir: &Path, out: &mut String) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                program_sources(&path, out);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                out.push_str(&text);
            }
        }
    }
}

// TEMP (TMP-990): removed at GATE-DEL (python.rs is deleted); the stronger form is
// `every_device_map_host_is_installed_by_the_programs_start_wiring` above.
/// A source scan: every setup call in the hybrid's `ui/src/python.rs` (a `set_host`,
/// `set_backend`, `set_watch`, `set_pairing`, `install`... of a ui model) has its counterpart in
/// the Rust program, or is listed hybrid-only with the reason. Fails on an unlisted new call, and
/// on a program wiring that is gone. (Before WIRE-HOSTS the options host, the mapped models'
/// watch were set only by `python.rs`.)
#[test]
fn every_python_rs_setup_call_has_a_program_counterpart() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let Ok(python) = std::fs::read_to_string(manifest.join("../ui/src/python.rs")) else {
        return; // GATE-DEL has deleted it: nothing left to compare.
    };
    let mut program = String::new();
    program_sources(&manifest.join("src"), &mut program);
    // The calls `python.rs` makes: `crate::<module path>::<setup fn>(`.
    let setup = [
        "set_host",
        "set_backend",
        "set_watch",
        "set_pairing",
        "set_log_backend",
        "set_monitor_backend",
        "set_card_backend",
        "set_factory",
        "set_worker_starter",
        "set_test_hooks",
        "install",
        "install_facts",
    ];
    let mut found: Vec<String> = Vec::new();
    let mut rest = python.as_str();
    while let Some(at) = rest.find("crate::") {
        rest = &rest[at + "crate::".len()..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
            .unwrap_or(rest.len());
        let path = &rest[..end];
        if !rest[end..].starts_with('(') {
            continue;
        }
        let Some((module, function)) = path.rsplit_once("::") else {
            continue;
        };
        if setup.contains(&function) && !module.starts_with("facade") {
            let call = format!("{module}::{function}");
            if !found.contains(&call) {
                found.push(call);
            }
        }
    }
    assert!(found.len() > 25, "the scan found too few calls: {found:?}");
    for call in &found {
        let wired = WIRED.iter().find(|(c, _)| c == call);
        let hybrid = HYBRID_ONLY.iter().find(|(c, _)| c == call);
        match (wired, hybrid) {
            (Some((_, needle)), _) => assert!(
                program.contains(needle),
                "python.rs calls {call}, the program must call `{needle}` and does not"
            ),
            (None, Some(_)) => {}
            (None, None) => panic!(
                "python.rs calls {call}: list it in WIRED (with the program's call) or in \
                 HYBRID_ONLY (with the reason)"
            ),
        }
    }
}
