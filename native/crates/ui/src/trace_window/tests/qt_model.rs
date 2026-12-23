// SPDX-License-Identifier: GPL-3.0-only

//! Review nit 1: the cxx-qt `TraceView` itself (`trace_model.rs`), made by QML on the off-screen
//! application with the change notifier wired as the program wires it: the trace's hook calls
//! `debug_mode_model::trace_changed`, whose `traceChanged` reaches `TraceView._switched` and
//! `TraceSwitch.changed` at once on this thread (`live_log.cpp`), inside the click's own step.
//! A click through `tickRow` builds the list once and leaves the rules in place, and a click a
//! QML handler of `TraceSwitch.changed` asks for during that step runs after it. One test, run in
//! its own process: Qt allows one application per process and every call from the thread that
//! made it (the platform is set inside Qt and asserted before any Qt work).

use std::sync::Arc;

use gremlin_ui_shim::app_ffi::app_shim;

use super::rows::three_sticks;
use crate::profile_qml_model::qml_check;
use crate::trace_window::TraceEnv;

/// `TraceTree`'s roles `rowKey` and `check` (`Qt::UserRole + 1 + n`, `trace_model.rs`).
const KEY_ROLE: i32 = 0x0100 + 1 + 9;
const CHECK_ROLE: i32 = 0x0100 + 1 + 3;

/// A `TraceView` and a `TraceSwitch` as `DialogLiveLog.qml` and `Main.qml` make them; `CLICK`
/// runs once both are made; with `NESTED` a handler of `TraceSwitch.changed` (the hook's
/// signal) clicks NXT's Out-of-step check once, during the step of the click that fired it.
const QML: &str = r#"
import QtQml
import Gremlin.Backend

QtObject {
    id: root
    property string result: ""
    property bool asked: false
    property bool nested: NESTED
    property list<QtObject> parts: [
        TraceView { id: view },
        TraceSwitch { id: sw },
        Connections {
            target: sw
            function onChanged() {
                if (root.nested && !root.asked) {
                    root.asked = true
                    view.tickRow("oos:dev-n", true)
                }
            }
        }
    ]

    function check(key) {
        var tree = view.tree
        for (var i = 0; i < tree.rowCount(); ++i) {
            var at = tree.index(i, 0)
            if (tree.data(at, KEY_ROLE) === key)
                return tree.data(at, CHECK_ROLE)
        }
        return "none"
    }

    Component.onCompleted: {
        var rows = view.treeRows().length
        CLICK
        result = [rows > 0, view.treeRows().length === rows, check("oos:dev-r"),
                  check("oos:dev-n"), root.asked].join(",")
    }
}
"#;

/// Makes the QML with a fresh fake behind the model, the hook wired; answers the QML's result
/// and how many times the list was built.
fn run(click: &str, nested: bool) -> (String, usize) {
    let (fake, _) = three_sticks();
    fake.on_change(crate::debug_mode_model::trace_changed);
    crate::trace_model::set_backend(fake.clone() as Arc<dyn TraceEnv>);
    let before = fake.builds();
    let qml = QML
        .replace("NESTED", if nested { "true" } else { "false" })
        .replace("CLICK", click)
        .replace("KEY_ROLE", &KEY_ROLE.to_string())
        .replace("CHECK_ROLE", &CHECK_ROLE.to_string());
    let result = qml_check(&qml, &[]);
    (result, fake.builds() - before)
}

const NAME: &str =
    "trace_window::tests::qt_model::the_real_model_builds_the_list_once_per_click_and_runs_a_nested_step";
const CHILD: &str = "GREMLIN_TRACE_MODEL_CHILD";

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

/// The old model held the rules borrowed (`rust_mut()`) across the click, so the hook entered
/// them a second time and the list was built twice (a mutation run with that `step` fails here
/// on the count); a `step` that skips `slot.end` leaves the tab with no rules (no rows after the
/// click); the old `slot.begin` dropped a step asked for during another (NXT stays unticked).
#[test]
fn the_real_model_builds_the_list_once_per_click_and_runs_a_nested_step() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_trace_model_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    // Made, no click: the builds of making the tab.
    let (made, made_builds) = run("", false);
    assert_eq!(made, "true,true,0,0,false", "made");

    // One click on EVO R's Out-of-step check: the hook fires inside the step and is only noted.
    let (clicked, builds) = run(r#"view.tickRow("oos:dev-r", true)"#, false);
    assert_eq!(
        clicked, "true,true,2,0,false",
        "the rules are back and show the click"
    );
    assert_eq!(builds, made_builds + 1, "one build for the click");

    // A handler of the hook's signal clicks NXT's during that step: it runs after it.
    let (nested, builds) = run(r#"view.tickRow("oos:dev-r", true)"#, true);
    assert_eq!(
        nested, "true,true,2,2,true",
        "the step asked for during the click ran"
    );
    assert_eq!(
        builds,
        made_builds + 2,
        "one build for each of the two clicks"
    );
}
