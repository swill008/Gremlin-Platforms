// SPDX-License-Identifier: GPL-3.0-only

//! ROWS-QML (checkpoint C dry run, F5): opening the Device Bindings page wrote "TypeError:
//! Property '_rowOf' of object ControlTree_QMLTYPE_147 is not a function", just after
//! "QQmlVMEMetaObject: Internal error - attempted to evaluate a function in an invalid
//! context". `showKey()` (the jump to an input) looks once more on the next pass with
//! `Qt.callLater`; when the page is rebuilt first (its Loader unloads it), the Loader ends the
//! page's context, and with it the tree's, before it deletes the page. The tree object still
//! exists when the queued call runs, but its functions can't run in that context.
//!
//! The real `_rowOf` and `showKey` are cut from `qml/ControlTree.qml` into a small tree (an
//! inline component, so it has its own context under its page's, as the real file does), with
//! the real file's own private flags and its `Component.onDestruction` line. Pages of that tree
//! are loaded by Loaders in an off-screen window: one keeps its page (the second look still
//! scrolls to the row), one is rebuilt while its look is pending, and in the second test the
//! unloaded page is also deleted before the look runs. No warning may be written. On the old
//! source the rebuilt page gives the dry run's two warnings.
//!
//! Each test runs alone in a child copy of the test program (the one-application-per-process
//! guard: the platform is set inside Qt and asserted before any Qt work).

#![allow(clippy::expect_used)] // tests: the real sources must hold what they cut

use std::sync::Mutex;
use std::sync::PoisonError;

use gremlin_ui_shim::app_ffi::{self, app_shim};

use crate::qml_text_tests::{block, src};

const CHILD: &str = "GREMLIN_CONTROL_TREE_REVEAL_CHILD";

/// Every Qt message the child copy gets (the QML's own result line too).
static MESSAGES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Runs the test named `name` alone in a child copy of the test program (waits at most 2 min)
/// and returns false; in the child it starts the off-screen application and returns true.
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
fn in_child(name: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        if app_shim::app_platform_name().is_empty() {
            let args = vec!["gremlin_ui_control_tree_reveal_test.exe".to_owned()];
            assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
        }
        assert_eq!(app_shim::app_platform_name(), "offscreen");
        return true;
    }
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let full = format!("control_tree_reveal_qml_tests::{name}");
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

/// The real file's root lines the reveal's queued call may read: its private flags (one-line
/// `property <type> _name: <value>`) and its `Component.onDestruction`.
fn root_lines(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let private_flag = line.starts_with("    property ")
            && line
                .split_whitespace()
                .nth(2)
                .is_some_and(|name| name.starts_with('_'))
            && !line.trim_end().ends_with('{');
        if private_flag {
            out.push_str(line);
            out.push('\n');
        }
    }
    if let Some(at) = text.find("\n    Component.onDestruction:") {
        let line_end = at + 1 + text[at + 1..].find('\n').expect("a line end");
        if text[at + 1..line_end].trim_end().ends_with('{') {
            out.push_str("    ");
            out.push_str(&block(
                text,
                "\n    Component.onDestruction:",
                "Component.onDestruction:",
            ));
        } else {
            out.push_str(&text[at + 1..line_end]);
        }
        out.push('\n');
    }
    out
}

