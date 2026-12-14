// SPDX-License-Identifier: GPL-3.0-only

//! W-LAYOUT (window audit 2026-12-13, layout findings 3 and 5): two rows drew past the
//! window's right edge. The Device Library footer ("Library folder: ..." sat at x=563, 380
//! wide, in a 760 px window: the status text and the last-change bar never shrank, the folder
//! label was only capped) and the Find bar's "Profile running: stop it to edit" note on the
//! control pages (x=695, 194 wide in 800 px: a plain label with no room to give). This test
//! cuts the real rows out of `qml/WindowDeviceLibrary.qml` and `qml/ControlFindBar.qml` (so an
//! old or new source is what runs), puts them in an off-screen item of a narrow width, forces
//! the layout and measures where each shown child ends. The child copy of the test program is
//! the one-application-per-process guard (the platform is set inside Qt and asserted before
//! any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

/// The block that starts at the last `open` before `anchor`, to its matching closing brace
/// (`Style.` becomes `stub.`).
fn block(src: &str, anchor: &str, open: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let at = src
        .find(anchor)
        .unwrap_or_else(|| panic!("{anchor} is in the QML source"));
    let from = src[..at]
        .rfind(open)
        .unwrap_or_else(|| panic!("{open} starts before it"));
    let mut depth = 0usize;
    for (i, c) in src[from..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return src[from..from + i + 1].replace("Style.", "stub.");
                }
            }
            _ => {}
        }
    }
    panic!("{open} is not closed");
}

const STUB: &str = r#"
        QtObject {
            id: stub
            property color fgMuted: "gray"
            property color fgSoft: "gray"
            function dp(x) { return x }
        }"#;

