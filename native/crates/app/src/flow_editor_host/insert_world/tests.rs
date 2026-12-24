// SPDX-License-Identifier: GPL-3.0-only

//! The program's insert world over the test-mode program (fake drivers, a temporary folder): what an insert's Create
//! makes is in memory (the title's `*`) and only the next save writes it (16 S197, 09 S200; D-Q10 a). Fails on
//! f8c8078d3: there is no insert world.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::{Arc, Mutex};

use gremlin_core::burst::{Job, Turns};
use gremlin_core::flow_insert::plan::FlowPlan;
use gremlin_ui::backends::flow_insert::FlowInsertWorld;
use serde_json::{json, Value};

use super::AppInsertWorld;
use crate::program_screens::tests::world;

const LD_UID: &str = "4f1c0000000000000000000000000abc";

/// The main thread's turns, run by hand.
#[derive(Default)]
struct HeldTurns(Mutex<Vec<Job>>);

impl Turns for HeldTurns {
    fn has_app(&self) -> bool {
        false
    }
    fn is_main(&self) -> bool {
        true
    }
    fn next_turn(&self, job: Job) {
        self.0.lock().unwrap().push(job);
    }
    fn to_main(&self, job: Job) {
        self.0.lock().unwrap().push(job);
    }
}

fn doc(value: Value) -> serde_json::Map<String, Value> {
    value.as_object().cloned().unwrap()
}

/// One missing Logical Device input, OSC input and OSC target, each selected.
fn plan() -> FlowPlan {
    let mut plan = FlowPlan {
        name: "Toggle by mode".to_owned(),
        missing_logical: vec![("button".to_owned(), 3, LD_UID.to_owned())],
        osc_inputs: vec![doc(
            json!({"uid": "u1", "type": "button", "id": 1, "label": "/fader/1"}),
        )],
        osc_targets: vec![doc(
            json!({"id": "t1", "name": "Mixer", "host": "192.168.1.20", "port": 9000}),
        )],
        ..FlowPlan::default()
    };
    plan.choices = plan.first_choices();
    plan
}

fn file_text(path: Option<std::path::PathBuf>) -> String {
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

#[test]
fn the_app_world_makes_in_memory_and_the_next_save_writes_it() {
    let w = world("insert-world");
    let library = w.install();
    let owners = Arc::clone(&library.owners);
    let insert = AppInsertWorld::new(
        Arc::clone(&library.store),
        &owners,
        Arc::new(HeldTurns::default()),
    );
    let made = insert.make_outside(&plan()).expect("made");
    assert!(!made.is_empty());
    assert_eq!(
        owners.unsaved(),
        (true, true),
        "the title's * (Logical Device, OSC)"
    );
    let ld_file = || file_text(owners.logical.file_path().ok());
    let osc_file = || file_text(owners.osc.file_path());
    assert!(!ld_file().contains(LD_UID) && !osc_file().contains("\"t1\""));
    // The world's facts read the target made in memory (every reader goes through OSC's file owner).
    let here = insert.box_facts(&[]).osc_targets_here;
    assert!(here.iter().any(|t| t["id"] == json!("t1")), "{here:?}");
    // File › Save Profile's step (`search_health::save_other`): each file written once.
    assert!(owners.logical.save_if_dirty("").unwrap());
    assert!(owners.osc.save_if_dirty("").unwrap());
    assert_eq!(owners.unsaved(), (false, false));
    assert!(ld_file().contains(LD_UID));
    assert!(osc_file().contains("\"t1\"") && osc_file().contains("/fader/1"));
    w.finish();
}

#[test]
fn the_app_worlds_restore_takes_out_and_puts_back() {
    let w = world("insert-restore");
    let library = w.install();
    let owners = Arc::clone(&library.owners);
    let insert = AppInsertWorld::new(
        Arc::clone(&library.store),
        &owners,
        Arc::new(HeldTurns::default()),
    );
    let made = insert.make_outside(&plan()).expect("made");
    let part = made.page_part().expect("a part");
    let mut restore = insert.restore();
    restore(&part.before);
    assert!(owners.logical.by_uid(LD_UID).is_none() && owners.osc.by_uid("u1").is_none());
    restore(&part.after);
    assert!(owners.logical.by_uid(LD_UID).is_some() && owners.osc.by_uid("u1").is_some());
    insert.take_back(&made);
    assert!(owners.logical.by_uid(LD_UID).is_none());
    assert_eq!(insert.take_note(), None);
    w.finish();
}
