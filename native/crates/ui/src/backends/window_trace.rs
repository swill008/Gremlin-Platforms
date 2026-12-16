// SPDX-License-Identifier: GPL-3.0-only

//! The window trace and the memory release, Rust hosts (MH-WIN, J3; 01 S175-S178, S199):
//! [`RustWindowTraceHost`] is [`WindowTraceHost`] and [`RustMemoryReleaseHost`] is
//! [`MemoryReleaseHost`] over the window state store ([`WindowState`], moved from
//! `gremlin/window_state.py`), the tracer (`core::trace::Tracer`: the recent events and the
//! WINDOW lines) and the program's clock. Python: `rust_install._WindowTraceBackend` and
//! `_MemoryReleaseBackend` over `gremlin.window_state` and `gremlin.trace`.
//!
//! Differences from Python: the memory release has no garbage collection of its own to run
//! (Python's `gc.collect()`); a destroyed main window reads as "the main window was destroyed"
//! (PySide's "already deleted" text names a Python wrapper); Screen Saver Mode's text is read
//! through a port ([`ScreenSaverText`]), "off" when the program gives none (Python's manager was
//! None before Screen Saver Mode ran).

use std::sync::Arc;

use gremlin_core::clock::{self, Clock};
use gremlin_core::trace::{self as core_trace, Tracer};

use crate::window_plumbing::state::{self, Snapshot, WindowState};
use crate::window_plumbing::trace::{RememberValue, MAIN};
use crate::window_trace_model::{
    set_memory_release_host, set_window_trace_host, window_trace_state_text, MemoryReleaseHost,
    WindowTraceHost,
};

/// Screen Saver Mode's state as the Save Window State block shows it
/// (`on, keeping displays off no`; "off" when it never ran).
pub type ScreenSaverText = Arc<dyn Fn() -> String + Send + Sync>;

/// The window trace over the state store, the tracer and the clock.
pub struct RustWindowTraceHost {
    state: &'static WindowState,
    tracer: Tracer,
    clock: Arc<dyn Clock>,
    screen_saver: ScreenSaverText,
}

impl RustWindowTraceHost {
    pub fn new(
        state: &'static WindowState,
        tracer: Tracer,
        clock: Arc<dyn Clock>,
        screen_saver: ScreenSaverText,
    ) -> Self {
        Self {
            state,
            tracer,
            clock,
            screen_saver,
        }
    }
}

impl WindowTraceHost for RustWindowTraceHost {
    fn note(&self, control: &str, text: &str, ring: bool) {
        self.state.note(control, text, ring);
    }

    fn remember(&self, key: &str, value: Option<bool>) {
        self.state.remember(vec![(key, RememberValue::Bool(value))]);
    }

    fn remember_all(&self, mut values: Vec<(&'static str, RememberValue)>) {
        values.push(("at", RememberValue::Text(self.state.clock_text())));
        self.state.remember(values);
    }

    fn set_page(&self, name: &str, what: &str) {
        self.state.set_page(name, what);
    }

    fn recall_page_trayed(&self) -> Option<bool> {
        self.state.recall_page_trayed()
    }

    fn monotonic(&self) -> f64 {
        self.clock.monotonic().as_secs_f64()
    }

    fn tray_says(&self) -> Option<bool> {
        self.state.tray_says()
    }

    fn snapshot(&self) -> Snapshot {
        self.state.snapshot()
    }

    fn recent_lines(&self) -> Vec<String> {
        self.tracer.recent_all_lines()
    }

    fn recent_max(&self) -> i64 {
        i64::try_from(core_trace::RECENT_MAX).unwrap_or(i64::MAX)
    }

    fn screen_saver_text(&self) -> String {
        (self.screen_saver)()
    }

    fn log_warning(&self, text: &str) {
        log::warn!(target: "system", "{text}");
    }

    fn trace_window(&self, control: &str, text: &str) {
        self.tracer.window(control, text);
    }

    fn window_gone_text(&self) -> String {
        "the main window was destroyed".to_owned()
    }
}

/// The memory release over the state store: it notes "unused QML memory released" for the
/// main window.
pub struct RustMemoryReleaseHost {
    state: &'static WindowState,
}

impl RustMemoryReleaseHost {
    pub fn new(state: &'static WindowState) -> Self {
        Self { state }
    }
}

impl MemoryReleaseHost for RustMemoryReleaseHost {
    fn collect(&self) {}

    fn note(&self, text: &str) {
        self.state.note(MAIN, text, true);
    }

    fn deleted(&self, type_name: &str) {
        log::error!(
            target: "system",
            "The tray memory release found its {type_name} gone"
        );
    }
}

/// Connects the program's window trace and memory release (`install_window_trace` and
/// `install_memory_release`): the hosts over the program's state store, tracer and clock, and
/// the store's Save Window State reader. `screen_saver` reads Screen Saver Mode's state; none
/// reads "off".
pub fn install(screen_saver: Option<ScreenSaverText>) {
    let state = state::global();
    let screen_saver = screen_saver.unwrap_or_else(|| Arc::new(|| "off".to_owned()));
    set_window_trace_host(Arc::new(RustWindowTraceHost::new(
        state,
        core_trace::global().clone(),
        clock::program(),
        screen_saver,
    )));
    set_memory_release_host(Arc::new(RustMemoryReleaseHost::new(state)));
    state.set_state_reader(Some(Arc::new(window_trace_state_text)));
}

#[cfg(test)]
mod tests;
