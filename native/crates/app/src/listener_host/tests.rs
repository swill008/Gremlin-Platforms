// SPDX-License-Identifier: GPL-3.0-only

use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::event::{InputId, InputValue};

use super::*;

struct Words1;

impl Words for Words1 {
    fn input_label(&self, input_type: InputType, id: &IdKey) -> Option<String> {
        match (input_type, id) {
            (InputType::Keyboard, IdKey::Key(30, false)) => Some("A".to_owned()),
            (InputType::JoystickButton, IdKey::Num(n)) => Some(format!("Button {n}")),
            _ => None,
        }
    }

    fn device_label(&self, guid: &str) -> String {
        format!("label of {guid}")
    }
}

fn heard(event_type: &str, identifier: &[i64]) -> Heard {
    Heard {
        guid: "abc".to_owned(),
        event_type: event_type.to_owned(),
        identifier: identifier.to_vec(),
    }
}

#[test]
fn listen_words_name_the_first_input_only() {
    let words = Words1;
    let heard_button =
        ProgramListen::heard(&words, &[heard("button", &[3]), heard("button", &[4])]);
    assert_eq!(
        heard_button,
        vec![SearchHeard {
            is_key: false,
            label: "Button 3".to_owned(),
            device: "label of abc".to_owned(),
        }]
    );
    let key = ProgramListen::heard(&words, &[heard("key", &[30, 0])]);
    assert_eq!(
        key,
        vec![SearchHeard {
            is_key: true,
            label: "A".to_owned(),
            device: String::new(),
        }]
    );
    // A name the layout has none for falls back to the id's text (`except: str(ident)`).
    let odd = ProgramListen::heard(&words, &[heard("key", &[99, 1])]);
    assert_eq!(odd[0].label, "(99, True)");
    assert!(ProgramListen::heard(&words, &[]).is_empty());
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

#[test]
fn the_bus_serves_only_the_streams_each_connection_wants() {
    let bus = Arc::new(ListenBus::default());
    let sink = Arc::new(Count(Mutex::default()));
    let event = Event::new(
        InputType::JoystickButton,
        InputId::Index(2),
        "abc",
        InputValue::Button(true),
    );
    let guard = bus.connect(
        Wants {
            joystick: false,
            mouse: false,
        },
        Arc::clone(&sink) as Arc<dyn Hear>,
    );
    bus.joystick(&event);
    bus.mouse(&event);
    bus.keyboard(&event);
    assert_eq!(*lock(&sink.0), vec!["keyboard 2".to_owned()]);
    let both = bus.connect(
        Wants {
            joystick: true,
            mouse: true,
        },
        Arc::clone(&sink) as Arc<dyn Hear>,
    );
    bus.joystick(&event);
    bus.mouse(&event);
    assert_eq!(lock(&sink.0).len(), 3);
    drop(both);
    drop(guard);
    bus.keyboard(&event);
    assert_eq!(
        lock(&sink.0).len(),
        3,
        "disconnected: nothing more is heard"
    );
}

#[test]
fn highlighting_returns_after_the_delay_and_a_new_hold_cancels_it() {
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(10));
    let holds = HighlightHolds::new(Arc::new(clock.clone()));
    assert!(!holds.suspended());
    holds.hold("listen-1");
    assert!(holds.suspended());
    holds.release("listen-1", Duration::from_secs(2));
    clock.step(Duration::from_secs(1));
    assert!(holds.suspended(), "still held before the delay");
    clock.step(Duration::from_secs(2));
    assert!(!holds.suspended());
    // A hold in the delay cancels the release.
    holds.hold("listen-1");
    holds.release("listen-1", Duration::from_secs(2));
    holds.hold("listen-1");
    clock.step(Duration::from_secs(5));
    assert!(holds.suspended());
    // No delay, or no hold: let go at once.
    holds.release("listen-1", Duration::ZERO);
    assert!(!holds.suspended());
    holds.release("never-held", Duration::from_secs(2));
    assert!(!holds.suspended());
}
