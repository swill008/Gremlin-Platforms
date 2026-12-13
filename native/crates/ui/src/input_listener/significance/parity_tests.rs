// SPDX-License-Identifier: GPL-3.0-only

//! Parity with Python `gremlin/device_helpers.py` `JoystickInputSignificant`
//! (J3 checklist item 3). Golden: `test/golden_files/parity2_expected.json`
//! (`make_parity2_expected.py` plays each script through the Python class with a fake clock).

use gremlin_core::event::InputId;

use super::*;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity2_expected.json"
    );
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity2_expected.json"))
            .expect("valid JSON");
    all["significance"].clone()
}

fn hat(name: &str) -> HatDirection {
    match name {
        "Center" => HatDirection::Center,
        "North" => HatDirection::North,
        "NorthEast" => HatDirection::NorthEast,
        "East" => HatDirection::East,
        "SouthEast" => HatDirection::SouthEast,
        "South" => HatDirection::South,
        "SouthWest" => HatDirection::SouthWest,
        "West" => HatDirection::West,
        "NorthWest" => HatDirection::NorthWest,
        other => panic!("hat {other}"),
    }
}

fn event_of(step: &serde_json::Value) -> Event {
    let guid = step["guid"].as_str().unwrap();
    let id = step["id"].as_u64().unwrap() as u32;
    let value = &step["value"];
    match step["kind"].as_str().unwrap() {
        "axis" => Event::new(
            InputType::JoystickAxis,
            InputId::Index(id),
            guid,
            InputValue::Axis(value.as_f64().unwrap()),
        ),
        "button" => Event::new(
            InputType::JoystickButton,
            InputId::Index(id),
            guid,
            InputValue::Button(value.as_bool().unwrap()),
        ),
        "hat" => Event::new(
            InputType::JoystickHat,
            InputId::Index(id),
            guid,
            InputValue::Hat(hat(value.as_str().unwrap())),
        ),
        "key" => Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: id,
                extended: false,
            },
            guid,
            InputValue::Button(true),
        ),
        other => panic!("kind {other}"),
    }
}

/// Every step of every script gives Python's answer: the first sight of an axis only starts
/// its record, a move of more than 0.33 counts (0.33 itself does not), 5 s without a sight
/// starts over (exactly 5 s does not), axes and devices are told apart, a button always
/// counts, a hat unless centred, a key never.
#[test]
fn every_script_gives_the_python_answers() {
    for script in golden()["scripts"].as_array().unwrap() {
        let name = script["name"].as_str().unwrap();
        let s = Significance::default();
        for step in script["steps"].as_array().unwrap() {
            let now = Duration::from_secs_f64(step["t"].as_f64().unwrap());
            assert_eq!(
                s.should_process(&event_of(step), now),
                step["expect"].as_bool().unwrap(),
                "{name}: {step}"
            );
        }
    }
}
