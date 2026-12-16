// SPDX-License-Identifier: GPL-3.0-only

//! GG4-C (gripe list numbers 63, 77, 79, 107). Real QML where a layout or an expression decides
//! the result, source reads for the rest.
//!
//! - 63: a long status line in Screen Saver Mode's Status table wraps inside its column. The
//!   real `Flow` is cut from `qml/WindowScreenSaverMode.qml`, put in a narrow row and measured
//!   (old source: the labels kept their full width and ended past the edge).
//! - 79: Options > Scripts shows the script file's name; the expression is cut from
//!   `qml/ScriptManager.qml` and run on a Windows and a slash path.
//! - 77 and 107: the captions, tips and the lighter red are pinned in the sources.
//!
//! The child copy of the test program is the one-application-per-process guard (the platform
//! is set inside Qt and asserted before any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The block that starts at the last `open` before `anchor`, to its matching closing brace
/// (`Style.` becomes `stub.`).
#[allow(clippy::expect_used)] // a test helper: the real QML source must hold the anchor
fn block(text: &str, anchor: &str, open: &str) -> String {
    let at = text
        .find(anchor)
        .unwrap_or_else(|| panic!("{anchor} is in the QML source"));
    let from = text[..at].rfind(open).expect("the block opens before it");
    let mut depth = 0usize;
    for (i, c) in text[from..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return text[from..from + i + 1].replace("Style.", "stub.");
                }
            }
            _ => {}
        }
    }
    panic!("{open} is not closed");
}

/// The status line's value and detail labels, in a 200 wide row beside a 50 wide label, with a
/// long value and a long detail. Answers the right edge of each (value, detail).
fn status_qml() -> String {
    let text = src(include_str!("../../../../qml/WindowScreenSaverMode.qml"));
    let flow = block(&text, "objectName: \"ssmStatusValue_\"", "Flow {");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: root
    width: 200
    height: 200
    property string result: ""
    Component.onCompleted: result = run()
    QtObject {
        id: stub
        property color okText: "green"
        property color warn: "yellow"
        property color fg: "white"
        property color fgMuted: "gray"
        function dp(x) { return x }
    }
    QtObject {
        id: _stRow
        property int index: 0
        property var modelData: ({ value: "listening on the loopback address only, nothing else", detail: "restart it from Devices when the port changes", tone: "ok" })
    }
    RowLayout {
        id: row
        anchors.fill: parent
        spacing: 12
        Rectangle { implicitWidth: 50; implicitHeight: 10; color: "red" }
        FLOW
    }
    function run() {
        var f = row.children[1]
        var out = []
        for (var i = 0; i < f.children.length; ++i)
            out.push(Math.round(f.x + f.children[i].x + f.children[i].width))
        return out.join(",")
    }
}
"#;
    tpl.replace("FLOW", &flow)
}

/// The script file name expression, run on three paths.
fn file_name_qml() -> String {
    let text = src(include_str!("../../../../qml/ScriptManager.qml"));
    let at = text
        .find("readonly property string fileName:")
        .unwrap_or_else(|| panic!("fileName is in ScriptManager.qml"));
    let line = &text[at..at + text[at..].find('\n').unwrap_or_default()];
    let expr = line.trim_start_matches("readonly property string fileName: ");
    let tpl = r#"
import QtQml

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()
    function name(path) {
        return EXPR
    }
    function run() {
        return [name("E:\\Scripts\\broken.py"), name("/home/u/follow_and_tick.py"), name("plain.py")].join("|")
    }
}
"#;
    tpl.replace("EXPR", expr)
}

const NAME: &str = "gg4c_qml_tests::real_qml_of_gg4_c";
const CHILD: &str = "GREMLIN_GG4C_CHILD";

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
fn real_qml_of_gg4_c() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_gg4c_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    // 63: the row is 200 wide, the first label 50 and the gap 12, so the column ends at 200.
    let got = qml_check(&status_qml(), &[]);
    let edges: Vec<f64> = got
        .split(',')
        .map(|v| v.parse().unwrap_or_else(|_| panic!("edges, not {got:?}")))
        .collect();
    assert_eq!(edges.len(), 2, "value and detail: {got}");
    for edge in &edges {
        assert!(
            *edge <= 200.5,
            "a status line ends at {edge} of 200 ({got})"
        );
    }

    // 79: the file's name, for either kind of slash.
    assert_eq!(
        qml_check(&file_name_qml(), &[]),
        "broken.py|follow_and_tick.py|plain.py"
    );
}

#[test]
fn calibration_names_its_bars_boxes_and_icon_buttons() {
    // 77: captions in the bars, above the boxes; tips on the two icon buttons.
    let qml = src(include_str!("../../../../qml/DialogCalibration.qml"));
    for caption in [
        "BarCaption { text: \"Raw\" }",
        "BarCaption { text: \"Calibrated\" }",
        "FieldCaption { text: \"Lowest\" }",
        "FieldCaption { text: \"Center from\" }",
        "FieldCaption { text: \"Center to\" }",
        "FieldCaption { text: \"Highest\" }",
        "ToolTip.text: \"Reset this axis\"",
        "ToolTip.text: \"Save this axis\"",
    ] {
        assert!(
            qml.contains(caption),
            "{caption} is in DialogCalibration.qml"
        );
    }
}

#[test]
fn script_rows_lead_with_the_file_and_tip_their_buttons() {
    // 79: the file's name first, the instance small under it; tips on path and buttons.
    let qml = src(include_str!("../../../../qml/ScriptManager.qml"));
    let file = qml
        .find("objectName: \"scriptFile\"")
        .expect("the file label");
    let name = qml
        .find("objectName: \"scriptName\"")
        .expect("the instance label");
    assert!(file < name, "the file's name comes before the instance's");
    assert!(qml.contains("text: _item.path\n                        visible: _hoverFile.hovered"));
    assert_eq!(
        qml.matches("ToolTip.text: \"").count(),
        3,
        "three button tips"
    );
}

#[test]
fn script_errors_use_a_red_that_reads_on_black() {
    // 107: Style.error is #A20025 (dark red); the shared light red is Style.dangerText.
    let qml = src(include_str!("../../../../qml/ScriptManager.qml"));
    let at = qml
        .find("objectName: \"scriptLoadError\"")
        .expect("the error label");
    let label = &qml[at..at + 400];
    assert!(label.contains("color: Style.dangerText"), "{label}");
    assert!(!label.contains("Style.error"), "{label}");
}
