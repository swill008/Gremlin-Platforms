// SPDX-License-Identifier: GPL-3.0-only

//! The foreground-program watcher's wiring (Python `Backend._sync_process_monitor`,
//! `_active_process_changed_cb`, `gremlin/process_monitor.py`): it runs only while
//! Options > Profiles > Automatic Profile Loading is on (02 Q19), starts and stops with that
//! option (`ConfigChanged`), and hands each program that comes to the front to the Backend's
//! `active_process_changed` on the main thread.
//!
//! The loop is `gremlin_core::process_monitor`; the Windows read is
//! `gremlin_os_win::foreground_watch` (it reads nothing outside the real program).

use std::sync::Arc;

use gremlin_core::config::{Config, Value};
use gremlin_core::notices::{Delivery, MainThread, NoticeHub, SubscriptionId, Topic};
use gremlin_core::process_monitor::{ForegroundSource, ProcessMonitor, Sink};

/// What the watcher hands each program to, on the main thread.
pub type Deliver = Arc<dyn Fn(String) + Send + Sync>;

/// The running wiring; [`stop`](Self::stop) at quit.
pub struct Wired {
    monitor: Arc<ProcessMonitor>,
    hub: Arc<dyn NoticeHub>,
    subscription: SubscriptionId,
}

/// `config.value("profile", "automation", "enable-auto-loading")`, false when unset.
fn auto_loading(config: &Config) -> bool {
    config.exists("profile", "automation", "enable-auto-loading")
        && matches!(
            config.value("profile", "automation", "enable-auto-loading"),
            Ok(Value::Bool(true))
        )
}

/// Starts the watcher when auto-load is on now, and follows the option from then on.
pub fn wire(
    config: &Arc<Config>,
    hub: &Arc<dyn NoticeHub>,
    main: Arc<dyn MainThread>,
    source: Arc<dyn ForegroundSource>,
    deliver: Deliver,
) -> Wired {
    // The watcher's thread only posts; the Backend is called on the main thread.
    let sink: Sink = Arc::new(move |path| {
        let deliver = Arc::clone(&deliver);
        main.post(Box::new(move || deliver(path)));
    });
    let monitor = Arc::new(ProcessMonitor::new(source, sink));
    let sync = {
        let (monitor, config) = (Arc::clone(&monitor), Arc::clone(config));
        move || sync_monitor(&monitor, &config)
    };
    sync();
    let subscription = hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        Arc::new(move |_| sync()),
    );
    Wired {
        monitor,
        hub: Arc::clone(hub),
        subscription,
    }
}

/// `_sync_process_monitor`: watch the program in front only while auto-load is on.
fn sync_monitor(monitor: &ProcessMonitor, config: &Config) {
    if auto_loading(config) {
        if let Err(error) = monitor.start() {
            ::log::error!(target: "system", "{error}");
        }
    } else {
        monitor.stop();
    }
}

impl Wired {
    /// Quit: no more option changes, the watcher stopped (bounded).
    pub fn stop(&self) {
        self.hub.unsubscribe(self.subscription);
        self.monitor.stop();
    }
}

/// The program's wiring: the real foreground reader, Qt's main thread, and the main window's
/// Backend at `backend`.
#[cfg(feature = "qt")]
pub fn wire_program(config: &Arc<Config>, hub: &Arc<dyn NoticeHub>, backend: usize) -> Wired {
    wire(
        config,
        hub,
        Arc::new(gremlin_ui::main_thread_qt::QtMainThread),
        Arc::new(gremlin_os_win::foreground_watch::WinForeground),
        Arc::new(move |path| {
            gremlin_ui::backend_model::call_address(
                backend,
                "active_process_changed",
                &serde_json::json!([path]),
            );
        }),
    )
}

#[cfg(test)]
mod tests;
