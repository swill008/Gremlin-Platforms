// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's rows that work on the selection have one rule (13 S127: an
//! action's state is its control's; checkpoint C, dry-run fault F1). `qml/flow_actions.js`
//! owns it (`canDelete`, `canDuplicate`, `canTidySelection`, `canAlign`, `canDistribute`,
//! `canZoomToSelection`), its declared actions read it, and `qml/FlowMenuBar.qml` binds each
//! row's `enabled` to the same function.
//!
//! The real `flow_actions.js` is declared through the program's real command list
//! (`theme/Gremlin/Menus/commands.js`, the `Gremlin.Menus` module) for a stand-in window whose
//! editor has only `running` and `selectionJson`, and `action.list`'s answer
//! (`Commands.listActions`) and `action.run`'s (`Commands.runAction`) are read off-screen.
//! On the old source, with nothing selected, Delete, Duplicate, Tidy Selection and Align were
//! listed as enabled while the menus greyed them.
//!
//! The child copy of the test program is the one-application-per-process guard (the platform
//! is set inside Qt and asserted before any Qt work); it finds `Gremlin.Menus` through
//! `QML_IMPORT_PATH` (the repository's `theme` folder).

#![allow(clippy::expect_used)] // tests: the real sources must hold what they cut

use std::path::{Path, PathBuf};

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;
use crate::qml_text_tests::src;

const NAME: &str = "flow_actions_qml_tests::action_list_reads_the_menus_rule";
const DISTRIBUTE: &str = "flow_actions_qml_tests::distribute_reads_the_menus_rule";
const MOVES: &str = "flow_actions_qml_tests::a_connection_already_first_or_last_cant_move";
const ZOOM: &str = "flow_actions_qml_tests::zoom_to_selection_reads_the_menus_rule";
const MISSING: &str = "flow_actions_qml_tests::a_run_names_every_missing_required_argument";
const LEADERS: &str =
    "flow_actions_qml_tests::the_leader_actions_call_the_editor_and_read_the_selection";
const SIZES: &str =
    "flow_actions_qml_tests::the_size_actions_call_the_editor_and_read_the_charts_sizes";
const CHILD: &str = "GREMLIN_FLOW_ACTIONS_CHILD";

/// A folder of the repository (from its root).
fn repo_path(folder: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(folder);
    std::fs::canonicalize(&path).unwrap_or(path)
}

/// A file of the repository as a file URL test QML imports.
fn file_url(folder: &str, file: &str) -> String {
    let path = repo_path(folder).join(file);
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.trim_start_matches("//?/");
    format!("file:///{}", text.trim_start_matches('/'))
}

/// The stand-in window and the checks; `result` is one line per case.
fn scenario_qml() -> String {
    let tpl = r#"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property string selectionJson: '{"boxes":[],"leaders":[]}'
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
    }
    // A menu row's binding, as FlowMenuBar.qml writes it: it must follow the selection.
    property bool alignRow: FlowActions.canAlign(_w)

    Component.onCompleted: result = run()

    readonly property var ids: ["flowEditor.delete", "flowEditor.box.duplicate",
                                "flowEditor.tidy.selection", "flowEditor.align"]

    // The Insert menu's rows while running: Frame works (a frame is layout), Action… doesn't.
    readonly property var insertIds: ["flowEditor.box.add", "flowEditor.frame.add"]

    function listed(ids) {
        var l = Commands.listActions("Binding Flow Editor")
        var out = []
        for (var i = 0; i < ids.length; i++) {
            var r = null
            for (var j = 0; j < l.actions.length; j++)
                if (l.actions[j].id === ids[i])
                    r = l.actions[j]
            out.push(ids[i].replace("flowEditor.", "") + "=" + (r === null ? "missing"
                     : (r.enabled ? "on" : "off:" + r.reason)))
        }
        return out.join(" ")
    }
    function select(boxes, leaders) {
        _editor.selectionJson = JSON.stringify({ boxes: boxes, leaders: leaders })
    }
    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        lines.push("none " + listed(ids))
        var ran = Commands.runAction("Binding Flow Editor", "flowEditor.delete", {})
        lines.push("run delete " + JSON.stringify(ran))
        lines.push("row " + alignRow)
        select(["b1"], [])
        lines.push("one " + listed(ids))
        select(["b1", "b2"], [])
        lines.push("two " + listed(ids))
        lines.push("row " + alignRow)
        select([], ["c1"])
        lines.push("leader " + listed(ids))
        select(["b1"], [])
        _editor.running = true
        lines.push("running " + listed(ids))
        // FRAMES (pf9/frames, 16 S343): a selection of frames alone is deleted while running.
        _editor.selectionJson = JSON.stringify({ boxes: [], leaders: [], frames: ["f1"] })
        lines.push("running frame " + listed(ids))
        // FRAMES (16 S60, S92, S343; question 31 a): Insert › Frame works while running.
        lines.push("running insert " + listed(insertIds))
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"#;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

