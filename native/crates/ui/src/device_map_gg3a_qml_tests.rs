// SPDX-License-Identifier: GPL-3.0-only

//! GG3-A (gripes 30, 31, 65, 71, 73, 74: the Device Mapping Editor's half of batch 3). The real
//! code is cut out of the QML and JS sources (so an old or new source is what runs) and run
//! off-screen over stubs of what it touches:
//!
//! - 30 (07 S156): `hitTest` in `qml/rig_hit.js`: a chip covering its own hotspot takes the press.
//! - 31 (07 S161): a command row of Insert / Arrange / Leader / Format works out whether it applies
//!   again each time its menu opens (`cmdRev`).
//! - 65: `qml/RigPropsPanel.qml` scrolls to the picture's Look sliders.
//! - 71: the message is at the right of the status bar and goes with the next action or device.
//! - 73 (07 S133, S135): a ticked menu row keeps its key; the Edit menu greys, not hides.
//! - 74 (07 S2): the window opens on the device it was last on.
//!
//! Each test runs alone in a child copy of the test program (the one-application-per-process
//! guard: the platform is set inside Qt and asserted before any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

const CHILD: &str = "GREMLIN_GG3A_CHILD";

fn editor() -> String {
    include_str!("../../../../qml/DialogDeviceMappingEditor.qml").replace("\r\n", "\n")
}

/// The editor's menu bar and status line, split out of the window (to-do 224).
fn menu_bar() -> String {
    include_str!("../../../../qml/DeviceMapMenuBar.qml").replace("\r\n", "\n")
}

/// The editor's plane code, split out of the window (to-do 224).
fn planes() -> String {
    include_str!("../../../../qml/DeviceMapPlanes.qml").replace("\r\n", "\n")
}

fn status_bar() -> String {
    include_str!("../../../../qml/DeviceMapStatusBar.qml").replace("\r\n", "\n")
}

fn hit_js() -> String {
    include_str!("../../../../qml/rig_hit.js").replace("\r\n", "\n")
}

/// From `start` to the first `end` after it, `end` included; panics when `start` is missing.
fn cut(src: &str, start: &str, end: &str) -> String {
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the source"));
    let len = src[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{start} ends"));
    src[from..from + len + end.len()].to_owned()
}

/// An editor method (four spaces in) as a whole, comments before it left out.
fn method(src: &str, name: &str) -> String {
    cut(src, &format!("    function {name}("), "\n    }\n")
}

/// The block that starts at `open` (the last one before `anchor`) to its closing brace.
fn block(src: &str, anchor: &str, open: &str) -> String {
    let at = src
        .find(anchor)
        .unwrap_or_else(|| panic!("{anchor} is in the source"));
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
                    return src[from..from + i + 1].to_owned();
                }
            }
            _ => {}
        }
    }
    panic!("{open} is not closed");
}

/// Runs the test named `name` alone in a child copy of the test program (waits at most 2 min)
/// and returns false; in the child it starts the off-screen application and returns true.
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
fn in_child(name: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        if app_shim::app_platform_name().is_empty() {
            let args = vec!["gremlin_ui_gg3a_test.exe".to_owned()];
            assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
        }
        assert_eq!(app_shim::app_platform_name(), "offscreen");
        return true;
    }
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let full = format!("device_map_gg3a_qml_tests::{name}");
    let mut child = Command::new(exe)
        .args(["--exact", &full, "--test-threads=1", "--nocapture"])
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
    false
}

// ---- 30: a chip covering its own hotspot -----------------------------------------------------

fn hit_qml() -> String {
    let js = hit_js();
    let hit = cut(&js, "function hitTest(mx, my) {", "\n}\n");
    // The old source has no `_chipCovers`: the cut is empty then and the old hit test runs.
    let covers = if js.contains("function _chipCovers(") {
        cut(&js, "function _chipCovers(", "\n}\n")
    } else {
        String::new()
    };
    let tpl = r##"
import QtQml

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()

    property var nodes: [ { id: "c1", kind: "chip" } ]
    property string groupEditId: ""
    property var chipRect: ({ x: 60, y: 92, w: 80, h: 16 })
    function inEditPlane(n) { return true }
    function isGroup(n) { return false }
    function isHidden(n) { return false }
    function isLocked(n) { return false }
    function isDraw(n) { return false }
    function isSelected(id) { return false }
    function leaderList(n) { return [] }
    function hotBlocked(n) { return false }
    function hotPt(n) { return { x: 100, y: 100 } }
    function hotSz(n) { return 10 }
    function _nearLeader(n, x, y) { return null }
    property var _ed: ({})
    property var chipItem: QtObject {
        property real width: root.chipRect.w
        property real height: root.chipRect.h
        function mapFromItem(from, x, y) { return { x: x - root.chipRect.x, y: y - root.chipRect.y } }
    }
    property var _chips: QtObject { function itemAt(i) { return root.chipItem } }

    COVERS
    HIT

    function kind(x, y) { return hitTest(x, y).kind }
    function run() {
        var out = []
        // The chip is drawn over its hotspot: a press on it is the chip's.
        out.push("on the chip: " + kind(100, 100))
        // Just under the chip, still within the hotspot's reach: the hotspot's.
        out.push("beside the chip: " + kind(100, 109))
        // The chip moved off: the hotspot can be dragged.
        chipRect = { x: 300, y: 92, w: 80, h: 16 }
        out.push("chip moved off: " + kind(100, 100))
        return out.join("\n")
    }
}
"##;
    tpl.replace("COVERS", &covers).replace("HIT", &hit)
}

