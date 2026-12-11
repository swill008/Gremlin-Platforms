// SPDX-License-Identifier: GPL-3.0-only

//! Wiring, profile, modes, clock, threads, errors and log. No Qt, no Windows calls.

/// The crate's name, so the workspace has one test that runs.
pub const NAME: &str = "gremlin_core";

pub mod clock;
pub mod error;
pub mod event;
pub mod fingerprint;
pub mod input_thread;
pub mod log;
pub mod output;
pub mod profile_xml;
pub mod run_scope;
pub mod sync;
pub mod threads;
pub mod wire;
pub mod wiring;

pub use error::{GremlinError, Result};

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name() {
        assert_eq!(super::NAME, "gremlin_core");
    }
}
