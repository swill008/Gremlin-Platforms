// SPDX-License-Identifier: GPL-3.0-only

//! WIN-GUARD: the window audit as a permanent guard (plan step
//! `claude/plans/rust-port-full-audit.md` step 1; the hand run and its findings are
//! `claude/audits/2026-12-13-window-audit.md`).
//!
//! The test starts the built program (`gremlin_app.exe`) in test mode, off-screen, over a
//! temporary `USERPROFILE`, and drives it with the control client of `gremlin_ctl` (a library
//! call, the same code `gremlin-ctl` runs). It asks the program for its menu commands
//! (`commands`, never a hard-coded list), opens every window they reach, reads each visible
//! window with `details`, closes what it opened and, last, ends the program with `file.exit`.
//!
//! It FAILS on:
//! * a new line of Qt's messages (the `qt.log` call, 13 S54; `logs/qt.log` after the program has
//!   ended) that is a QML or Qt problem (a binding loop, "is not a type",
//!   "unavailable", ReferenceError, TypeError, "Cannot assign", a file not found, any line that
//!   names a `.qml` file, a "warning" or "error");
//! * a window or item whose x, y, width or height is not a finite number (a NaN comes through
//!   the control API as null), is negative, or is zero-sized while it shows text (text and
//!   button rows);
//! * an editor side panel marked open that is drawn narrower than its width (the `open` and
//!   `panelWidth` fields of the window read, 13 S52);
//! * a menu command the program lists that this test does not know (add it to `NOT_RUN` or
//!   `PAGE_COMMANDS`, with a reason), a window command that opens no window, a window that
//!   will not close, a missing qt.log capture marker, a program that does not exit.
//!
//! It SKIPS (prints `SKIPPED: <why>` and passes; set `GREMLIN_WINDOW_AUDIT_REQUIRE=1` and a
//! skip fails instead, which is how the batch build runs it) when there is no built program,
//! the program has no Qt beside it (not deployed), no off-screen Qt platform plugin, no
//! `qml/Main.qml`, another copy of the program is open, or the program has no windows (a build
//! without the `qt` feature).
//!
//! Run it (a program built with `--features qt` must exist; the test never builds one):
//! `cargo test -p gremlin_app --features qt --test window_audit`. Settings, all optional:
//! * `GREMLIN_WINDOW_AUDIT_EXE`: the program; else the newest `gremlin_app.exe` in
//!   `CARGO_TARGET_DIR` or `native/target` (release and debug). It must have its Qt DLLs
//!   beside it (a folder made by `tools/deploy_batch.py`): the program loads DLLs at run time
//!   only from its own folder and System32 (`dll_search.rs`), so a bare build's QML modules
//!   cannot find theirs (`qtquickcontrols2plugin.dll` needs `Qt6QuickControls2.dll`);
//! * `GREMLIN_RESOURCE_DIR`: the folder with `qml/Main.qml` (default: the repository);
//! * `QT_PLUGIN_PATH`: where `platforms/qoffscreen.dll` is (the deployed folder does not ship
//!   it: the audit found the program hangs without it); else the program's folder (and its
//!   `plugins` and `qt/plugins`, where `tools/package_native.py` puts it), else
//!   `C:/Qt/6.11.2/msvc2022_64/plugins`;
//! * `GREMLIN_WINDOW_AUDIT_OUT`: a folder that gets `qt.log`, the program's output and every
//!   window read as JSON (the batch build's evidence).
//!
//! The run is bounded: the program is started within `START_LIMIT_S`, every call has
//! `CALL_TIMEOUT_S`, the whole run `RUN_LIMIT_S`; the child is killed on any exit of this test
//! (a panic too) and it also ends itself (`GREMLIN_TEST_HANG_LIMIT`). The platform is
//! confirmed off-screen through the program (`test.clipboard` refuses on any other) before the
//! first window action.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code; the report goes to the test's error output"
)]

mod window_audit_common;

use std::fs;
use std::time::Duration;

use serde_json::{json, Value};

use window_audit_common::*;

// ---- What the guard does not run, and why ----------------------------------------------------

