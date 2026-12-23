// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server's plan, lines and freeze note (01 S220), its doctor check (01 S236) and
//! the start in a running copy (13 S157). The S220 cases fail on the old code, which had no
//! server, no plan and a freeze line without the note; the later cases say why each fails.

use super::*;

fn flags(list: &[&str]) -> StartFlags {
    let args: Vec<String> = list.iter().map(|s| (*s).to_owned()).collect();
    StartFlags::read(&args, false)
}

#[test]
fn without_the_flag_nothing_is_started_even_with_a_qt_argument() {
    assert_eq!(plan(&flags(&[])), None);
    assert_eq!(plan(&flags(&["-qmljsdebugger=port:3768"])), None);
    // A refused flag starts nothing either.
    assert_eq!(plan(&flags(&["--qml-debug=everything"])), None);
}

#[test]
fn the_flag_gives_the_shim_qt_keys_and_the_connection() {
    let all = plan(&flags(&["--qml-debug"])).expect("a start");
    assert_eq!(
        all,
        Plan {
            keys: String::new(),
            transport: "tcp".into(),
            services: vec!["all".into()],
            address: None
        }
    );
    assert_eq!(all.kind(), "tcp");
    let local = plan(&flags(&[
        "--qml-debug=profiler",
        "--qml-debug-transport=local:gremlin-tool-1234",
    ]))
    .expect("a start");
    assert_eq!(local.keys, "CanvasFrameRate,EngineControl,DebugMessages");
    assert_eq!(local.transport, "local:gremlin-tool-1234");
    assert_eq!(local.kind(), "local");
}

// A Qt tool started the copy: Qt's argument configures the server on 127.0.0.1.
#[test]
fn a_qt_tools_argument_sets_the_address_and_services() {
    let got = plan(&flags(&[
        "--qml-debug",
        "-qmljsdebugger=port:3768,3770,host:10.0.0.2,block,services:CanvasFrameRate,EngineControl",
    ]))
    .expect("a start");
    assert_eq!(got.transport, "qt-argument");
    assert_eq!(got.kind(), "qt-argument");
    assert_eq!(got.address.as_deref(), Some("127.0.0.1:3768-3770"));
    assert_eq!(got.services, ["CanvasFrameRate", "EngineControl"]);
    let local = plan(&flags(&[
        "--qml-debug",
        "-qmljsdebugger=file:qtc-socket,block",
    ]))
    .expect("a start");
    assert_eq!(local.address.as_deref(), Some("local:qtc-socket"));
    assert_eq!(local.services, ["all"]);
}

#[test]
fn the_warning_line_names_the_services_address_and_who_asked() {
    let status = QmlDebugStatus {
        on: true,
        services: vec!["all".into()],
        transport: "tcp".into(),
        address: "127.0.0.1:52431".into(),
        asked_by: "command line".into(),
        since: "2026-12-22T06:00:00Z".into(),
    };
    assert_eq!(
        status_line(&status),
        "QML debug server on: services all, 127.0.0.1:52431, asked by command line"
    );
    // Off (this test process never starts it): no freeze note.
    assert_eq!(freeze_note(), None);
}

// Freeze reports say "QML debugger on." while it is on.
#[test]
fn the_freeze_line_carries_the_note_while_on() {
    assert_eq!(
        crate::watchdog::freeze_text("12", Some(FREEZE_NOTE)),
        "Not responding for 12 s. QML debugger on."
    );
    assert_eq!(
        crate::watchdog::freeze_text("12", None),
        "Not responding for 12 s."
    );
}

fn on_status() -> QmlDebugStatus {
    QmlDebugStatus {
        on: true,
        services: vec!["all".into()],
        transport: "tcp".into(),
        address: "127.0.0.1:52431".into(),
        asked_by: "control API (qml.debug.start now)".into(),
        since: "2026-12-22T06:00:00Z".into(),
    }
}

// 01 S236, S220: the doctor's "server on" check warns while the server is on, with the status
// line and the fix; off is ok (and says when the copy was started ready). Does not compile on
// the old code (no `checks`, `check_result`).
#[test]
fn the_doctor_warns_while_the_server_is_on() {
    let on = check_result(Some(&on_status()), false);
    assert_eq!(on.result, Outcome::Warning);
    assert_eq!(on.area, "qml-debug");
    assert_eq!(on.check, "QML debug server");
    assert_eq!(on.detail, status_line(&on_status()));
    assert_eq!(on.fix, DOCTOR_FIX);
    assert_eq!(on.source, "qml.debug.status");
    let off = check_result(None, false);
    assert_eq!((off.result, off.detail.as_str()), (Outcome::Ok, "off"));
    let ready = check_result(None, true);
    assert_eq!(ready.result, Outcome::Ok);
    assert!(
        ready.detail.contains("--qml-debug-ready"),
        "{}",
        ready.detail
    );
    // The registered check (page 01, area qml-debug): this test process never starts the server.
    let checks = checks();
    assert_eq!(checks.len(), 1);
    assert_eq!((checks[0].page, checks[0].area), ("01", "qml-debug"));
    let scope = Scope {
        profile: false,
        settings: false,
    };
    let lines = (checks[0].run)(&scope);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Ok);
}

