// SPDX-License-Identifier: GPL-3.0-only

//! The shared flag reader (02 S155). Every test fails to compile on the old code: there was no
//! `gremlin_core::tool_flags` (the reader lived in the program's `start_flags.rs`, and the Input
//! Tester read nothing but `--gremlin-dir`).

use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

// 02 S155: the tester takes the program's QML debug, census and test-home flags, plus its own
// `--memory-lines`; everything else on the line is left alone.
#[test]
fn reads_the_shared_flags_and_skips_the_rest() {
    let flags = ToolFlags::read(&args(&[
        "--gremlin-dir",
        r"E:\h\Gremlin Platforms",
        "--qml-debug=profiler",
        "--qml-debug-transport=native",
        "--qml-census",
        "--test-home",
        r"E:\h",
        "--memory-lines",
        "--qt-env",
        "QSG_SAMPLES=4",
        "--enable",
    ]));
    assert_eq!(
        flags.qml_debug,
        Some(QmlDebugAsk {
            services: Services::Named(vec![Service::Profiler]),
            transport: Transport::Native,
        })
    );
    assert!(flags.qml_census && flags.memory_lines);
    assert_eq!(flags.test_home, Some(PathBuf::from(r"E:\h")));
    assert!(flags.refused.is_empty(), "{:?}", flags.refused);
    // Without a flag, nothing changes (setting 15).
    assert_eq!(
        ToolFlags::read(&args(&["--gremlin-dir", r"E:\g"])),
        ToolFlags::default()
    );
}

#[test]
fn refuses_bad_forms_and_never_reads_a_qt_debugger_value_as_a_flag() {
    let flags = ToolFlags::read(&args(&[
        "--memory-lines=1",
        "--test-home",
        "relative",
        "--qml-debug-transport=tcp",
    ]));
    assert!(!flags.memory_lines);
    assert_eq!(flags.test_home, None);
    assert_eq!(
        flags.refused,
        [
            "--memory-lines: takes no value",
            "--test-home: the folder must be absolute, not \"relative\"",
            "--qml-debug-transport: only with --qml-debug",
        ]
    );
    // Qt's two-argument form takes the next argument as its value.
    let skipped = ToolFlags::read(&args(&["-qmljsdebugger", "--qml-census"]));
    assert!(!skipped.qml_census);
    assert_eq!(
        qt_debugger_form("--qmljsdebugger=port:1"),
        Some((false, Some("port:1")))
    );
}

// The program passes the flags on as text the tester reads back as they were.
#[test]
fn the_text_reads_back_as_the_same_flags() {
    let flags = ToolFlags {
        qml_debug: Some(QmlDebugAsk {
            services: Services::Named(vec![Service::Inspector, Service::Messages]),
            transport: Transport::Local("gremlin-tool-1234".into()),
        }),
        qml_census: true,
        test_home: Some(PathBuf::from(r"E:\Test Home")),
        memory_lines: true,
        refused: Vec::new(),
    };
    let text = flags.args();
    assert_eq!(
        text,
        args(&[
            "--qml-debug=inspector,messages",
            "--qml-debug-transport=local:gremlin-tool-1234",
            "--qml-census",
            "--test-home",
            r"E:\Test Home",
            "--memory-lines",
        ])
    );
    assert_eq!(ToolFlags::read(&text), flags);
    // All services over TCP: the plain flag.
    let all = QmlDebugAsk {
        services: Services::All,
        transport: Transport::Tcp,
    };
    assert_eq!(all.args(), ["--qml-debug"]);
    assert!(ToolFlags::default().args().is_empty());
}