/// Menu commands this test does not run (`commands` lists them; each needs a reason).
const NOT_RUN: &[(&str, &str)] = &[
    (
        "file.new",
        "starts a new profile and may ask a question about the open one",
    ),
    (
        "file.load",
        "a native file picker, which the control API cannot see",
    ),
    (
        "file.save",
        "a profile with no file opens a native Save As picker",
    ),
    ("file.saveAs", "a native file picker"),
    ("file.programFolder", "opens Explorer"),
    ("file.dataFolder", "opens Explorer"),
    ("file.exit", "ends the program; the test sends it last"),
    (
        "debug.qmlDebugServer",
        "restarts the program with the QML debug server on or off (01 S241)",
    ),
    (
        "help.updates",
        "the update check is off in test mode (it would ask the network)",
    ),
    ("help.diagnostics", "a native save picker"),
    (
        "tools.inputTester",
        "starts the separate Input Tester program, which is not a window of this one",
    ),
    (
        "tools.options.startupMacros",
        "opens the Options window on one page; tools.options opens the window",
    ),
    (
        "tools.options.vjoy",
        "opens the Options window on one page; tools.options opens the window",
    ),
    (
        "tools.options.scripts",
        "opens the Options window on one page; tools.options opens the window",
    ),
];

/// Menu commands that change the main window's page (or switch something) and open no window of
/// their own: run, and the main window is read after each.
const PAGE_COMMANDS: &[&str] = &[
    "view.home",
    "view.deviceBindings",
    "view.layout.single",
    "view.layout.side",
    "view.layout.stacked",
    "view.xboxOutput",
    "tools.logical",
    "tools.oscMonitor",
    "debug.tracing",
    "debug.saveWindowState",
];

/// Window commands that open nothing when the program has no card to open it for. Not a
/// finding: the guard runs them, expects no window and notes it if one appears.
/// `tools.configureOutput`: the code's behaviour (`qml/Main.qml` `openConfigureModule(direction,
/// card)`, called by `qml/main_commands.js`, returns when a kind is asked and there is no card
/// of it): 03 S38a, "If no output device has been set up yet, Tools > Configure Output does
/// nothing" (D-AUDIT-Q17-23).
const OPENS_NOTHING: &[&str] = &["tools.configureOutput"];

#[test]
fn every_window_the_menu_reaches_opens_and_reads_clean() {
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the window audit cannot run: {why}"
            );
            eprintln!("SKIPPED: the window audit cannot run here: {why}");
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

    let rows = a.call("commands", &json!({})).expect("commands");
    let commands: Vec<(String, bool)> = rows["commands"]
        .as_array()
        .expect("commands is a list")
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap_or("").to_owned(),
                r["window"].as_bool().unwrap_or(false),
            )
        })
        .collect();
    assert!(
        commands.len() > 20,
        "the program lists only {} menu commands",
        commands.len()
    );
    a.notes
        .push(format!("{} menu commands listed", commands.len()));

    a.scan_qt_log("start-up");
    // Every window shown at the start reads clean too.
    for title in a.base.clone() {
        a.read_window("start-up", &title);
    }

    for (id, window) in &commands {
        if let Some(why) = NOT_RUN
            .iter()
            .find(|entry| entry.0 == id.as_str())
            .map(|entry| entry.1)
        {
            a.notes.push(format!("not run: {id}: {why}"));
        } else if id == PALETTE {
            a.palette();
        } else if *window {
            a.run_command(id, true, OPENS_NOTHING.contains(&id.as_str()));
        } else if PAGE_COMMANDS.contains(&id.as_str()) {
            a.run_command(id, false, false);
        } else {
            a.problem(
                id,
                "a menu command this test does not know: add it to NOT_RUN or PAGE_COMMANDS with \
                 a reason"
                    .to_owned(),
            );
        }
    }
    // End the program the way a user does, then read the rest of qt.log.
    let _ = a.call("command.run", &json!({"id": "file.exit"}));
    let mut waited = Duration::ZERO;
    let mut exited = false;
    while waited < Duration::from_secs(EXIT_LIMIT_S) {
        if matches!(a.guard.child.try_wait(), Ok(Some(_))) {
            exited = true;
            break;
        }
        a.pause(TICK);
        waited += TICK;
    }
    if !exited {
        a.problem(
            "file.exit",
            format!("the program did not exit within {EXIT_LIMIT_S} s"),
        );
        let _ = a.guard.child.kill();
        let _ = a.guard.child.wait();
    }
    a.scan_qt_file("end");
    if !a.marker_seen {
        a.problem(
            "end",
            format!("qt.log has no '{QT_MARKER}' line: the capture is broken"),
        );
    }
    let qt_log = a
        .guard
        .home
        .join("Gremlin Platforms")
        .join("logs")
        .join("qt.log");
    if let Ok(bytes) = fs::read(&qt_log) {
        a.save("qt.log", &bytes);
    }
    a.save("program-output.txt", a.guard.output(200_000).as_bytes());

    eprintln!("window audit: {} window reads, {:?}", a.reads, a.elapsed());
    for note in &a.notes {
        eprintln!("note: {note}");
    }
    assert!(
        a.problems.is_empty(),
        "the window audit found {} problem(s):\n{}\n(program output tail:\n{})",
        a.problems.len(),
        a.problems.join("\n"),
        a.guard.output(2000)
    );
}