/// Distribute (Arrange › Distribute Across and Down): three boxes, as its menu rows; it only
/// moves boxes, so it works while the profile is running.
fn distribute_qml() -> String {
    let tpl = r#"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property string selectionJson: '{"boxes":["b1","b2"],"leaders":[]}'
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
    }
    property bool row: FlowActions.canDistribute(_w)

    Component.onCompleted: result = run()

    function listed() {
        var l = Commands.listActions("Binding Flow Editor")
        for (var j = 0; j < l.actions.length; j++)
            if (l.actions[j].id === "flowEditor.distribute")
                return (l.actions[j].enabled ? "on" : "off:" + l.actions[j].reason) + " row " + row
        return "missing"
    }
    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        lines.push("two " + listed())
        lines.push("run " + JSON.stringify(Commands.runAction("Binding Flow Editor", "flowEditor.distribute",
                                                               { how: "horizontal" })))
        _editor.selectionJson = '{"boxes":["b1","b2","b3"],"leaders":[]}'
        lines.push("three " + listed())
        _editor.running = true
        lines.push("running " + listed())
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"#;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

/// Move Earlier / Move Later on a connection and on a control box (16 S21): the editor's
/// `connectionMoveReason` and `bindingMoveReason` say "" or why; the stand-in editor knows c1
/// (first) and c2 (last) of one point, and s1 (first) and s2 (last) of one control's bindings.
fn moves_qml() -> String {
    let tpl = r#"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property string selectionJson: '{"boxes":[],"leaders":[]}'
        function bindingMoveReason(start, earlier) {
            if (start === "s1" && earlier)
                return "It is already the first binding."
            if (start === "s2" && !earlier)
                return "It is already the last binding."
            return ""
        }
        function moveBinding(start, earlier) { return "" }
        function connectionMoveReason(id, earlier) {
            if (id === "c1" && earlier)
                return "It is already the first connection."
            if (id === "c2" && !earlier)
                return "It is already the last connection."
            return ""
        }
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
    }

    Component.onCompleted: result = run()

    function oneBinding(action, s) {
        var ran = Commands.runAction("Binding Flow Editor", action, { binding: s })
        return action.replace("flowEditor.", "") + " " + s + " " + JSON.stringify(ran)
    }
    function one(action, c) {
        var ran = Commands.runAction("Binding Flow Editor", action, { connection: c })
        return action.replace("flowEditor.connection.", "") + " " + c + " "
               + JSON.stringify(ran)
    }
    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        lines.push(one("flowEditor.connection.moveEarlier", "c1"))
        lines.push(one("flowEditor.connection.moveLater", "c2"))
        lines.push(oneBinding("flowEditor.binding.moveEarlier", "s1"))
        lines.push(oneBinding("flowEditor.binding.moveLater", "s2"))
        _editor.running = true
        lines.push(one("flowEditor.connection.moveEarlier", "c2"))
        lines.push(oneBinding("flowEditor.binding.moveEarlier", "s2"))
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"#;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

/// View › Zoom to Selection: anything selected (a box or a connection); it works while the
/// profile runs.
fn zoom_qml() -> String {
    let tpl = r#"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property string selectionJson: '{"boxes":[],"leaders":[]}'
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
    }
    property bool row: FlowActions.canZoomToSelection(_w)

    Component.onCompleted: result = run()

    function listed() {
        var l = Commands.listActions("Binding Flow Editor")
        for (var j = 0; j < l.actions.length; j++)
            if (l.actions[j].id === "flowEditor.zoomToSelection")
                return (l.actions[j].enabled ? "on" : "off:" + l.actions[j].reason) + " row " + row
        return "missing"
    }
    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        lines.push("none " + listed())
        lines.push("run " + JSON.stringify(Commands.runAction("Binding Flow Editor",
                                                               "flowEditor.zoomToSelection", {})))
        _editor.selectionJson = '{"boxes":[],"leaders":["c1"]}'
        lines.push("leader " + listed())
        _editor.selectionJson = '{"boxes":["b1"],"leaders":[]}'
        lines.push("box " + listed())
        _editor.running = true
        lines.push("running " + listed())
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"#;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

