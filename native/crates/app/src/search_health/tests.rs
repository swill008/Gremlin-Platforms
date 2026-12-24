// SPDX-License-Identifier: GPL-3.0-only

//! The Search and Health adapters over the test-mode runtime (fake drivers, no window).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::health::Facts;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{Delivery, MainThread, Notice, NoticeHub, Origin, Topic};
use gremlin_core::sync::lock;
use gremlin_drivers::fakes::{stick_guid, STICK_NAME};
use serde_json::json;

use gremlin_core::binding_edit::device_name;
use gremlin_core::burst::{Job, Turns};
use gremlin_core::event::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::modules::{stored_guid_key, UUID_OSC};
use gremlin_os_win::osc_discovery::HostInfo;

use super::*;
use crate::profile_host::SaveIssue;
use crate::program_owners::{build, OscProfile, OwnerInputs};
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, TestInputs};
use crate::test_mode::guid_text;

/// No application: a burst notice goes out at once.
struct NoApp;

impl Turns for NoApp {
    fn has_app(&self) -> bool {
        false
    }
    fn is_main(&self) -> bool {
        true
    }
    fn next_turn(&self, job: Job) {
        job();
    }
    fn to_main(&self, job: Job) {
        job();
    }
}

struct NoActions;

impl OscProfile for NoActions {
    fn has_osc_actions(&self, _: InputType, _: i64) -> bool {
        false
    }
}

struct NoHost;

impl HostInfo for NoHost {
    fn pc_name(&self) -> String {
        "test pc".to_owned()
    }
    fn local_ipv4_addresses(&self) -> Vec<String> {
        Vec::new()
    }
}

struct World {
    dir: PathBuf,
    runtime: Runtime,
    config: Arc<Config>,
    notices: Arc<dyn NoticeHub>,
    main: Arc<MainJobs>,
    folders: DataFolders,
    clock: Arc<dyn Clock>,
}

