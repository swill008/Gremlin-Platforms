// SPDX-License-Identifier: GPL-3.0-only

//! The History window's read warning (08 S21; the damaged-file study's H2,
//! findings/q3b-damaged-files.md) as QML runs it: the warning line is cut out of the real
//! `qml/DialogHistory.qml` (so an old or new source is what runs) and run off-screen over a
//! stand-in model. The child copy of the test program is the one-application-per-process guard
//! (the platform is set inside Qt and asserted before any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;
use crate::qml_text_tests::block;

/// The line over a model whose `readWarning` goes "", then `said`, then "": its shown state and
/// text each time, one line each.
fn warning_qml(said: &str) -> String {
    let line = block(
        include_str!("../../../../qml/DialogHistory.qml"),
        "objectName: \"historyReadWarningBox\"",
        "Rectangle {",
    )
    .replace("Style.", "stub.");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    id: host
    width: 600
    property string result: ""
    Component.onCompleted: result = run()
    QtObject {
        id: stub
        property color warn: "orange"
        property color fgStrong: "white"
        function dp(x) { return x }
        function alpha(c, a) { return c }
    }
    QtObject {
        id: _model
        property string readWarning: ""
    }
LINE
    function find(item, name) {
        for (var i = 0; i < item.children.length; ++i) {
            var c = item.children[i]
            if (c.objectName === name)
                return c
            var r = find(c, name)
            if (r !== null)
                return r
        }
        return null
    }
    function seen() {
        var box = find(host, "historyReadWarningBox")
        var label = find(host, "historyReadWarning")
        if (box === null || label === null)
            return "exception: no warning line"
        return box.visible + "|" + label.text
    }
    function run() {
        try {
            var out = [seen()]
            _model.readWarning = SAID
            out.push(seen())
            _model.readWarning = ""
            out.push(seen())
            return out.join("\n")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("LINE", &line)
        .replace("SAID", &serde_json::to_string(said).unwrap_or_default())
}

const NAME: &str =
    "history_warning_qml_tests::the_history_window_says_a_replaced_character_while_it_holds";
const CHILD: &str = "GREMLIN_HISTORY_WARNING_CHILD";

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

/// H2 (the lead: "the F8 warning on read"; DISPLAY question 5, a): the window shows the model's
/// `readWarning` on a line of its own while it is set, and hides it when it is "". FAILS on
/// ea1c74c7f: the window had no such line.
#[test]
fn the_history_window_says_a_replaced_character_while_it_holds() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_history_warning_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    let said = gremlin_core::error::CHARACTERS_REPLACED_SENTENCE;
    let got = qml_check(&warning_qml(said), &[]);
    assert_eq!(got, format!("false|\ntrue|{said}\nfalse|"));
}
