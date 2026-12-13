// SPDX-License-Identifier: GPL-3.0-only

//! The rest of the script surface: saved values seen by top-level code, the keyboard, Logical
//! Device and OSC variable bindings, the `osc` parameter, the plugin classes and the mouse
//! button, Logical Device and OSC macro steps.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_scripting::{
    CallbackInfo, Control, ControlValue, InputKind, KeyCallbackInfo, MacroDescription, MacroStep,
    OscArg, OscOutput, ScriptApp, ScriptEvent, ScriptHost, ScriptIo, ScriptServices, ScriptValue,
    StepValue,
};

/// Python starts once per process; tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn take<T>(list: &Mutex<Vec<T>>) -> Vec<T> {
    std::mem::take(&mut *list.lock().unwrap_or_else(|e| e.into_inner()))
}

fn push<T>(list: &Mutex<Vec<T>>, item: T) {
    list.lock().unwrap_or_else(|e| e.into_inner()).push(item);
}

/// Target, address, values and the types the script named.
type Sent = (String, String, Vec<OscArg>, Option<Vec<String>>);

#[derive(Default)]
struct RecordingOsc {
    sent: Mutex<Vec<Sent>>,
}

impl OscOutput for RecordingOsc {
    fn send(
        &self,
        target_name: &str,
        address: &str,
        values: &[OscArg],
        types: Option<&[String]>,
    ) -> bool {
        push(
            &self.sent,
            (
                target_name.into(),
                address.into(),
                values.to_vec(),
                types.map(<[String]>::to_vec),
            ),
        );
        target_name == "Lights"
    }
}

#[derive(Default)]
struct FakeIo {
    writes: Mutex<Vec<(i64, Control, i64, ControlValue)>>,
}

impl ScriptIo for FakeIo {
    fn vjoy_write(
        &self,
        vjoy_id: i64,
        control: Control,
        index: i64,
        value: ControlValue,
    ) -> Result<(), String> {
        push(&self.writes, (vjoy_id, control, index, value));
        Ok(())
    }
    fn vjoy_read(&self, _: i64, control: Control, _: i64) -> ControlValue {
        ControlValue::rest(control)
    }
    fn vjoy_linear_axis(&self, _: i64, _: i64) -> Option<i64> {
        None
    }
    fn joy_read(&self, _: &str, _: Control, _: i64) -> ControlValue {
        ControlValue::Axis(0.75)
    }
    fn key_pressed(&self, _: &str) -> bool {
        false
    }
}

#[derive(Debug, PartialEq)]
enum Request {
    Run(MacroDescription),
    Start,
    Stop,
}

#[derive(Default)]
struct RecordingApp {
    requests: Mutex<Vec<Request>>,
}

impl ScriptApp for RecordingApp {
    fn run_macro(&self, description: MacroDescription, _: f64) {
        push(&self.requests, Request::Run(description));
    }
    fn start_macros(&self) {
        push(&self.requests, Request::Start);
    }
    fn stop_all_macros(&self) {
        push(&self.requests, Request::Stop);
    }
}

fn event(input_type: &str, identifier: i64) -> ScriptEvent {
    ScriptEvent {
        input_type: input_type.into(),
        identifier,
        mode: "Default".into(),
        value: Some(0.5),
        hat: None,
        is_pressed: Some(true),
    }
}