/// F-SHAPE (behaviour walk C, FAIL 1 of page 07): in the Device Mapping Editor, after File >
/// Edit Mapping on the Test Stick, opening Insert > Shape (or Line) froze the program: the
/// greyed-row watcher (`dmeCmdWhy`, 07 S121) was made inside the submenu's list, the Menu took
/// it as a row, and a row filling the list it is laid out in kept the list's layout from
/// settling (one thread at 100%, every control call timed out). Each submenu is opened and the
/// window read with details; a frozen program fails the read within `CALL_TIMEOUT_S` (the
/// child is killed when the test ends), and the watcher must not be laid out as a menu row.
#[test]
fn the_editor_insert_submenus_open_and_the_program_keeps_answering() {
    const EDITOR: &str = "Device Mapping Editor";
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the Insert menu check cannot run: {why}"
            );
            eprintln!("SKIPPED: the Insert menu check cannot run here: {why}");
            return;
        }
    };
    if let Err(e) = a.call("test.clipboard", &json!({})) {
        panic!(
            "the program did not confirm the off-screen platform (test.clipboard: {} ({})); \
             no window is touched",
            e.text(),
            e.code()
        );
    }
    a.call("window.open", &json!({"id": "tools.deviceMappingEditor"}))
        .unwrap_or_else(|e| panic!("window.open failed: {} ({})", e.text(), e.code()));
    let mut waited = Duration::ZERO;
    while !a.visible().iter().any(|t| t.starts_with(EDITOR)) {
        assert!(waited < WINDOW_WAIT, "the {EDITOR} did not open");
        a.pause(TICK);
        waited += TICK;
    }
    let press = |a: &mut Audit, button: &str| {
        if let Err(e) = a.call("window.press", &json!({"window": EDITOR, "button": button})) {
            panic!(
                "pressing '{button}' failed: {} ({}); program output:\n{}",
                e.text(),
                e.code(),
                a.guard.output(2000)
            );
        }
        a.pause(PAGE_SETTLE);
    };
    for step in ["File", "Device", "Test Stick", "File", "Edit Mapping"] {
        press(&mut a, step);
    }
    for sub in ["Shape", "Line"] {
        press(&mut a, "Insert");
        press(&mut a, sub);
        // Twice: the freeze began at the first layout after the submenu showed.
        for _ in 0..2 {
            let read = a
                .call("window.read", &json!({"window": EDITOR, "details": true}))
                .unwrap_or_else(|e| {
                    panic!(
                        "after Insert > {sub} the program stopped answering: window.read {} ({})",
                        e.text(),
                        e.code()
                    )
                });
            let rows = read["items"].as_array().cloned().unwrap_or_default();
            let watchers: Vec<&Value> = rows.iter().filter(|r| r["name"] == "dmeCmdWhy").collect();
            assert!(
                watchers.len() >= 2,
                "Insert and its {sub} submenu should each show a greyed-row watcher: {watchers:?}"
            );
            // A watcher laid out as a row is a row high or squashed to nothing; it covers its
            // menu's rows instead (more than one row high).
            for w in &watchers {
                let h = num(&w["height"]).unwrap_or(0.0);
                assert!(
                    h > 30.0,
                    "a greyed-row watcher is laid out as a menu row (height {h}): {w}"
                );
            }
            for text in check_window_read(&read) {
                a.problem(sub, text);
            }
            a.pause(PAGE_SETTLE);
        }
        let _ = a.call("window.key", &json!({"window": EDITOR, "keys": "Escape"}));
        let _ = a.call("window.key", &json!({"window": EDITOR, "keys": "Escape"}));
        a.pause(PAGE_SETTLE);
    }
    let _ = a.call("command.run", &json!({"id": "file.exit"}));
    assert!(
        a.problems.is_empty(),
        "the Insert menu check found {} problem(s):\n{}",
        a.problems.len(),
        a.problems.join("\n")
    );
}

