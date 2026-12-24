// SPDX-License-Identifier: GPL-3.0-only

//! A shared item edited from a box (16 S325, 09 S200; contract EDIT-SHARED 3.7) over the real owners: the Logical
//! Device rows over their file, OSC's rows over the real `OscFiles` (a store in memory). Each test fails on
//! 16572bf54: there is no `edit_shared`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::burst::tests::FakeTurns;
use crate::event::InputType;
use crate::flow_insert::outside::{OutsideOwners, OutsideState};
use crate::flow_insert::shared_edit::{SharedChange, SharedEdit};
use crate::logical_device::LogicalDeviceRows;
use crate::logical_store::{LogicalFile, LogicalFileHooks};
use crate::notices::NoticeHub;
use crate::osc_device::testkit::{self, FakeHub, FakeStore};
use crate::osc_files::OscResult;
use crate::owners::Doc;
use crate::profile_model::{PagePart, ProfileModel, StepKind, StepPlace};
use crate::sync::lock;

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
    folder: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.owners.logical.close();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The owners, read from empty files, with three OSC targets and three Logical Device inputs in memory, then
/// counted as saved, so each test starts clean and in a known order.
fn fixture() -> Fixture {
    static N: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "gremlin-shared-edit-{}-{}",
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
    let owners = OutsideOwners::new(logical, osc.device.clone(), turns.clone());
    for n in 1..=3 {
        owners
            .logical
            .add_unsaved(InputType::JoystickButton, n, &format!("u{n}"))
            .expect("made");
    }
    for (id, name, port) in [
        ("t1", "Lights", 8000),
        ("t2", "Mixer", 9000),
        ("t3", "Stage", 7000),
    ] {
        let target = doc(json!({"id": id, "name": name, "host": "192.168.1.20", "port": port}));
        assert_eq!(osc.device.add_target_unsaved(&target), Ok(true));
    }
    assert!(owners.logical.save_if_dirty("test").expect("LD saved"));
    assert!(osc.device.save_if_dirty("test").expect("OSC saved"));
    assert!(!owners.logical.dirty() && !osc.device.dirty());
    assert_eq!(osc.device.targets_unsaved(), None, "the file holds them");
    turns.run();
    osc.hub.take();
    Fixture {
        owners,
        osc,
        ld_store,
        folder,
    }
}

fn doc(value: Value) -> Doc {
    value.as_object().cloned().expect("an object")
}

/// The targets every reader sees now, as (id, host, port), in order.
fn targets(fx: &Fixture) -> Vec<(String, String, i64)> {
    fx.osc
        .device
        .files
        .read_targets()
        .expect("targets")
        .iter()
        .filter(|t| t["id"].as_str().is_some_and(|id| id.starts_with('t')))
        .map(|t| {
            (
                t["id"].as_str().unwrap_or_default().to_owned(),
                t["host"].as_str().unwrap_or_default().to_owned(),
                t["port"].as_i64().unwrap_or_default(),
            )
        })
        .collect()
}

fn ld_labels(fx: &Fixture) -> Vec<String> {
    fx.owners
        .logical
        .ordered()
        .into_iter()
        .map(|r| r.choice_label())
        .collect()
}

/// What OSC's notices were since the last call.
fn osc_told(fx: &Fixture) -> Vec<Value> {
    fx.osc.hub.take()
}

fn files_written(fx: &Fixture) -> (Option<Doc>, Option<Doc>) {
    (
        lock(&fx.ld_store.doc).clone(),
        lock(&fx.osc.store.doc).clone(),
    )
}

fn mixer_to(host: &str, port: i64) -> SharedEdit {
    SharedEdit::OscTargetAddress {
        id: "t2".to_owned(),
        host: host.to_owned(),
        port,
    }
}

