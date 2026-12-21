// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve's live dot over the test-mode engine (fake driver, the Test Stick's input
//! module) and the fake Qt objects: events travel the real path (driver queue, pump, the
//! modules' claim gate, the module feed).

use gremlin_core::profile_model::{InputKey, ItemRef};
use gremlin_drivers::events::{INPUT_AXIS, INPUT_BUTTON};
use gremlin_drivers::fakes::{stick_axis_raw, stick_guid};
use gremlin_ui::action_editor_backend::Record;
use gremlin_ui::profile_qml::bindings::BindingAt;

use super::*;
use crate::editor_worlds::testkit::{kit, FakePort, Kit};
use crate::test_mode::guid_text;

fn record(handle: Handle, item: ItemRef) -> Record {
    Record {
        handle,
        tag: "response-curve".to_owned(),
        at: BindingAt {
            item,
            root: "root".to_owned(),
        },
        node: 0,
        parent: None,
        action: String::new(),
        enumeration_index: 0,
        pending: None,
        released: Vec::new(),
    }
}

struct World {
    port: Arc<FakePort>,
    kit: Kit,
    curve: AppCurveWorld,
}

/// The Test Stick's input module claims axis 2 only (the file claims axes 1-8).
fn world(tag: &str) -> World {
    let kit = kit(tag, |dir| {
        let file = dir.join("modules").join("Test Stick").join("module.json");
        let mut doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        doc["claim"]["axes"] = serde_json::json!([2]);
        std::fs::write(&file, doc.to_string()).unwrap();
    });
    let port = FakePort::new();
    let curve = AppCurveWorld::new(
        Arc::clone(&port) as Arc<dyn ProfilePort>,
        Arc::downgrade(kit.engine()),
        Arc::clone(&kit.objects) as _,
    );
    World { port, kit, curve }
}

fn input(w: &World, kind: InputType, id: i64) -> ItemRef {
    let key = InputKey::new(&guid_text(&stick_guid()), kind, id, "Default");
    w.port.model.lock().unwrap().add_binding(&key);
    ItemRef::Input(key)
}

/// One axis value through the driver's queue, the pump and the claim gate.
fn send(w: &World, axis: u8, value: f64) {
    assert!(w
        .kit
        .engine()
        .deliver(stick_guid(), INPUT_AXIS, axis, stick_axis_raw(value)));
}

// `_FeedHandler.on_event`: this input's axis values, queued to the main-thread editor.
#[test]
fn an_axis_editor_hears_its_claimed_inputs_values_on_the_main_thread() {
    let w = world("curve-claimed");
    let item = input(&w, InputType::JoystickAxis, 2);
    w.curve.connect_feed(&record(5, item));
    send(&w, 2, 0.25);
    assert_eq!(
        w.kit.objects.posted_count(),
        1,
        "queued, not run on the pump"
    );
    assert!(w.kit.objects.live().is_empty());
    w.kit.objects.run_posted();
    let live = w.kit.objects.live();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].0, 5);
    assert!((live[0].1 - 0.25).abs() < 0.01, "{live:?}");
    w.kit.finish();
}

// Fails on the old code: the dot listened to every hardware axis, claimed or not; the old program's
// `_connect_feed` follows `InputModuleRuntime().event`, which only has claimed inputs.
#[test]
fn an_axis_no_input_module_claims_does_not_move_the_dot() {
    let w = world("curve-unclaimed");
    // The editor sits on axis 3, which the Test Stick's module does not claim.
    let item = input(&w, InputType::JoystickAxis, 3);
    w.curve.connect_feed(&record(5, item));
    send(&w, 3, 0.5);
    w.kit.objects.run_posted();
    assert!(w.kit.objects.live().is_empty());
    assert_eq!(w.kit.objects.posted_count(), 0);
    w.kit.finish();
}

#[test]
fn another_input_or_a_button_is_not_this_editors() {
    let w = world("curve-other");
    let item = input(&w, InputType::JoystickAxis, 2);
    w.curve.connect_feed(&record(5, item));
    send(&w, 1, 0.5);
    assert!(w.kit.engine().deliver(stick_guid(), INPUT_BUTTON, 2, 1));
    w.kit.objects.run_posted();
    assert!(w.kit.objects.live().is_empty());
    w.kit.finish();
}

// Only an axis input has a curve to show.
#[test]
fn an_editor_on_a_button_listens_to_nothing() {
    let w = world("curve-button");
    let item = input(&w, InputType::JoystickButton, 1);
    w.curve.connect_feed(&record(5, item));
    send(&w, 2, 0.5);
    assert_eq!(w.kit.objects.posted_count(), 0);
    w.kit.finish();
}

#[test]
fn a_let_go_editor_hears_no_more_and_a_second_connect_does_not_double() {
    let w = world("curve-letgo");
    let item = input(&w, InputType::JoystickAxis, 2);
    w.curve.connect_feed(&record(5, item.clone()));
    w.curve.connect_feed(&record(5, item));
    send(&w, 2, 0.5);
    w.kit.objects.run_posted();
    assert_eq!(w.kit.objects.live().len(), 1, "one listener per editor");
    w.curve.disconnect_feed(5);
    w.curve.disconnect_feed(5);
    send(&w, 2, -0.5);
    assert_eq!(w.kit.objects.posted_count(), 0);
    w.kit.finish();
}