/// Runs the test `name` alone in a child copy of the test program; the wait is bounded (2 min).
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
fn in_own_process(name: &str) {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", name, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .env("QML_IMPORT_PATH", repo_path("theme"))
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

/// With nothing selected `action.list` gives Delete, Duplicate, Tidy Selection and Align as
/// disabled, as the menus grey them, and `action.run` refuses with the shared reason; each
/// follows the selection as its menu row does, and Delete and Duplicate are greyed while the
/// profile runs ("The profile is running.") while Tidy and Align are not (16 S93, S100, S101),
/// except that Delete takes a selection of frames alone then (a frame is layout, 16 S343).
#[test]
fn action_list_reads_the_menus_rule() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(NAME);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&scenario_qml(), &[]);
    let want = [
        "none delete=off:Select a box, a connection or a frame to delete. box.duplicate=off:Select one box to duplicate. \
         tidy.selection=off:Select a box to tidy. align=off:Select two or more boxes to align.",
        r#"run delete {"ran":false,"reason":"Select a box, a connection or a frame to delete."}"#,
        "row false",
        "one delete=on box.duplicate=on tidy.selection=on align=off:Select two or more boxes to align.",
        "two delete=on box.duplicate=off:Select one box to duplicate. tidy.selection=on align=on",
        "row true",
        "leader delete=on box.duplicate=off:Select one box to duplicate. \
         tidy.selection=off:Select a box to tidy. align=off:Select two or more boxes to align.",
        "running delete=off:The profile is running. box.duplicate=off:The profile is running. \
         tidy.selection=on align=off:Select two or more boxes to align.",
        "running frame delete=on box.duplicate=off:The profile is running. \
         tidy.selection=off:Select a box to tidy. align=off:Select two or more boxes to align.",
        "running insert box.add=off:The profile is running. frame.add=on",
    ]
    .join("\n");
    assert_eq!(got, want);
}

/// Distribute is listed disabled under three boxes, as its menu rows grey it, and refused by
/// `action.run` with the shared reason; it follows the selection and works while running.
#[test]
fn distribute_reads_the_menus_rule() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(DISTRIBUTE);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&distribute_qml(), &[]);
    let want = [
        "two off:Select three or more boxes to distribute. row false",
        r#"run {"ran":false,"reason":"Select three or more boxes to distribute."}"#,
        "three on row true",
        "running on row true",
    ]
    .join("\n");
    assert_eq!(got, want);
}

/// Move Earlier on the first connection of a point and Move Later on the last are refused by
/// `action.run` with the reason (not {ran: true}); a middle one is not refused here, and while
/// the profile runs the running sentence comes first (16 S21; 13 S121).
#[test]
fn a_connection_already_first_or_last_cant_move() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(MOVES);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&moves_qml(), &[]);
    assert!(
        got.contains(
            r#"moveEarlier c1 {"ran":false,"reason":"It is already the first connection."}"#
        ),
        "{got}"
    );
    assert!(
        got.contains(r#"moveLater c2 {"ran":false,"reason":"It is already the last connection."}"#),
        "{got}"
    );
    assert!(
        got.contains(r#"moveEarlier c2 {"ran":false,"reason":"The profile is running."}"#),
        "{got}"
    );
    // A control box's Move Earlier / Move Later (16 S21, changed 2026-12-24: Move Earlier/Later
    // at the ends a): the same rule with the binding's words. Fails on the old code: both ran.
    assert!(
        got.contains(
            r#"binding.moveEarlier s1 {"ran":false,"reason":"It is already the first binding."}"#
        ),
        "{got}"
    );
    assert!(
        got.contains(
            r#"binding.moveLater s2 {"ran":false,"reason":"It is already the last binding."}"#
        ),
        "{got}"
    );
    assert!(
        got.contains(r#"binding.moveEarlier s2 {"ran":false,"reason":"The profile is running."}"#),
        "{got}"
    );
}

/// Zoom to Selection is listed disabled with nothing selected, as its menu row greys it, and
/// refused by `action.run` with "Select a box to zoom to."; a box or a connection selected
/// makes it enabled, also while the profile runs.
#[test]
fn zoom_to_selection_reads_the_menus_rule() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(ZOOM);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&zoom_qml(), &[]);
    let want = [
        "none off:Select a box to zoom to. row false",
        r#"run {"ran":false,"reason":"Select a box to zoom to."}"#,
        "leader on row true",
        "box on row true",
        "running on row true",
    ]
    .join("\n");
    assert_eq!(got, want);
}

