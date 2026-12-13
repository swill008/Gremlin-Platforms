// SPDX-License-Identifier: GPL-3.0-only

//! The program's owners over the test-mode runtime (fake drivers, no window, no keyboard).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gremlin_core::burst::Job;
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;
use gremlin_core::owners::FileOwner;
use gremlin_os_win::osc_traffic::Direction;
use serde_json::Map;

use super::*;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, TestInputs};

/// No application: the burst notice goes out at once.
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

#[derive(Default)]
struct FakeProfile(AtomicBool);

impl OscProfile for FakeProfile {
    fn has_osc_actions(&self, _: InputType, _: i64) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

struct FakeHost;

impl HostInfo for FakeHost {
    fn pc_name(&self) -> String {
        "test pc".to_owned()
    }
    fn local_ipv4_addresses(&self) -> Vec<String> {
        vec!["10.1.2.3".to_owned()]
    }
}

struct World {
    dir: PathBuf,
    runtime: Runtime,
    owners: ProgramOwners,
    profile: Arc<FakeProfile>,
}

impl World {
    fn engine(&self) -> &Arc<Engine> {
        self.runtime.engine().unwrap()
    }

    /// The Logical Device's module file, where the store has it.
    fn logical_path(&self) -> PathBuf {
        module_folders::device_dir(
            &self.dir.join("modules"),
            &self.engine().device_context(),
            LOGICAL_WHO,
            UUID_LOGICAL_DEVICE,
        )
        .join(MODULE_JSON)
    }

    fn osc_path(&self) -> PathBuf {
        self.runtime.osc_files().unwrap().owned_paths().remove(0)
    }

    fn finish(self) {
        self.owners.close();
        self.runtime.shutdown(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `before` runs on the user folder after the runtime stands and before the owners are built.
fn world(tag: &str, before: impl FnOnce(&Path)) -> World {
    let dir = std::env::temp_dir().join(format!("gremlin-owners-{tag}-{}", std::process::id()));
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
            clock,
            config,
            notices: Arc::clone(&notices),
            main,
        },
        &Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    before(&dir);
    let profile = Arc::new(FakeProfile::default());
    let owners = build(
        &runtime,
        OwnerInputs {
            notices,
            turns: Arc::new(NoApp),
            profile: Arc::clone(&profile) as Arc<dyn OscProfile>,
            host: Arc::new(FakeHost),
        },
    )
    .expect("the runtime has an engine, a store and OSC's file");
    World {
        dir,
        runtime,
        owners,
        profile,
    }
}

fn make_button(world: &World) {
    world
        .owners
        .logical
        .edit(|rows| rows.create(InputType::JoystickButton, None, None, "", "", None))
        .unwrap();
}

fn make_address(world: &World, address: &str) {
    world
        .owners
        .osc
        .with_rows(|rows| rows.create(InputType::JoystickButton, address, None, None, &Map::new()))
        .unwrap();
}

#[test]
fn test_mode_keeps_this_pcs_key_layout_and_the_table_is_one() {
    // D-J3-TEST-KEY-LAYOUT. Scan code 30 (A) is not in the built-in table: only this PC's
    // layout knows it. A Map to Keyboard action (the wiring's key service), a Macro key step
    // and a keyboard condition all read the owner's layout, so all three resolve it.
    let world = world("keys", |_| {});
    let key = gremlin_core::sync::lock(&world.owners.keys).key_from_code(
        world.owners.key_layout.as_ref(),
        30,
        false,
    );
    assert!(key.is_ok(), "{key:?}");
    assert!(key.unwrap().name().eq_ignore_ascii_case("a"));
    let service = gremlin_core::wiring::KeyService::new(Arc::clone(&world.owners.key_layout));
    let action_key = service
        .key_from_code(30, false)
        .expect("a Map to Keyboard key");
    assert_ne!(action_key.virtual_code, 0);
    // The one owner: the engine's and History's layouts are the same Windows layout.
    assert_eq!(
        key_layout().scan_to_virtual(30),
        world.owners.key_layout.scan_to_virtual(30)
    );
    world.finish();
}

#[test]
fn the_logical_rows_are_filled_from_the_file_and_feedback_reads_the_controls_in_memory() {
    let world = world("logical", |dir| {
        let folder = dir.join("modules").join("Logical Device");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("module.json"),
            r#"{"logical-device": {"controls": [
                {"uid": "abc", "type": "button", "id": 1, "label": "Fire", "user-label": "Trigger"}
            ]}}"#,
        )
        .unwrap();
        // The id file a module folder has (03 S130); the rule checks want it.
        std::fs::write(
            folder.join("device.json"),
            r#"{"format": 1, "id": "F0AF472F8E17493BA1EB7333EE8543F2", "name": "Logical Device"}"#,
        )
        .unwrap();
    });
    let controls = world.engine().logical_controls();
    assert_eq!(controls.len(), 1, "{controls:?}");
    assert_eq!(controls[0].get("uid"), Some(&serde_json::json!("abc")));
    assert_eq!(world.owners.unsaved(), (false, false));
    // An edit not saved yet is in the picker at once (the file does not have it).
    make_button(&world);
    assert_eq!(world.engine().logical_controls().len(), 2);
    assert_eq!(world.owners.unsaved(), (true, false));
    world.finish();
}