#[test]
fn a_chip_over_its_own_hotspot_takes_the_press() {
    if !in_child("a_chip_over_its_own_hotspot_takes_the_press") {
        return;
    }
    let want = [
        "on the chip: chip",
        "beside the chip: hot",
        "chip moved off: hot",
    ]
    .join("\n");
    assert_eq!(qml_check(&hit_qml(), &[]), want);
}

// ---- 31: a command row is worked out again as its menu opens ---------------------------------

fn row_qml() -> String {
    let ed = editor();
    let comp = &ed[ed
        .find("id: _cmdItemComp")
        .unwrap_or_else(|| panic!("the row component"))..];
    let enabled = cut(comp, "enabled:", "\n");
    let tpl = r##"
import QtQuick

Item {
    id: _editorWin
    property string result: ""
    Component.onCompleted: result = run()

    property int cmdRev: 0
    // What the editor's state says without telling anyone (a plain value in a plain object).
    property var plain: ({ ok: false })
    // The command-menus part's `cmdOk`, which the row calls through its id.
    QtObject {
        id: _dmCommands
        function cmdOk(id) { return plain.ok }
    }

    Item {
        id: row
        property string cmdId: "arrange.resetPicture"
        ENABLED
    }

    function run() {
        var before = row.enabled
        plain.ok = true
        // What refreshCommandTexts does as the menu opens.
        cmdRev++
        return before + "," + row.enabled
    }
}
"##;
    tpl.replace("ENABLED", enabled.trim_end())
}

#[test]
fn a_command_row_reads_the_editor_again_as_its_menu_opens() {
    if !in_child("a_command_row_reads_the_editor_again_as_its_menu_opens") {
        return;
    }
    assert_eq!(qml_check(&row_qml(), &[]), "false,true");
}

// ---- 65: Properties scrolls to the picture sliders -------------------------------------------

fn props_qml() -> String {
    let src = include_str!("../../../../qml/RigPropsPanel.qml").replace("\r\n", "\n");
    let body = &src[src
        .find("\nRectangle {")
        .unwrap_or_else(|| panic!("the panel"))
        + 1..];
    let body = body
        .replace("Style.", "stub.")
        .replace(
            "id: _panel\n",
            "id: _panel\n    width: 260\n    height: 120\n",
        )
        .replace("property var ed: null", "property var ed: top.edStub");
    let tpl = r##"
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: top
    width: 260
    height: 120
    property string result: ""
    Component.onCompleted: result = run()

    QtObject {
        id: stub
        property color accent: "orange"
        property color bgCard: "black"
        property color bgSelected: "gray"
        property color clear: "transparent"
        property color fg: "white"
        property color fgDisabled: "gray"
        property color fgMuted: "gray"
        property color fgSoft: "gray"
        property color fgStrong: "white"
        property string iconFont: "Arial"
        property color line: "gray"
        property color lineStrong: "gray"
        property color onColor: "black"
        function dp(x) { return x }
    }

    property var edStub: QtObject {
        property bool linkSize: false
        function setProp(key, value) {}
        function propsModel() {
            var fields = []
            for (var i = 0; i < 14; i++)
                fields.push({ kind: "number", key: "n" + i, label: "Field " + i, value: 1, min: 0, max: 100, suffix: "" })
            fields.push({ kind: "heading", key: "look", label: "Look" })
            fields.push({ kind: "slider", key: "opacity", label: "Opacity", value: 50, min: 0, max: 100, step: 1, suffix: "%" })
            return { title: "Picture", locked: false, fields: fields }
        }
    }

    PANEL

    function find(item, name) {
        if (item.objectName === name)
            return item
        var kids = item.children ? Array.from(item.children) : []
        if (item.contentItem && item.contentItem.children)
            kids = kids.concat(Array.from(item.contentItem.children))
        for (var i = 0; i < kids.length; i++) {
            var hit = find(kids[i], name)
            if (hit)
                return hit
        }
        return null
    }

    function run() {
        var slider = find(_panel, "propSlider_opacity")
        if (!slider)
            return "no opacity slider"
        var before = slider.mapToItem(_panel, 0, 0).y + slider.height
        var flick = find(_panel, "propsFlick")
        if (!flick)
            return "the panel does not scroll: the slider ends at " + Math.round(before) + " of " + _panel.height
        flick.contentY = Math.max(0, flick.contentHeight - flick.height)
        var after = slider.mapToItem(_panel, 0, 0).y + slider.height
        return "below at first=" + (before > _panel.height) + " reachable=" + (after <= _panel.height + 1)
    }
}
"##;
    tpl.replace("PANEL", &body)
}

