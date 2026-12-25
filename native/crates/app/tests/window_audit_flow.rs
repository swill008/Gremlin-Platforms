// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's window audit (16 S54, S57, S65, S127, S141, S142; 13 S52, S120,
//! S127, S161, S162; Stage 1 contract, EDFRAME). It starts the built program as
//! `window_audit.rs` does (test mode, off-screen, a temporary `USERPROFILE`; the shared parts
//! are `window_audit_common`), then:
//!
//! * opens the editor through its open id with no arguments (`window.open {id:
//!   "tools.bindingFlowEditor"}`), as the toolbar and Tools › Mapping do, and reads it clean:
//!   finite sizes, open side panels drawn as wide as their width, every button, check and
//!   field with an action that is in the window's `action.list`, unique field names, no new
//!   line of Qt's messages;
//! * opens it again on a control of the Test Stick (`args: {device, control}`, 16 S142): one
//!   window (16 S54), still clean;
//! * asks for a control the stick does not have: `not_found` (13 S162);
//! * closes it and ends the program, then reads the rest of `qt.log`.
//!
//! It fails today: `tools.bindingFlowEditor` is no menu command, so `window.open` refuses and
//! no window shows. It skips as `window_audit.rs` does (`GREMLIN_WINDOW_AUDIT_REQUIRE=1` makes a
//! skip a failure). Run it: `cargo test -p gremlin_app --features qt --test window_audit_flow`.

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

const OPEN_ID: &str = "tools.bindingFlowEditor";
/// The window's own title starts with these words; the title bar puts the program first
/// (01 S57), and the control API names the window by them (13 S161).
const EDITOR: &str = "Binding Flow Editor";
/// The Test Stick test mode always has (`test/behaviour/harness.py` `STICK_ID`).
const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

fn editor_windows(a: &mut Audit) -> Vec<String> {
    a.visible()
        .into_iter()
        .filter(|t| t.starts_with(EDITOR))
        .collect()
}

/// Opens the editor with `args`, waits for it, and reads it: its title.
fn open_and_read(a: &mut Audit, ctx: &str, args: Option<serde_json::Value>) -> Option<String> {
    let mut call = json!({"id": OPEN_ID});
    if let Some(args) = args {
        call["args"] = args;
    }
    if let Err(e) = a.call("window.open", &call) {
        a.problem(
            ctx,
            format!("window.open {call} failed: {} ({})", e.text(), e.code()),
        );
        a.scan_qt_log(ctx);
        return None;
    }
    let mut waited = Duration::ZERO;
    let mut shown = editor_windows(a);
    while shown.is_empty() && waited < WINDOW_WAIT {
        a.pause(TICK);
        waited += TICK;
        shown = editor_windows(a);
    }
    a.pause(WINDOW_SETTLE);
    if shown.len() != 1 {
        a.problem(
            ctx,
            format!(
                "expected one {EDITOR} window, {} are shown: {shown:?}",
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
fn the_binding_flow_editor_opens_and_reads_clean() {
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the editor's window audit cannot run: {why}"
            );
            eprintln!("SKIPPED: the editor's window audit cannot run here: {why}");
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

    // As the toolbar and Tools › Mapping open it (16 S141).
    let title = open_and_read(&mut a, "open", None);
    // On a control (16 S142): the same one window shows it.
    if title.is_some() {
        open_and_read(
            &mut a,
            "open on a control",
            Some(json!({"device": STICK, "control": "button 1"})),
        );
        // A control the stick does not have (13 S162).
        let unknown = json!({"id": OPEN_ID, "args": {"device": STICK, "control": "button 999"}});
        match a.call("window.open", &unknown) {
            Err(e) if e.code() == "not_found" => {}
            Err(e) => a.problem(
                "unknown control",
                format!("answered {} ({}), not not_found", e.text(), e.code()),
            ),
            Ok(v) => a.problem(
                "unknown control",
                format!("window.open on button 999 answered {v}, not not_found"),
            ),
        }
        let shown = editor_windows(&mut a);
        if shown.len() == 1 {
            a.close_window("close", &shown[0]);
        } else {
            a.problem("close", format!("{EDITOR} windows shown: {shown:?}"));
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
        "the editor's window audit found {} problem(s):\n{}\n(program output tail:\n{})",
        a.problems.len(),
        a.problems.join("\n"),
        a.guard.output(2000)
    );
}

/// 13 S42 (D-13-FLOW-READ): `window.read` on the Binding Flow Editor answers a top-level
/// `flowEditor` key, the editor's chart JSON as an object (its lanes, boxes and connections;
/// the bindings are in each lane); the main window's answer has no such key.
#[test]
fn window_read_answers_the_flow_editor_chart_and_only_for_that_window() {
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the editor's window audit cannot run: {why}"
            );
            eprintln!("SKIPPED: the editor's window audit cannot run here: {why}");
            return;
        }
    };
    let title = open_and_read(&mut a, "open for read", None).expect("the editor opened");
    for details in [false, true] {
        let read = a
            .call("window.read", &json!({"window": title, "details": details}))
            .unwrap_or_else(|e| panic!("window.read failed: {} ({})", e.text(), e.code()));
        let chart = &read["flowEditor"];
        assert!(
            chart.is_object(),
            "details {details}: flowEditor is not an object: {read}"
        );
        // The no-bands chart (16 S69, D-16-NO-BANDS; `chart::build`'s doc comment): no `lanes`.
        for key in [
            "layout",
            "bounds",
            "modes",
            "bindings",
            "central",
            "guides",
            "boxes",
            "connections",
        ] {
            assert!(
                chart.get(key).is_some(),
                "details {details}: no {key} in the chart"
            );
        }
        assert!(
            chart.get("lanes").is_none(),
            "details {details}: a lanes key"
        );
        for list in ["modes", "bindings", "central"] {
            assert!(chart[list].is_array(), "details {details}: {list}");
        }
    }
    // The key works as the window name too, and reads the same chart.
    let by_key = a
        .call("window.read", &json!({"window": "flowEditor"}))
        .unwrap_or_else(|e| panic!("window.read by key failed: {} ({})", e.text(), e.code()));
    assert!(by_key["flowEditor"].is_object());
    // Another window has no flowEditor key.
    let main = a
        .visible()
        .into_iter()
        .find(|t| !t.starts_with(EDITOR))
        .expect("the main window is shown");
    let other = a.call("window.read", &json!({"window": main})).unwrap();
    assert!(other.get("flowEditor").is_none(), "{other}");
    a.close_window("close", &title);
    let _ = a.call("command.run", &json!({"id": "file.exit"}));
    // The clean-read audit is the other test's job; this one is about the answer only.
}
