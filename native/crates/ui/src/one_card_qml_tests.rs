// SPDX-License-Identifier: GPL-3.0-only

//! ONE-CARD (07 S11, gripe 16): choosing another device in the Device Mapping Editor makes one
//! map card, for that device. The name was changed before the id, and the card's key follows
//! both, so a card for the new name and the OLD device was made first, worked out that
//! device's chips, worked out the new device's chips when the id followed, and was thrown
//! away. The real device change, card key and card id are cut out of
//! `qml/DialogDeviceMappingEditor.qml` and its map area part
//! `qml/DeviceMapCanvas.qml` (so an old or new source is what runs) and run
//! off-screen over an `Instantiator` in the `Repeater`'s place. The child copy of the test
//! program is the one-application-per-process guard (the platform is set inside Qt and
//! asserted before any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

/// The text of `src` from `start` up to `end`.
fn cut<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let len = src[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{start} ends"));
    &src[from..from + len]
}

fn card_qml() -> String {
    let editor =
        include_str!("../../../../qml/DialogDeviceMappingEditor.qml").replace("\r\n", "\n");
    // To-do 224 moved the map card's delegate into the editor's map area part.
    let canvas = include_str!("../../../../qml/DeviceMapCanvas.qml").replace("\r\n", "\n");
    let tpl = r#"
import QtQml
import QtQml.Models

QtObject {
    id: _editorWin
    property string result: ""
    Component.onCompleted: result = run()

    property string targetName: ""
    property string targetGuid: ""
    property string pendingGuid: ""
    property var log: []
    KEY
    readonly property var rows: [{ guid: "{t}", name: "Throttle" }, { guid: "{k}", name: "Keyboard" }]
    readonly property var targetRow: {
        for (var i = 0; i < rows.length; i++) {
            if (isTarget(rows[i].guid, rows[i].name))
                return rows[i]
        }
        return null
    }
    function isTarget(guid, name) {
        return guid === targetGuid || (targetName.length > 0 && name === targetName)
    }

    property list<QtObject> parts: [
        Instantiator {
            model: _editorWin.cardKey.length ? [_editorWin.cardKey] : []
            delegate: QtObject {
                required property var modelData
                GUID
                // The card works its chips out when it is made and when its device changes.
                onDGuidChanged: if (dGuid.length) _editorWin.log.push("chips " + dGuid)
                Component.onCompleted: _editorWin.log.push("card " + modelData)
            }
        }
    ]

    function choose(name, guid) {
        log = []
        pendingGuid = guid
        SWAP
        return log.join(", ")
    }
    function run() {
        return [choose("Keyboard", "{k}"), choose("Throttle", "{t}"), choose("Keyboard", "{k}")].join("\n")
    }
}
"#;
    tpl.replace(
        "KEY",
        cut(&editor, "readonly property string cardKey:", "\n"),
    )
    .replace(
        "GUID",
        cut(
            &canvas,
            "property string dGuid:",
            "property string dName: _editorWin",
        ),
    )
    .replace(
        "SWAP",
        cut(
            &editor[editor
                .find("function _finishSwitchSteps")
                .unwrap_or_default()..],
            "targetName = ",
            "_hw.responseEnd",
        ),
    )
}

const NAME: &str = "one_card_qml_tests::another_device_makes_one_card_for_that_device";
const CHILD: &str = "GREMLIN_ONE_CARD_CHILD";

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
fn another_device_makes_one_card_for_that_device() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_one_card_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&card_qml(), &[]);
    let want = [
        "chips {k}, card {k}|Keyboard",
        "chips {t}, card {t}|Throttle",
        "chips {k}, card {k}|Keyboard",
    ]
    .join("\n");
    assert_eq!(got, want);
}