fn world(tag: &str) -> World {
    let dir = std::env::temp_dir().join(format!("gremlin-wire2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let runtime = Runtime::build_test_mode(
        TestInputs {
            clock: Arc::clone(&clock),
            config: Arc::clone(&config),
            notices: Arc::clone(&notices),
            main: Arc::clone(&main),
        },
        &Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    let folders = DataFolders::new(dir.clone(), Some(Arc::clone(&config)));
    World {
        dir,
        runtime,
        config,
        notices,
        main,
        folders,
        clock,
    }
}

impl World {
    fn engine(&self) -> &Arc<Engine> {
        self.runtime.engine().unwrap()
    }

    fn profile(&self) -> Arc<ProfileHost> {
        let facts = self.engine().program_facts();
        let env = Arc::new(ProgramProfileEnv::new(
            Arc::clone(&self.config),
            self.runtime.devices().cloned(),
            Arc::downgrade(self.engine()),
            facts,
        ));
        let history = &self
            .runtime
            .history()
            .expect("the program's History")
            .history;
        program_profile(
            env.clone(),
            program_recorder(history, env),
            &self.config,
            &self.notices,
            &self.folders,
            &self.clock,
        )
    }

    /// The open profile over the env the program makes (`install_program`): the module store,
    /// the activity log and the given slot; no Search or Health installed.
    fn profile_over(&self, owners: &ProfileOwnersSlot) -> Arc<ProfileHost> {
        let mut env = ProgramProfileEnv::new(
            Arc::clone(&self.config),
            self.runtime.devices().cloned(),
            Arc::downgrade(self.engine()),
            self.engine().program_facts(),
        )
        .with_owners(owners.clone());
        let store = self.runtime.store_host().expect("the module store");
        env = env.with_store(Arc::clone(store), self.engine().modules_dir());
        env = env.with_activity(Arc::clone(
            self.runtime.activity().expect("the activity log"),
        ));
        let history = &self.runtime.history().expect("History").history;
        let env = Arc::new(env);
        program_profile(
            env.clone(),
            program_recorder(history, env),
            &self.config,
            &self.notices,
            &self.folders,
            &self.clock,
        )
    }

    /// The Logical Device's and OSC's owners, built as the program builds them.
    fn owners(&self) -> Arc<crate::program_owners::ProgramOwners> {
        Arc::new(
            build(
                &self.runtime,
                OwnerInputs {
                    notices: Arc::clone(&self.notices),
                    turns: Arc::new(NoApp),
                    profile: Arc::new(NoActions),
                    host: Arc::new(NoHost),
                },
            )
            .expect("the owners"),
        )
    }

    fn finish(self) {
        self.runtime.shutdown(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_facts_know_the_plugged_in_stick_and_its_name() {
    let w = world("facts");
    let facts = w.engine().program_facts();
    let stick = guid_text(&stick_guid());
    assert!(facts.plugged(&stick, STICK_NAME));
    assert!(!facts.plugged("00000000-0000-0000-0000-000000000000", "x"));
    assert_eq!(facts.device_name(&stick.to_uppercase(), ""), STICK_NAME);
    // The one rule (`binding_edit::device_name`) answers a non-guid with its own text; the
    // facts no longer answer "" (02 S151).
    assert_eq!(facts.device_name("not a guid", ""), "not a guid");
    let labels = ProgramLabels(Arc::clone(&facts));
    let key = gremlin_core::modules::guid_key(&stick);
    assert_eq!(labels.device_name(&json!(key)), STICK_NAME);
    // A part that is no device id reads as its own text: the rule's answer, not Search's own.
    assert_eq!(labels.device_name(&json!("not a guid")), "not a guid");
    assert!(labels
        .input_label(3, &json!(2))
        .is_some_and(|t| t.contains('2')));
    assert_eq!(labels.input_label(99, &json!(1)), None);
    w.finish();
}

/// D-OFFLINE-EDIT (03 S150, S151, 01 S195). Fails on the old code: Open's check was only
/// "plugged in", so a device with a module folder and no stick could not open its page.
#[test]
fn open_goes_to_a_plugged_in_device_or_one_with_a_module_and_to_no_other() {
    let w = world("pages");
    let devices = w.runtime.devices().expect("the device list");
    let pages = ProgramPages(w.engine().device_controls(Arc::clone(devices)));
    let stick = guid_text(&stick_guid());
    assert!(pages.can_open(&stick, STICK_NAME), "plugged in");
    let away = "00000000-0000-0000-0000-0000000000e5";
    assert!(!pages.can_open(away, "Pedals"), "not plugged in, no module");
    let folder = w.engine().modules_dir().join("Pedals");
    std::fs::create_dir_all(&folder).unwrap();
    let id = json!({"format": 1, "id": stored_guid_key(away), "name": "Pedals"});
    std::fs::write(folder.join("device.json"), id.to_string()).unwrap();
    assert!(
        !pages.can_open(away, "Pedals"),
        "a folder with no module file"
    );
    std::fs::write(folder.join(gremlin_core::modules::MODULE_FILE), "{}").unwrap();
    assert!(
        pages.can_open(away, "Pedals"),
        "not plugged in, has a module"
    );
    w.finish();
}

#[test]
fn health_follows_a_device_change_through_the_engine() {
    let w = world("devices");
    let heard = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&heard);
    let changes = EngineDeviceChanges(Arc::downgrade(w.engine()));
    changes
        .follow(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();
    assert_eq!(heard.load(Ordering::SeqCst), 0);
    w.engine().hot_plug_sink().device_change();
    assert_eq!(heard.load(Ordering::SeqCst), 1);
    let gone = EngineDeviceChanges(Weak::new());
    assert!(
        gone.follow(Arc::new(|| {})).is_err(),
        "no engine: it can't be followed"
    );
    w.finish();
}

#[test]
fn the_edit_host_holds_the_notice_until_the_profile_is_let_go() {
    let w = world("edit");
    let host = AppEditHost::new(w.profile());
    let told = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = Arc::clone(&told);
    w.notices.subscribe(
        Topic::ActionsChanged,
        Delivery::Direct,
        Arc::new(move |_| lock(&log).push("notice".to_owned())),
    );
    let first = host.profile_serial();
    assert!(first.is_some());
    let mut saw_model = false;
    let log = Arc::clone(&told);
    host.with_profile(&mut |model, env| {
        saw_model = model.is_some();
        assert!(!env.editing_locked(), "no Run is going");
        env.actions_changed();
        lock(&log).push("inside".to_owned());
    });
    assert!(saw_model);
    assert_eq!(*lock(&told), vec!["inside", "notice"]);
    // Another profile opened: another serial (Search's Undo ends).
    w.profile();
    let profile = w.profile();
    let host = AppEditHost::new(Arc::clone(&profile));
    let before = host.profile_serial();
    profile.open_new();
    assert_ne!(host.profile_serial(), before);
    w.finish();
}

#[test]
fn the_profile_env_names_the_internal_inputs_and_follows_the_run() {
    let w = world("env");
    let env = ProgramProfileEnv::new(
        Arc::clone(&w.config),
        w.runtime.devices().cloned(),
        Arc::downgrade(w.engine()),
        w.engine().program_facts(),
    );
    assert_eq!(
        env.internal_name(&UUID_KEYBOARD.to_uppercase()).as_deref(),
        Some("Keyboard")
    );
    assert_eq!(
        env.internal_name(UUID_LOGICAL_DEVICE).as_deref(),
        Some("Logical Device")
    );
    assert_eq!(
        env.internal_name("11111111-1111-1111-1111-111111111111"),
        None
    );
    let stick = guid_text(&stick_guid());
    assert_eq!(env.connected_name(&stick).as_deref(), Some(STICK_NAME));
    assert_eq!(env.driver_name(&stick), STICK_NAME);
    assert_eq!(
        env.connected_name("22222222-2222-2222-2222-222222222222"),
        None
    );
    assert!(!env.editing_locked());
    assert!(env.options_macro_delay() > 0.0);
    assert!(env.facts().is_some());
    w.finish();
}

/// What a new action takes from the program: nothing without the owners, their answers with.
#[test]
fn the_profile_env_gives_a_new_actions_firsts_from_the_creation_owners() {
    use crate::editor_worlds::creation::CreationFacts;

    struct Firsts;
    impl CreationFacts for Firsts {
        fn logical_first(&self, _: InputType) -> Option<(i64, String)> {
            Some((2, "u2".to_owned()))
        }
        fn ensure_logical(&self, _: InputType) -> Option<(i64, String)> {
            Some((2, "u2".to_owned()))
        }
        fn vjoy_first(&self) -> Option<(i64, Option<i64>)> {
            Some((1, Some(3)))
        }
        fn osc_first_target(&self) -> Option<(String, String)> {
            Some(("t1".to_owned(), "Mixer".to_owned()))
        }
    }

    let w = world("env-creation");
    let make = || {
        ProgramProfileEnv::new(
            Arc::clone(&w.config),
            w.runtime.devices().cloned(),
            Arc::downgrade(w.engine()),
            w.engine().program_facts(),
        )
    };
    let bare = make();
    assert_eq!(bare.vjoy_first(), None);
    assert_eq!(bare.logical_first(InputType::JoystickButton), None);
    assert_eq!(bare.osc_first_target(), None);
    // The slot is filled after the env is made (the owners come later in the start).
    let slot = crate::editor_worlds::creation::CreationSlot::default();
    let env = make().with_creation(slot.clone());
    assert_eq!(env.vjoy_first(), None);
    assert!(slot.set(Arc::new(Firsts)));
    assert_eq!(env.vjoy_first(), Some((1, Some(3))));
    assert_eq!(
        env.logical_first(InputType::JoystickAxis),
        Some((2, "u2".to_owned()))
    );
    assert_eq!(
        env.osc_first_target(),
        Some(("t1".to_owned(), "Mixer".to_owned()))
    );
    w.finish();
}

#[test]
fn both_backends_are_installed_and_search_reads_the_open_profile() {
    let w = world("install");
    let profile = install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        &ProfileOwnersSlot::default(),
    )
    .expect("the program's open profile");
    let search = gremlin_ui::search_window::backend().expect("Search has its backend");
    assert!(
        gremlin_ui::health_window::backend().is_some(),
        "Health has its backend"
    );
    // Nothing broken, and the index answers.
    search.follow();
    assert!(!search.can_undo());
    let index = search_index::current_index().expect("the program's one index");
    assert!(index.wait(Duration::from_secs(5)));
    // A new, empty profile: no rows. Search and Health show the rows of the index they are
    // given; the program's one index holds the profile, folder and sources of whichever test
    // installed first (see `own_index`), so the rows are read from this world's index.
    let own = own_index(&w, &profile);
    assert!(own.wait(Duration::from_secs(5)));
    assert!(own.rows().is_empty());
    own.stop();
    // The notices the index follows reach it (a timer 300 ms after the last one).
    w.notices
        .send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    stop();
    w.finish();
}

/// 04 S-profile-save (`trace("READ"/"SAVE", "Profile", ...)`): a read and a save
/// are lines in the activity log. Fails on the old env: `trace` was the trait's empty default.
#[test]
fn the_profiles_read_and_save_are_traced_in_the_activity_log() {
    let w = world("trace");
    let profile = w.profile_over(&ProfileOwnersSlot::default());
    let path = w.dir.join("traced.xml");
    profile.save(&path).unwrap();
    profile.load(&path).unwrap();
    let dest = w.dir.join("logs.txt");
    w.runtime.activity().unwrap().write_to(&dest).unwrap();
    let text = std::fs::read_to_string(&dest)
        .unwrap()
        .replace("\r\n", "\n");
    let shown = activity_log::shown_path(&path);
    assert!(
        text.contains(&format!("SAVE | Profile | to_xml | {shown} | ok\n")),
        "{text}"
    );
    assert!(
        text.contains(&format!("READ | Profile | from_xml | {shown} | ok\n")),
        "{text}"
    );
    w.finish();
}

/// `module_file.write_text`: a profile written onto a module file goes through the module
/// store (History keeps it, `device.json` follows). Fails on the old env: the file was written
/// as a plain profile file, so no `device.json` was made.
#[test]
fn a_profile_saved_onto_a_module_file_goes_through_the_module_store() {
    let w = world("modfile");
    let profile = w.profile_over(&ProfileOwnersSlot::default());
    let device = w.engine().modules_dir().join("Test Stick");
    std::fs::create_dir_all(&device).unwrap();
    profile.save(&device.join("module.json")).unwrap();
    assert!(device.join("module.json").is_file());
    assert!(
        device.join("device.json").is_file(),
        "the store wrote it: its id file follows"
    );
    // A path that is not a module file is written as a profile file.
    let plain = w.dir.join("plain.xml");
    profile.save(&plain).unwrap();
    assert!(plain.is_file());
    assert!(!w.dir.join("device.json").exists());
    // The made-up module folder (an empty profile, no id) would fail the end-of-test rules.
    std::fs::remove_dir_all(&device).unwrap();
    w.finish();
}

/// `osc_persist.resolve_osc_reference`: a loaded OSC input takes its uid's current number from
/// OSC's rows. Fails on the old env: no lookup, so the input stayed on its saved number.
#[test]
fn a_loaded_osc_input_follows_its_uid_in_oscs_rows() {
    let w = world("osc");
    let slot = ProfileOwnersSlot::default();
    // The profile (and its first model) is made before the owners, as in the program.
    let profile = w.profile_over(&slot);
    let owners = w.owners();
    assert!(slot.set_owners(Arc::clone(&owners)));
    let row = owners
        .osc
        .with_rows(|rows| {
            rows.create(
                InputType::JoystickButton,
                "/fire",
                None,
                None,
                &serde_json::Map::new(),
            )
        })
        .unwrap();
    let uid = row.uid_text().expect("a uid").to_owned();
    let saved_number = row.input_id + 8;
    let action = "11111111-1111-1111-1111-111111111111";
    let xml = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{UUID_OSC}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{saved_number}</input-id><osc-uid>{uid}</osc-uid><binding id=\"{action}\"><behavior>button</behavior></binding></input></inputs><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings><library/><modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    );
    let path = w.dir.join("osc.xml");
    std::fs::write(&path, xml).unwrap();
    profile.load(&path).unwrap();
    let key = |number: i64| {
        gremlin_core::profile_model::InputKey::new(
            UUID_OSC,
            InputType::JoystickButton,
            number,
            "Default",
        )
    };
    profile.with_open(|model| {
        assert!(
            model.input(&key(row.input_id)).is_some(),
            "on its row's number"
        );
        assert!(model.input(&key(saved_number)).is_none());
    });
    owners.close();
    w.finish();
}

/// `Profile._osc_changed`: when OSC's rows change (`oscDeviceModified`,
/// `oscDeviceReloaded`) the open profile's OSC bindings are refreshed: a binding whose input
/// is gone is missing. Fails on the old code: nothing subscribed, so the model kept its
/// old state until it was reloaded.
#[test]
fn the_open_profile_refreshes_its_osc_inputs_when_oscs_rows_change() {
    let w = world("osc-refresh");
    let slot = ProfileOwnersSlot::default();
    let profile = w.profile_over(&slot);
    let owners = w.owners();
    assert!(slot.set_owners(Arc::clone(&owners)));
    let _subscriptions = follow_osc(&profile, w.notices.as_ref());
    let row = owners
        .osc
        .with_rows(|rows| {
            rows.create(
                InputType::JoystickButton,
                "/fire",
                None,
                None,
                &serde_json::Map::new(),
            )
        })
        .unwrap();
    let uid = row.uid_text().expect("a uid").to_owned();
    let action = "11111111-1111-1111-1111-111111111111";
    let xml = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{UUID_OSC}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{}</input-id><osc-uid>{uid}</osc-uid><binding id=\"{action}\"><behavior>button</behavior></binding></input></inputs><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings><library/><modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        row.input_id
    );
    let path = w.dir.join("osc-refresh.xml");
    std::fs::write(&path, xml).unwrap();
    profile.load(&path).unwrap();
    let key = gremlin_core::profile_model::InputKey::new(
        UUID_OSC,
        InputType::JoystickButton,
        row.input_id,
        "Default",
    );
    profile.with_open(|model| assert!(!model.is_osc_missing(&key)));
    // The input is deleted in OSC's page; the notice reaches the open profile.
    owners.osc.with_rows(|rows| rows.delete(&uid)).unwrap();
    w.notices
        .send(Notice::Plain(Topic::OscDeviceModified), Origin::Rust);
    w.main.run_pending();
    profile.with_open(|model| assert!(model.is_osc_missing(&key), "its input is gone"));
    owners.close();
    w.finish();
}

/// `binding_edit._alias`: a device's name is the user's alias for it. Fails on the old env:
/// `alias_name` was "", so the name fell through to the id.
#[test]
fn a_devices_name_in_the_profile_is_the_users_alias() {
    let w = world("alias");
    let slot = ProfileOwnersSlot::default();
    let profile = w.profile_over(&slot);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = crate::program_screens::install_device_names(
        &w.runtime, &w.config, &w.notices, &profile, &root,
    )
    .expect("the device names");
    assert!(slot.set_aliases(Arc::clone(&names.aliases)));
    let uid = "00000000-0000-0000-0000-0000000000a1";
    assert_eq!(names.aliases.set_alias(uid, "My stick").unwrap(), "");
    let host = AppEditHost::new(Arc::clone(&profile));
    let mut shown = String::new();
    host.with_profile(&mut |model, env| {
        shown = device_name(uid, model.as_deref(), env);
    });
    assert_eq!(shown, "My stick");
    w.finish();
}

/// `binding_edit._module_name`: an unplugged device with a Device Library module is named by
/// its module folder's `device.json` name. Fails on the old env: `module_name` was "".
#[test]
fn a_devices_name_in_the_profile_falls_back_to_its_module_folders_name() {
    let w = world("modname");
    let profile = w.profile_over(&ProfileOwnersSlot::default());
    let uid = "00000000-0000-0000-0000-0000000000b2";
    let folder = w.engine().modules_dir().join("Some Folder");
    std::fs::create_dir_all(&folder).unwrap();
    let id = json!({"format": 1, "id": stored_guid_key(uid), "name": "Library Name"});
    std::fs::write(folder.join("device.json"), id.to_string()).unwrap();
    let host = AppEditHost::new(Arc::clone(&profile));
    let mut shown = String::new();
    host.with_profile(&mut |model, env| {
        shown = device_name(uid, model.as_deref(), env);
        // An id with no folder has no module name.
        assert_eq!(env.module_name("00000000-0000-0000-0000-0000000000c3"), "");
    });
    assert_eq!(shown, "Library Name");
    // device.json without a name: the folder's own name (04 S32a).
    let bare = w.engine().modules_dir().join("Bare Folder");
    std::fs::create_dir_all(&bare).unwrap();
    let other = "00000000-0000-0000-0000-0000000000d4";
    std::fs::write(
        bare.join("device.json"),
        json!({"format": 1, "id": stored_guid_key(other)}).to_string(),
    )
    .unwrap();
    host.with_profile(&mut |_, env| {
        assert_eq!(env.module_name(other), "Bare Folder");
    });
    w.finish();
}

/// `profile._failed_file(label, where, error)`: a Save that couldn't write the Logical
/// Device's or OSC's file names its file. Fails on the old env: `other_path` was None, so the
/// message had no "(module.json)".
#[test]
fn a_failed_logical_or_osc_file_save_names_its_file() {
    let w = world("otherpath");
    let slot = ProfileOwnersSlot::default();
    let profile = w.profile_over(&slot);
    let owners = w.owners();
    assert!(slot.set_owners(Arc::clone(&owners)));
    let logical = owners.logical.file_path().unwrap();
    let osc = owners.osc.file_path().expect("OSC's file");
    // A folder where each file belongs: neither can be written.
    std::fs::create_dir_all(&logical).unwrap();
    std::fs::create_dir_all(&osc).unwrap();
    owners
        .logical
        .edit(|rows| rows.create(InputType::JoystickButton, None, None, "", "", None))
        .unwrap();
    owners
        .osc
        .with_rows(|rows| {
            rows.create(
                InputType::JoystickButton,
                "/fire",
                None,
                None,
                &serde_json::Map::new(),
            )
        })
        .unwrap();
    let issue = profile.save(&w.dir.join("p.xml")).unwrap_err();
    let SaveIssue::Incomplete { failed, .. } = issue else {
        panic!("the profile was written, its other files were not: {issue:?}");
    };
    assert_eq!(failed.len(), 2, "{failed:?}");
    assert!(
        failed[0].starts_with("the Logical Device's file (module.json): "),
        "{failed:?}"
    );
    assert!(
        failed[1].starts_with("OSC's file (module.json): "),
        "{failed:?}"
    );
    owners.close();
    w.finish();
}

/// 08 Device Library / Search: the index Search reads holds the Device Library's saved setups
/// (`search_index.library_rows`). Fails on the old code: the program's index was made with no
/// Device Library source, so a saved setup's bindings were never rows ("library" source).
#[test]
fn the_search_index_finds_a_device_library_setups_bindings() {
    use gremlin_core::library::{DiskFs, Library, SetupDraft};

    struct NoEnv;
    impl gremlin_core::library::LibraryEnv for NoEnv {
        fn connected(&self) -> Vec<(String, String)> {
            Vec::new()
        }
        fn set_up(&self) -> Vec<gremlin_core::library::SetUp> {
            Vec::new()
        }
        fn is_built_in_guid(&self, _: &str) -> bool {
            false
        }
        fn internal_inputs(&self) -> Vec<gremlin_core::library::InternalInput> {
            Vec::new()
        }
        fn device_kind(&self, _: &str, _: &str) -> String {
            String::new()
        }
        fn alias(&self, _: &str, default: &str) -> String {
            default.to_owned()
        }
        fn set_alias(&self, _: &str, _: &str) -> String {
            String::new()
        }
        fn remove_device_folder(&self, _: &str, _: &str) -> String {
            String::new()
        }
    }

    let w = world("library-source");
    install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        &ProfileOwnersSlot::default(),
    );
    let index = search_index::current_index().expect("the program's one index");
    assert!(index.wait(Duration::from_secs(5)));
    // A Device Library holding one saved setup with bindings (a Device Pack's own file).
    let library = Library::new(
        Box::new(DiskFs::new(w.dir.join("library"))),
        Box::new(NoEnv),
        Arc::clone(&w.clock),
    );
    let pack = include_bytes!("../../../core/src/device_pack/testdata/imp1_pack.gmap");
    let kept = library.keep_setups(
        "Library Stick",
        "{AAAAAAAA-1111-2222-3333-444455556666}",
        &[SetupDraft {
            name: "Wired".to_owned(),
            origin: "user".to_owned(),
            own: true,
            reason: String::new(),
            holds: vec!["setup".to_owned(), "bindings".to_owned()],
            profiles: Vec::new(),
            vjoys: serde_json::Map::new(),
            covers: None,
            module_file: String::new(),
            pack: pack.to_vec(),
            ..SetupDraft::default()
        }],
        false,
        "Saved",
    );
    assert!(kept.ok, "{}", kept.error);
    let in_library = |index: &SearchIndex| {
        index
            .rows()
            .iter()
            .filter(|row| row.source == "library")
            .count()
    };
    assert_eq!(in_library(&index), 0, "no Device Library source yet");
    let refresh = add_library_source(
        &index,
        Arc::new(library),
        w.engine().program_facts() as Arc<dyn IndexFacts>,
    )
    .expect("the sources are read again");
    assert!(refresh.wait(Duration::from_secs(10)));
    assert!(
        in_library(&index) > 0,
        "the saved setup's bindings are rows"
    );
    stop();
    w.finish();
}

/// Options > Action defaults reach a new action: the program's env reads the four saved
/// numbers (a new Axis Delta, Double Tap, Tempo and Smart Toggle ignored them before).
#[test]
fn the_profile_env_reads_the_saved_action_defaults() {
    let w = world("env-action-defaults");
    // The saved defaults are registered options; the test world doesn't register them.
    let here = w.dir.display().to_string();
    gremlin_core::settings_registry::register_with(&w.config, &here, &here).unwrap();
    let env = ProgramProfileEnv::new(
        Arc::clone(&w.config),
        w.runtime.devices().cloned(),
        Arc::downgrade(w.engine()),
        w.engine().program_facts(),
    );
    let set = |group: &str, name: &str, v: f64| {
        w.config
            .set("action", group, name, gremlin_core::config::Value::Float(v))
            .unwrap();
    };
    set("axis-delta", "threshold", 0.3);
    set("double-tap", "duration", 0.8);
    set("tempo", "duration", 1.25);
    set("smart-toggle", "duration", 2.5);
    let defaults = env.action_defaults();
    assert_eq!(defaults.axis_delta_threshold, Some(0.3));
    assert_eq!(defaults.double_tap_duration, Some(0.8));
    assert_eq!(defaults.tempo_duration, Some(1.25));
    assert_eq!(defaults.smart_toggle_duration, Some(2.5));
    w.finish();
}

// ---- 02 S151: one naming rule on the index Health and Search read (NAMES-E2E) -----------------

const EVO_ID: &str = "03357ca0-a6e3-11f1-8001-444553540000";
/// A second unplugged device the open profile binds, so it does not store `EVO_ID`.
const STICK_OTHER_ID: &str = "0b0b0b0b-1111-2222-3333-444455556666";

/// A profile with one button on `device` mapped to vJoy 1 button 1, plus the given
/// `<devices>` entries.
fn named_profile_xml(device: &str, devices: &str) -> String {
    let action = "11111111-1111-1111-1111-111111111111";
    let start = "22222222-2222-2222-2222-222222222222";
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{{{}}}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"{start}\"><behavior>button</behavior>\
         <connect id=\"33333333-3333-3333-3333-333333333333\" to=\"{action}\"/></binding></input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source>\
         </settings><library>\
         <action id=\"{action}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name>\
         <value>1</value></property><property type=\"int\"><name>vjoy-input-id</name><value>1</value>\
         </property><property type=\"input_type\"><name>vjoy-input-type</name><value>button</value>\
         </property><property type=\"bool\"><name>button-inverted</name><value>False</value></property>\
         <property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>\
         </action></library><modes><mode>Default</mode></modes><scripts/><devices>{devices}</devices></profile>",
        device.to_uppercase()
    )
}

fn stored_device(id: &str, name: &str) -> String {
    format!(
        "<device><device-id>{{{}}}</device-id><device-name>{name}</device-name></device>",
        id.to_uppercase()
    )
}

/// An index made with what [`program_index`] gives the program's (this world's profiles
/// folder, the engine's `program_facts()`, the open profile's load context and holder, the
/// clock), but this test's own. The program's one index (`search_index::current_index`) is
/// made once per test process by whichever test installs first and cannot be reset from
/// here, so a later test reading it would see the first test's profile and folder.
fn own_index(w: &World, profile: &Arc<ProfileHost>) -> Arc<SearchIndex> {
    let folder = w.folders.profiles_dir();
    let mut config = IndexConfig::new(
        move || folder.clone(),
        w.engine().program_facts() as Arc<dyn IndexFacts>,
    );
    config.ctx = profile.load_context();
    config.clock = Arc::clone(&w.clock);
    let open: Arc<ProfileHost> = Arc::clone(profile);
    config.open = Some(open);
    let index = SearchIndex::new(config);
    index.build();
    index
}

/// The open profile's rows, as Search and Health read them, after the program is installed
/// (`install_program`: the program's env, and the engine's facts naming devices for this
/// profile) and the profile is open; returns the profile, this test's index and the rows.
fn open_rows_of(
    w: &World,
    slot: &ProfileOwnersSlot,
    xml: &str,
) -> (
    Arc<ProfileHost>,
    Arc<SearchIndex>,
    Vec<Arc<gremlin_core::search_index::SearchRow>>,
) {
    let profile = install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        slot,
    )
    .expect("the program's open profile");
    let index = own_index(w, &profile);
    assert!(index.wait(Duration::from_secs(5)));
    let path = w.dir.join("names.xml");
    std::fs::write(&path, xml).unwrap();
    profile.load(&path).unwrap();
    index.rebuild_open_from_holder();
    let rows: Vec<_> = index
        .rows()
        .iter()
        .filter(|row| row.source == "open")
        .cloned()
        .collect();
    (profile, index, rows)
}

