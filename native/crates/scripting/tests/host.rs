// SPDX-License-Identifier: GPL-3.0-only

//! ScriptHost against the embedded Python: load, callbacks, and the `gremlin` names.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gremlin_scripting::{CallbackInfo, ScriptEvent, ScriptHost};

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
            input_type: "JoystickButton".into(),
            input_id: 1,
            mode: "Default".into(),
        }]
    );
    assert_eq!(host.global_repr("seen").unwrap(), "[]");
    let press = ScriptEvent {
        input_type: "JoystickButton".into(),
        identifier: 1,
        mode: "Default".into(),
        value: None,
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
    for module in ["types", "user_script"] {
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
