// SPDX-License-Identifier: GPL-3.0-only

//! 02 S79: the HidHide setup's lines go to the system log, at the level the setup gave them.

use gremlin_drivers::hidhide_setup::{Level as Setup, SetupEnv};
use log::Level;

use super::device_env::HidHideLog;
use crate::log_capture::{capture, Line};

fn system(level: Level, text: &str) -> Line {
    Line {
        target: "system".to_owned(),
        level,
        text: text.to_owned(),
    }
}

/// The drivers crate proves the setup says "start skipped, driver not present" as a warning
/// (`a_missing_driver_at_start_is_a_warning_in_the_log`); this proves the program's log owner
/// writes each setup line to the `system` target (the system.log file, `logs.rs`), as
/// `HidHide <text>`, an info as an info and a warning as a warning. With any other target
/// (or `user`) the lines would not equal these and the assert would fail: the file the
/// Diagnostics tools and Save Diagnostics read would miss them.
#[test]
fn hidhide_lines_go_to_the_system_log_with_their_level() {
    let log = HidHideLog::plain();
    let lines = capture(|| {
        log.hh_log("start skipped, driver not present", Setup::Warning);
        log.hh_log("turned on", Setup::Info);
        log.hh_log("asked the driver", Setup::Debug);
    });
    assert_eq!(
        lines,
        vec![
            system(Level::Warn, "HidHide start skipped, driver not present"),
            system(Level::Info, "HidHide turned on"),
            system(Level::Debug, "HidHide asked the driver"),
        ]
    );
}