/// Reconnect a Leader End with no arguments: the answer names every required argument it lacks.
fn missing_qml() -> String {
    let tpl = r#"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property string selectionJson: '{"boxes":[],"leaders":[]}'
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
    }

    Component.onCompleted: result = run()

    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        lines.push(JSON.stringify(Commands.runAction("Binding Flow Editor",
                                                     "flowEditor.leader.reconnect", {})))
        lines.push(JSON.stringify(Commands.runAction("Binding Flow Editor",
                                                     "flowEditor.leader.reconnect", { id: "c1", end: "output" })))
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"#;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

/// Fails on the old code (FIX-LIST 8, L-11): `action.run` with no arguments for Reconnect a
/// Leader End named only the first; it names every missing required argument.
#[test]
fn a_run_names_every_missing_required_argument() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(MISSING);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&missing_qml(), &[]);
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), 2, "{got}");
    assert!(
        lines[0].contains("needs 'id', 'end' and 'box'.") && lines[0].contains("bad_args"),
        "{got}"
    );
    assert!(
        lines[1].contains("needs 'box'.") && !lines[1].contains("'end' and"),
        "{got}"
    );
}

/// The menu rows read the same rule: each row's `enabled` is the `flow_actions.js` function.
#[test]
fn the_menu_rows_bind_to_the_declared_rule() {
    let menu = src(include_str!("../../../../qml/FlowMenuBar.qml"));
    assert!(menu.contains("import \"flow_actions.js\" as FlowActions"));
    for (id, rule) in [
        ("flowEditor.box.duplicate", "FlowActions.canDuplicate(_win)"),
        ("flowEditor.delete", "FlowActions.canDelete(_win)"),
        (
            "flowEditor.tidy.selection",
            "FlowActions.canTidySelection(_win)",
        ),
        ("flowEditor.align", "FlowActions.canAlign(_win)"),
        ("flowEditor.distribute", "FlowActions.canDistribute(_win)"),
        ("flowEditor.size.resetAll", "FlowActions.hasSizes(_win)"),
        (
            "flowEditor.zoomToSelection",
            "FlowActions.canZoomToSelection(_win)",
        ),
    ] {
        let at = menu
            .find(&format!("actionId: \"{id}\""))
            .unwrap_or_else(|| panic!("the {id} row"));
        let row = &menu[at..at + menu[at..].find("onTriggered").expect("its onTriggered")];
        assert!(
            row.contains(&format!("enabled: {rule}")),
            "{id}: its enabled is not {rule}:\n{row}"
        );
    }

    let actions = src(include_str!("../../../../qml/flow_actions.js"));
    for (id, rule) in [
        ("a(\"box.duplicate\"", "canDuplicate(w, args.box)"),
        ("a(\"delete\"", "canDelete(w)"),
        ("a(\"tidy.selection\"", "canTidySelection(w)"),
        ("a(\"align\"", "canAlign(w)"),
        ("a(\"distribute\"", "canDistribute(w)"),
        ("a(\"size.resetAll\"", "hasSizes(w)"),
        ("a(\"zoomToSelection\"", "canZoomToSelection(w)"),
    ] {
        let at = actions.find(id).unwrap_or_else(|| panic!("{id}"));
        let next = actions[at + 1..]
            .find("\n        a(")
            .map_or(actions.len(), |n| at + 1 + n);
        assert!(
            actions[at..next].contains(&format!("return {rule}")),
            "{id} does not read {rule}"
        );
    }
}