#[test]
fn top_level_code_sees_the_saved_values() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let guid = "00000000-0000-0000-0000-0000000000aa";
    let values = HashMap::from([
        ("Mode".to_string(), ScriptValue::Mode("Combat".into())),
        (
            "Button".to_string(),
            ScriptValue::Physical {
                device_guid: guid.into(),
                input_type: "JoystickButton".into(),
                input_id: 4,
            },
        ),
        ("Flag".to_string(), ScriptValue::Bool(true)),
        // A float variable takes an int too, and clamps.
        ("Gain".to_string(), ScriptValue::Int(5)),
        ("Count".to_string(), ScriptValue::Int(7)),
        ("Label".to_string(), ScriptValue::Text("saved".into())),
        ("Choice".to_string(), ScriptValue::Selection(1)),
        (
            "Target".to_string(),
            ScriptValue::VJoy {
                vjoy_id: 2,
                input_type: "JoystickButton".into(),
                input_id: 9,
            },
        ),
        (
            "Logical".to_string(),
            ScriptValue::Logical {
                uid: "ld-1".into(),
                input_type: "JoystickAxis".into(),
                input_id: 2,
            },
        ),
        ("Osc".to_string(), ScriptValue::Uid("osc-1".into())),
        (
            "Key".to_string(),
            ScriptValue::Keyboard {
                name: "Numpad 5".into(),
                scan_code: 76,
                is_extended: false,
                virtual_code: 12,
            },
        ),
    ]);
    let services = ScriptServices {
        saved_values: values.clone(),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&fixture("top_level_values.py"), &[], services).unwrap();
    assert_eq!(
        host.global_repr("at_load").unwrap(),
        format!(
            "{{'mode': 'Combat', 'button': ('{guid}', 'JoystickButton', 4), 'flag': True, 'gain': 2.0, 'count': 7, 'label': 'saved', 'choice': 'b', 'target': (2, 'JoystickButton', 9), 'logical': 'ld-1', 'osc': 'osc-1', 'key': ('Numpad 5', 76, False)}}"
        )
    );
    // The decorator bound to the applied input and mode.
    assert_eq!(
        host.callbacks(),
        vec![CallbackInfo {
            variable: "Button".into(),
            kind: InputKind::Physical,
            input_type: "JoystickButton".into(),
            input_id: 4,
            mode: "Combat".into(),
            device_guid: Some(guid.into()),
            uid: None,
        }]
    );
    // `apply_values` still works after the load, with the same values or new ones.
    host.apply_values(&values).unwrap();
    let later = HashMap::from([("Label".to_string(), ScriptValue::Text("later".into()))]);
    host.apply_values(&later).unwrap();

    // Without saved values the script's own defaults show.
    let plain = ScriptHost::load(&fixture("top_level_values.py"), &[]).unwrap();
    let at_load = plain.global_repr("at_load").unwrap();
    assert!(at_load.contains("'mode': 'Default'"), "{at_load}");
    assert!(at_load.contains("'label': 'hi'"), "{at_load}");
    assert!(at_load.contains("'logical': None"), "{at_load}");
    assert!(at_load.contains("'key': None"), "{at_load}");
}

#[test]
fn keyboard_logical_and_osc_variables_register_callbacks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let osc = Arc::new(RecordingOsc::default());
    let io = Arc::new(FakeIo::default());
    let services = ScriptServices {
        io: io.clone(),
        osc: osc.clone(),
        saved_values: HashMap::from([
            ("Mode".to_string(), ScriptValue::Mode("Combat".into())),
            (
                "Key".to_string(),
                ScriptValue::Keyboard {
                    name: "Numpad 5".into(),
                    scan_code: 76,
                    is_extended: false,
                    virtual_code: 12,
                },
            ),
            (
                "Logical".to_string(),
                ScriptValue::Logical {
                    uid: "ld-1".into(),
                    input_type: "JoystickAxis".into(),
                    input_id: 2,
                },
            ),
            ("Osc".to_string(), ScriptValue::Uid("osc-1".into())),
        ]),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&fixture("bound_variables.py"), &[], services).unwrap();

    // The key, with its scan code (a name alone does not round-trip); the variable with no
    // key binds nothing.
    assert_eq!(
        host.key_callbacks(),
        vec![KeyCallbackInfo {
            key: "Numpad 5".into(),
            mode: "Combat".into(),
            scan_code: Some(76),
            is_extended: false,
        }]
    );
    let info = |variable: &str, kind, uid: Option<&str>, input_type: &str| CallbackInfo {
        variable: variable.into(),
        kind,
        input_type: input_type.into(),
        input_id: 0,
        mode: "Combat".into(),
        device_guid: None,
        uid: uid.map(Into::into),
    };
    assert_eq!(
        host.callbacks(),
        vec![
            info(
                "Logical",
                InputKind::LogicalDevice,
                Some("ld-1"),
                "JoystickButton"
            ),
            info("Osc", InputKind::Osc, Some("osc-1"), "JoystickAxis"),
            // No input chosen: listed with no uid, the app skips it.
            info("OscNone", InputKind::Osc, None, "JoystickAxis"),
        ]
    );

    // The key callback gets the `osc` parameter, backed by the host's OscOutput.
    host.call_key(0, &event("Keyboard", 76)).unwrap();
    host.call(0, &event("JoystickButton", 3)).unwrap();
    host.call(1, &event("JoystickAxis", 1)).unwrap();
    assert_eq!(
        take(&osc.sent),
        vec![(
            "Lights".to_string(),
            "/x".to_string(),
            vec![
                OscArg::Int(1),
                OscArg::Float(2.5),
                OscArg::Bool(true),
                OscArg::Text("t".into())
            ],
            Some(vec!["int".to_string()]),
        )]
    );
    assert_eq!(
        host.global_repr("log").unwrap(),
        "[('key', True, True), ('logical', 3), ('osc', 0.5)]"
    );
}