#[test]
fn a_module_file_the_store_replaces_is_read_again_by_its_rows() {
    let world = world("replace", |_| {});
    let store = world.runtime.store_host().unwrap();

    make_button(&world);
    world.owners.logical.save("Test").unwrap();
    let logical_path = world.logical_path();
    let one_button = std::fs::read_to_string(&logical_path).unwrap();
    make_button(&world);
    world.owners.logical.save("Test").unwrap();
    assert_eq!(world.owners.logical.controls().len(), 2);

    make_address(&world, "/a");
    world.owners.osc.save("Test").unwrap();
    let osc_path = world.osc_path();
    let one_address = std::fs::read_to_string(&osc_path).unwrap();
    make_address(&world, "/b");
    world.owners.osc.save("Test").unwrap();
    assert_eq!(world.owners.osc.len(), 2);

    // Restore / Undo / History Restore put the older text back through the store.
    store
        .write_text(&logical_path, &one_button, "Test")
        .unwrap();
    assert_eq!(world.owners.logical.controls().len(), 1);
    assert_eq!(
        world.owners.osc.len(),
        2,
        "OSC's file was not the one replaced"
    );
    store.write_text(&osc_path, &one_address, "Test").unwrap();
    assert_eq!(world.owners.osc.len(), 1);
    assert_eq!(world.owners.logical.controls().len(), 1);
    world.finish();
}

#[test]
fn osc_files_owner_saves_the_rows_it_was_given_when_they_changed() {
    let world = world("osc-save", |_| {});
    let files = world.runtime.osc_files().unwrap();
    assert!(!files.save_if_dirty("Test").unwrap(), "nothing changed");
    make_address(&world, "/fire");
    assert!(world.owners.osc.dirty());
    assert!(files.save_if_dirty("Test").unwrap());
    assert!(!world.owners.osc.dirty());
    assert!(std::fs::read_to_string(world.osc_path())
        .unwrap()
        .contains("/fire"));
    world.finish();
}

#[test]
fn the_oscs_rows_ask_the_profile_and_the_monitor_through_the_program() {
    let world = world("ports", |_| {});
    make_address(&world, "/fire");
    let row = world.owners.osc.rows().remove(0);
    assert!(!world.owners.osc.has_actions(row.input_type, row.input_id));
    world.profile.0.store(true, Ordering::SeqCst);
    assert!(world.owners.osc.has_actions(row.input_type, row.input_id));
    // The Monitor's traffic of the one OSC manager: in messages, newest first, once each.
    let traffic = world.engine().osc_manager().shared().traffic().clone();
    traffic.note(Direction::In, "/seen", &[], "", &[]);
    traffic.note(Direction::Out, "/sent", &[], "", &[]);
    assert_eq!(world.owners.osc.seen_addresses(), vec!["/seen".to_owned()]);
    world.finish();
}

#[test]
fn what_the_start_up_read_of_a_module_file_warned_of_is_kept_to_be_told_once() {
    // A Logical Device file that can't be read: one warning, told once the window is up
    // (`Backend.__init__`'s `_tell_load_warnings`); the build used to drop it.
    let world = world("start-warnings", |dir| {
        let folder = dir.join("modules").join("Logical Device");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("module.json"), "{ this is not json").unwrap();
        std::fs::write(
            folder.join("device.json"),
            r#"{"format": 1, "id": "F0AF472F8E17493BA1EB7333EE8543F2", "name": "Logical Device"}"#,
        )
        .unwrap();
    });
    let (logical, osc) = world.owners.take_start_warnings();
    assert_eq!(logical.len(), 1, "{logical:?}");
    assert!(logical[0].contains("can't be read"), "{logical:?}");
    assert!(osc.is_empty(), "{osc:?}");
    assert_eq!(
        world.owners.take_start_warnings(),
        (Vec::new(), Vec::new()),
        "told once"
    );
    // This world holds a damaged module file on purpose: its end-of-test rules check is left out.
    world.engine().rules_off();
    world.finish();
}