/// The leader actions (to-dos 272, 271): each calls the editor's invokable of the contract's
/// name with the contract's arguments, `ids` as comma-joined text (the selected leaders when
/// left out); Paste Format is greyed until a format is held; Delete Leader works while the
/// profile runs only on loose leaders (16 S93).
fn leaders_qml() -> String {
    let tpl = r##"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property bool leaderFormatHeld: false
        property string selectionJson: '{"boxes":[],"leaders":[]}'
        property string calls: ""
        function _rec(s) { calls += s + ";"; return "" }
        function setLeaderStyle(ids, style) { return _rec("style " + ids + " " + style) }
        function swapLeaderHeads(ids) { return _rec("swap " + ids) }
        function pasteLeaderFormat(ids) { return _rec("paste " + ids) }
        function deleteLeaders(ids) { return _rec("delete " + ids) }
        function selectLeader(id, spine) { return _rec("select " + id + " " + spine) }
        function addSpine(id, seg, shape, x, y) { return _rec("addSpine " + id + " " + seg + " " + shape + " " + x + " " + y) }
        function setOption(key, value) { return _rec("option " + key + " " + value) }
        function boxNamed(name) { return JSON.stringify({ box: name }) }
        function reconnectLeaderEnd(id, end, box, point, x, y) {
            return _rec("reconnect " + id + " " + end + " " + box + " [" + point + "] " + x + " " + y)
        }
    }
    QtObject {
        id: _canvas
        property var chart: ({ leaders: [{ id: "c1", loose: false }, { id: "c2", loose: true }] })
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
        property var canvas: _canvas
    }

    Component.onCompleted: result = run()

    function listed(ids) {
        var l = Commands.listActions("Binding Flow Editor")
        var out = []
        for (var i = 0; i < ids.length; i++) {
            var r = null
            for (var j = 0; j < l.actions.length; j++)
                if (l.actions[j].id === ids[i])
                    r = l.actions[j]
            out.push(ids[i].replace("flowEditor.", "") + "=" + (r === null ? "missing"
                     : (r.enabled ? "on" : "off:" + r.reason)))
        }
        return out.join(" ")
    }
    function go(id, args) {
        return JSON.stringify(Commands.runAction("Binding Flow Editor", id, args))
    }
    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        var rows = ["flowEditor.leader.pasteFormat", "flowEditor.leader.delete", "flowEditor.leader.swapHeads"]
        lines.push("none " + listed(rows))
        _editor.selectionJson = '{"boxes":[],"leaders":["c1"]}'
        lines.push("c1 " + listed(rows))
        _editor.leaderFormatHeld = true
        lines.push("held " + listed(rows))
        _editor.running = true
        lines.push("running c1 " + listed(rows))
        _editor.selectionJson = '{"boxes":[],"leaders":["c2"]}'
        lines.push("running c2 " + listed(rows))
        _editor.running = false
        go("flowEditor.leader.style", { ids: "c1,c2", weight: 20, color: "#ffa500" })
        go("flowEditor.leader.swapHeads", {})
        go("flowEditor.leader.pasteFormat", {})
        go("flowEditor.leader.delete", { ids: "c1, c2" })
        go("flowEditor.select.leader", { id: "c1" })
        go("flowEditor.select.leader", { id: "c1", spine: 0 })
        go("flowEditor.leader.spine.add", { id: "c1", segment: 0, shape: "curved", x: 10.4, y: 20 })
        go("flowEditor.option.leaderDefault", { key: "flow-editor-leader-weight", value: 20 })
        go("flowEditor.option.leaderDefault", { key: "flow-editor-leader-shape", value: "straight" })
        go("flowEditor.leader.reconnect", { id: "c2", end: "input", box: "a7" })
        lines.push(_editor.calls.split(";").filter(function(s) { return s.length }).join("\n"))
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"##;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

#[test]
fn the_leader_actions_call_the_editor_and_read_the_selection() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(LEADERS);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&leaders_qml(), &[]);
    let want = [
        "none leader.pasteFormat=off:Select a leader first. leader.delete=off:Select a leader first. \
         leader.swapHeads=off:Select a leader first.",
        "c1 leader.pasteFormat=off:Copy a leader's format first. leader.delete=on leader.swapHeads=on",
        "held leader.pasteFormat=on leader.delete=on leader.swapHeads=on",
        "running c1 leader.pasteFormat=on leader.delete=off:The profile is running. leader.swapHeads=on",
        "running c2 leader.pasteFormat=on leader.delete=on leader.swapHeads=on",
        r##"style c1,c2 {"weight":20,"color":"#ffa500"}"##,
        "swap c2",
        "paste c2",
        "delete c1,c2",
        "select c1 -1",
        "select c1 0",
        "addSpine c1 0 curved 10 20",
        "option flow-editor-leader-weight 20",
        r#"option flow-editor-leader-shape "straight""#,
        "reconnect c2 input a7 [] NaN NaN",
    ]
    .join("\n");
    assert_eq!(got, want);
}

