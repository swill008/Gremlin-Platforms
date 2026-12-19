// SPDX-License-Identifier: GPL-3.0-only

//! W-LAYOUT (window audit 2026-12-13, layout findings 3 and 5): two rows drew past the
//! window's right edge. The Device Library footer ("Library folder: ..." sat at x=563, 380
//! wide, in a 760 px window: the status text and the last-change bar never shrank, the folder
//! label was only capped) and the Find bar's "Stop the profile to edit." note on the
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

// ---- Device Library gripes 54-56, 67, 74 and 111 (batch 3, agent GG3-C) ------------------------

/// The function `name`, from `function name(` to its closing brace.
fn func_block(src: &str, name: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let from = src
        .find(&format!("function {name}("))
        .unwrap_or_else(|| panic!("function {name} is in the QML source"));
    let mut depth = 0usize;
    let mut started = false;
    for (i, c) in src[from..].char_indices() {
        match c {
            '{' => {
                depth += 1;
                started = true;
            }
            '}' => {
                depth -= 1;
                if started && depth == 0 {
                    return src[from..from + i + 1].to_owned();
                }
            }
            _ => {}
        }
    }
    panic!("function {name} is not closed");
}

/// A stand-in for the `Style` singleton with the members the cut-out pieces read.
const STYLE_STUB: &str = r#"
    QtObject {
        id: stub
        property color fg: "white"
        property color fgMuted: "gray"
        property color fgSoft: "gray"
        property color fgDisabled: "gray"
        property int fontSize: 15
        property color accent: "blue"
        property color danger: "red"
        property color dangerText: "red"
        property color bgRaised: "black"
        property string iconFont: "Arial"
        function dp(x) { return x }
        function alpha(c, a) { return c }
    }"#;

const FIND_JS: &str = r#"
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
    }"#;