/// 02 S151, D-NAMES-ONE-PATH: an unplugged device whose name the open profile stores is shown
/// by that name (trimmed) in the Health group header and the Search heading, never by its id.
/// Fails on the old code: `EngineFacts::device_name` answered "" for an unplugged device and
/// `references::device_name` fell back to the id.
#[test]
fn s151_an_unplugged_device_in_the_open_profile_is_named_by_its_stored_name() {
    let w = world("s151-stored");
    let slot = ProfileOwnersSlot::default();
    let xml = named_profile_xml(EVO_ID, &stored_device(EVO_ID, " VKBsim Gladiator EVO R  "));
    let (_profile, index, rows) = open_rows_of(&w, &slot, &xml);
    assert!(!rows.is_empty(), "the binding is a row");
    for row in &rows {
        assert_eq!(row.device_name, "VKBsim Gladiator EVO R");
    }
    index.stop();
    w.finish();
}

/// 02 S151: Search finds the unplugged device's rows by its name. Fails on the old code: the
/// rows carried the id, so "Gladiator" matched nothing.
#[test]
fn s151_search_finds_an_unplugged_devices_rows_by_its_name() {
    let w = world("s151-search");
    let slot = ProfileOwnersSlot::default();
    let xml = named_profile_xml(EVO_ID, &stored_device(EVO_ID, " VKBsim Gladiator EVO R  "));
    let (_profile, index, rows) = open_rows_of(&w, &slot, &xml);
    assert!(!rows.is_empty());
    let labels = ProgramLabels(w.engine().program_facts());
    let query = gremlin_core::search_query::parse("Gladiator", false, false, false);
    for row in &rows {
        assert!(
            gremlin_core::search_query::match_one(row.as_ref(), &query, &labels).is_some(),
            "'Gladiator' finds the row of {}",
            row.device_name
        );
    }
    index.stop();
    w.finish();
}