// ---- The guard's own checks (no program needed) ----------------------------------------------

#[test]
fn a_binding_loop_is_a_problem() {
    let ssm =
        "2026-12-13 09:00:00 qrc:/qml/WindowScreenSaverMode.qml:402:9: QML TabBar: Binding loop \
               detected for property \"implicitWidth\"";
    let dme =
        "2026-12-13 09:00:00 file:///x/DialogDeviceMappingEditor.qml:19:1: Binding loop detected \
               for property \"keysHere\"";
    let new =
        "2026-12-13 09:00:00 qrc:/qml/Home.qml:12:3: Binding loop detected for property \"width\"";
    for line in [ssm, dme, new] {
        assert!(is_problem_line(line), "{line}");
    }
    assert!(!is_problem_line(&format!(
        "2026-12-13 09:00:00 {QT_MARKER}"
    )));
    assert!(is_problem_line(
        "2026-12-13 09:00:00 qrc:/qml/X.qml:1:1: Foo is not a type"
    ));
    assert!(is_problem_line(QT_FULL));
    assert!(!is_problem_line(
        "2026-12-13 09:00:00 propagateSizeHints is fine"
    ));
}

#[test]
fn a_window_read_is_checked_for_bad_sizes() {
    let good = json!({
        "geometry": {"x": 0, "y": 0, "width": 800, "height": 600},
        "items": [
            {"kind": "text", "name": "t", "text": "Hello", "x": 1, "y": 1, "width": 40, "height": 12},
            {"kind": "item", "name": "folded", "text": "", "x": 771, "y": 0, "width": 0, "height": 600},
            {"kind": "button", "name": "b", "text": "Hid", "x": -5, "y": 0, "width": -16, "height": 4, "visible": false},
            {"kind": "item", "name": "chipsSide", "text": "", "x": 0, "y": 0, "width": 260, "height": 600,
             "open": true, "panelWidth": 260},
        ],
    });
    assert!(
        check_window_read(&good).is_empty(),
        "{:?}",
        check_window_read(&good)
    );

    let bad = json!({
        "geometry": {"x": 0, "y": 0, "width": 0, "height": 600},
        "items": [
            {"kind": "text", "name": "nan", "text": "x", "x": 0, "y": 0, "width": null, "height": 12},
            {"kind": "button", "name": "neg", "text": "x", "x": 0, "y": 0, "width": -3, "height": 12},
            {"kind": "text", "name": "flat", "text": "Shown", "x": 0, "y": 0, "width": 0, "height": 12},
            {"kind": "item", "name": "layersSide", "text": "", "x": 0, "y": 0, "width": 7, "height": 600,
             "open": true, "panelWidth": 300},
        ],
    });
    let found = check_window_read(&bad);
    assert_eq!(found.len(), 5, "{found:?}");
}

/// S127 live check, on fixtures: a row with an id missing from the list, a row with neither
/// `action` nor `exempt`, and a repeated listed id are each a problem; a listed action, an
/// exempt row, a hidden row and a text row are not. Fails on the old code (no such check).
#[test]
fn a_window_read_is_checked_against_its_action_list() {
    let list = json!({"actions": [{"id": "library.delete"}, {"id": "library.add"}]});
    let read = json!({"items": [
        {"kind": "button", "name": "d", "text": "Delete", "action": "library.delete"},
        {"kind": "check", "name": "c", "text": "Auto", "exempt": true},
        {"kind": "button", "name": "h", "text": "Hid", "visible": false},
        {"kind": "text", "name": "t", "text": "Label"},
    ]});
    assert!(check_action_rows(&read, &list, "W").is_empty());

    let bad = json!({"items": [
        {"kind": "button", "name": "x", "text": "Gone", "action": "library.gone"},
        {"kind": "check", "name": "y", "text": "Bare"},
    ]});
    let dup = json!({"actions": [{"id": "a.b"}, {"id": "a.b"}]});
    let problems = check_action_rows(&bad, &list, "W");
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("library.gone"));
    assert!(problems[1].contains("no `action`"));
    assert_eq!(check_action_rows(&json!({"items": []}), &dup, "W").len(), 1);
}

