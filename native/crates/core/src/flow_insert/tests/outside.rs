// SPDX-License-Identifier: GPL-3.0-only

//! An insert's outside part over the real owners (contract D-OWNERS 1.4, 2): the Logical Device rows over their
//! file, OSC's rows over the real `OscFiles` (a store in memory), and a profile model whose one Undo list carries
//! the part. Each test fails on f8c8078d3: there is no `OutsideOwners`, and OSC's targets are never held in memory.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::burst::tests::FakeTurns;
use crate::flow_insert::outside::{MadeOutside, OutsideOwners};
use crate::flow_insert::plan::FlowPlan;
use crate::flow_insert::InsertChoices;
use crate::logical_device::LogicalDeviceRows;
use crate::logical_store::{LogicalFile, LogicalFileHooks};
use crate::notices::NoticeHub;
use crate::osc_device::testkit::{self, FakeHub, FakeStore};
use crate::osc_files::OscResult;
use crate::owners::{Doc, OscFilesOwner};
use crate::profile_model::{ProfileModel, StepKind, StepPlace};
use crate::sync::lock;

const LD_UID: &str = "4f1c0000000000000000000000000abc";

struct Hooks(PathBuf);

impl LogicalFileHooks for Hooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(self.0.clone())
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        Ok(self.0.clone())
    }
}

struct Fixture {
    owners: OutsideOwners,
    osc: testkit::Fixture,
    ld_store: Arc<FakeStore>,
    turns: Arc<FakeTurns>,
    folder: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.owners.logical.close();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn fixture() -> Fixture {
    static N: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "gremlin-insert-outside-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let turns = FakeTurns::new(true);
    let hub: Arc<dyn NoticeHub> = Arc::new(FakeHub::default());
    let ld_store = Arc::new(FakeStore {
        doc: Mutex::new(None),
    });
    let file = Arc::new(LogicalFile::new(
        ld_store.clone(),
        Arc::clone(&hub),
        Arc::new(Hooks(folder.join("Logical Device").join("module.json"))),
    ));
    let n = Arc::new(AtomicU64::new(0));
    let ids = Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1));
    let logical = LogicalDeviceRows::new(ids, file, hub, turns.clone());
    logical.load_file().expect("the Logical Device reads");
    let osc = testkit::fixture(None, false);
    osc.device.load_file().expect("OSC reads");
    turns.run();
    osc.hub.take();
    Fixture {
        owners: OutsideOwners::new(logical, osc.device.clone(), turns.clone()),
        osc,
        ld_store,
        turns,
        folder,
    }
}

fn doc(value: Value) -> Doc {
    value.as_object().cloned().expect("an object")
}

/// A plan naming one missing Logical Device input, OSC input and OSC target, each selected (D-PLAN's
/// `first_choices` form: the box's names and the target's id).
fn plan(osc_address: &str) -> FlowPlan {
    let osc_row = doc(json!({"uid": "u1", "type": "button", "id": 1, "label": osc_address}));
    let target = doc(json!({"id": "t1", "name": "Mixer", "host": "192.168.1.20", "port": 9000}));
    let mut plan = FlowPlan {
        name: "Toggle by mode".to_owned(),
        missing_logical: vec![("button".to_owned(), 3, LD_UID.to_owned())],
        osc_inputs: vec![osc_row],
        osc_targets: vec![target],
        ..FlowPlan::default()
    };
    plan.choices = plan.first_choices();
    plan
}