/// The real `qml/MessageLine.qml` showing `text`, in a 400 wide item: the bar's height, the close
/// button's and the text area's bottom edges, the text area's height and its content's height.
fn message_line_qml(text: &str) -> String {
    let src = include_str!("../../../../qml/MessageLine.qml");
    let line = block(src, "objectName: \"messageLine\"", "Rectangle {")
        .replace(
            "property string text: \"\"",
            &format!("property string text: \"{text}\""),
        )
        .replace(
            "objectName: \"messageLine\"",
            "objectName: \"messageLine\"\n    width: 400",
        );
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: host
    width: 400
    height: 700
    property string result: ""
    Component.onCompleted: result = run()
STYLE
    LINE
FIND
    function run() {
        try {
            var close = find(_root, "messageClose")
            var flick = find(_root, "messageScroll")
            if (close === null || flick === null)
                return "exception: no close button or text area (" + (close === null) + "," + (flick === null) + ")"
            return [_root.height, close.y + close.height, flick.y + flick.height, flick.height, flick.contentHeight]
                .map((v) => Math.round(v * 10) / 10).join(",")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("STYLE", STYLE_STUB)
        .replace("LINE", &line)
        .replace("FIND", FIND_JS)
}

/// The real Undo / Redo pair: the gap between the words "Undo" and "Redo".
fn undo_bar_qml() -> String {
    let src = include_str!("../../../../qml/UndoBar.qml");
    let bar = block(src, "id: _root", "RowLayout {");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: host
    width: 600
    height: 60
    property string result: ""
    Component.onCompleted: result = run()
STYLE
    component DisabledReason: QtObject {
        property Item target
        property string reason
    }
    BAR
    function run() {
        try {
            var undo = _root.children[0]
            var redo = _root.children[1]
            return [(redo.x + redo.leftPadding) - (undo.x + undo.width - undo.rightPadding)]
                .map((v) => Math.round(v * 10) / 10).join(",")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("STYLE", STYLE_STUB).replace("BAR", &bar)
}

/// The real Device Library Settings dialog (stand-ins for the file picker and the heading):
/// its own height.
fn library_settings_qml() -> String {
    let src = include_str!("../../../../qml/DialogLibrarySettings.qml");
    let dialog = block(src, "objectName: \"librarySettingsDialog\"", "Dialog {").replace(
        "property var lib: null",
        "property var lib: QtObject { property bool busy: false; property var partList: []; function settings() { return {} } }",
    );
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: host
    width: 700
    height: 700
    property string result: ""
    Component.onCompleted: result = run()
STYLE
    component FilePicker: QtObject {
        property string kind
        property string mode
        property string title
        property string folder
        signal picked(var selected)
        function open() {}
    }
    component SectionHeading: Label { font.bold: true }
    DIALOG
    function run() {
        try {
            return String(Math.round(_dlg.implicitHeight))
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("STYLE", STYLE_STUB).replace("DIALOG", &dialog)
}

/// The real Copy to Another Stick dialog with `modes` modes: the width its contents ask for
/// and the number of rows made for the modes.
fn library_copy_qml(modes: u32) -> String {
    let src = include_str!("../../../../qml/DialogLibraryCopy.qml");
    let dialog = block(src, "objectName: \"libraryCopyDialog\"", "Dialog {");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: host
    width: 700
    height: 700
    property string result: ""
    Component.onCompleted: result = run()
STYLE
    component SectionHeading: Label { font.bold: true }
    component LibraryBefore: Item {
        property string title
        property var plan: null
        signal outputsPicked()
    }
    DIALOG
    function run() {
        try {
            var list = []
            for (var i = 0; i < MODES; ++i)
                list.push({ name: "A mode with a long name " + i, checked: true })
            _dlg.parts = { bindings: true }
            _dlg.modes = list
            var box = _modeScroll.parent
            var column = box.parent.parent
            return [column.implicitWidth, _modeFlow.children.length]
                .map((v) => Math.round(v)).join(",")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("STYLE", STYLE_STUB)
        .replace("DIALOG", &dialog)
        .replace("MODES", &modes.to_string())
}

/// The real History right pane in a split view `width` wide: its content width and the width it
/// has to show it in.
fn history_pane_qml(width: u32) -> String {
    let src = include_str!("../../../../qml/DialogHistory.qml");
    let pane = block(src, "id: _detailScroll", "Flickable {");
    let tpl = r#"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: host
    width: WIDTH
    height: 400
    property string result: ""
    Component.onCompleted: result = run()
STYLE
    QtObject {
        id: _root
        property string selected: "a"
        property var shown: ({ title: "Changed the modes", when: "today", area: "profile", tag: "",
                               effect: "Puts the modes back.", canRestoreBefore: true,
                               canRestoreAfter: true, effectAfter: "" })
        property bool isCleared: false
        property bool showFull: false
        property string message: ""
        property int diffAt: 0
        property var diffBlocks: []
        function restore(w) {}
        function goToChange(i) {}
    }
    component DiffSide: Item { property string side }
    component DiffList: Item { property string side; property var twin }
    SplitView {
        anchors.fill: parent
        Item { SplitView.preferredWidth: 10; SplitView.minimumWidth: 10 }
        PANE
    }
    function run() {
        try {
            return [_detail.width, _detailScroll.width, _detailButtons.columns]
                .map((v) => Math.round(v * 10) / 10).join(",")
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("WIDTH", &width.to_string())
        .replace("STYLE", STYLE_STUB)
        .replace("PANE", &pane)
}

/// Gripe 74: the Library's `openOn` from the menu (no name, no id) with the stored last device.
fn library_open_qml() -> String {
    let src = include_str!("../../../../qml/WindowDeviceLibrary.qml");
    let funcs: String = ["openOn", "_lastDevice", "_rowOf"]
        .iter()
        .map(|name| func_block(src, name))
        .collect::<Vec<_>>()
        .join("\n");
    let tpl = r#"
import QtQuick

Item {
    id: _lib
    property string result: ""
    property bool hasSel: false
    Component.onCompleted: result = run()
    property var lib: QtObject {
        property var rows: [{ key: "dev-A" }]
        property string selected: "untouched"
        property var selectedKeys: []
        function refresh() {}
        function findDevice(n, g) { return "" }
        function select(k) { selected = k }
    }
    property var _place: QtObject {
        property string stored: "{\"device\":\"dev-A\"}"
        property string asked: ""
        function toolRowState(n) { asked = n; return stored }
    }
    function showMessage(t, b) {}
    function openCopy() {}
    function openSwap() {}
    function openOutput() {}
FUNCS
    function run() {
        try {
            openOn("", "", "")
            var present = lib.selected
            _place.stored = "{\"device\":\"dev-GONE\"}"
            openOn("", "", "")
            var gone = lib.selected
            return present + "|" + gone + "|" + _place.asked
        } catch (e) {
            return "exception: " + e
        }
    }
}
"#;
    tpl.replace("FUNCS", &funcs)
}

/// The checks of gripes 54-56, 67, 74 and 111 over the real QML pieces (the caller has made the
/// off-screen application).
fn library_gripes() {
    // 67 and 111 (bar): the shared message line. A short text: the close button and the text
    // sit inside the bar. A long report (every missing control): the bar stops growing and the
    // text scrolls inside it. Old source: the bar was 12 px more than the text and its
    // close button overshot it; a long text made the bar as high as the text.
    let short = qml_check(&message_line_qml("This file can't be read."), &[]);
    let v = numbers(&short);
    assert!(v[1] <= v[0] + 0.5, "close button inside the bar ({short})");
    assert!(v[2] <= v[0] + 0.5, "text area inside the bar ({short})");
    let words: Vec<String> = (9..=64).map(|n| format!("Button {n}")).collect();
    let long = qml_check(&message_line_qml(&words.join(", ")), &[]);
    let v = numbers(&long);
    assert!(
        v[0] <= 120.0 + 16.0 + 0.5,
        "a long report stops at its cap ({long})"
    );
    assert!(
        v[4] > v[3] + 1.0,
        "the long report scrolls inside the bar ({long})"
    );
    assert!(
        v[1] <= v[0] + 0.5 && v[2] <= v[0] + 0.5,
        "everything inside the bar ({long})"
    );

    // 111 (Undo / Redo): the two words sit side by side.
    let gap = numbers(&qml_check(&undo_bar_qml(), &[]))[0];
    assert!(gap <= 16.0, "Undo and Redo are {gap} apart");

    // 56: the settings dialog is as high as its settings (old source: 143 px, the content
    // spilled out).
    let high = numbers(&qml_check(&library_settings_qml(), &[]))[0];
    // (The stub holds no part tick boxes, so the content is its shortest: 167 here, 143 on the old source.)
    assert!(high >= 160.0, "the settings dialog is {high} high");

    // LIB-COPY-MODES-CUT (10 S23): 40 modes ask for no more width than 2 do, and all are
    // there (old source: one row, over 8,000 px wide). How they wrap and scroll in the real
    // window: test/parity_ui/test_library_copy_undo_names.py.
    let few = numbers(&qml_check(&library_copy_qml(2), &[]));
    let many = numbers(&qml_check(&library_copy_qml(40), &[]));
    assert!(
        many[0] <= few[0] + 0.5,
        "40 modes {many:?}, 2 modes {few:?}"
    );
    assert!(few[1] >= 2.0 && many[1] >= 40.0, "a mode is missing");

    // 55: History's right pane is never wider than its window: its buttons go under each other
    // when they don't fit in one row.
    let narrow = numbers(&qml_check(&history_pane_qml(330), &[]));
    assert!(
        narrow[0] <= narrow[1] && narrow[2] < 2.0,
        "narrow: the buttons are under each other inside the pane ({narrow:?})"
    );
    let wide = numbers(&qml_check(&history_pane_qml(1600), &[]));
    assert!(
        wide[0] <= wide[1] && wide[2] > 3.0,
        "wide: one row of buttons ({wide:?})"
    );

    // 74: the Library opens on the device used last, empty when it is gone, and reads that
    // from its own remembered name.
    let got = qml_check(&library_open_qml(), &[]);
    assert_eq!(got, "dev-A||deviceLibrary", "the remembered device");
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
        "7 devices \u{00b7} no configurations     Autosaved: the newest 10 per stick     Library: 1.8 KB",
    );
    let got = qml_check(&real, &[]);
    let all = edges(&got);
    let shown = all.iter().find(|(n, _)| n == "item").map(|e| e.1);
    let full = all.iter().find(|(n, _)| n == "full").map(|e| e.1);
    assert!(
        shown.zip(full).is_some_and(|(s, f)| s >= f - 0.5),
        "1111 footer: the status ends at {shown:?}, its full text at {full:?} ({got})"
    );

    library_gripes();
}
