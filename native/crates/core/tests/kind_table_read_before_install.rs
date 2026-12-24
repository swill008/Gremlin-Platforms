// SPDX-License-Identifier: GPL-3.0-only

//! The action kinds read before they were installed (05 S6, S7; 16 S47-S50): the table answers
//! "no kinds" and the log says why, once, with no panic. A process of its own (an integration
//! test file): no other test has installed the kinds first, and this file owns the global `log`
//! hook.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use std::sync::Mutex;

use gremlin_core::action_registry;

/// Every line logged: level, target and text.
struct Lines(Mutex<Vec<(log::Level, String, String)>>);

static LINES: Lines = Lines(Mutex::new(Vec::new()));

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        self.0.lock().unwrap().push((
            record.level(),
            record.target().to_owned(),
            record.args().to_string(),
        ));
    }

    fn flush(&self) {}
}

fn told() -> Vec<(log::Level, String, String)> {
    LINES
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, _, text)| text == action_registry::READ_BEFORE_INSTALL)
        .cloned()
        .collect()
}

/// Old code: the empty table answered silently (no line; `READ_BEFORE_INSTALL` did not exist).
#[test]
fn reading_the_kinds_before_the_install_logs_one_error_line() {
    log::set_logger(&LINES).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    assert!(action_registry::all().is_empty());
    assert!(action_registry::get("macro").is_none());
    assert_eq!(action_registry::shown_name("macro"), "macro");
    assert_eq!(
        told(),
        [(
            log::Level::Error,
            "system".to_owned(),
            action_registry::READ_BEFORE_INSTALL.to_owned()
        )],
        "one error line, the first time only"
    );
    assert!(
        action_registry::READ_BEFORE_INSTALL.contains("read before they were installed"),
        "the line names the cause"
    );
    // Once installed, the kinds are there and nothing more is logged.
    common::install_registry();
    assert_eq!(action_registry::shown_name("macro"), "Macro");
    assert_eq!(told().len(), 1);
}
