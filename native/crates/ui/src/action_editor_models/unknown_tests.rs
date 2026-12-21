// SPDX-License-Identifier: GPL-3.0-only

//! UNKNOWN-ACTION: an action of a type this program doesn't have gets the unknown editor
//! model whatever its tag (the old program's `model_for`: `UnknownActionData.tag`), and QML reads its
//! `note`, `qmlPath` and `name` from the editors' backend. Off-screen, in a child copy of
//! the test program (Qt allows one application per process). Before,
//! `new_editor("future-thing", ..)` answered 0 (no model) and the editor's page failed.

use std::sync::Arc;

use gremlin_ui_shim::app_ffi::app_shim;

use crate::action_editor_backend as backend;
use crate::action_editor_backend::unknown_tests::{editors, open, NOTE};
use crate::action_editor_models as models;
use crate::profile_qml_model::qml_check;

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

    // The editors' backend over a profile with an unknown action (`type="future-thing"`).
    let (port, editors_backend) = open();
    let (_, handle) = editors(&port, &editors_backend)
        .into_iter()
        .find(|(tag, _)| tag == "future-thing")
        .expect("the unknown action has an editor");
    backend::install(Arc::new(editors_backend));
    let editor = models::new_editor("future-thing", handle, 0);
    assert_ne!(editor, 0, "an unknown tag has an editor model");
    let said = qml_check(QML, &[("model", editor)]);
    assert_eq!(
        said,
        format!("Unknown Action | file:///qml:UnknownAction.qml | {NOTE}")
    );
}
