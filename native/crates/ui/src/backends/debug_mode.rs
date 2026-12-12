// SPDX-License-Identifier: GPL-3.0-only

//! Red debug mode (01 S125), Rust backend (J2-W5): [`RustDebugModeBackend`] is
//! [`DebugModeEnv`] over the tracer, the Live log feed port and the settings owner. Python:
//! `rust_install._DebugModeBackend` (`log_feed.active()`, `trace.enabled()`, the saved
//! Diagnostic logs value). The frame shows while Diagnostic logs is ALL, the Live feed runs
//! or tracing is on (`diagnostics_window::debug_mode_active`).
//!
//! The change notices Python connected (`trace.on_change`, `log_feed.add_listener`, the log
//! level's own signal) are [`install`]'s: the tracer's hook and the feed's listener call
//! `debug_mode_changed`; whoever applies a new Diagnostic logs level (the option backend's
//! `LogLevelApplier`) calls `debug_mode_model::debug_mode_changed` after it.

use std::sync::Arc;

use gremlin_core::owners::ConfigOwner;
use gremlin_core::trace::Tracer;

use crate::backends::live_log::{setting_text, LogFeed};
use crate::diagnostics_window::DebugModeEnv;

/// What red debug mode reads.
pub struct RustDebugModeBackend {
    feed: Arc<dyn LogFeed>,
    tracer: Tracer,
    config: Arc<dyn ConfigOwner>,
}

impl RustDebugModeBackend {
    pub fn new(feed: Arc<dyn LogFeed>, tracer: Tracer, config: Arc<dyn ConfigOwner>) -> Self {
        Self {
            feed,
            tracer,
            config,
        }
    }
}

impl DebugModeEnv for RustDebugModeBackend {
    fn feed_active(&self) -> bool {
        self.feed.active()
    }

    fn tracing(&self) -> bool {
        self.tracer.enabled()
    }

    fn saved_level(&self) -> Option<String> {
        // `None` when it was never saved or has no value, else `str(value)`.
        if !self.config.exists("global", "general", "log-level") {
            return None;
        }
        self.config
            .value("global", "general", "log-level")
            .ok()
            .map(|v| setting_text(&v))
    }
}

/// The program's wiring: red debug mode reads this backend, and the tracer's and the feed's
/// changes tell it.
#[cfg(feature = "qt_base")]
pub fn install(backend: Arc<RustDebugModeBackend>) {
    let feed = backend.feed.clone();
    crate::debug_mode_model::set_backend(backend);
    // The tracer's changes reach the frame through `trace::install` (`trace_changed`).
    feed.add_listener(Box::new(crate::debug_mode_model::debug_mode_changed));
}

#[cfg(test)]
mod tests;
