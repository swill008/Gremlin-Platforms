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

use super::*;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, TestInputs};
use crate::test_mode::guid_text;

struct World {
    dir: PathBuf,
    runtime: Runtime,
    config: Arc<Config>,
    notices: Arc<dyn NoticeHub>,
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
            main,
        },
        &Options {
            no_hooks: true,
            user_folder: dir.clone(),
            folders: None,
        },
    )
    .unwrap();
    let folders = DataFolders::new(dir.clone(), Some(Arc::clone(&config)));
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
            env,
            program_recorder(history),
            &self.config,
            &self.notices,
            &self.folders,
            &self.clock,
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
    assert!(ProgramPlugged(Arc::clone(&facts)).plugged(&stick, STICK_NAME));
    assert!(
        !ProgramPlugged(Arc::clone(&facts)).plugged("00000000-0000-0000-0000-000000000000", "x")
    );
    assert_eq!(facts.device_name(&stick.to_uppercase()), STICK_NAME);
    assert_eq!(facts.device_name("not a guid"), "");
    let labels = ProgramLabels(Arc::clone(&facts));
    let key = gremlin_core::modules::guid_key(&stick);
    assert_eq!(labels.device_name(&json!(key)), Some(STICK_NAME.to_owned()));
    assert!(labels
        .input_label(3, &json!(2))
        .is_some_and(|t| t.contains('2')));
    assert_eq!(labels.input_label(99, &json!(1)), None);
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
    install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
    );
    let search = gremlin_ui::search_window::backend().expect("Search has its backend");
    let health = gremlin_ui::health_window::backend().expect("Health has its backend");
    // A new, empty profile: no rows, nothing broken, and the index answers.
    search.follow();
    assert!(search.rows().is_empty());
    assert!(health.rows().is_empty());
    assert!(!search.can_undo());
    let index = search_index::current_index().expect("the program's one index");
    assert!(index.wait(Duration::from_secs(5)));
    // The notices the index follows reach it (a timer 300 ms after the last one).
    w.notices
        .send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    stop();
    w.finish();
}
