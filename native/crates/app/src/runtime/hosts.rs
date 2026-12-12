// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 skeleton (J1 group C): the real hosts the actions call (speech, sound,
//! program launcher; RUST-HOST-TRAITS) in normal mode, and the test hosts (`host.rs`) in
//! test mode.

/// Which hosts the runtime installs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hosts {
    /// `os_win`'s real hosts.
    Real,
    /// The recording hosts of test mode.
    Test,
}
