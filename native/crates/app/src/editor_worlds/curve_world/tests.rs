// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve's live dot over the fake input feed (no device) and the fake Qt objects.

use gremlin_core::profile_model::{InputKey, ItemRef};
use gremlin_ui::action_editor_backend::Record;
use gremlin_ui::profile_qml::bindings::BindingAt;

use super::*;
use crate::editor_worlds::objects::FakeObjects;
use crate::editor_worlds::testkit::FakePort;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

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
    bus: Arc<ProgramBus>,
    objects: Arc<FakeObjects>,
    curve: AppCurveWorld,
}

fn world() -> World {
    let port = FakePort::new();
    let (bus, objects) = (ProgramBus::new(), Arc::new(FakeObjects::default()));
    let curve = AppCurveWorld::new(
        Arc::clone(&port) as Arc<dyn ProfilePort>,
        Arc::clone(&bus),
        Arc::clone(&objects) as _,
    );
    World {
        port,
        bus,
        objects,
        curve,
    }
}

fn input(w: &World, kind: InputType, id: i64) -> ItemRef {
    let key = InputKey::new(STICK, kind, id, "Default");
    w.port.model.lock().unwrap().add_binding(&key);
    ItemRef::Input(key)
}

fn axis(device: &str, id: u32, value: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(id),
        device,
        InputValue::Axis(value),
    )
}

// `_FeedHandler.on_event`: this input's axis values, queued to the main-thread editor.
#[test]
fn an_axis_editor_hears_its_inputs_values_on_the_main_thread() {
    let w = world();
    let item = input(&w, InputType::JoystickAxis, 2);
    w.curve.connect_feed(&record(5, item));
    w.bus.emit_joystick(&axis(STICK, 2, 0.25));
    assert!(
        w.objects.live().is_empty(),
        "queued, not run on the input thread"
    );
    w.objects.run_posted();
    assert_eq!(w.objects.live(), [(5, 0.25)]);
    // The device's text may be any case.
    w.bus.emit_joystick(&axis(&STICK.to_uppercase(), 2, -1.0));
    w.objects.run_posted();
    assert_eq!(w.objects.live().len(), 2);
}

#[test]
fn another_input_a_made_event_or_a_button_is_not_this_editors() {
    let w = world();
    let item = input(&w, InputType::JoystickAxis, 2);
    w.curve.connect_feed(&record(5, item));
    w.bus.emit_joystick(&axis(STICK, 3, 0.5));
    w.bus
        .emit_joystick(&axis("22222222-2222-4222-8222-222222222222", 2, 0.5));
    let mut made = axis(STICK, 2, 0.5);
    made.synthetic = true;
    w.bus.emit_joystick(&made);
    w.bus.emit_joystick(&Event::new(
        InputType::JoystickButton,
        InputId::Index(2),
        STICK,
        InputValue::Button(true),
    ));
    w.objects.run_posted();
    assert!(w.objects.live().is_empty());
}

// Only an axis input has a curve to show.
#[test]
fn an_editor_on_a_button_listens_to_nothing() {
    let w = world();
    let item = input(&w, InputType::JoystickButton, 1);
    w.curve.connect_feed(&record(5, item));
    w.bus.emit_joystick(&axis(STICK, 1, 0.5));
    assert_eq!(w.objects.posted_count(), 0);
}

#[test]
fn a_let_go_editor_hears_no_more_and_a_second_connect_does_not_double() {
    let w = world();
    let item = input(&w, InputType::JoystickAxis, 2);
    w.curve.connect_feed(&record(5, item.clone()));
    w.curve.connect_feed(&record(5, item));
    w.bus.emit_joystick(&axis(STICK, 2, 0.5));
    w.objects.run_posted();
    assert_eq!(w.objects.live().len(), 1, "one listener per editor");
    w.curve.disconnect_feed(5);
    w.curve.disconnect_feed(5);
    w.bus.emit_joystick(&axis(STICK, 2, 0.5));
    assert_eq!(w.objects.posted_count(), 0);
}