/// To-do 216: a text box is a `field` row and needs an action (or `exempt`) like a button; a
/// read-only field is a `text` row and is not checked; the gap message names the row.
/// Fails on the old code (fields were not checked).
#[test]
fn a_field_row_needs_an_action_too() {
    let list = json!({"actions": [{"id": "w.name"}]});
    let ok = json!({"items": [
        {"kind": "field", "name": "n", "text": "x", "action": "w.name"},
        {"kind": "field", "name": "m", "text": "", "exempt": true},
        {"kind": "text", "name": "ro", "text": "read only"},
    ]});
    assert!(check_action_rows(&ok, &list, "W").is_empty());
    let bad =
        json!({"items": [{"kind": "field", "name": "", "text": "5", "placeholder": "Search"}]});
    let problems = check_action_rows(&bad, &list, "W");
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("field row(s) named ''"),
        "{problems:?}"
    );
    // 13 S129: a named field is covered with no action; a name shared in one window fails
    let named = json!({"items": [{"kind": "field", "name": "a", "text": "5"}]});
    assert!(check_action_rows(&named, &list, "W").is_empty());
    let dup = json!({"items": [
        {"kind": "field", "name": "a", "text": "5"},
        {"kind": "field", "name": "a", "text": "6"},
    ]});
    let problems = check_action_rows(&dup, &list, "W");
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("unique in its window"), "{problems:?}");
    // a named drop-down or slider shares the rule with the text boxes
    let mixed = json!({"items": [
        {"kind": "field", "name": "a", "text": "5"},
        {"kind": "choice", "name": "a", "value": "x"},
        {"kind": "item", "name": "b", "value": 3},
        {"kind": "item", "name": "card"},
    ]});
    assert_eq!(check_action_rows(&mixed, &list, "W").len(), 1);
}

#[test]
fn every_not_run_and_page_command_has_one_place() {
    for (id, why) in NOT_RUN {
        assert!(!why.is_empty(), "{id}");
        assert!(!PAGE_COMMANDS.contains(id), "{id} is in both lists");
        assert_ne!(*id, PALETTE, "{id} has its own step");
    }
    for id in OPENS_NOTHING {
        assert!(!PAGE_COMMANDS.contains(id), "{id} is in both lists");
        assert_ne!(*id, PALETTE, "{id} has its own step");
        assert!(NOT_RUN.iter().all(|e| e.0 != *id), "{id} is also NOT_RUN");
    }
    assert!(
        !PAGE_COMMANDS.contains(&PALETTE),
        "{PALETTE} has its own step"
    );
}

/// 15 S3, S4: `plugins.window` is a window command: the guard runs it like any other and reads
/// the window it opens. It is in neither list above (no plugin is on in test mode, so there is no
/// `plugin.open.<id>` command to know). The control API lists the "plugins" owner too (`Main.qml`
/// `_apiCommandList`), or a plugin's command would be invisible to it.
#[test]
fn plugins_window_command_is_run_as_a_window() {
    assert!(NOT_RUN.iter().all(|e| e.0 != "plugins.window"));
    assert!(!PAGE_COMMANDS.contains(&"plugins.window"));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let commands = std::fs::read_to_string(root.join("qml/main_commands.js")).unwrap_or_default();
    let at = commands
        .find("id: \"plugins.window\"")
        .unwrap_or(usize::MAX);
    assert!(at != usize::MAX, "main_commands.js has no plugins.window");
    assert!(
        commands[at..]
            .lines()
            .take(3)
            .any(|l| l.contains("window: true")),
        "plugins.window must be marked window: true"
    );
    let main = std::fs::read_to_string(root.join("qml/Main.qml")).unwrap_or_default();
    assert!(
        main.matches("c.owner === \"plugins\"").count() >= 1
            && main.contains("c.owner !== \"plugins\""),
        "the control API must accept the plugins owner"
    );
    assert!(main.contains("owners: [\"main\", \"plugins\"]"));
}