/// 02 S151 (rule step 2 before step 5): the user's name for the device is shown, once, over the
/// name the profile stored. Fails on the old code: the id was shown.
#[test]
fn s151_the_users_alias_names_an_unplugged_device_exactly_once() {
    let w = world("s151-alias");
    let slot = ProfileOwnersSlot::default();
    let xml = named_profile_xml(EVO_ID, &stored_device(EVO_ID, " VKBsim Gladiator EVO R  "));
    let (profile, index, _) = open_rows_of(&w, &slot, &xml);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = crate::program_screens::install_device_names(
        &w.runtime, &w.config, &w.notices, &profile, &root,
    )
    .expect("the device names");
    assert!(slot.set_aliases(Arc::clone(&names.aliases)));
    assert_eq!(names.aliases.set_alias(EVO_ID, "My EVO R").unwrap(), "");
    index.rebuild_open_from_holder();
    let rows: Vec<_> = index
        .rows()
        .iter()
        .filter(|row| row.source == "open")
        .cloned()
        .collect();
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!(row.device_name, "My EVO R");
    }
    index.stop();
    w.finish();
}

/// 02 S151, D-GG5-ANSWERS: a device nothing knows (never plugged in, no module, no stored
/// name) is shown as "Unnamed device", the rule's last step, never its id.
#[test]
fn s151_a_device_nothing_names_is_an_unnamed_device() {
    let w = world("s151-id");
    let slot = ProfileOwnersSlot::default();
    let xml = named_profile_xml(EVO_ID, "");
    let (_profile, index, rows) = open_rows_of(&w, &slot, &xml);
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!(row.device_name, "Unnamed device");
    }
    index.stop();
    w.finish();
}