/// 16 S325, 09 S200, answer 2: the Mixer target's host and port change in memory (OSC's file shows `*`; every
/// reader sees the new address at once; nothing is written), OSC's target readers are told, and the restore of
/// `before` gives the list back as it was, in its order. Fails on 16572bf54: no `edit_shared`.
#[test]
fn a_targets_host_and_port_change_in_memory_and_before_restores_the_list_in_order() {
    let fx = fixture();
    let saved = files_written(&fx);
    let was = targets(&fx);
    let change = fx
        .owners
        .edit_shared(&mixer_to("10.0.0.9", 9001))
        .expect("edited");
    assert!(fx.osc.device.dirty(), "OSC's file shows *");
    assert_eq!(files_written(&fx), saved, "nothing is saved");
    assert_eq!(
        targets(&fx),
        [
            ("t1".to_owned(), "192.168.1.20".to_owned(), 8000),
            ("t2".to_owned(), "10.0.0.9".to_owned(), 9001),
            ("t3".to_owned(), "192.168.1.20".to_owned(), 7000),
        ]
    );
    assert_eq!(osc_told(&fx), [json!(["oscServerSettingsChanged"])]);
    fx.owners.restore(&change.before.to_json());
    assert_eq!(targets(&fx), was, "back, in its order");
    fx.owners.restore(&change.after.to_json());
    assert_eq!(targets(&fx)[1].1, "10.0.0.9", "Redo changes it again");
}

/// Risk 1: each side names only the one item edited (the target by id, the input by uid), so the restore touches
/// nothing else; `before` is the item as it was, `after` as edited.
#[test]
fn each_side_names_only_the_item_edited() {
    let fx = fixture();
    let change = fx
        .owners
        .edit_shared(&mixer_to("10.0.0.9", 9001))
        .expect("edited");
    let only_t2 = |state: &OutsideState| {
        state.logical.is_empty()
            && state.osc_inputs.is_empty()
            && state.osc_targets.keys().collect::<Vec<_>>() == ["t2"]
    };
    assert!(only_t2(&change.before) && only_t2(&change.after));
    let side = |state: &OutsideState| state.osc_targets["t2"].clone().expect("there");
    assert_eq!(
        (&side(&change.before)["host"], &side(&change.before)["port"]),
        (&json!("192.168.1.20"), &json!(9000))
    );
    assert_eq!(
        (&side(&change.after)["host"], &side(&change.after)["port"]),
        (&json!("10.0.0.9"), &json!(9001))
    );
    assert_eq!(side(&change.after)["name"], json!("Mixer"), "the name kept");
    let named = fx
        .owners
        .edit_shared(&SharedEdit::LogicalName {
            uid: "u2".to_owned(),
            name: "Gear".to_owned(),
        })
        .expect("renamed");
    for state in [&named.before, &named.after] {
        assert!(state.osc_targets.is_empty() && state.osc_inputs.is_empty());
        assert_eq!(state.logical.keys().collect::<Vec<_>>(), ["u2"]);
    }
}

/// A Logical Device input's name changed from its box (the rows' own rule: the text stripped), in memory (the
/// Logical Device's file shows `*`), and restored in place: input 2 of 3 stays second both ways.
#[test]
fn a_name_is_changed_and_restored_in_place() {
    let fx = fixture();
    let saved = files_written(&fx);
    let change = fx
        .owners
        .edit_shared(&SharedEdit::LogicalName {
            uid: "u2".to_owned(),
            name: "  Gear  ".to_owned(),
        })
        .expect("renamed");
    assert_eq!(ld_labels(&fx), ["Button 1", "Button 2 — Gear", "Button 3"]);
    assert!(
        fx.owners.logical.dirty(),
        "the Logical Device's file shows *"
    );
    assert_eq!(files_written(&fx), saved, "nothing is saved");
    assert_eq!(
        change.before.logical["u2"]
            .as_ref()
            .expect("there")
            .get("user-label"),
        Some(&json!(""))
    );
    assert_eq!(
        change.after.logical["u2"]
            .as_ref()
            .expect("there")
            .get("user-label"),
        Some(&json!("Gear"))
    );
    fx.owners.restore(&change.before.to_json());
    assert_eq!(ld_labels(&fx), ["Button 1", "Button 2", "Button 3"]);
    assert_eq!(
        fx.owners.logical.by_uid("u2").expect("2").to_json(),
        change.before.logical["u2"].clone().expect("there")
    );
    fx.owners.restore(&change.after.to_json());
    assert_eq!(ld_labels(&fx), ["Button 1", "Button 2 — Gear", "Button 3"]);
}