#[test]
fn properties_scrolls_to_the_picture_sliders() {
    if !in_child("properties_scrolls_to_the_picture_sliders") {
        return;
    }
    assert_eq!(
        qml_check(&props_qml(), &[]),
        "below at first=true reachable=true"
    );
}

// ---- 71: the message is in the status bar and goes with the next action or device ------------

fn status_qml() -> String {
    let ed = editor();
    let state = cut(
        &ed,
        "    property string statusText: \"\"",
        "    function say(text, failed) {\n        showStatus(text, failed === true)\n    }\n",
    );
    let moved = method(&planes(), "notePlaneMoved");
    let on_key = cut(&ed, "onCardKeyChanged:", "\n");
    let tpl = r##"
import QtQml

QtObject {
    id: _editorWin
    property string result: ""
    Component.onCompleted: result = run()

    property string cardKey: ""
    property var edObj: QtObject {
        property int histAt: 0
        property int undone: 0
        function undo() { undone++ }
    }
    function _ed() { return edObj }

    ONKEY
    STATE
    MOVED

    function shown() { return statusText + (statusFailed ? " (failed)" : "") }
    function run() {
        var out = []
        say("Saved to the module file.")
        out.push("said: " + shown())
        statusActed(false)
        out.push("same history step: " + shown())
        edObj.histAt = 1
        statusActed(false)
        out.push("a new step: [" + shown() + "]")
        say("Mirrored.")
        statusActed(true)
        out.push("a map press: [" + shown() + "]")
        say("Not written.", true)
        out.push("failure: " + shown())
        cardKey = "{k}|Keyboard"
        out.push("another device: [" + shown() + "]")
        notePlaneMoved("background", 2)
        out.push("moved: " + shown() + " / " + statusUndoText)
        _statusUndo()
        out.push("undo link ran: " + edObj.undone)
        return out.join("\n")
    }
}
"##;
    tpl.replace("ONKEY", on_key.trim_end())
        .replace("STATE", &state)
        .replace("MOVED", &moved)
}

#[test]
fn the_message_goes_with_the_next_action_or_device() {
    if !in_child("the_message_goes_with_the_next_action_or_device") {
        return;
    }
    let want = [
        "said: Saved to the module file.",
        "same history step: Saved to the module file.",
        "a new step: []",
        "a map press: []",
        "failure: Not written. (failed)",
        "another device: []",
        "moved: Moved to Background / Undo",
        "undo link ran: 1",
    ]
    .join("\n");
    assert_eq!(qml_check(&status_qml(), &[]), want);
}

/// Where the message is: in the status bar, not in a line of its own above the map.
#[test]
fn the_message_sits_in_the_status_bar() {
    let ed = editor();
    assert!(
        !ed.contains("id: _messageLine"),
        "no message line above the map"
    );
    let bar = block(&status_bar(), "id: _statusLine", "ToolBar {");
    assert!(
        bar.contains("objectName: \"dmeStatusMessage\""),
        "the message is a label of the status bar"
    );
    assert!(
        bar.contains("statusFailed ? Style.dangerText"),
        "red for a failure"
    );
}

// ---- 73: a ticked row keeps its key; Edit greys, not hides ------------------------------------