/// 02 S151 (rule step 3): a plugged-in device keeps its connected name, ahead of the name the
/// profile stored. Passes on the old code too (a guard that the one path keeps it).
#[test]
fn s151_a_plugged_in_device_shows_its_connected_name() {
    let w = world("s151-plugged");
    let slot = ProfileOwnersSlot::default();
    let stick = guid_text(&stick_guid());
    let xml = named_profile_xml(&stick, &stored_device(&stick, "Old Stick"));
    let (_profile, index, rows) = open_rows_of(&w, &slot, &xml);
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!(row.device_name, STICK_NAME);
    }
    index.stop();
    w.finish();
}

/// Writes `xml` as a profile file in the profiles folder (not the open profile) and waits for
/// `index` to read it; returns that file's rows.
fn other_profile_rows(
    w: &World,
    index: &SearchIndex,
    file: &str,
    xml: &str,
) -> Vec<Arc<gremlin_core::search_index::SearchRow>> {
    let folder = w.folders.profiles_dir();
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(file);
    std::fs::write(&path, xml).unwrap();
    let read = index
        .file_saved(&path)
        .expect("the file is inside the profiles folder");
    assert!(read.wait(Duration::from_secs(10)));
    index
        .rows()
        .iter()
        .filter(|row| row.source == "profile")
        .cloned()
        .collect()
}

