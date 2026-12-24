// SPDX-License-Identifier: GPL-3.0-only

//! The shared items world over the program's real owners (the test-mode runtime: fake drivers,
//! no window): an edit from a box changes the item in memory only, the next save writes it, and
//! the restore is the insert world's (16 S325; 09 S200; contract edit-on-the-chart 3.7, 6.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use gremlin_core::burst::{Job, Turns};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::event::InputType;
use gremlin_core::flow_insert::outside::OutsideState;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, NoticeHub};
use gremlin_core::owners::Doc;
use gremlin_os_win::osc_discovery::HostInfo;
use serde_json::{json, Value};

use super::*;
use crate::program_owners::{build, OscProfile, OwnerInputs};
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, Runtime, TestInputs};

/// No application: the restore's notices go out at once.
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
}

impl World {
    fn finish(self) {
        self.owners.close();
        self.runtime.shutdown(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The program's owners over a test-mode runtime in a temporary user folder of its own.
fn world(tag: &str) -> World {
    let dir = std::env::temp_dir().join(format!("gremlin-shared-{tag}-{}", std::process::id()));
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
    let owners = build(
        &runtime,
        OwnerInputs {
            notices,
            turns: Arc::new(NoApp),
            profile: Arc::new(NoActions),
            host: Arc::new(FakeHost),
        },
    )
    .expect("the runtime has an engine, a store and OSC's file");
    World {
        dir,
        runtime,
        owners,
    }
}

/// The owners the insert world makes through, over these rows.
fn outside(owners: &ProgramOwners) -> OutsideOwners {
    OutsideOwners::new(
        Arc::clone(&owners.logical),
        Arc::clone(&owners.osc),
        Arc::new(NoApp),
    )
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The keys one side of a page part names: Logical Device inputs, OSC inputs, OSC targets.
fn named(side: &OutsideState) -> [Vec<String>; 3] {
    [
        side.logical.keys().cloned().collect(),
        side.osc_inputs.keys().cloned().collect(),
        side.osc_targets.keys().cloned().collect(),
    ]
}

#[test]
fn a_target_edited_from_a_box_is_in_memory_and_the_next_save_writes_it() {
    // 16 S325, 09 S200 (C-2): Mixer's address changed from one Send OSC box.
    let world = world("target");
    let owners = &world.owners;
    let mixer: Doc = json!({"id": "mixer", "name": "Mixer", "host": "192.168.1.20", "port": 9000})
        .as_object()
        .cloned()
        .unwrap();
    assert_eq!(owners.osc.add_target_unsaved(&mixer), Ok(true));
    assert!(owners.osc.save_if_dirty("Test").unwrap());
    assert_eq!(owners.unsaved(), (false, false));
    let file = owners.osc.file_path().expect("OSC's file");
    let saved = read(&file);
    assert!(saved.contains("192.168.1.20"), "{saved}");
    let outside = outside(owners);
    let shared = AppSharedWorld::new(owners, &outside).unwrap();
    let address = |id: &str| SharedEdit::OscTargetAddress {
        id: id.to_owned(),
        host: "10.0.0.5".to_owned(),
        port: 9001,
    };

    // A target that is gone is refused, and nothing changes.
    let gone = shared.edit_shared(&address("gone")).err();
    assert!(gone.is_some_and(|why| !why.is_empty()));
    assert_eq!(owners.unsaved(), (false, false));

    let change = shared
        .edit_shared(&address("mixer"))
        .expect("Mixer is there");
    // In memory: OSC's side shows `*`, its file is unchanged, every reader sees the new address.
    assert_eq!(owners.unsaved(), (false, true));
    assert_eq!(read(&file), saved);
    let held = |field: &str| {
        owners
            .osc
            .targets_unsaved()
            .expect("the edit waits for the save")
            .into_iter()
            .find(|t| t.get("id") == Some(&json!("mixer")))
            .and_then(|t| t.get(field).cloned())
    };
    assert_eq!(held("host"), Some(json!("10.0.0.5")));
    assert_eq!(held("port").as_ref().and_then(Value::as_i64), Some(9001));
    // The page part names only the target edited: as it was, and as edited.
    for side in [&change.before, &change.after] {
        assert_eq!(named(side), [vec![], vec![], vec!["mixer".to_owned()]]);
    }
    let host = |side: &OutsideState| {
        side.osc_targets["mixer"]
            .as_ref()
            .and_then(|t| t.get("host").cloned())
    };
    assert_eq!(host(&change.before), Some(json!("192.168.1.20")));
    assert_eq!(host(&change.after), Some(json!("10.0.0.5")));

    // The next File › Save Profile writes it into OSC's file.
    assert!(owners.osc.save_if_dirty("Test").unwrap());
    assert_eq!(owners.unsaved(), (false, false));
    assert!(read(&file).contains("10.0.0.5"));

    // Undo after the save: the old address in memory again, and `*` again (D-OWNERS 2).
    let mut restore = shared.restore();
    restore(&change.before.to_json());
    assert_eq!(owners.unsaved(), (false, true));
    assert_eq!(held("host"), Some(json!("192.168.1.20")));
    world.finish();
}

#[test]
fn a_logical_name_edited_from_a_box_is_undone_and_redone_where_it_is() {
    // 16 S325 (answer 2): input 2 of 3 renamed from its box; Undo and Redo keep it second.
    let world = world("logical");
    let owners = &world.owners;
    for number in 1..=3 {
        owners
            .logical
            .add_unsaved(InputType::JoystickButton, number, "")
            .unwrap();
    }
    owners.logical.save("Test").unwrap();
    assert_eq!(owners.unsaved(), (false, false));
    let order = || {
        owners
            .logical
            .ordered()
            .into_iter()
            .map(|row| row.uid)
            .collect::<Vec<_>>()
    };
    let uids = order();
    let second = uids.get(1).cloned().expect("three inputs");
    let name = || owners.logical.by_uid(&second).map(|row| row.user_label);
    let file = owners.logical.file_path().unwrap();
    let saved = read(&file);
    let outside = outside(owners);
    let shared = AppSharedWorld::new(owners, &outside).unwrap();

    let change = shared
        .edit_shared(&SharedEdit::LogicalName {
            uid: second.clone(),
            name: "  Gear lever ".to_owned(),
        })
        .expect("the input is there");
    // In memory: the Logical Device's side shows `*`, its file is unchanged; the label rule
    // (the text stripped) stays its owner's.
    assert_eq!(owners.unsaved(), (true, false));
    assert_eq!(read(&file), saved);
    assert_eq!(name().as_deref(), Some("Gear lever"));
    for side in [&change.before, &change.after] {
        assert_eq!(named(side), [vec![second.clone()], vec![], vec![]]);
    }
    let label = |side: &OutsideState| {
        side.logical[&second]
            .as_ref()
            .and_then(|row| row.get("user-label").cloned())
    };
    assert_eq!(label(&change.before), Some(json!("")));
    assert_eq!(label(&change.after), Some(json!("Gear lever")));

    let mut restore = shared.restore();
    restore(&change.before.to_json());
    assert_eq!(order(), uids, "Undo puts the name back where the input is");
    assert_eq!(name().as_deref(), Some(""));
    restore(&change.after.to_json());
    assert_eq!(order(), uids, "Redo too");
    assert_eq!(name().as_deref(), Some("Gear lever"));
    world.finish();
}

#[test]
fn the_restore_is_the_insert_worlds_so_a_redos_note_reaches_it() {
    // Contract 6.1: one restore per place. Whichever step registered last, an insert's Redo
    // played through the shared world's restore leaves its note where the insert world reads
    // it (`OutsideOwners::take_note`), so the editor's status bar still says it.
    let world = world("note");
    let owners = &world.owners;
    let first = owners
        .logical
        .add_unsaved(InputType::JoystickButton, 1, "")
        .unwrap();
    let outside = outside(owners);
    let shared = AppSharedWorld::new(owners, &outside).unwrap();
    // The insert's input comes back while another control holds its label.
    let mut made = first.to_json();
    made["uid"] = json!("made-by-the-insert");
    made["id"] = json!(2);
    let mut restore = shared.restore();
    restore(&json!({"logical": {"made-by-the-insert": made}}));
    let note = outside.take_note();
    let taken = format!("{} was taken", first.label);
    assert!(
        note.as_deref().is_some_and(|n| n.contains(&taken)),
        "{note:?}"
    );
    world.finish();
}

#[test]
fn only_a_world_over_the_programs_rows_is_installed() {
    let other = world("install-other");
    let world = world("install");
    let owners = &world.owners;
    let mixed = OutsideOwners::new(
        Arc::clone(&owners.logical),
        Arc::clone(&other.owners.osc),
        Arc::new(NoApp),
    );
    assert!(AppSharedWorld::new(owners, &outside(&other.owners)).is_none());
    assert!(AppSharedWorld::new(owners, &mixed).is_none());

    flow_shared::uninstall();
    install(owners, &mixed);
    assert!(
        flow_shared::installed().is_none(),
        "owners that aren't the program's are not installed"
    );
    install(owners, &outside(owners));
    let installed = flow_shared::installed().expect("installed");
    // The installed world edits the program's own rows.
    let row = owners
        .logical
        .add_unsaved(InputType::JoystickButton, 1, "")
        .unwrap();
    installed
        .edit_shared(&SharedEdit::LogicalName {
            uid: row.uid.clone(),
            name: "Gear lever".to_owned(),
        })
        .expect("the input is there");
    assert_eq!(
        owners.logical.by_uid(&row.uid).map(|r| r.user_label),
        Some("Gear lever".to_owned())
    );
    flow_shared::uninstall();
    other.finish();
    world.finish();
}
