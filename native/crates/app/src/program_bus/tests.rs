// SPDX-License-Identifier: GPL-3.0-only

//! The program's bus over fake sinks: no hook, no device.

#![allow(clippy::unwrap_used, reason = "test code")]

use gremlin_core::event::normalize_guid;
use gremlin_core::output::MouseButton;

use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn button(id: u32) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(id),
        STICK,
        InputValue::Button(true),
    )
}

/// A sink that writes `<name> <identifier>` for each event it hears.
fn tap(log: &Arc<Mutex<Vec<String>>>, name: &'static str) -> EventSink {
    let log = Arc::clone(log);
    Arc::new(move |event| lock(&log).push(format!("{name} {}", event.identifier)))
}

#[test]
fn each_stream_reaches_only_its_own_connections() {
    let bus = ProgramBus::new();
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let _guards: Vec<Guard> = [
        (Kind::Joystick, "joystick"),
        (Kind::Keyboard, "keyboard"),
        (Kind::Mouse, "mouse"),
    ]
    .into_iter()
    .map(|(kind, name)| bus.connect_kind(kind, tap(&log, name)))
    .collect();
    bus.emit_joystick(&button(1));
    bus.emit_keyboard(&button(2));
    bus.emit_mouse(&button(3));
    assert_eq!(*lock(&log), ["joystick 1", "keyboard 2", "mouse 3"]);
}

#[test]
fn every_connection_to_a_stream_hears_it() {
    let bus = ProgramBus::new();
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let (_a, _b) = (
        bus.connect_kind(Kind::Joystick, tap(&log, "a")),
        bus.connect_kind(Kind::Joystick, tap(&log, "b")),
    );
    bus.emit_joystick(&button(7));
    assert_eq!(*lock(&log), ["a 7", "b 7"]);
}

#[test]
fn dropping_the_guard_disconnects_and_the_others_stay() {
    let bus = ProgramBus::new();
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let first = bus.connect_kind(Kind::Keyboard, tap(&log, "first"));
    let _second = bus.connect_kind(Kind::Keyboard, tap(&log, "second"));
    bus.emit_keyboard(&button(1));
    drop(first);
    bus.emit_keyboard(&button(1));
    assert_eq!(*lock(&log), ["first 1", "second 1", "second 1"]);
}

#[test]
fn a_sink_may_disconnect_itself_while_it_is_called() {
    let bus = ProgramBus::new();
    let calls = Arc::new(Mutex::new(0));
    let slot: Arc<Mutex<Option<Guard>>> = Arc::default();
    let (count, own) = (Arc::clone(&calls), Arc::clone(&slot));
    *lock(&slot) = Some(bus.connect_kind(
        Kind::Joystick,
        Arc::new(move |_| {
            *lock(&count) += 1;
            drop(lock(&own).take());
        }),
    ));
    bus.emit_joystick(&button(1));
    bus.emit_joystick(&button(1));
    assert_eq!(*lock(&calls), 1, "no bus lock is held while a sink runs");
}

struct Count(Mutex<Vec<String>>);

impl Hear for Count {
    fn joystick(&self, event: &Event) {
        lock(&self.0).push(format!("joystick {}", event.identifier));
    }
    fn keyboard(&self, event: &Event) {
        lock(&self.0).push(format!("keyboard {}", event.identifier));
    }
    fn mouse(&self, event: &Event) {
        lock(&self.0).push(format!("mouse {}", event.identifier));
    }
}

// `InputListenerModel._connect_listeners`: the keyboard always, the joystick and mouse when
// wanted; virtual buttons never.
#[test]
fn a_listener_hears_the_keyboard_and_the_streams_it_wants() {
    let bus = ProgramBus::new();
    let sink = Arc::new(Count(Mutex::default()));
    let none = bus.connect(
        Wants {
            joystick: false,
            mouse: false,
        },
        Arc::clone(&sink) as Arc<dyn Hear>,
    );
    bus.emit_joystick(&button(1));
    bus.emit_mouse(&button(2));
    bus.emit_keyboard(&button(4));
    assert_eq!(*lock(&sink.0), ["keyboard 4"]);
    let all = bus.connect(
        Wants {
            joystick: true,
            mouse: true,
        },
        Arc::clone(&sink) as Arc<dyn Hear>,
    );
    bus.emit_joystick(&button(1));
    bus.emit_mouse(&button(2));
    assert_eq!(lock(&sink.0).len(), 3, "keyboard, joystick and mouse");
    drop((none, all));
    bus.emit_keyboard(&button(4));
    bus.emit_joystick(&button(1));
    assert_eq!(
        lock(&sink.0).len(),
        3,
        "disconnected: nothing more is heard"
    );
}

// `_mouse_handler`: the keyboard's device id, the button as identifier; a button the old program does
// not name is dropped in the conversion.
#[test]
fn a_mouse_hook_event_is_converted_and_an_unknown_button_is_dropped() {
    let bus = ProgramBus::new();
    let heard: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let _guard = bus.connect_kind(Kind::Mouse, Arc::new(move |e| lock(&sink).push(e.clone())));
    if let Some(e) = mouse_event(&MouseEvent {
        button: None,
        is_pressed: true,
    }) {
        bus.emit_mouse(&e);
    }
    assert!(lock(&heard).is_empty(), "an unknown button is dropped");
    if let Some(e) = mouse_event(&MouseEvent {
        button: Some(MouseButton::Middle),
        is_pressed: true,
    }) {
        bus.emit_mouse(&e);
    }
    if let Some(e) = mouse_event(&MouseEvent {
        button: Some(MouseButton::WheelDown),
        is_pressed: false,
    }) {
        bus.emit_mouse(&e);
    }
    let heard = lock(&heard);
    assert_eq!(heard.len(), 2);
    assert_eq!(heard[0].event_type, InputType::Mouse);
    assert_eq!(heard[0].identifier, InputId::Index(3));
    assert_eq!(heard[0].device_guid, normalize_guid(UUID_KEYBOARD));
    assert_eq!(heard[0].value, InputValue::Button(true));
    assert_eq!(heard[1].identifier, InputId::Index(11));
    assert_eq!(heard[1].value, InputValue::Button(false));
}

#[test]
fn a_muted_mouse_stream_reaches_no_sink_until_every_hold_is_let_go() {
    let bus = ProgramBus::new();
    let heard = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&heard);
    let _guard = bus.connect_kind(
        Kind::Mouse,
        Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let click = Event::new(
        InputType::Mouse,
        InputId::Index(1),
        UUID_KEYBOARD,
        InputValue::Button(true),
    );
    bus.mute_mouse(true);
    bus.mute_mouse(true);
    bus.emit_mouse(&click);
    bus.mute_mouse(false);
    bus.emit_mouse(&click);
    assert_eq!(heard.load(Ordering::SeqCst), 0, "one hold is still on");
    bus.mute_mouse(false);
    bus.mute_mouse(false); // an extra release is ignored
    bus.emit_mouse(&click);
    assert_eq!(heard.load(Ordering::SeqCst), 1);
}
