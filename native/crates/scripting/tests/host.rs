// SPDX-License-Identifier: GPL-3.0-only

//! ScriptHost against the embedded Python: load, callbacks, and the `gremlin` names.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gremlin_scripting::{CallbackInfo, InputKind, ScriptEvent, ScriptHost};

/// Python starts once per process; tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn load_registers_and_calls_the_callback() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = ScriptHost::load(&fixture("button_counter.py"), &[]).unwrap();
    assert_eq!(
        host.callbacks(),
        vec![CallbackInfo {
            variable: "Button".into(),
            kind: InputKind::Physical,
            input_type: "JoystickButton".into(),
            input_id: 1,
            mode: "Default".into(),
            device_guid: None,
            uid: None,
        }]
    );
    assert_eq!(host.global_repr("seen").unwrap(), "[]");
    let press = ScriptEvent {
        input_type: "JoystickButton".into(),
        identifier: 1,
        mode: "Default".into(),
        value: None,
        hat: None,
        is_pressed: Some(true),
    };
    host.call(0, &press).unwrap();
    host.call(
        0,
        &ScriptEvent {
            is_pressed: Some(false),
            ..press.clone()
        },
    )
    .unwrap();
    assert_eq!(host.global_repr("seen").unwrap(), "[(1, True), (1, False)]");
    assert!(host.call(1, &press).is_err());
}

#[test]
fn each_load_is_a_fresh_module() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let first = ScriptHost::load(&fixture("button_counter.py"), &[]).unwrap();
    let second = ScriptHost::load(&fixture("button_counter.py"), &[]).unwrap();
    let press = ScriptEvent {
        input_type: "JoystickButton".into(),
        identifier: 1,
        mode: "Default".into(),
        value: None,
        hat: None,
        is_pressed: Some(true),
    };
    first.call(0, &press).unwrap();
    assert_eq!(first.global_repr("seen").unwrap(), "[(1, True)]");
    assert_eq!(second.global_repr("seen").unwrap(), "[]");
}

#[test]
fn a_script_error_is_returned() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("gremlin_scripting_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bad = dir.join("raises.py");
    std::fs::write(&bad, "raise ValueError('boom')\n").unwrap();
    let err = ScriptHost::load(&bad, &[]).err().unwrap();
    assert!(err.to_string().contains("boom"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn gremlin_names_are_in_the_script_api() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let golden =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test/golden_files/script_api.json");
    let api: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(golden).unwrap()).unwrap();
    for module in ["types", "user_script", "clock", "macro", "keyboard"] {
        let allowed = api[format!("gremlin.{module}")].as_object().unwrap();
        let names = ScriptHost::gremlin_names(module).unwrap();
        assert!(!names.is_empty());
        for name in names {
            assert!(
                allowed.contains_key(&name),
                "gremlin.{module}.{name} is not in script_api.json"
            );
        }
    }
}

use std::sync::Arc;

use gremlin_scripting::{Control, ControlValue, ScriptIo};

/// Records every vJoy write; reads come from fixed values.
#[derive(Default)]
struct Recorder {
    writes: Mutex<Vec<(i64, Control, i64, ControlValue)>>,
}

impl ScriptIo for Recorder {
    fn vjoy_write(
        &self,
        vjoy_id: i64,
        control: Control,
        index: i64,
        value: ControlValue,
    ) -> Result<(), String> {
        self.writes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((vjoy_id, control, index, value));
        Ok(())
    }

    fn vjoy_read(&self, _: i64, control: Control, _: i64) -> ControlValue {
        ControlValue::rest(control)
    }

    fn vjoy_linear_axis(&self, _: i64, linear_index: i64) -> Option<i64> {
        Some(linear_index + 10)
    }

    fn joy_read(&self, guid: &str, control: Control, index: i64) -> ControlValue {
        assert_eq!(guid, "00000000-0000-0000-0000-0000000000aa");
        match control {
            Control::Axis => ControlValue::Axis(0.5 * index as f64),
            other => ControlValue::rest(other),
        }
    }

    fn key_pressed(&self, key: &str) -> bool {
        key == "a"
    }
}

fn press(is_pressed: bool) -> ScriptEvent {
    ScriptEvent {
        input_type: "JoystickButton".into(),
        identifier: 1,
        mode: "Default".into(),
        value: None,
        hat: None,
        is_pressed: Some(is_pressed),
    }
}

#[test]
fn variables_work_and_the_vjoy_parameter_writes_through_the_io() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let io = Arc::new(Recorder::default());
    let host = ScriptHost::load_with(&fixture("vars_and_io.py"), &[], io.clone()).unwrap();
    // Two callbacks, both on the Button variable.
    let callbacks = host.callbacks();
    assert_eq!(callbacks.len(), 2);
    assert_eq!(callbacks[0].variable, "Button");
    assert_eq!(callbacks[0].input_type, "JoystickButton");

    let summary = host.global_repr("summary").unwrap();
    for expected in [
        "'gain': 2.0",
        "'count': 0",
        "'choice': 'a'",
        "'options': ['a', 'b']",
        "'flag': True",
        "'label': 'hi'",
        "'key': None",
        "'osc': None",
        "'target': (1, 1, 'JoystickButton')",
        "'button': ('Button', 1, 'JoystickButton', None)",
        "'mode': 'Default'",
        "'is_abstract': True",
    ] {
        assert!(summary.contains(expected), "{expected} not in {summary}");
    }

    host.call(0, &press(true)).unwrap();
    let writes = io.writes.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        writes,
        vec![
            (2, Control::Button, 5, ControlValue::Button(true)),
            (2, Control::Axis, 3, ControlValue::Axis(0.5)),
            (2, Control::Hat, 1, ControlValue::Hat(0, 1)),
            (2, Control::Axis, 12, ControlValue::Axis(0.25)),
            // The key "a" is down, so the VirtualInputVariable remaps button 1 of vJoy 1.
            (1, Control::Button, 1, ControlValue::Button(true)),
        ]
    );

    // A callback that asks only for the event gets only the event.
    host.call(1, &press(true)).unwrap();
    assert!(host
        .global_repr("summary")
        .unwrap()
        .contains("'only_event': 1"));
}

