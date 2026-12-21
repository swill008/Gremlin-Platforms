// SPDX-License-Identifier: GPL-3.0-only

//! The rules against saved answers of the old Python `UIState` (golden.json, saved answers, kept by hand): the op list is in the file, the test replays it and compares
//! the signals in order, the facts read, and every property after every op.

use super::*;
use crate::main_window::device::InputIdentifier;
use gremlin_core::event::InputType;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

struct Facts {
    physical: RefCell<Vec<String>>,
    calls: RefCell<Vec<String>>,
    /// The devices that have a module here (they can be edited unplugged).
    with_module: Vec<String>,
}

impl UiFacts for Facts {
    fn physical_devices(&self) -> Result<Vec<String>, MainError> {
        self.calls.borrow_mut().push("physical_devices".to_owned());
        Ok(self.physical.borrow().clone())
    }
    fn has_module(&self, guid: &str) -> Result<bool, MainError> {
        Ok(self.with_module.iter().any(|g| g == guid))
    }
}

fn type_of(name: &str) -> InputType {
    match name {
        "axis" => InputType::JoystickAxis,
        "button" => InputType::JoystickButton,
        "hat" => InputType::JoystickHat,
        "key" => InputType::Keyboard,
        other => panic!("type {other}"),
    }
}

fn emit_name(e: UiEmit) -> &'static str {
    match e {
        UiEmit::DeviceChanged => "deviceChanged",
        UiEmit::InputChanged => "inputChanged",
        UiEmit::ModeChanged => "modeChanged",
        UiEmit::TabChanged => "tabChanged",
        UiEmit::RoomChanged => "roomChanged",
    }
}

#[test]
fn ui_state_matches_python_op_by_op() {
    let golden = golden();
    let facts = Facts {
        physical: RefCell::new(Vec::new()),
        calls: RefCell::new(Vec::new()),
        with_module: Vec::new(),
    };
    let mut state = UiStateRules::new();
    let mut made: BTreeMap<String, (Handle, InputIdentifier)> = BTreeMap::new();
    let mut names: BTreeMap<Handle, String> = BTreeMap::new();
    for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let op = step["op"].as_array().unwrap();
        let name = op[0].as_str().unwrap();
        let at = format!("step {n} {op:?}");
        facts.calls.borrow_mut().clear();
        let mut result: Option<String> = None;
        match name {
            "physical" => {
                *facts.physical.borrow_mut() = op[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|g| g.as_str().unwrap().to_owned())
                    .collect();
            }
            "make" => {
                let id = match &op[4] {
                    Value::Null => None,
                    Value::Array(a) => {
                        Some(IdKey::Key(a[0].as_i64().unwrap(), a[1].as_bool().unwrap()))
                    }
                    n => Some(IdKey::Num(n.as_i64().unwrap())),
                };
                let identifier =
                    InputIdentifier::new(op[2].as_str(), op[3].as_str().map(type_of), id);
                let handle = made.len() as Handle + 1;
                let label = op[1].as_str().unwrap().to_owned();
                names.insert(handle, label.clone());
                made.insert(label, (handle, identifier));
            }
            "setCurrentInput" => {
                let input = op[1].as_str().map(|label| made[label].clone());
                state.set_current_input(input, op[2].as_i64().unwrap());
            }
            "deviceChange" | "deviceChanged" => state.device_change(&facts).unwrap(),
            "profileChanged" => {
                state.device_change(&facts).unwrap();
                state.clear_keyboard_input();
            }
            "str" => result = Some(state.to_text()),
            "currentInput" => {}
            "clearKeyboardInput" => state.clear_keyboard_input(),
            "setCurrentDevice" => state.set_current_device(op[1].as_str().unwrap()),
            "setCurrentMode" => state.set_current_mode(op[1].as_str().unwrap()),
            "setCurrentTab" => state.set_current_tab(op[1].as_str().unwrap()),
            "setCurrentRoom" => state.set_current_room(op[1].as_str().unwrap()),
            other => panic!("op {other}"),
        }
        let emits: Vec<&str> = state.take_emits().into_iter().map(emit_name).collect();
        let want: Vec<&str> = step["emits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap())
            .collect();
        assert_eq!(emits, want, "{at}: signals");
        let calls = facts.calls.borrow().clone();
        let want_calls: Vec<&str> = step["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap())
            .collect();
        assert_eq!(calls, want_calls, "{at}: facts read");
        assert_eq!(result.as_deref(), step["result"].as_str(), "{at}: result");
        assert_eq!(
            state.current_device(),
            step["device"].as_str().unwrap(),
            "{at}: device"
        );
        let input = match state.current_input() {
            CurrentInput::Set(handle) => names[&handle].clone(),
            CurrentInput::Fresh => "fresh".to_owned(),
        };
        assert_eq!(input, step["input"].as_str().unwrap(), "{at}: input");
        assert_eq!(
            state.current_input_index(),
            step["index"].as_i64().unwrap(),
            "{at}: index"
        );
        assert_eq!(
            state.current_mode(),
            step["mode"].as_str().unwrap(),
            "{at}: mode"
        );
        assert_eq!(
            state.current_tab(),
            step["tab"].as_str().unwrap(),
            "{at}: tab"
        );
        assert_eq!(
            state.current_room(),
            step["room"].as_str().unwrap(),
            "{at}: room"
        );
        assert_eq!(
            state.to_text(),
            step["text"].as_str().unwrap(),
            "{at}: text"
        );
    }
}

#[test]
fn python_uuid_reading() {
    use crate::main_window::py_uuid_text as read;
    assert_eq!(
        read("{ABCDEF01-2345-6789-ABCD-EF0123456789}").as_deref(),
        Some("abcdef01-2345-6789-abcd-ef0123456789")
    );
    assert_eq!(read("0x_1"), None);
    assert_eq!(
        read(&format!("0x_{}", "1".repeat(29))).as_deref(),
        Some("00011111-1111-1111-1111-111111111111")
    );
    assert_eq!(read("1__2"), None);
    assert_eq!(read(&"g".repeat(32)), None);
}

/// 02 S33 (D-OFFLINE-EDIT): an unplugged device that has a module keeps the page; one with none
/// moves it (fails on the old code, which moved on any unplugged device).
#[test]
fn the_page_stays_on_an_unplugged_device_that_has_a_module() {
    const A: &str = "11111111-1111-1111-1111-111111111111";
    const B: &str = "22222222-2222-2222-2222-222222222222";
    let facts = Facts {
        physical: RefCell::new(vec![A.to_owned(), B.to_owned()]),
        calls: RefCell::new(Vec::new()),
        with_module: vec![B.to_owned()],
    };
    let mut state = UiStateRules::new();
    state.set_current_room("device");
    state.set_current_device(B);
    let _ = state.take_emits();
    // B is unplugged: it has a module, so the page stays on it.
    *facts.physical.borrow_mut() = vec![A.to_owned()];
    state.device_change(&facts).unwrap();
    assert_eq!(state.current_device(), B, "stays on B");
    assert!(state.take_emits().is_empty());
    // Plugged in again: still there, nothing moved.
    *facts.physical.borrow_mut() = vec![A.to_owned(), B.to_owned()];
    state.device_change(&facts).unwrap();
    assert!(state.take_emits().is_empty());
    // A device with no module is moved away from.
    let none = Facts {
        physical: RefCell::new(vec![A.to_owned()]),
        calls: RefCell::new(Vec::new()),
        with_module: Vec::new(),
    };
    state.device_change(&none).unwrap();
    assert_eq!(state.current_device(), A, "moved to the first device");
}
