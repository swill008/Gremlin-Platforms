// SPDX-License-Identifier: GPL-3.0-only

//! Home's and Configure Module's live presses (03 S41, G1): the old program's `_home_joy`,
//! `_joy_spec` and `_input_key` as pure rules, and the whole path from the engine's pump and
//! the program bus to the models' notice. The old code passed empty arguments, so none of
//! these notices existed.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;
use std::sync::Mutex;

use gremlin_core::event::{HatDirection, UUID_KEYBOARD};
use gremlin_core::sync::lock;
use gremlin_drivers::events::INPUT_BUTTON;

use super::*;

type Told = Arc<Mutex<Vec<(i32, String, String, String, f64)>>>;

fn recorder() -> (Deliver, Told) {
    let told: Told = Arc::default();
    let sink = Arc::clone(&told);
    let deliver: Deliver = Arc::new(move |class, kind, a, b, n| {
        lock(&sink).push((class, kind.to_owned(), a.to_owned(), b.to_owned(), n));
    });
    (deliver, told)
}

fn joy(event_type: InputType, id: u32, value: InputValue) -> Event {
    Event::new(
        event_type,
        InputId::Index(id),
        "{12345678-ABCD-4ef0-9a1b-0123456789ab}",
        value,
    )
}

fn key(scan_code: u32, extended: bool, down: bool) -> Event {
    Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code,
            extended,
        },
        UUID_KEYBOARD,
        InputValue::Button(down),
    )
}

/// Fails on old code: there was no `home_joy`; Home's card was never told a kind or an id.
#[test]
fn home_is_told_the_events_device_kind_and_hardware_id() {
    let button = joy(InputType::JoystickButton, 7, InputValue::Button(true));
    let (guid, kind, hid) = home_joy(&button);
    assert_eq!(guid, button.device_guid);
    assert_eq!((kind, hid), ("button", 7.0));
    assert_eq!(
        home_joy(&joy(InputType::JoystickAxis, 2, InputValue::Axis(0.5))).1,
        "axis"
    );
    assert_eq!(
        home_joy(&joy(
            InputType::JoystickHat,
            1,
            InputValue::Hat(HatDirection::Center)
        ))
        .1,
        "hat"
    );
    // A kind no claim covers is a button; a key has no number (the old program's `int(tuple)` raised).
    assert_eq!(
        home_joy(&joy(InputType::Mouse, 1, InputValue::Button(true))).1,
        "button"
    );
    assert!(home_joy(&key(30, false, true)).2.is_nan());
}

/// Fails on old code: `joy_spec` did not exist; Configure Module's list got `""`.
#[test]
fn a_joystick_event_is_written_as_python_joy_spec_wrote_it() {
    let text = joy_spec(&joy(InputType::JoystickAxis, 3, InputValue::Axis(0.75)));
    let spec: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(spec["type"], "axis");
    assert_eq!(spec["value"], 0.75);
    assert_eq!(spec["identifier"], 3);
    assert_eq!(spec["is_pressed"], Value::Null);
    assert_eq!(spec["synthetic"], false);
    assert_eq!(spec["device_guid"], "12345678-abcd-4ef0-9a1b-0123456789ab");
    // A button has no value; only a release is told apart (False, else None).
    let down: Value = serde_json::from_str(&joy_spec(&joy(
        InputType::JoystickButton,
        1,
        InputValue::Button(true),
    )))
    .unwrap();
    assert_eq!(
        (&down["type"], &down["value"], &down["is_pressed"]),
        (&json!("button"), &Value::Null, &Value::Null)
    );
    let up: Value = serde_json::from_str(&joy_spec(&joy(
        InputType::JoystickButton,
        1,
        InputValue::Button(false),
    )))
    .unwrap();
    assert_eq!(up["is_pressed"], false);
    // A hat is its pair.
    let hat: Value = serde_json::from_str(&joy_spec(&joy(
        InputType::JoystickHat,
        1,
        InputValue::Hat(HatDirection::North),
    )))
    .unwrap();
    assert_eq!(hat["type"], "hat");
    assert_eq!(hat["value"].as_array().map(Vec::len), Some(2));
}

/// Fails on old code: `key_spec` did not exist.
#[test]
fn a_key_event_is_written_as_python_input_key_wrote_it() {
    let down: Value = serde_json::from_str(&key_spec(&key(30, true, true))).unwrap();
    assert_eq!(down["identifier"], json!([30, true]));
    assert_eq!(down["is_pressed"], Value::Null);
    assert_eq!(down["synthetic"], false);
    let mut up = key(30, false, false);
    up.synthetic = true;
    let up: Value = serde_json::from_str(&key_spec(&up)).unwrap();
    assert_eq!(
        (&up["is_pressed"], &up["synthetic"]),
        (&json!(false), &json!(true))
    );
}

/// Fails on old code: `ModelNotices` passed empty arguments and nothing followed the module
/// feed or the bus, so a press reached neither Home nor the list.
#[test]
fn a_press_the_pump_hears_reaches_home_and_the_raw_streams_reach_the_list() {
    // The Test Stick's module claims button 1: Home hears only what a module lets through.
    let (engine, dir) = crate::test_mode::tests::behaviour_engine(
        "gaphome-feed",
        crate::test_mode::tests::KEY_LOOPBACK,
    );
    let (deliver, told) = recorder();
    let before = engine.module_listener_count();
    let guards = follow(&engine, &engine.program_bus(), &deliver);
    assert_eq!(
        engine.module_listener_count(),
        before + 1,
        "OSC has its own list"
    );
    assert_eq!(guards.len(), 2);
    // The real path: the fake driver's queue, the pump, the gate, the listeners.
    let stick = gremlin_drivers::fakes::stick_guid();
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    {
        let told = lock(&told);
        let home: Vec<_> = told.iter().filter(|t| t.0 == 0).collect();
        let list: Vec<_> = told.iter().filter(|t| t.0 == 1).collect();
        assert_eq!(home.len(), 1, "{told:?}");
        assert_eq!(
            (home[0].1.as_str(), home[0].3.as_str(), home[0].4),
            ("joy", "button", 1.0)
        );
        assert_eq!(list.len(), 1, "{told:?}");
        assert_eq!(list[0].1, "joy");
        assert!(list[0].2.contains("\"identifier\":1"));
    }
    // A key goes to the list only (Home shows the joystick feed).
    engine.program_bus().emit_keyboard(&key(30, false, true));
    {
        let told = lock(&told);
        let last = told.last().expect("a notice");
        assert_eq!((last.0, last.1.as_str()), (1, "key"));
    }
    // Dropping the guards disconnects the bus streams.
    drop(guards);
    let count = lock(&told).len();
    engine.program_bus().emit_keyboard(&key(31, false, true));
    assert_eq!(lock(&told).len(), count);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
