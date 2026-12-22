// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server's plan, lines and freeze note (01 S220). Every case fails on the old
//! code, which had no server, no plan and a freeze line without the note.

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
