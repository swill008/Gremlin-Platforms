// SPDX-License-Identifier: GPL-3.0-only

//! The ports the diagnostics calls read through: the heartbeats ([`HealthPort`]) and the
//! update state ([`UpdatesPort`]), with the program's own pieces behind them.

use crate::test_mode::Engine;
use crate::watchdog::Watchdog;
use gremlin_ui::update::StatusSnapshot;
use std::sync::Arc;
use std::time::Duration;

/// The input thread's heartbeat.
pub(crate) struct InputBeat {
    pub running: bool,
    /// Time since its latest beat (zero when not running).
    pub silent: Duration,
}

/// The two threads' beats (`threads.list`, `program.ping`).
pub(crate) trait HealthPort: Send + Sync {
    /// `None` when the program has no input thread.
    fn input(&self) -> Option<InputBeat>;
    /// Time since the window thread's latest beat; `None` before the watchdog exists.
    fn window_silent(&self) -> Option<Duration>;
    /// The "Log When Not Responding" thread runs.
    fn watchdog_running(&self) -> bool;
    /// The input thread ran a no-op within `limit`.
    fn input_answers(&self, limit: Duration) -> bool;
    /// Driver events dropped because the input thread's queue was full (or none was installed).
    fn dropped_events(&self) -> u64;
    /// The input thread's queue: calls and events waiting now, and the most at once since start
    /// (01 S235). A port without an input thread has none.
    fn input_queue(&self) -> (u64, u64) {
        (0, 0)
    }
}

/// The real beats: the engine's input thread and the watchdog's window beat.
pub(crate) struct ProgramHealth {
    pub(super) engine: Arc<Engine>,
    pub(super) watchdog: Option<Arc<Watchdog>>,
}

impl HealthPort for ProgramHealth {
    fn input(&self) -> Option<InputBeat> {
        let beat = self.engine.input_heartbeat();
        Some(InputBeat {
            running: beat.is_running(),
            silent: beat.silent_for(),
        })
    }

    fn window_silent(&self) -> Option<Duration> {
        self.watchdog.as_ref().map(|w| w.main_silent_for())
    }

    fn watchdog_running(&self) -> bool {
        self.watchdog.as_ref().is_some_and(|w| w.running())
    }

    fn input_answers(&self, limit: Duration) -> bool {
        self.engine.settle_input(limit)
    }

    fn dropped_events(&self) -> u64 {
        self.engine.dropped_events()
    }

    fn input_queue(&self) -> (u64, u64) {
        self.engine.input_queue()
    }
}

/// What the program knows of updates, read without asking anyone (never a check).
pub(crate) struct UpdateFacts {
    pub version: String,
    pub install_kind: String,
    pub offline: bool,
    pub check_on_start: bool,
    pub skipped_version: String,
    pub last_run_version: String,
    /// `(update-pending-version, update-pending-setup)`.
    pub pending: (String, String),
    pub feed: String,
    pub updates_dir: String,
    /// The Update window's published state; `None` before the model exists.
    pub window: Option<StatusSnapshot>,
    /// The releases this session's checks found: version and date.
    pub found: Vec<(String, Option<String>)>,
}

/// The update state.
pub(crate) trait UpdatesPort: Send + Sync {
    /// `None` when the program has no update backend.
    fn facts(&self) -> Option<UpdateFacts>;
}

/// The real update state: the installed backend and what the Update model published.
pub(super) struct ProgramUpdates;

impl UpdatesPort for ProgramUpdates {
    fn facts(&self) -> Option<UpdateFacts> {
        let backend = gremlin_ui::update::backend()?;
        Some(UpdateFacts {
            version: backend.running_version(),
            install_kind: backend.install_kind(),
            offline: backend.offline(),
            check_on_start: backend.check_for_updates(),
            skipped_version: backend.skipped_version(),
            last_run_version: backend.last_run_version(),
            pending: backend.pending(),
            feed: backend.feed_url(),
            updates_dir: backend.updates_dir().display().to_string(),
            window: gremlin_ui::update::status_snapshot(),
            found: gremlin_ui::update::found_releases()
                .into_iter()
                .map(|r| (r.version, r.date))
                .collect(),
        })
    }
}
