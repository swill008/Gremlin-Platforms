// SPDX-License-Identifier: GPL-3.0-only

//! The real command runner refuses in the integration tests too (the old program
//! `RealRunnerBlocked`). The command here is harmless (`cmd /c exit 0`), so a missing
//! guard shows up as a failed test, never as a real pnputil or device change.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

use gremlin_helper::runner::{under_test, CommandRunner, RealCommands};

#[test]
fn the_guard_sees_an_integration_test_run() {
    assert!(under_test());
}

#[test]
fn the_real_runner_refuses_in_an_integration_test() {
    let command = vec!["cmd".to_owned(), "/c".to_owned(), "exit 0".to_owned()];
    let refused = catch_unwind(AssertUnwindSafe(|| {
        RealCommands::default().run(&command, Duration::from_secs(5))
    }));
    assert!(refused.is_err(), "the real runner ran a command in a test");
}