/// The size actions (16 S372-S374, D-16-GATES-RESIZE): a resize calls `resizeItem` with -1 for a
/// side not given and `invert` (Alt held, LG8 58 a) false unless the call says true, Reset Size calls `resetSizes` with comma-joined ids and is greyed when none
/// of the named items (the selection when none are named) has a size the person gave, and Reset
/// All Sizes is greyed when no item of the chart has one; all three work while the profile runs.
fn sizes_qml() -> String {
    let tpl = r##"
import QtQuick
import Gremlin.Menus
import "FLOW_ACTIONS" as FlowActions

Item {
    id: host
    property string result: ""

    QtObject {
        id: _editor
        property bool running: false
        property string selectionJson: '{"boxes":[],"leaders":[]}'
        property string chartJson: '{"boxes":[{"id":"b1","size":{"saved":false}},{"id":"b2","size":{"w":240,"h":56,"saved":true}}],"bindings":[{"start":"s1","gate_sizes":{"mode":{"saved":false},"claim":{"saved":false}}}],"central":[]}'
        property string calls: ""
        function _rec(s) { calls += s + ";"; return "" }
        function boxNamed(name) { return JSON.stringify({ box: name }) }
        function resizeItem(id, x, y, w, h, invert) { return _rec("resize " + id + " " + x + " " + y + " " + w + " " + h + " " + invert) }
        function resetSizes(ids) { return _rec("reset " + ids) }
        function resetAllSizes() { return _rec("resetAll") }
    }
    QtObject {
        id: _w
        property string title: "Binding Flow Editor"
        property bool visible: true
        property var editor: _editor
    }

    Component.onCompleted: result = run()

    function listed(ids, args) {
        var l = Commands.listActions("Binding Flow Editor")
        var out = []
        for (var i = 0; i < ids.length; i++) {
            var r = null
            for (var j = 0; j < l.actions.length; j++)
                if (l.actions[j].id === ids[i])
                    r = l.actions[j]
            out.push(ids[i].replace("flowEditor.", "") + "=" + (r === null ? "missing"
                     : (r.enabled ? "on" : "off:" + r.reason)))
        }
        return out.join(" ")
    }
    function go(id, args) {
        return JSON.stringify(Commands.runAction("Binding Flow Editor", id, args))
    }
    function run() {
        var token = Commands.openWindow(_w, "flowEditor")
        Commands.defineActions(token, FlowActions.list(_w))
        var lines = []
        var rows = ["flowEditor.box.resetSize", "flowEditor.size.resetAll"]
        lines.push("none " + listed(rows))
        _editor.selectionJson = '{"boxes":["b1"],"leaders":[]}'
        lines.push("b1 " + listed(rows))
        _editor.selectionJson = '{"boxes":["b1","b2"],"leaders":[]}'
        lines.push("b1,b2 " + listed(rows))
        _editor.running = true
        lines.push("running " + listed(rows))
        _editor.running = false
        go("flowEditor.box.resize", { id: "b1", x: 100.4, y: 50, w: 240 })
        go("flowEditor.box.resize", { id: "b2", x: 10, y: 20, w: 90, h: 70, invert: true })
        go("flowEditor.box.resetSize", { ids: "b1, b2" })
        go("flowEditor.size.resetAll", {})
        _editor.chartJson = '{"boxes":[{"id":"b1","size":{"saved":false}}],"bindings":[{"start":"s1","gate_sizes":{"claim":{"saved":true}}}]}'
        _editor.selectionJson = '{"boxes":[],"leaders":[]}'
        lines.push("gate " + listed(["flowEditor.size.resetAll"]))
        _editor.chartJson = '{"boxes":[{"id":"b1","size":{"saved":false}}]}'
        lines.push("auto " + listed(["flowEditor.size.resetAll"]))
        lines.push(_editor.calls.split(";").filter(function(s) { return s.length }).join("\n"))
        Commands.closeWindow(token)
        return lines.join("\n")
    }
}
"##;
    tpl.replace("FLOW_ACTIONS", &file_url("qml", "flow_actions.js"))
}

#[test]
fn the_size_actions_call_the_editor_and_read_the_charts_sizes() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process(SIZES);
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_flow_actions_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&sizes_qml(), &[]);
    let want = [
        "none box.resetSize=off:That box already has its normal size. size.resetAll=on",
        "b1 box.resetSize=off:That box already has its normal size. size.resetAll=on",
        "b1,b2 box.resetSize=on size.resetAll=on",
        "running box.resetSize=on size.resetAll=on",
        "gate size.resetAll=on",
        "auto size.resetAll=off:Every box already has its normal size.",
        "resize b1 100 50 240 -1 false",
        "resize b2 10 20 90 70 true",
        "reset b1, b2",
        "resetAll",
    ]
    .join("\n");
    assert_eq!(got, want);
}