/// 02 S151 step 5, user 10a: a binding in a profile that is NOT open, on a device that is
/// unplugged and stored only in that profile with a name, is shown (Search heading, Health
/// group, and found by name) by the name that profile stored. Fails on the old code: the index
/// made that profile's rows with the engine's facts, which answered "" for an unplugged device
/// and fell back to the id (and the open profile, which does not store the device, was the only
/// one ever asked for a stored name).
#[test]
fn s151_a_binding_in_a_profile_that_is_not_open_shows_the_name_that_profile_stored() {
    let w = world("s151-held");
    let slot = ProfileOwnersSlot::default();
    // The open profile has no binding for the device and does not store it.
    let (_profile, index, _) = open_rows_of(&w, &slot, &named_profile_xml(STICK_OTHER_ID, ""));
    let xml = named_profile_xml(EVO_ID, &stored_device(EVO_ID, " VKBsim Gladiator EVO R  "));
    let rows = other_profile_rows(&w, &index, "other.xml", &xml);
    assert!(!rows.is_empty(), "the other profile's binding is a row");
    let labels = ProgramLabels(w.engine().program_facts());
    let query = gremlin_core::search_query::parse("Gladiator", false, false, false);
    for row in &rows {
        assert_eq!(row.device_name, "VKBsim Gladiator EVO R");
        assert!(
            gremlin_core::search_query::match_one(row.as_ref(), &query, &labels).is_some(),
            "'Gladiator' finds the row of {}",
            row.device_name
        );
    }
    index.stop();
    w.finish();
}

