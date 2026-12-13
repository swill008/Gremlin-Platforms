// SPDX-License-Identifier: GPL-3.0-only

//! UNKNOWN-ACTION: an action of a type this program doesn't have gets the unknown editor
//! model whatever its tag (Python `model_for`: `UnknownActionData.tag`), and QML reads its
//! `note`, `qmlPath` and `name` from the backend. Off-screen, in a child copy of the test
//! program (Qt allows one application per process). Before, `new_editor("future-thing", ..)`
//! answered 0 (no model) and the editor's page failed.

use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::{json, Value};

use crate::action_editor_host::{self as host, EditorBackend, Handle, PyError};
use crate::action_editor_models as models;
use crate::profile_qml_model::qml_check;

const HANDLE: Handle = 77;

/// Answers the base reads of an unknown action as the backend does.
struct Backend;

impl EditorBackend for Backend {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        assert_eq!(handle, HANDLE);
        assert_eq!(name, "base_get", "only base reads are expected");
        Ok(match args[0].as_str().unwrap_or_default() {
            "qmlPath" => json!("file:///qml/UnknownAction.qml"),
            "note" => json!("This program has no 'future-thing' action."),
            "name" => json!("Unknown Action"),
            other => panic!("unexpected read of {other}"),
        })
    }
}

const QML: &str = r#"
import QtQml

QtObject {
    property string result: model.name + " | " + model.qmlPath + " | " + model.note
}
"#;

const NAME: &str =
    "action_editor_models::unknown_tests::an_unknown_tags_editor_is_the_unknown_model";
const CHILD: &str = "GREMLIN_UNKNOWN_ACTION_CHILD";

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
fn an_unknown_tags_editor_is_the_unknown_model() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_unknown_action_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    host::install(std::sync::Arc::new(Backend));
    let editor = models::new_editor("future-thing", HANDLE, 0);
    assert_ne!(editor, 0, "an unknown tag has an editor model");
    let said = qml_check(QML, &[("model", editor)]);
    assert_eq!(
        said,
        "Unknown Action | file:///qml/UnknownAction.qml | This program has no 'future-thing' action."
    );
}