fn tick_qml() -> String {
    let src =
        include_str!("../../../../theme/Gremlin/Menus/ThemedMenuItem.qml").replace("\r\n", "\n");
    let content = block(
        &src,
        "// A ticked row keeps its shortcut",
        "contentItem: Item {",
    )
    .replacen("contentItem: Item {", "Item {", 1)
    .replace("Style.", "stub.");
    let tpl = r##"
import QtQuick

Item {
    id: control
    width: 300
    height: 30
    property string result: ""
    Component.onCompleted: result = run()

    property bool checkable: true
    property bool checked: true
    property string hint: "F6"
    property string text: "Chips"
    property var subMenu: null
    property bool danger: false
    property font font

    QtObject {
        id: stub
        property color menuAccent: "orange"
        property color menuDanger: "red"
        property color menuHint: "gray"
        property color menuText: "white"
        property color menuTextOff: "gray"
        property int menuRowH: 24
        property int menuTextPx: 13
        function dp(x) { return x }
    }

    CONTENT

    function texts() {
        var row = control.children[0]
        var out = []
        for (var i = 0; i < row.children.length; i++) {
            var c = row.children[i]
            if (c.visible && typeof c.text === "string")
                out.push(c.text)
        }
        return out.join("|")
    }

    function run() {
        var out = []
        out.push("ticked: " + texts())
        checked = false
        out.push("not ticked: " + texts())
        checkable = false
        out.push("plain: " + texts())
        return out.join("\n")
    }
}
"##;
    tpl.replace("CONTENT", &content)
}

#[test]
fn a_ticked_menu_row_keeps_its_key() {
    if !in_child("a_ticked_menu_row_keeps_its_key") {
        return;
    }
    let want = [
        "ticked: Chips|F6|\u{2713}",
        "not ticked: Chips|F6|",
        "plain: Chips|F6",
    ]
    .join("\n");
    assert_eq!(qml_check(&tick_qml(), &[]), want);
}

/// The Edit menu greys what cannot be used (it was hidden), and a greyed submenu stays too.
#[test]
fn the_edit_menu_greys_instead_of_hiding() {
    let menu = block(&menu_bar(), "objectName: \"dmeMenuEdit\"", "ThemedMenu {");
    let head = &menu[..menu.find("beforeShow").expect("its beforeShow")];
    assert!(head.contains("compact: false"), "Edit is not compact");
    let theme =
        include_str!("../../../../theme/Gremlin/Menus/ThemedMenu.qml").replace("\r\n", "\n");
    let sub = cut(
        &theme,
        "if (item.subMenu) {",
        "} else {\n                on = item.shown",
    );
    assert!(
        sub.contains("if (compact)") && sub.contains("item.enabled = item.subMenu.enabled"),
        "a submenu of a menu that is not compact is greyed, not left out"
    );
}

// ---- 74: the window opens on the device it was last on ----------------------------------------

fn last_qml() -> String {
    let ed = editor();
    let same = method(&ed, "sameGuid");
    let remembered = method(&ed, "rememberedDevice");
    let open_blank = method(&ed, "openBlank");
    let tpl = r##"
import QtQml

QtObject {
    id: win
    property string result: ""
    Component.onCompleted: result = run()

    property bool editing: false
    property string pendingDevice: ""
    property var log: []
    property var kept: ({ name: "", guid: "" })
    property var rowsNow: []
    property var _opts: QtObject { function lastDevice() { return win.kept } }
    property var _devices: QtObject { function listRows() { return win.rowsNow } }
    function isDirty() { return false }
    function show() {}
    function raise() {}
    function requestActivate() {}
    function askLeave(kind) { log.push("ask " + kind) }
    function clearToBlank() { log.push("blank") }
    function openForDevice(name, guid) { log.push("open " + name + " " + guid) }

    SAME
    REMEMBERED
    OPENBLANK

    function press(label, keptNow, rows) {
        log = []
        kept = keptNow
        rowsNow = rows
        openBlank()
        return label + ": " + log.join(", ")
    }
    function run() {
        var rows = [{ guid: "{t}", name: "Throttle" }, { guid: "{k}", name: "Keyboard" }]
        return [
            press("kept and there", { name: "Throttle", guid: "{T}" }, rows),
            press("kept, gone", { name: "Pedals", guid: "{p}" }, rows),
            press("nothing kept", { name: "", guid: "" }, rows),
            press("kept by name only", { name: "Keyboard", guid: "" }, rows)
        ].join("\n")
    }
}
"##;
    tpl.replace("SAME", &same)
        .replace("REMEMBERED", &remembered)
        .replace("OPENBLANK", &open_blank)
}

#[test]
fn the_window_opens_on_the_device_it_was_last_on() {
    if !in_child("the_window_opens_on_the_device_it_was_last_on") {
        return;
    }
    let want = [
        "kept and there: open Throttle {t}",
        "kept, gone: blank",
        "nothing kept: blank",
        "kept by name only: open Keyboard {k}",
    ]
    .join("\n");
    assert_eq!(qml_check(&last_qml(), &[]), want);
}
