// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor writes back only what really changed (16 S20-S24: an unchanged edit
//! changes nothing; 16 S83: nothing counts as an edit until OK). The list model's
//! `actionChanged` (the feedback re-read, 05 S45) follows a real change once, and a change to
//! the same value sends nothing. Off-screen, in a child copy of the test program (Qt allows one
//! application per process), over the Condition box of `actions_all.xml` and the saved
//! answers of its program (`testdata/condition.json`).
//!
//! Before, setting a Keyboard condition's keys to the keys it has made the model send
//! `actionChanged` (the rule's counted-edit line, not the data, decided it).

use std::sync::Arc;

use gremlin_ui_shim::app_ffi::app_shim;

use crate::action_editor_backend as backend;
use crate::action_editor_backend::condition::tests::{open_the_condition, FakeEnv, GOLDEN};
use crate::action_editor_backend::RustEditorBackend;
use crate::action_editor_models as models;
use crate::profile_qml::fake::{self, FakePort};
use crate::profile_qml::with_open;
use crate::profile_qml_model::qml_check;

/// The Keyboard condition (the box's fourth, keys 30 and 29 extended) is given `keys`; then
/// `result` is the number of the list model's `actionChanged` signals and the keys' names.
fn qml(keys: &str) -> String {
    format!(
        r#"
import QtQml

QtObject {{
    id: root
    property int changes: 0
    property var watch: Connections {{
        target: model
        function onActionChanged() {{ root.changes += 1 }}
    }}
    property string result: ""
    Component.onCompleted: {{
        const keyboard = model.conditions[3]
        keyboard.updateFromUserInput([{keys}])
        result = root.changes + " | " + keyboard.states.join(", ")
    }}
}}
"#
    )
}

/// The key event the input listener gives (`eventType`, `deviceGuid`, `identifier`).
fn key(scan: i64, extended: bool) -> String {
    format!(
        r#"{{eventType: "key", deviceGuid: "keyboard", identifier: [{scan}, {}]}}"#,
        i32::from(extended)
    )
}

/// Runs the test `name` alone in a child copy of the test program; the wait is bounded (2 min).
fn in_own_process(name: &str, child_var: &str) {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", name, "--test-threads=1", "--nocapture"])
        .env(child_var, "1")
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

/// In the child: the off-screen application, the backend over the file's Condition box and
/// its editor model. Gives the port, the box's draft settings as text before any edit, and the
/// model's address.
fn open_condition_model() -> (Arc<FakePort>, gremlin_core::profile_model::DraftId, usize) {
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_condition_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    crate::binding_pages::testkit::ensure_registry();
    let golden: serde_json::Value = serde_json::from_str(GOLDEN).unwrap();
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(crate::action_editor_backend::tests::FakeWorld {
        port: Arc::clone(&port),
        facts: golden["world"].clone(),
        trace_on: std::sync::Mutex::new(false),
    });
    let editors = RustEditorBackend::new(port.clone(), world);
    backend::condition::register(&editors, Arc::new(FakeEnv::from_golden(&golden)));
    let (draft, handle) = open_the_condition(&editors, &port);
    backend::install(Arc::new(editors));
    let editor = models::new_editor("condition", handle, 0);
    assert_ne!(editor, 0, "the Condition box has an editor model");
    (port, draft, editor)
}

fn draft_text(port: &FakePort, draft: gremlin_core::profile_model::DraftId) -> String {
    with_open(port, |m| {
        gremlin_core::profile_model::actions::et_tostring(
            m.draft_settings(draft).expect("the draft"),
        )
    })
    .unwrap()
}

const SAME: &str =
    "action_editor_models::condition_tests::keys_set_to_the_keys_they_are_change_nothing";
const SAME_CHILD: &str = "GREMLIN_CONDITION_SAME_CHILD";

#[test]
fn keys_set_to_the_keys_they_are_change_nothing() {
    if std::env::var_os(SAME_CHILD).is_none() {
        in_own_process(SAME, SAME_CHILD);
        return;
    }
    let (port, draft, editor) = open_condition_model();
    let before = draft_text(&port, draft);
    let keys = format!("{}, {}", key(30, false), key(29, true));
    let said = qml_check(&qml(&keys), &[("model", editor)]);
    assert_eq!(said, "0 | A, Right Control");
    assert_eq!(draft_text(&port, draft), before, "nothing is written");
}

const OTHER: &str = "action_editor_models::condition_tests::another_key_is_written_once";
const OTHER_CHILD: &str = "GREMLIN_CONDITION_OTHER_CHILD";

#[test]
fn another_key_is_written_once() {
    if std::env::var_os(OTHER_CHILD).is_none() {
        in_own_process(OTHER, OTHER_CHILD);
        return;
    }
    let (port, draft, editor) = open_condition_model();
    let before = draft_text(&port, draft);
    let said = qml_check(&qml(&key(31, false)), &[("model", editor)]);
    assert_eq!(said, "1 | S");
    let after = draft_text(&port, draft);
    assert_ne!(after, before, "the new key is written");
    assert!(
        after.contains("<name>scan-code</name><value>31</value>"),
        "{after}"
    );
}
