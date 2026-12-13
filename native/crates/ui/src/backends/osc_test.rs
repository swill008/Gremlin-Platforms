// SPDX-License-Identifier: GPL-3.0-only

//! OSC test mode's switch, status line and Send test message, Rust backend (OSC-SWITCH,
//! 09 S178-S180, D-OSC-TEST-MODE-WORDING): [`OscTestBackend`] over the OSC manager, the one
//! owner of the test mode's port (`OscManager::open_loopback` / `close_loopback`, which the
//! control API's `test.osc_loopback` calls too). The three places that show it (the Trace
//! window's OSC area, the OSC Monitor and the Home OSC card) read the same backend.
//!
//! The switch lives in the manager's memory only: it is off at every start, never saved in
//! OSC's file or the settings, and never written to History. Send test message blocks up to
//! 2 s on the program clock, so it runs on a program thread (`gremlin_core::threads`) and
//! leaves its result for the views' next refresh.

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_core::threads;
use gremlin_os_win::osc_manager::{test_outcome_text, test_status_line, OscManager};

/// What the last Send test message did, until the switch changes.
#[derive(Default)]
struct Last {
    /// A test message is out and its wait has not ended.
    busy: bool,
    /// The result line, empty before any.
    result: String,
}

/// The views' side of OSC test mode.
pub struct OscTestBackend {
    manager: OscManager,
    last: Arc<Mutex<Last>>,
}

impl OscTestBackend {
    pub fn new(manager: OscManager) -> Self {
        Self {
            manager,
            last: Arc::new(Mutex::new(Last::default())),
        }
    }

    /// The switch is on.
    pub fn on(&self) -> bool {
        self.manager.loopback_on()
    }

    /// Turns OSC test mode on or off (the manager's owner does it and writes the trace line).
    /// A failed bind leaves it off. The last result goes either way.
    pub fn set_on(&self, on: bool) {
        *lock(&self.last) = Last::default();
        if on {
            self.manager.open_loopback();
        } else {
            self.manager.close_loopback();
        }
    }

    /// The status line while the test mode is on and its port is open, else empty (the
    /// views show it only while it is on).
    pub fn status_text(&self) -> String {
        self.manager
            .loopback_port()
            .map(test_status_line)
            .unwrap_or_default()
    }

    /// The last result line ("Test message received in N ms." / "... not received within
    /// 2 s."), empty before one and after the switch changes.
    pub fn result_text(&self) -> String {
        lock(&self.last).result.clone()
    }

    /// A test message is out.
    pub fn busy(&self) -> bool {
        lock(&self.last).busy
    }

    /// Send test message: one message to 127.0.0.1 and the test mode's port, off the caller's
    /// thread. Does nothing while the switch is off or a message is already out.
    pub fn send_test(&self) {
        if !self.on() {
            return;
        }
        {
            let mut last = lock(&self.last);
            if last.busy {
                return;
            }
            last.busy = true;
            last.result.clear();
        }
        let manager = self.manager.clone();
        let last = Arc::clone(&self.last);
        let worker = Arc::clone(&self.last);
        let started = threads::start(
            "OSC test message",
            move || {
                let text = test_outcome_text(&manager.send_test_message());
                let mut last = lock(&worker);
                last.result = text;
                last.busy = false;
            },
            None,
        );
        if let Err(error) = started {
            log::error!(target: "system", "OSC test message: {error}");
            let mut last = lock(&last);
            last.busy = false;
            last.result = test_outcome_text(&gremlin_os_win::osc_manager::TestOutcome::NotReceived);
        }
    }
}

static BACKEND: Mutex<Option<Arc<OscTestBackend>>> = Mutex::new(None);

/// The installed backend (none before the program installs it: the views show the switch off).
pub fn backend() -> Option<Arc<OscTestBackend>> {
    lock(&BACKEND).clone()
}

/// Installs the backend over `manager`; replaces an earlier one.
pub fn install(manager: OscManager) {
    *lock(&BACKEND) = Some(Arc::new(OscTestBackend::new(manager)));
}

#[cfg(test)]
mod tests;
