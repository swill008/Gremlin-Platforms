// SPDX-License-Identifier: GPL-3.0-only

//! F-UI17 (01 S42, S45): Options > General showed the group "VJoy" for the display group
//! "vJoy": `ConfigGroup.qml` capitalised every heading that began with a lower-case letter,
//! and `Helpers.capitalize` turns the "v" into "V". The heading expression is cut from the
//! real `qml/ConfigGroup.qml` and run with the real `Helpers.capitalize` from
//! `qml/helpers.js`, off-screen: "vJoy" stays "vJoy" (on the old source it is "VJoy"), a
//! stored all-lower-case group ("labels") is still capitalised. The child copy of the test
//! program is the one-application-per-process guard.

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

#[allow(clippy::expect_used)] // a test helper: the real QML source must have its expressions
fn heading_qml() -> String {
    let group = include_str!("../../../../qml/ConfigGroup.qml").replace("\r\n", "\n");
    let helpers = include_str!("../../../../qml/helpers.js").replace("\r\n", "\n");
    let at = group
        .find("text: /^[a-z]/")
        .expect("the heading expression is in ConfigGroup.qml");
    let line = &group[at..at + group[at..].find('\n').expect("a line end")];
    let expr = line.trim_start_matches("text: ");
    let from = helpers
        .find("function capitalize(value)")
        .expect("Helpers.capitalize");
    let cap = &helpers[from..from + helpers[from..].find("\n}\n").expect("its end") + 2];
    let tpl = r#"
import QtQml

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()

    property QtObject helpers: QtObject {
        id: helpersStub
        CAP
    }

    function heading(groupName) {
        var Helpers = helpersStub
        return EXPR
    }

    function run() {
        return ["vJoy", "labels", "Startup and Tray", "recovery"].map(heading).join("|")
    }
}
"#;
    tpl.replace("CAP", cap).replace("EXPR", expr)
}

const NAME: &str = "config_group_heading_qml_tests::a_display_group_heading_keeps_its_capitals";
const CHILD: &str = "GREMLIN_CONFIG_GROUP_HEADING_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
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
fn a_display_group_heading_keeps_its_capitals() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_config_group_heading_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    assert_eq!(
        qml_check(&heading_qml(), &[]),
        "vJoy|Labels|Startup and Tray|Recovery"
    );
}