/// A target that went while its value was open (`replace_target_unsaved`'s Ok(false) case) is refused with the
/// box's "can't send" words and nothing changes: no `*`, no notice, the list as it was. A gone input the same.
#[test]
fn a_gone_target_or_input_is_refused_and_nothing_changes() {
    let fx = fixture();
    let was = targets(&fx);
    let refused = fx
        .owners
        .edit_shared(&SharedEdit::OscTargetAddress {
            id: "gone".to_owned(),
            host: "10.0.0.9".to_owned(),
            port: 9001,
        })
        .expect_err("refused");
    assert_eq!(refused, "OSC target gone is not Found.");
    assert_eq!(targets(&fx), was);
    assert!(!fx.osc.device.dirty());
    assert_eq!(fx.osc.device.targets_unsaved(), None);
    assert!(osc_told(&fx).is_empty());
    let refused = fx
        .owners
        .edit_shared(&SharedEdit::LogicalName {
            uid: "nope".to_owned(),
            name: "Gear".to_owned(),
        })
        .expect_err("refused");
    assert_eq!(refused, "Logical Device nope is not Found.");
    assert_eq!(ld_labels(&fx), ["Button 1", "Button 2", "Button 3"]);
    assert!(!fx.owners.logical.dirty());
}

/// The same host and port (`replace_target_unsaved`'s other Ok(false) case) is not a refusal: `before == after`,
/// nothing changed, nothing said, so the caller makes no step (05 S24).
#[test]
fn the_same_address_answers_before_equal_to_after_and_changes_nothing() {
    let fx = fixture();
    let change = fx
        .owners
        .edit_shared(&mixer_to("192.168.1.20", 9000))
        .expect("answered");
    assert_eq!(change.before, change.after);
    assert!(!fx.osc.device.dirty());
    assert!(osc_told(&fx).is_empty());
}

/// `before` and `after` round-trip through D-OWNERS' `OutsideState::to_json` / `from_json`, the page part's shape
/// (`{"logical": {..}, "oscInputs": {}, "oscTargets": {..}}`).
#[test]
fn before_and_after_round_trip_through_the_outside_state_json() {
    let fx = fixture();
    let target = fx
        .owners
        .edit_shared(&mixer_to("10.0.0.9", 9001))
        .expect("edited");
    let name = fx
        .owners
        .edit_shared(&SharedEdit::LogicalName {
            uid: "u3".to_owned(),
            name: "Gear".to_owned(),
        })
        .expect("renamed");
    for SharedChange { before, after } in [&target, &name] {
        for side in [before, after] {
            assert_eq!(&OutsideState::from_json(&side.to_json()), side);
        }
    }
    assert_eq!(
        target.after.to_json(),
        json!({"logical": {}, "oscInputs": {}, "oscTargets": {"t2": {
            "id": "t2", "name": "Mixer", "host": "10.0.0.9", "port": 9001}}})
    );
}

/// 3.7's step: the edit's page part on the one FlowEditor restore; Undo puts the item back in memory, Redo changes
/// it again, one step each.
#[test]
fn an_edit_step_is_undone_and_redone_through_the_one_flow_editor_restore() {
    let fx = fixture();
    let change = fx
        .owners
        .edit_shared(&mixer_to("10.0.0.9", 9001))
        .expect("edited");
    let mut m = ProfileModel::new();
    m.set_page_restore(StepPlace::FlowEditor, Some(fx.owners.page_restore()));
    m.record_step_with_page(
        StepPlace::FlowEditor,
        StepKind::Settings,
        "Edit Mixer: Address",
        PagePart {
            device: None,
            modes: vec![],
            before: change.before.to_json(),
            after: change.after.to_json(),
        },
        |_| Ok(()),
    )
    .expect("one step");
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Edit Mixer: Address")
    );
    m.binding_undo().expect("undone");
    assert_eq!(
        targets(&fx)[1],
        ("t2".to_owned(), "192.168.1.20".to_owned(), 9000)
    );
    m.binding_redo().expect("redone");
    assert_eq!(
        targets(&fx)[1],
        ("t2".to_owned(), "10.0.0.9".to_owned(), 9001)
    );
}