/// The Find bar's note inside a row like the bar's first row: a search box (fills, least 160),
/// a combo box and a button, each of a fixed width, then the note. `WIDTH` wide.
fn find_bar_qml(width: u32) -> String {
    let src = include_str!("../../../../qml/ControlFindBar.qml");
    let note = block(src, "Why nothing here can be changed", "Label {");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: root
    width: WIDTH
    height: 60
    property string result: ""
    Component.onCompleted: result = run()
STUB
    QtObject { id: _bar; property bool locked: true; property string namePrefix: "t" }
    RowLayout {
        id: row
        anchors.fill: parent
        spacing: 8
        Rectangle {
            objectName: "box"
            Layout.fillWidth: true; Layout.minimumWidth: 160
            implicitWidth: 300; implicitHeight: 20; color: "red"
        }
        Rectangle { implicitWidth: 120; implicitHeight: 20; color: "green" }
        Rectangle { implicitWidth: 70; implicitHeight: 20; color: "blue" }
        NOTE
    }
    function run() {
        try {
            // No forceLayout() in JS (Qt 6.11): a Layout arranges its children when it is
            // completed and again on every geometry change, so by the root's onCompleted
            // (children complete first) the rows are laid out at the item's width.
            var n = null
            for (var i = 0; i < row.children.length; ++i) {
                if (row.children[i].objectName === "tLockedNote")
                    n = row.children[i]
            }
            if (n === null)
                return "exception: the note is not a child of the row (" + row.children.length + " children)"
            // the note's right edge, its width, its full text width, the search box's width
            return [n.x + n.width, n.width, n.implicitWidth, row.children[0].width].map(
                (v) => Math.round(v * 10) / 10).join(",")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("WIDTH", &width.to_string())
        .replace("STUB", STUB)
        .replace("NOTE", &note)
}

/// The Device Library footer row, cut from the real source, in an item `width` wide, with a
/// long status text, a last-change bar that wants 300 and a long folder.
fn footer_qml(width: u32) -> String {
    let src = include_str!("../../../../qml/WindowDeviceLibrary.qml");
    let row = block(src, "objectName: \"libraryStatus\"", "RowLayout {");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: _lib
    width: WIDTH
    height: 40
    property string result: ""
    Component.onCompleted: result = run()
STUB
    property bool busy: false
    property string undoText: "Rename"
    property string redoText: ""
    property string undoTitle: "Rename Test Stick to a long name"
    property string redoTitle: ""
    property bool justUndid: false
    function undo() {}
    function redo() {}
    property var lib: QtObject {
        property string statusText: "4 devices, 12 saved setups, autosaves kept 5, Library: 48 MB"
        property string folderText: "E:\\Users\\Someone\\Documents\\Gremlin Platforms\\device library"
    }
    // The shared bar wants 300 wide; the row caps it.
    component UndoBar: Item {
        property bool canUndo
        property bool canRedo
        property string undoTip
        property string redoTip
        property string lastChange
        property string undone
        signal undo()
        signal redo()
        implicitWidth: 300
        implicitHeight: 24
    }
    ROW
    function run() {
        try {
            var row = _footerRow
            // No forceLayout() in JS (Qt 6.11): a Layout arranges its children when it is
            // completed and again on every geometry change, so by the root's onCompleted
            // (children complete first) the rows are laid out at the item's width.
            // a child's x is the row's own: the row sits inside the item by its margins
            var out = []
            for (var i = 0; i < row.children.length; ++i) {
                var c = row.children[i]
                if (!c.visible)
                    continue
                if (c.objectName === "libraryStatus")
                    out.push("full:" + Math.round((row.x + c.x + c.implicitWidth) * 10) / 10)
                out.push((c.text !== undefined && String(c.text).indexOf("Library folder") === 0 ? "folder" : "item")
                         + ":" + Math.round((row.x + c.x + c.width) * 10) / 10)
            }
            return out.join(",")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("WIDTH", &width.to_string())
        .replace("STUB", STUB)
        .replace(
            "ROW",
            &row.replacen("RowLayout {", "RowLayout {\n    id: _footerRow", 1),
        )
}

/// The comma-separated numbers a find-bar run printed; a load error or script exception (the
/// QML check answers with its text) fails the test with that text instead of an empty parse.
fn numbers(got: &str) -> Vec<f64> {
    got.split(',')
        .map(|s| {
            s.parse()
                .unwrap_or_else(|_| panic!("the QML answered numbers, not: {got:?}"))
        })
        .collect()
}

/// `item:<right edge>` and `folder:<right edge>` entries, read back.
fn edges(got: &str) -> Vec<(String, f64)> {
    got.split(',')
        .map(|e| {
            let (name, edge) = e
                .split_once(':')
                .unwrap_or_else(|| panic!("the QML answered name:edge entries, not: {got:?}"));
            (
                name.to_owned(),
                edge.parse().unwrap_or_else(|_| panic!("a number: {got}")),
            )
        })
        .collect()
}

const NAME: &str = "layout_qml_tests::narrow_rows_stay_inside_the_window";
const CHILD: &str = "GREMLIN_LAYOUT_CHILD";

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
fn narrow_rows_stay_inside_the_window() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_layout_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    // Finding 5: in a 500 wide row the note ends inside it (old source: it kept its full width
    // and ended past the edge), is not squeezed to nothing, and with room keeps its full text.
    let narrow = qml_check(&find_bar_qml(500), &[]);
    let v = numbers(&narrow);
    assert!(
        v[0] <= 500.5,
        "narrow row: the note ends at {} of 500 ({narrow})",
        v[0]
    );
    assert!(
        v[1] >= 40.0,
        "narrow row: the note keeps some width ({narrow})"
    );
    let wide = qml_check(&find_bar_qml(1500), &[]);
    let v = numbers(&wide);
    assert!(
        v[0] <= 1500.5,
        "wide row: the note ends at {} ({wide})",
        v[0]
    );
    assert!(
        (v[1] - v[2]).abs() < 1.0,
        "wide row: the note shows its full text ({wide})"
    );

    // Finding 3: in a 760 wide footer every shown child ends inside the right margin (12), and
    // the folder text reaches to it. Old source: the status and last-change bar kept their
    // full width and the folder ended at 563 + 380 = 943.
    let got = qml_check(&footer_qml(760), &[]);
    for (name, edge) in edges(&got).into_iter().filter(|(n, _)| n != "full") {
        assert!(
            edge <= 760.0 - 12.0 + 0.5,
            "footer: {name} ends at {edge} of 760 ({got})"
        );
    }
    assert!(
        edges(&got)
            .iter()
            .any(|(n, e)| n == "folder" && *e >= 760.0 - 12.0 - 1.0),
        "footer: the folder text reaches the right margin ({got})"
    );
    // With room (1600) nothing is shortened and the folder is still at the right edge.
    let got = qml_check(&footer_qml(1600), &[]);
    assert!(
        edges(&got)
            .iter()
            .any(|(n, e)| n == "folder" && *e >= 1600.0 - 12.0 - 1.0),
        "wide footer: the folder at the right edge ({got})"
    );

    // The status shows in full in a 1111 wide window (the real text, size last). Old source:
    // the status was capped at a third of the width (370) and ended "Libr...".
    let real = footer_qml(1111).replace(
        "4 devices, 12 saved setups, autosaves kept 5, Library: 48 MB",
        "7 devices \u{00b7} no saved setups     Autosaves: newest 10 per stick     Library: 1.8 KB",
    );
    let got = qml_check(&real, &[]);
    let all = edges(&got);
    let shown = all.iter().find(|(n, _)| n == "item").map(|e| e.1);
    let full = all.iter().find(|(n, _)| n == "full").map(|e| e.1);
    assert!(
        shown.zip(full).is_some_and(|(s, f)| s >= f - 0.5),
        "1111 footer: the status ends at {shown:?}, its full text at {full:?} ({got})"
    );
}
