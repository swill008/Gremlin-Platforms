// SPDX-License-Identifier: GPL-3.0-only

//! FIND-POOL (07 S58 S163, D-07-FIND-POOL-FILTER): Press to find for a control with no chip.
//! The real `findInPool` is cut out of `qml/DialogDeviceMappingEditor.qml` (so an old or new
//! source is what runs) and run off-screen over stubs of what it touches. Option off (the
//! default): the pool filter text is kept, the control's entry is flagged lit and scrolled to,
//! and the note adds "(clear the filter to see it)" only when the filter hides the entry.
//! Option on: the filter becomes the control's name. On the old source there is no
//! `findInPool` (the handler set the filter at once), so the cut fails. The child copy of the
//! test program is the one-application-per-process guard (the platform is set inside Qt and
//! asserted before any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

/// `findInPool` as the window source has it.
fn cut(src: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let start = "function findInPool(label, kind, hwId) {";
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let len = src[from..]
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{start} ends"));
    src[from..from + len + "\n    }\n".len()].to_owned()
}

fn find_qml() -> String {
    let editor = include_str!("../../../../qml/DialogDeviceMappingEditor.qml");
    let tpl = r#"
import QtQml

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()

    property string poolFilter: ""
    property string poolFlashKey: ""
    property var resItems: []
    property var opts: ({ values: { "find-filters-pool": false } })
    property var _opts: opts
    property var notes: []
    property var scrolled: []
    property int flashStarts: 0

    property list<QtObject> parts: [
        QtObject {
            id: ed
            function leafKind(k) { return (k === "axis_stack") ? "axis" : k }
            function showFindMessage(t) { root.notes = root.notes.concat([t]) }
        },
        QtObject { id: _poolFlashTimer; function restart() { root.flashStarts++ } }
    ]
    function _ed() { return ed }
    function scrollPoolTo(i) { scrolled = scrolled.concat([i]) }

    FIND

    function row(kind, hw) { return { kind: kind, hwId: hw, key: kind + ":" + hw } }

    function snap(tag) {
        var s = tag + ": filter=[" + poolFilter + "] flash=[" + poolFlashKey + "] scrolled=["
            + scrolled.join(",") + "] notes=[" + notes.join("|") + "] timer=" + flashStarts
        poolFilter = ""; poolFlashKey = ""; scrolled = []; notes = []; flashStarts = 0
        return s
    }

    function run() {
        var out = []
        resItems = [row("btn", 1), row("btn", 3), row("axis_stack", 2)]
        // Off, no filter: the entry is lit and scrolled to; the filter stays empty.
        findInPool("Button 3", "btn", 3)
        out.push(snap("off"))
        // Off, a filter that already shows nothing of it: the entry is not in the list.
        poolFilter = "xyz"
        resItems = [row("btn", 1)]
        findInPool("Button 3", "btn", 3)
        out.push(snap("hidden"))
        // Off, the pool lists a stacked axis under its own kind: the leaf kind matches.
        resItems = [row("axis_stack", 2)]
        findInPool("Axis 2", "axis", 2)
        out.push(snap("stack"))
        // Off, filter text kept while the entry is shown.
        poolFilter = "button"
        resItems = [row("btn", 3)]
        findInPool("Button 3", "btn", 3)
        var keep = poolFilter
        out.push(snap("kept") + " keep=" + keep)
        // On: today's behaviour, the filter becomes the label.
        opts = { values: { "find-filters-pool": true } }
        findInPool("Button 3", "btn", 3)
        out.push(snap("on"))
        return out.join("\n")
    }
}
"#;
    tpl.replace("FIND", &cut(editor))
}

const NAME: &str =
    "find_pool_qml_tests::find_not_placed_scrolls_and_lights_unless_the_filter_option_is_on";
const CHILD: &str = "GREMLIN_FIND_POOL_CHILD";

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
fn find_not_placed_scrolls_and_lights_unless_the_filter_option_is_on() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_find_pool_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&find_qml(), &[]);
    let want = [
        "off: filter=[] flash=[btn:3] scrolled=[1] notes=[] timer=1",
        "hidden: filter=[xyz] flash=[] scrolled=[] notes=[Button 3 is not on the map yet: it is in the pool. (clear the filter to see it)] timer=0",
        "stack: filter=[] flash=[axis_stack:2] scrolled=[0] notes=[] timer=1",
        "kept: filter=[button] flash=[btn:3] scrolled=[0] notes=[] timer=1 keep=button",
        "on: filter=[Button 3] flash=[] scrolled=[] notes=[] timer=0",
    ]
    .join("\n");
    assert_eq!(got, want, "the pool's find handler");
}