/// The window: a tree made of the real reveal code, its pages in three Loaders. On load it
/// shows row "k40" on each page; the kept page's list is put back to the top, the rebuilt one
/// is unloaded and loaded again, the dropped one only unloaded. A call queued after those
/// writes the result line once the tree's own queued calls have run.
fn window_qml() -> String {
    let text = src(include_str!("../../../../qml/ControlTree.qml"));
    let row_of = block(&text, "if (!layout || !key)", "function _rowOf(key)");
    let show_key = block(&text, "var row = _rowOf(key)", "function showKey(key)");
    let tpl = r#"
import QtQuick
import QtQuick.Window

Window {
    id: host
    width: 200
    height: 100
    visible: true

    // The page's layout model: one key per row.
    QtObject {
        id: _layoutStub
        function keyAt(i) { return i >= 0 && i < 60 ? "k" + i : "" }
    }

    component Tree: Item {
        id: _tree
        property var layout: _layoutStub
        property var opened: ({})
        property var collapsed: ({})
        property string highlightKey: ""
        readonly property alias list: _list
ROOT
        function toggleGroup(key) {}
        function toggleOpen(key) {}
        Timer { id: _flashTimer; interval: 600 }
        ListView {
            id: _list
            anchors.fill: parent
            model: 60
            delegate: Item {
                width: 200
                height: 20
                property string rowKind: "parent"
                property string groupKey: ""
                property string parentKey: ""
            }
        }
        ROWOF
        SHOWKEY
    }

    Component {
        id: _pageComp
        Item {
            readonly property alias tree: _pageTree
            Tree { id: _pageTree; anchors.fill: parent }
        }
    }

    Loader { id: _keep; width: 200; height: 100; sourceComponent: _pageComp }
    Loader { id: _rebuilt; width: 200; height: 100; sourceComponent: _pageComp }
    Loader { id: _dropped; width: 200; height: 100; sourceComponent: _pageComp }

    Component.onCompleted: {
        var kept = _keep.item.tree
        kept.list.forceLayout()
        var shown = kept.showKey("k40")
        kept.list.contentY = 0
        _rebuilt.item.tree.showKey("k40")
        _rebuilt.active = false
        _rebuilt.active = true
        _dropped.item.tree.showKey("k40")
        _dropped.active = false
        Qt.callLater(function() {
            console.log("reveal-test shown=" + shown + " again=" + (kept.list.contentY > 0)
                        + " newPage=" + (_rebuilt.item !== null))
        })
    }
}
"#;
    tpl.replace("ROOT", &root_lines(&text))
        .replace("ROWOF", &row_of)
        .replace("SHOWKEY", &show_key)
}

/// Loads the window, deletes the unloaded pages first when `delete_first`, then turns the
/// event loop until the result line is written (at most 1000 turns). Answers every message.
fn run_window(file_name: &str, delete_first: bool) -> Vec<String> {
    app_ffi::install_message_handler(Box::new(|message| {
        MESSAGES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message.to_owned());
    }));
    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    let dir = std::env::temp_dir().join(format!("gp-control-tree-reveal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the test folder");
    let file = dir.join(file_name);
    std::fs::write(&file, window_qml()).expect("the test window");
    let mut errors = String::new();
    let roots = app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(roots, 1, "{errors}");
    if delete_first {
        app_shim::app_send_deferred_deletes();
    }
    let done = |all: &Vec<String>| all.iter().any(|m| m.contains("reveal-test "));
    for _ in 0..1000 {
        if done(&MESSAGES.lock().unwrap_or_else(PoisonError::into_inner)) {
            break;
        }
        assert!(app_shim::app_events_turn(), "the application is closing");
    }
    app_ffi::remove_message_handler();
    let all = MESSAGES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(done(&all), "no result line: {all:#?}");
    all
}

/// The kept page shows its row again; the rebuilt page has a new page; nothing was written
/// about a function that couldn't run.
fn assert_quiet_reveal(all: &[String]) {
    assert!(
        all.iter()
            .any(|m| m.contains("reveal-test shown=true again=true newPage=true")),
        "{all:#?}"
    );
    let bad: Vec<&String> = all
        .iter()
        .filter(|m| {
            m.contains("TypeError")
                || m.contains("ReferenceError")
                || m.contains("invalid context")
                || m.contains("is not a function")
        })
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Fails on the old source: the rebuilt page's queued look calls `_rowOf` in the ended
/// context ("QQmlVMEMetaObject: Internal error - attempted to evaluate a function in an
/// invalid context", then "TypeError: Property '_rowOf' of object Tree(...) is not a
/// function").
#[test]
fn a_reveal_pending_while_the_page_is_rebuilt_writes_no_error() {
    if !in_child("a_reveal_pending_while_the_page_is_rebuilt_writes_no_error") {
        return;
    }
    assert_quiet_reveal(&run_window("RevealRebuilt.qml", false));
}

/// The unloaded pages are deleted before the queued look runs: still no error.
#[test]
fn a_reveal_pending_while_the_page_is_deleted_writes_no_error() {
    if !in_child("a_reveal_pending_while_the_page_is_deleted_writes_no_error") {
        return;
    }
    assert_quiet_reveal(&run_window("RevealDeleted.qml", true));
}
