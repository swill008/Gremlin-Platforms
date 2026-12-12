// SPDX-License-Identifier: GPL-3.0-only

//! Wiring, profile, modes, clock, threads, errors and log. No Qt, no Windows calls.

/// The crate's name, so the workspace has one test that runs.
pub const NAME: &str = "gremlin_core";

pub mod clock;
pub mod config;
pub mod control;
pub mod device_helper_protocol;
pub mod device_pack;
pub mod device_zip;
pub mod error;
pub mod event;
pub mod fingerprint;
pub mod history;
pub mod input_thread;
pub mod keys;
pub mod library;
pub mod library_build;
pub mod library_copy;
pub mod library_profiles;
pub mod library_swap;
pub mod log;
pub mod modules;
pub mod osc;
pub mod output;
pub mod profile_model;
pub mod profile_xml;
pub mod recovery;
pub mod run_scope;
pub mod screen_saver;
pub mod stores;
pub mod sync;
pub mod threads;
pub mod trace;
pub mod updater;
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
