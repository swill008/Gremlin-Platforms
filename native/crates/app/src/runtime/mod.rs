// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 skeleton of `app::runtime` (J1 group C fills it): one build of the input
//! thread, wiring, input and output modules, drivers, hooks, OSC, Screen Saver Mode and the
//! control API, over the real drivers in normal mode and over fakes in test mode
//! (D-RUST-J-TESTMODE: one program). `test_mode.rs`'s `Engine` pieces move here; the
//! RUST-STAGE-J-WIRING list (page 14 section 10) is the checklist. Shutdown mirrors the
//! Python order S3-S19 (plan section 2b), each step bounded.
#![allow(
    dead_code,
    reason = "J0 skeleton: J1 group C builds it and main calls it"
)]

pub(crate) mod devices;
pub(crate) mod hosts;

use std::time::Duration;

use gremlin_core::error::GremlinError;
use gremlin_core::Result;

use crate::context::AppContext;

/// What the build leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Options {
    /// Off-screen: no keyboard or mouse hooks (start-up steps 16, 24).
    pub no_hooks: bool,
}

/// The running program's engine. Built after the context, before the QML engine loads.
pub(crate) struct Runtime {
    _built: (),
}

impl Runtime {
    /// Builds the runtime over `context` (its mode picks real drivers or fakes).
    pub(crate) fn build(_context: &AppContext, _options: Options) -> Result<Runtime> {
        Err(GremlinError::MissingImplementation(
            "app::runtime is stage J1 group C's".to_owned(),
        ))
    }

    /// Stops the Run, the hooks, OSC, Screen Saver Mode, the control API and the Device
    /// Helper, then releases the output drivers (Python shutdown steps S3-S13), each within
    /// `limit`.
    pub(crate) fn shutdown(self, _limit: Duration) {}
}
