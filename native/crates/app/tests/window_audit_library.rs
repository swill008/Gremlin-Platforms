// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library window's audit (16 S151, S152, S258; 13 S120, S127, S162, S179; Stage 2
//! contract section 5.4, group B, LIBWAYS). It starts the built program as `window_audit_flow.rs`
//! does (test mode, off-screen, a temporary `USERPROFILE`; the shared parts are
//! `window_audit_common`), then:
//!
//! * opens the window through its open id (`window.open {id: "tools.actionLibrary"}`), as
//!   Tools › Mapping and the Command Palette do, and reads it clean: finite sizes, every button,
//!   check and field with an action that is in the window's `action.list`, unique field names, no
//!   new line of Qt's messages;
//! * opens it again: still one window (16 S151);
//! * closes it and ends the program, then reads the rest of `qt.log`.
//!
//! WAITING FOR LIBWIN: the window itself (`qml/WindowActionLibrary.qml`) is written by LIBWIN and
//! is not on this branch. Until that file exists the test skips, and the skip says so by name;
//! `GREMLIN_WINDOW_AUDIT_REQUIRE=1` does not turn that one skip into a failure, because the
//! window cannot be opened at all. Once LIBWIN's file is merged the test runs for real with no
//! edit. On the base it fails because `tools.actionLibrary` is no menu command, so `window.open`
//! refuses and no window shows. Run it: `cargo test -p gremlin_app --features qt --test
//! window_audit_library`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code; the report goes to the test's error output"
)]

mod window_audit_common;

use std::time::Duration;

use serde_json::json;

use window_audit_common::*;

const OPEN_ID: &str = "tools.actionLibrary";
/// The window's own title starts with these words; the title bar puts the program first
/// (01 S57), and the control API names the window by them (13 S161).
const LIBRARY: &str = "Action Library";

/// LIBWIN's window file; the audit has nothing to open until it exists.
fn window_file_is_there() -> bool {
    repo_root().join("qml").join("WindowActionLibrary.qml").is_file()
}

fn library_windows(a: &mut Audit) -> Vec<String> {
    a.visible()
        .into_iter()
        .filter(|t| t.starts_with(LIBRARY))
        .collect()
}

/// Opens the window, waits for it, and reads it: its title.
fn open_and_read(a: &mut Audit, ctx: &str) -> Option<String> {
    let call = json!({"id": OPEN_ID});
    if let Err(e) = a.call("window.open", &call) {
        a.problem(
            ctx,
            format!("window.open {call} failed: {} ({})", e.text(), e.code()),
        );
        a.scan_qt_log(ctx);
        return None;
    }
    let mut waited = Duration::ZERO;
    let mut shown = library_windows(a);
    while shown.is_empty() && waited < WINDOW_WAIT {
        a.pause(TICK);
        waited += TICK;
        shown = library_windows(a);
    }
    a.pause(WINDOW_SETTLE);
    if shown.len() != 1 {
        a.problem(
            ctx,
            format!(
                "expected one {LIBRARY} window, {} are shown: {shown:?}",
                shown.len()
            ),
        );
    }
    let title = shown.first().cloned()?;
    a.read_window(ctx, &title);
    a.scan_qt_log(ctx);
    Some(title)
}

#[test]
fn the_action_library_opens_and_reads_clean() {
    if !window_file_is_there() {
        eprintln!(
            "SKIPPED: waiting for LIBWIN: qml/WindowActionLibrary.qml is not on this branch, so \
             there is no Action Library window to audit yet (this test runs by itself once it is)"
        );
        return;
    }
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the Action Library's window audit cannot run: {why}"
            );
            eprintln!("SKIPPED: the Action Library's window audit cannot run here: {why}");
            return;
        }
    };
    // The platform is off-screen before any window action: test.clipboard refuses on any other.
    if let Err(e) = a.call("test.clipboard", &json!({})) {
        panic!(
            "the program did not confirm the off-screen platform (test.clipboard: {} ({})); \
             no window is touched",
            e.text(),
            e.code()
        );
    }
    a.scan_qt_log("start-up");

    // As Tools › Mapping opens it (16 S258).
    let title = open_and_read(&mut a, "open");
    if title.is_some() {
        // Again: one window, raised (16 S151).
        open_and_read(&mut a, "open again");
        let shown = library_windows(&mut a);
        if shown.len() == 1 {
            a.close_window("close", &shown[0]);
        } else {
            a.problem("close", format!("{LIBRARY} windows shown: {shown:?}"));
        }
        a.scan_qt_log("close");
    }

    let _ = a.call("command.run", &json!({"id": "file.exit"}));
    let mut waited = Duration::ZERO;
    while waited < Duration::from_secs(EXIT_LIMIT_S) {
        if matches!(a.guard.child.try_wait(), Ok(Some(_))) {
            break;
        }
        a.pause(TICK);
        waited += TICK;
    }
    a.scan_qt_file("end");
    if !a.marker_seen {
        a.problem(
            "end",
            format!("qt.log has no '{QT_MARKER}' line: the capture is broken"),
        );
    }
    for note in &a.notes {
        eprintln!("note: {note}");
    }
    assert!(
        a.problems.is_empty(),
        "the Action Library's window audit found {} problem(s):\n{}\n(program output tail:\n{})",
        a.problems.len(),
        a.problems.join("\n"),
        a.guard.output(2000)
    );
}
