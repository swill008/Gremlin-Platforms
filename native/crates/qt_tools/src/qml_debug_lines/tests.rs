// SPDX-License-Identifier: GPL-3.0-only

//! 02 S155: the QML debug server's line is one text for the program and the Input Tester.
//! Fails on the old code: `gremlin_qt_tools` did not exist (the line was the program's own
//! `format!` in `app/src/qml_debug.rs`); it does not compile there.

use super::{failed_text, on_text};

#[test]
fn the_on_line_names_the_services_and_the_address() {
    assert_eq!(
        on_text(&["all".to_owned()], "127.0.0.1:50123"),
        "QML debug server on: services all, 127.0.0.1:50123"
    );
    assert_eq!(
        on_text(&["profiler".to_owned(), "messages".to_owned()], "native"),
        "QML debug server on: services profiler, messages, native"
    );
}

#[test]
fn the_failed_line_names_the_connection() {
    assert_eq!(
        failed_text("local:gremlin-tool-1"),
        "The QML debug server couldn't start (local:gremlin-tool-1); it stays off"
    );
}