#[test]
fn plugin_classes_bind_the_parameters() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let osc = Arc::new(RecordingOsc::default());
    let io = Arc::new(FakeIo::default());
    let services = ScriptServices {
        io: io.clone(),
        osc: osc.clone(),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&fixture("bound_variables.py"), &[], services).unwrap();
    host.call_periodic(0).unwrap();
    assert_eq!(
        host.global_repr("log").unwrap(),
        "[('joy', 'vjoy', 'osc', 'keyboard'), ['joy'], ['vjoy'], ['osc'], ['keyboard'], ('read', 0.75), True, 'a']"
    );
    // The plugin objects reach this host's io and OSC output.
    assert_eq!(
        take(&io.writes),
        vec![(3, Control::Button, 4, ControlValue::Button(true))]
    );
    assert_eq!(take(&osc.sent).len(), 1);
}

#[test]
fn new_macro_steps_are_described_for_the_app() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(RecordingApp::default());
    let services = ScriptServices {
        app: app.clone(),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&fixture("new_macro_steps.py"), &[], services).unwrap();
    host.call_periodic(0).unwrap();
    let mut requests = take(&app.requests);
    assert_eq!(requests.len(), 3);
    assert_eq!(requests.remove(0), Request::Start);
    assert_eq!(requests.pop(), Some(Request::Stop));
    let Some(Request::Run(description)) = requests.pop() else {
        panic!("the macro was not run");
    };
    assert_eq!(
        description.steps,
        vec![
            MacroStep::MouseButton {
                button: "Left".into(),
                is_pressed: true
            },
            MacroStep::MouseButton {
                button: "WheelUp".into(),
                is_pressed: false
            },
            MacroStep::LogicalDevice {
                uid: None,
                input_type: "JoystickButton".into(),
                input_id: Some(3),
                value: StepValue::Button(true),
                axis_mode: "Absolute".into(),
            },
            MacroStep::LogicalDevice {
                uid: Some("ld-uid".into()),
                input_type: "JoystickAxis".into(),
                input_id: Some(2),
                value: StepValue::Axis(0.5),
                axis_mode: "Relative".into(),
            },
            MacroStep::LogicalDevice {
                uid: None,
                input_type: "JoystickHat".into(),
                input_id: None,
                value: StepValue::Hat(0, 1),
                axis_mode: "Absolute".into(),
            },
            MacroStep::Osc {
                uid: Some("osc-uid".into()),
                input_type: "JoystickAxis".into(),
                value: StepValue::Axis(0.25),
            },
            MacroStep::Osc {
                uid: None,
                input_type: "JoystickButton".into(),
                value: StepValue::Button(true),
            },
        ]
    );
    // Setting the number or type points a Logical Device step away from its old uid; no
    // threads play macros in Python's sense.
    assert_eq!(
        host.global_repr("log").unwrap(),
        "[(None, 5, 'JoystickAxis'), None, []]"
    );
    let err = host.call_periodic(1).unwrap_err();
    assert!(err.to_string().contains("Invalid mouse button"), "{err}");
}

#[test]
fn a_saved_selection_index_out_of_range_keeps_the_default() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    for (saved, shown) in [(1, "'b'"), (2, "'a'"), (-1, "'a'")] {
        let services = ScriptServices {
            saved_values: HashMap::from([("Choice".to_string(), ScriptValue::Selection(saved))]),
            ..ScriptServices::default()
        };
        let host =
            ScriptHost::load_services(&fixture("top_level_values.py"), &[], services).unwrap();
        let at_load = host.global_repr("at_load").unwrap();
        assert!(at_load.contains(&format!("'choice': {shown}")), "{at_load}");
    }
}
