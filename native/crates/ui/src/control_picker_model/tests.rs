// SPDX-License-Identifier: GPL-3.0-only

//! `ControlPicker` as QML sees it: the four properties, `changed`, `refresh()` and `pick(row)`,
//! over a backend that answers `pickerState`. Off-screen, in a child copy of the test program
//! (Qt allows one application per process).

use std::sync::{Arc, Mutex};

use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::{json, Value};

use crate::action_editor_host::{self as host, EditorBackend, Handle, PyError};
use crate::action_editor_models as models;
use crate::profile_qml_model::qml_check;

const HANDLE: Handle = 41;

/// Answers `pickerState` with what a Logical Device with buttons 1-3 gives an action that
/// drives button 2 and sits on button 3; writes down every other call.
#[derive(Default)]
struct Backend {
    calls: Mutex<Vec<(String, Vec<Value>)>>,
}

impl EditorBackend for Backend {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        assert_eq!(handle, HANDLE);
        if name == "pickerState" {
            return Ok(json!({
                "choices": ["Button 1", "Button 2 — Fire"],
                "targets": [["button", 1], ["button", 2]],
                "index": 1,
                "cantSendText": "Logical Device Button 9 is not Found.",
                "missingLabel": "Button 9",
            }));
        }
        if name == "simple_state" {
            return Ok(json!({
                "fields": {"logical_input_type": "button", "logical_input_id": 2},
                "first_mode": "Default",
                "enumeration_index": 0,
            }));
        }
        self.calls.lock().unwrap().push((name.to_owned(), args));
        Ok(Value::Null)
    }
}

const QML: &str = r#"
import QtQml

QtObject {
    id: root
    property int changes: 0
    property string result: run()

    function run() {
        var out = []
        picker.changed.connect(function() { root.changes++ })
        out.push(picker.choices.length + ":" + picker.choices.join("|"))
        out.push("index=" + picker.index)
        out.push("cant=" + picker.cantSendText)
        out.push("label=" + picker.missingLabel)
        picker.refresh()
        out.push("changes=" + root.changes)
        // Out of range: nothing happens (Python returned).
        picker.pick(-1)
        picker.pick(2)
        picker.pick(0)
        return out.join(" ; ")
    }
}
"#;

const NAME: &str = "control_picker_model::tests::the_picker_works_in_qml_off_screen";
const CHILD: &str = "GREMLIN_CONTROL_PICKER_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
fn in_own_process() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

#[test]
fn the_picker_works_in_qml_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_control_picker_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let backend = Arc::new(Backend::default());
    host::install(backend.clone());
    // The editor's model: the picker's parent, and the object `pick` writes through.
    let editor = models::new_editor("map-to-logical-device", HANDLE, 0);
    assert_ne!(editor, 0);
    let picker = super::picker_address(editor, HANDLE);
    assert_ne!(picker, 0);
    assert_eq!(
        super::picker_address(editor, HANDLE),
        picker,
        "the editor's one"
    );
    assert_eq!(super::picker_address(0, HANDLE), 0, "no parent, no picker");

    let said = qml_check(QML, &[("picker", picker)]);
    assert_eq!(
        said,
        "2:Button 1|Button 2 — Fire ; index=1 ; cant=Logical Device Button 9 is not Found. ; \
         label=Button 9 ; changes=1"
    );
    // `pick(0)` (button 1) went through the identifier's rule: a write to the action.
    let calls = backend.calls.lock().unwrap().clone();
    assert!(
        calls.iter().any(|(name, _)| name != "pickerState"),
        "pick(0) wrote nothing: {calls:?}"
    );
}
