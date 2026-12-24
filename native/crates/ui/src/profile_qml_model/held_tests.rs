// SPDX-License-Identifier: GPL-3.0-only

//! The control box dialog's binding model ([`new_binding`]; 16 S85, USER 1 a)) on the
//! off-screen application: while it holds an edit it tells the open profile
//! (`ProfileModel::set_held_edits`), so the one fact "a settings dialog has edits not applied"
//! (`settings_have_edits`, 13 S58 (4)) is the profile's; when the model goes, the profile holds
//! none for it. Nothing reaches the binding until OK.
//!
//! Fails on the old code: the model stored into an editor's flag the profile never saw (and the
//! profile had no `settings_have_edits`). One test, run in its own process (Qt allows one
//! application per process).

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{InputKey, ProfileModel};
use gremlin_ui_shim::app_ffi::app_shim;

use super::{new_binding, qml_check, register_types};
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::fake::FakePort;
use crate::profile_qml::{self as rules, ProfilePort};

const QML: &str = r#"
import QtQml
import Gremlin.Profile 1.0

QtObject {
    property InputItemBindingModel held: heldObject
    property string result: {
        var before = held.note
        held.note = "Held in the dialog"
        return "note=" + held.note + " was=" + before
    }
}
"#;

const NAME: &str = "profile_qml_model::held_tests::a_control_box_dialog_model_tells_the_open_profile_while_it_holds_edits";
const CHILD: &str = "GREMLIN_PROFILE_QML_HELD_CHILD";

/// Runs this test alone in a child copy of the test program (bounded: 2 min).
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
fn a_control_box_dialog_model_tells_the_open_profile_while_it_holds_edits() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_profile_held_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let port = Arc::new(FakePort::with_file("actions_all.xml"));
    rules::install(port.clone());
    register_types();
    let has_edits = || {
        let mut answer = None;
        port.with_profile(&mut |m: &mut ProfileModel| answer = Some(m.settings_have_edits()));
        answer.expect("a profile is open")
    };

    let key = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickAxis,
        1,
        "Default",
    );
    let mut root = String::new();
    port.with_profile(&mut |m: &mut ProfileModel| {
        root = m.input(&key).expect("the axis").bindings[0].id.clone();
    });
    let before = port.xml();
    let held = new_binding(
        0,
        BindingAt {
            item: ItemRef::Input(key.clone()),
            root,
        },
        -1,
    );
    assert_ne!(held, 0);
    assert!(!has_edits(), "a dialog that holds nothing");

    let result = qml_check(QML, &[("heldObject", held)]);
    assert!(
        result.starts_with("note=Held in the dialog was="),
        "{result}"
    );
    assert!(has_edits(), "the dialog holds an edit: the profile says so");
    assert_eq!(port.xml(), before, "nothing reaches the binding until OK");

    // The dialog closes (the editor frees its model): the profile holds none for it.
    assert!(app_shim::object_delete_later(held));
    app_shim::app_send_deferred_deletes();
    assert!(!has_edits(), "the dialog is gone");
    rules::uninstall();
}
