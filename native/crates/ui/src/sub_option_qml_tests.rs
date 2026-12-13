// SPDX-License-Identifier: GPL-3.0-only

//! SUB-OPTIONS (01 S202, 07 S163, D-07-FIND-POOL-PLACE): the Device Map Options pane puts a
//! sub-option's row in its parent's cell and turns it off while the parent is off. The real
//! `rowsOf` and `rowOn` are cut out of `qml/RigOptionsPanel.qml` (so an old or new source is
//! what runs) and run off-screen over a stub of the options model. On the old source neither
//! function exists, so the cut fails. The child copy of the test program is the
//! one-application-per-process guard (the platform is set inside Qt and asserted before any
//! Qt work).

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

/// One function of the panel source, from its `function` line to its closing brace.
fn cut(src: &str, start: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let len = src[from..]
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{start} ends"));
    src[from..from + len + "\n    }\n".len()].to_owned()
}

fn panel_qml() -> String {
    let panel = include_str!("../../../../qml/RigOptionsPanel.qml");
    let tpl = r#"
import QtQml

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()

    property var opts: ({
        values: { "press-to-find": true },
        entries: [
            { group: "editing", key: "press-to-find" },
            { group: "editing", key: "find-axes", parent: "press-to-find" },
            { group: "editing", key: "find-filters-pool", parent: "press-to-find" },
            { group: "editing", key: "chip-only" },
            { group: "labels", key: "find-axes", parent: "press-to-find" }
        ]
    })

    ROWS
    ROWON

    function keys(rows) { return rows.map(function(r) { return r.key }).join(",") }

    function run() {
        var e = opts.entries
        var out = []
        out.push("cell: " + keys(rowsOf(e[0])))
        out.push("plain: " + keys(rowsOf(e[3])))
        out.push("on: " + [e[0], e[1], e[2], e[3]].map(rowOn).join(","))
        opts = { values: { "press-to-find": false }, entries: opts.entries }
        out.push("off: " + [e[0], e[1], e[2], e[3]].map(rowOn).join(","))
        return out.join("\n")
    }
}
"#;
    tpl.replace("ROWS", &cut(panel, "function rowsOf(e) {"))
        .replace("ROWON", &cut(panel, "function rowOn(e) {"))
}

const NAME: &str = "sub_option_qml_tests::sub_options_sit_in_their_parents_cell_and_follow_it";
const CHILD: &str = "GREMLIN_SUB_OPTION_CHILD";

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
fn sub_options_sit_in_their_parents_cell_and_follow_it() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_sub_option_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let got = qml_check(&panel_qml(), &[]);
    let want = [
        "cell: press-to-find,find-axes,find-filters-pool",
        "plain: chip-only",
        "on: true,true,true,true",
        "off: true,false,false,true",
    ]
    .join("\n");
    assert_eq!(got, want, "the pane's sub-option rows");
}