fn target_ids(fx: &Fixture) -> Vec<String> {
    fx.osc
        .device
        .files
        .read_targets()
        .expect("targets")
        .iter()
        .map(|t| t["id"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn all_there(fx: &Fixture) -> (bool, bool, bool) {
    (
        fx.owners.logical.by_uid(LD_UID).is_some(),
        fx.osc.device.by_uid("u1").is_some(),
        target_ids(fx).contains(&"t1".to_owned()),
    )
}

fn saved_anything(fx: &Fixture) -> bool {
    lock(&fx.ld_store.doc).is_some() || lock(&fx.osc.store.doc).is_some()
}

/// What OSC's notices were since the last call (the Logical page hears the rows' own burst notice).
fn osc_told(fx: &Fixture) -> Vec<Value> {
    fx.osc.hub.take()
}

/// 16 S197, 09 S200, D-Q10 a: Insert makes what the box selected, in memory only; the title's `*` shows (both
/// owners dirty) and no file is written.
#[test]
fn make_creates_what_the_choices_select_and_saves_nothing() {
    let fx = fixture();
    let made = fx.owners.make(&plan("/fader/1")).expect("made");
    assert_eq!(
        (
            made.logical.len(),
            made.osc_inputs.len(),
            made.osc_targets.len()
        ),
        (1, 1, 1)
    );
    assert_eq!(all_there(&fx), (true, true, true));
    assert!(fx.owners.logical.dirty() && fx.osc.device.dirty());
    assert!(!saved_anything(&fx), "nothing is saved");
    assert_eq!(
        osc_told(&fx),
        [
            json!(["oscDeviceModified"]),
            json!(["oscServerSettingsChanged"])
        ]
    );
}

/// S196's rule for every Create: what the box cleared is not made.
#[test]
fn a_cleared_create_makes_nothing_of_it() {
    let fx = fixture();
    let mut plan = plan("/fader/1");
    plan.choices = InsertChoices::default();
    let made = fx.owners.make(&plan).expect("made");
    assert!(made.is_empty());
    assert_eq!(made.page_part(), None);
    assert_eq!(all_there(&fx), (false, false, false));
    assert!(!fx.owners.logical.dirty() && !fx.osc.device.dirty());
}

/// All or nothing: the OSC input can't be made (no address), so the Logical Device input made before it is taken
/// out again and OSC's own refusal is the answer.
#[test]
fn make_is_all_or_nothing() {
    let fx = fixture();
    let refused = fx.owners.make(&plan("")).expect_err("refused");
    assert!(!refused.is_empty());
    assert_eq!(all_there(&fx), (false, false, false));
}

/// 16 S198, D-Q2 a: one Undo of the insert's step takes the made things out with the model part; Redo puts them
/// back with the same uids and ids.
#[test]
fn the_page_part_takes_out_on_undo_and_puts_back_on_redo() {
    let fx = fixture();
    let made = fx.owners.make(&plan("/fader/1")).expect("made");
    let mut m = ProfileModel::new();
    m.set_page_restore(StepPlace::FlowEditor, Some(fx.owners.page_restore()));
    let part = made.page_part().expect("a part");
    m.record_step_with_page(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Insert Toggle by mode",
        part,
        |m| m.make_modes_for_insert(&["Landing".to_owned()]),
    )
    .expect("one step");
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Insert Toggle by mode")
    );
    m.binding_undo().expect("undone");
    assert!(!m.mode_exists("Landing"));
    assert_eq!(all_there(&fx), (false, false, false));
    m.binding_redo().expect("redone");
    assert!(m.mode_exists("Landing"));
    assert_eq!(all_there(&fx), (true, true, true));
    assert_eq!(
        fx.owners.logical.by_uid(LD_UID).expect("back").to_json(),
        made.logical[0]
    );
    assert_eq!(
        fx.osc.device.by_uid("u1").expect("back").to_json(),
        made.osc_inputs[0]
    );
    assert!(!saved_anything(&fx), "Undo and Redo save nothing either");
}

/// The restore runs while the profile is held: it says OSC's notices only on the next main-thread turn.
#[test]
fn the_restore_says_its_notices_on_the_next_turn() {
    let fx = fixture();
    let made = fx.owners.make(&plan("/fader/1")).expect("made");
    fx.turns.run();
    osc_told(&fx);
    let part = made.page_part().expect("a part");
    fx.owners.restore(&part.before);
    assert_eq!(all_there(&fx), (false, false, false));
    assert!(osc_told(&fx).is_empty(), "nothing said under the lock");
    fx.turns.run();
    assert_eq!(
        osc_told(&fx),
        [
            json!(["oscDeviceModified"]),
            json!(["oscServerSettingsChanged"])
        ]
    );
}

/// The step was refused after Create: everything made goes again.
#[test]
fn take_back_takes_everything_made_out_again() {
    let fx = fixture();
    let made = fx.owners.make(&plan("/fader/1")).expect("made");
    fx.owners.take_back(&made);
    assert_eq!(all_there(&fx), (false, false, false));
}

/// The lead's Q4 d: a Redo whose label another input took meanwhile comes back under the next free label, and the
/// status bar's sentence says so, once.
#[test]
fn a_redo_whose_label_was_taken_leaves_a_note_for_the_status_bar() {
    let fx = fixture();
    let made = fx.owners.make(&plan("/fader/1")).expect("made");
    let part = made.page_part().expect("a part");
    fx.owners.restore(&part.before);
    let label = made.logical[0]["label"]
        .as_str()
        .expect("a label")
        .to_owned();
    fx.owners
        .logical
        .edit(|rows| {
            rows.create(
                crate::event::InputType::JoystickButton,
                Some(7),
                Some(&label),
                "",
                "",
                None,
            )
        })
        .expect("another input takes the label");
    fx.owners.restore(&part.after);
    let back = fx.owners.logical.by_uid(LD_UID).expect("back");
    assert_ne!(back.label, label);
    assert_eq!(
        fx.owners.take_note(),
        Some(format!(
            "{label} was taken, so the input came back as {}.",
            back.label
        ))
    );
    assert_eq!(fx.owners.take_note(), None, "said once");
}

/// MadeOutside's page part: no device, no modes, the same lists on both sides, "made" false then true.
#[test]
fn the_page_part_is_the_same_lists_made_false_then_true() {
    let made = MadeOutside {
        logical: vec![json!({"uid": LD_UID})],
        ..MadeOutside::default()
    };
    let part = made.page_part().expect("a part");
    assert_eq!((part.device, part.modes.len()), (None, 0));
    assert_eq!(part.before["made"], json!(false));
    assert_eq!(part.after["made"], json!(true));
    assert_eq!(part.before["logical"], part.after["logical"]);
}