/// 02 S151 step 5, user 10a: when the open profile stores a different name for the same device,
/// each profile's rows keep the name of the profile that holds them. Fails on the old code (the
/// id was shown for both).
#[test]
fn s151_each_profiles_rows_show_the_name_their_own_profile_stored() {
    let w = world("s151-held-two");
    let slot = ProfileOwnersSlot::default();
    let open_xml = named_profile_xml(EVO_ID, &stored_device(EVO_ID, "Open Name"));
    let (_profile, index, open_rows) = open_rows_of(&w, &slot, &open_xml);
    let other_xml = named_profile_xml(EVO_ID, &stored_device(EVO_ID, "Held Name"));
    let held_rows = other_profile_rows(&w, &index, "held.xml", &other_xml);
    assert!(!open_rows.is_empty() && !held_rows.is_empty());
    for row in &open_rows {
        assert_eq!(row.device_name, "Open Name");
    }
    for row in &held_rows {
        assert_eq!(row.device_name, "Held Name");
    }
    index.stop();
    w.finish();
}

/// 16 S25, 01 S269: the open profile's loops reach Health through the program's loop source;
/// Fails on old code: no loop source.
#[test]
fn the_program_hands_the_open_profiles_loops_to_health() {
    let w = world("loops");
    let slot = ProfileOwnersSlot::default();
    let looped = named_profile_xml(EVO_ID, "").replace(
        "</action></library>",
        "<connect id=\"44444444-4444-4444-4444-444444444444\" point=\"out\" to=\"11111111-1111-1111-1111-111111111111\"/></action></library>",
    );
    let (profile, index, _) = open_rows_of(&w, &slot, &looped);
    let lines = ProgramLoops(Arc::clone(&profile)).lines();
    assert_eq!(lines.len(), 1, "the one binding loops through its one box");
    assert_eq!(lines[0].boxes, ["11111111-1111-1111-1111-111111111111"]);
    index.stop();
    w.finish();
}