// 13 S157: the answer of a start in a running copy names only the started sets that cannot see
// what was made before it. Does not compile on the old code (no `misses_earlier`).
#[test]
fn a_start_now_names_the_started_sets_that_miss_what_came_before() {
    let names = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(misses_earlier(&names(&["all"])), ["debugger", "inspector"]);
    assert_eq!(
        misses_earlier(&names(&["profiler", "inspector"])),
        ["inspector"]
    );
    assert!(misses_earlier(&names(&["profiler", "preview"])).is_empty());
    // A copy started without --qml-debug-ready (this test process): not ready.
    assert!(!ready());
}

// 13 S157: the start in a running copy needs one Qt internal (`QJSEnginePrivate::addToDebugServer`
// from `private/qjsengine_p.h`); the C++ file names it and the Qt it was read in, and that Qt is
// the pinned one, so a Qt upgrade fails here until the internal is read again. Fails on the old
// code: `qt_tools/src/qml_debug_ready.cpp` did not exist.
#[test]
fn the_qt_internal_of_a_start_now_is_named_for_qt_upgrades() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates folder");
    let cpp = std::fs::read_to_string(crates.join("qt_tools/src/qml_debug_ready.cpp"))
        .expect("qt_tools/src/qml_debug_ready.cpp");
    assert!(cpp.contains("`private/qjsengine_p.h`"));
    assert!(cpp.contains("QJSEnginePrivate::addToDebugServer(engine)"));
    let read_in = cpp
        .lines()
        .find_map(|line| line.strip_prefix("// Read in Qt "))
        .and_then(|rest| rest.split(". ").next())
        .expect("a \"// Read in Qt <version>.\" line");
    let tools = crates.join("../../tools/package_native.py");
    let package = std::fs::read_to_string(&tools).expect("tools/package_native.py");
    let pinned = package
        .lines()
        .find_map(|line| line.strip_prefix("QT_VERSION = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("package_native.py's QT_VERSION");
    assert_eq!(
        read_in, pinned,
        "Qt moved to {pinned}: read private/qjsengine_p.h and QJSEnginePrivate::addToDebugServer \
         again, then update the \"Read in Qt\" line in qt_tools/src/qml_debug_ready.cpp"
    );
}

// 01 S241: selecting the Debug menu's QML Debug Server item restarts with the server on, with the
// default services (all) and connection (tcp). Old code: no `menu_next_start` (the compile
// fails on it), and a restart's next start could only carry the server through the control API.
#[test]
fn ticking_the_menu_item_asks_for_the_default_services_and_connection() {
    let next = menu_next_start(true);
    let ask = next.qml_debug.as_ref().expect("the server is asked for");
    assert_eq!(ask.services.names(), ["all"]);
    assert_eq!(ask.transport.text(), "tcp");
    assert_eq!(next.asked_by, MENU_ASKED_BY);
    // The restarted copy's flags: the running copy's own server flags are replaced, not doubled.
    let running = ["gremlin.exe", "--qml-debug=profiler", "--profile", "a.xml"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(
        crate::start_flags::next_start_args(&running, &next)
            .iter()
            .map(String::as_str)
            .filter(|a| a.starts_with("--qml-debug"))
            .collect::<Vec<_>>(),
        ["--qml-debug"]
    );
}

// 01 S241: clearing restarts without the server. Old code: no `menu_next_start` (fails to
// compile).
#[test]
fn unticking_the_menu_item_asks_for_no_server_and_drops_the_running_flags() {
    let next = menu_next_start(false);
    assert_eq!(next.qml_debug, None);
    let running = [
        "gremlin.exe",
        "--qml-debug",
        "--qml-debug-transport=native",
        "--profile",
        "a.xml",
    ]
    .map(str::to_owned)
    .to_vec();
    assert_eq!(
        crate::start_flags::next_start_args(&running, &next)
            .iter()
            .filter(|a| a.starts_with("--qml-debug"))
            .count(),
        0
    );
}
