// SPDX-License-Identifier: GPL-3.0-only

//! The program's mode: normal (the real drivers) or test mode (the fakes). `main` picks it
//! from the command line and the shell (`shell/program.rs`) builds the runtime for it
//! (D-RUST-J-TESTMODE: one program).

/// Real drivers and hosts, or the fakes test mode uses (13 S32-S37).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The shipped program.
    Normal,
    /// `--test-api` / `GREMLIN_TEST_API=1`: the same program over fake drivers, the test
    /// clock and no hooks.
    Test,
}