#[test]
fn a_write_error_reaches_the_script() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    // `load` has no output connected: the callback's vJoy write fails.
    let host = ScriptHost::load(&fixture("vars_and_io.py"), &[]).unwrap();
    let err = host.call(0, &press(true)).unwrap_err();
    assert!(err.to_string().contains("no vJoy output"), "{err}");
}

/// The script-facing names of the variable classes in `script_api.json`: every member the
/// golden lists, minus what the program (not scripts) uses and what the host does not offer.
#[test]
fn variable_classes_carry_their_script_members() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let golden =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test/golden_files/script_api.json");
    let api: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(golden).unwrap()).unwrap();
    let user_script = api["gremlin.user_script"].as_object().unwrap();
    // Read by the program only (stage G decision), plus `create_decorator`: it returns a
    // `JoystickDecorator`, which the host does not have; `Identifier` is a type alias.
    let not_offered = [
        "from_xml",
        "to_xml",
        "swap_uuid",
        "is_valid",
        "valid_types",
        "create_decorator",
        "Identifier",
    ];
    let classes = [
        "AbstractVariable",
        "BoolVariable",
        "FloatVariable",
        "IntegerVariable",
        "StringVariable",
        "SelectionVariable",
        "ModeVariable",
        "KeyboardVariable",
        "LogicalDeviceVariable",
        "OscInputVariable",
        "PhysicalInputVariable",
        "VirtualInputVariable",
    ];
    for class in classes {
        let wanted: Vec<String> = user_script[class]["members"]
            .as_object()
            .unwrap()
            .keys()
            .filter(|k| !not_offered.contains(&k.as_str()))
            .cloned()
            .collect();
        let have = ScriptHost::gremlin_members("user_script", class).unwrap();
        for name in &wanted {
            assert!(have.contains(name), "{class}.{name} is missing");
        }
        for name in &have {
            assert!(
                user_script[class]["members"].get(name).is_some(),
                "{class}.{name} is not in script_api.json"
            );
        }
    }
    let names = ScriptHost::gremlin_names("user_script").unwrap();
    for class in classes {
        assert!(names.contains(&class.to_string()), "{class} missing");
    }
}

#[test]
fn a_hat_callback_gets_a_hat_direction() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = ScriptHost::load(&fixture("hat_callback.py"), &[]).unwrap();
    let hat = |xy| ScriptEvent {
        input_type: "JoystickHat".into(),
        identifier: 1,
        mode: "Default".into(),
        value: None,
        hat: Some(xy),
        is_pressed: None,
    };
    host.call(0, &hat((1, 1))).unwrap();
    host.call(0, &hat((0, 0))).unwrap();
    assert_eq!(
        host.global_repr("seen").unwrap(),
        "[('HatDirection', 'NorthEast', (1, 1)), ('HatDirection', 'Center', (0, 0))]"
    );
}
