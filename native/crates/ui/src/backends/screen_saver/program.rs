// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's program calls (SSM-REAL; 12 S1, S2, S21, S23-S26, S40): the rest of
//! Python's `gremlin/ui/screen_saver_mode_model.py`, on the same backend because they share its
//! helper state (refused, starting) and its last apply, as the one Python module did.
//!
//! - [`RustScreenSaverBackend::start`] (`start`, called once after the window, start-up step
//!   85): apply the saved settings, register the state snapshot, follow `configChanged` (History's
//!   Restore), set the device hooks, follow the device list's changes for the arrival retry, and
//!   start the Device Helper when it is wanted.
//! - [`RustScreenSaverBackend::shutdown`] (`shutdown`, S9): stop following, clear the hooks, end
//!   the mode. [`RustScreenSaverBackend::stop_helper`] (S11) and
//!   [`RustScreenSaverBackend::recover_at_start`] (S24, `joystick_gremlin._recover_devices`).
//! - The tray's calls: [`RustScreenSaverBackend::ssm_enabled`],
//!   [`RustScreenSaverBackend::set_ssm_enabled`], [`RustScreenSaverBackend::turn_displays_off_now`].
//!
//! The device hooks run on the main thread under the mode's lock (the core's rule): they read
//! the settings and the HID list and queue a disabler job, and never call the mode.
//!
//! Golden: `test/golden_files/ssm_start_expected.json` (`make_ssm_start_expected.py`, the Python
//! model over recording fakes), replayed by `program/tests.rs`.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::screen_saver::PowerOffWait;
use gremlin_core::sync::lock;

use super::{Inner, RustScreenSaverBackend};
use crate::screen_saver_window as w;

/// `EventListener().device_change_event` (the device list changed): what the arrival retry
/// follows.
pub trait ArrivalSource: Send + Sync {
    /// Calls `slot` after each change until [`ArrivalSource::disconnect`]; returns its id.
    fn connect(&self, slot: Arc<dyn Fn() + Send + Sync>) -> u64;
    fn disconnect(&self, id: u64);
}

/// What `start` follows.
#[derive(Clone)]
pub struct ProgramPorts {
    /// `signal.configChanged` comes from here; the tray's switch sends it.
    pub hub: Arc<dyn NoticeHub>,
    pub arrival: Arc<dyn ArrivalSource>,
}

/// Python's `_following` and `_arrival_signal`, and the hub the tray's switch tells.
#[derive(Default)]
pub struct Follows {
    hub: Option<Arc<dyn NoticeHub>>,
    config: Option<SubscriptionId>,
    arrival: Option<(Arc<dyn ArrivalSource>, u64)>,
}

impl Inner {
    /// `_settings_changed`: the manager gets the settings and the helper starts when it is now
    /// wanted (S25).
    fn settings_changed(self: &Arc<Self>) {
        self.apply_saved();
        self.ensure_helper();
    }

    /// `_before_power_off` (S21): the Automatic devices connected now are disabled just before
    /// the power-off when the helper runs; `None` when there is nothing to switch off.
    fn before_power_off(&self) -> Option<Arc<dyn PowerOffWait>> {
        let rows = self.saved_devices().unwrap_or_else(|_| {
            log::error!("Screen Saver Mode: the devices could not be read");
            Vec::new()
        });
        if w::automatic_rows(&rows).is_empty() {
            return None;
        }
        if !self.disabler.helper_running() {
            self.trace(w::TRACE_HELPER_NOT_RUNNING);
            return None;
        }
        let present = match self.scans.present() {
            Ok(present) => present,
            Err(error) => {
                log::error!("Screen Saver Mode: the connected devices could not be read\n{error}");
                self.trace(w::TRACE_DEVICES_UNREADABLE);
                return None;
            }
        };
        let ids: Vec<String> = present.iter().map(|d| d.instance_id.clone()).collect();
        let by_id: HashMap<&str, _> = present
            .iter()
            .map(|d| (d.instance_id.as_str(), d))
            .collect();
        let name_of = |id: &str| {
            by_id
                .get(id)
                .map(|d| self.scans.device_name(d))
                .unwrap_or_default()
        };
        let devices = w::saved_pairs(&rows, &ids, &name_of);
        if devices.is_empty() {
            self.trace(w::TRACE_NO_AUTOMATIC_CONNECTED);
            return None;
        }
        Some(self.disabler.disable(&devices))
    }

    /// `_value(ENABLED)` as the tray reads it (false when unreadable, logged).
    fn ssm_enabled(&self) -> bool {
        self.truthy(w::ENABLED).unwrap_or_else(|_| {
            log::error!("Screen Saver Mode: the setting could not be read");
            false
        })
    }
}

impl RustScreenSaverBackend {
    /// `start()`: at program start, after the window (start-up step 85).
    pub fn start(&self, ports: &ProgramPorts) {
        let inner = &self.inner;
        inner.apply_saved();
        // `register_snapshot()`: the trace's section reads this backend's lines.
        let provider = Arc::clone(inner);
        inner
            .tracer
            .register_snapshot(w::SNAPSHOT_SECTION, move || provider.snapshot_text());
        // Python connects configChanged once (`_following`); the slot runs on the main thread
        // (where the notice is sent).
        let follow_config = lock(&inner.program).config.is_none();
        if follow_config {
            let weak = Arc::downgrade(inner);
            let id = ports.hub.subscribe(
                Topic::ConfigChanged,
                Delivery::Auto,
                Arc::new(move |_| {
                    if let Some(inner) = weak.upgrade() {
                        inner.settings_changed();
                    }
                }),
            );
            let mut follows = lock(&inner.program);
            follows.config = Some(id);
            follows.hub = Some(Arc::clone(&ports.hub));
        }
        inner
            .manager
            .set_device_hooks(Some(before_hook(inner)), Some(after_hook(inner)));
        let follow_arrival = lock(&inner.program).arrival.is_none();
        if follow_arrival {
            let weak = Arc::downgrade(inner);
            let id = ports.arrival.connect(Arc::new(move || {
                if let Some(inner) = weak.upgrade() {
                    // `_device_arrival`: retry what is still to be enabled (S23).
                    inner.disabler.on_device_arrival();
                }
            }));
            lock(&inner.program).arrival = Some((Arc::clone(&ports.arrival), id));
        }
        inner.ensure_helper();
    }

    /// `shutdown()` (S9): no more follows, no device hooks, the mode ends.
    pub fn shutdown(&self) {
        let (hub, config, arrival) = {
            let mut follows = lock(&self.inner.program);
            (
                follows.hub.clone(),
                follows.config.take(),
                follows.arrival.take(),
            )
        };
        if let (Some(hub), Some(id)) = (hub, config) {
            hub.unsubscribe(id);
        }
        if let Some((source, id)) = arrival {
            source.disconnect(id);
        }
        self.inner.manager.set_device_hooks(None, None);
        self.inner.manager.shutdown();
    }

    /// `device_disable.manager().stop_helper()` (S11): the helper ends with the program.
    pub fn stop_helper(&self) {
        self.inner.disabler.stop_helper();
    }

    /// `_recover_devices` (S24): the journal's devices not yet enabled are enabled again (the
    /// helper starts for it; async).
    pub fn recover_at_start(&self) {
        self.inner.disabler.recover_at_start();
    }

    /// `_settings_changed`.
    pub fn settings_changed(&self) {
        self.inner.settings_changed();
    }

    /// The tray's checkable item: whether Screen Saver Mode is on.
    pub fn ssm_enabled(&self) -> bool {
        self.inner.ssm_enabled()
    }

    /// The tray's switch, as the window's: saved, handed to the manager, `configChanged` sent
    /// (an open window and anything else following it read again), the snapshot rewritten.
    pub fn set_ssm_enabled(&self, on: bool) {
        let inner = &self.inner;
        if on == inner.ssm_enabled() {
            return;
        }
        inner.trace(&format!(
            "Screen Saver Mode {} (tray)",
            if on { "on" } else { "off" }
        ));
        inner.ensure_options();
        if let Err(error) = inner.config.set(
            w::SECTION,
            w::GROUP,
            w::ENABLED,
            gremlin_core::config::Value::Bool(on),
        ) {
            log::error!("Screen Saver Mode: the setting could not be saved: {error}");
        }
        inner.settings_changed();
        let hub = lock(&inner.program).hub.clone();
        if let Some(hub) = hub {
            hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
        }
        inner.tracer.snapshot_changed(w::SNAPSHOT_SECTION);
    }

    /// The tray's "Turn displays off now" (S40): devices first, then the displays, then keep-off.
    pub fn turn_displays_off_now(&self) {
        self.inner.trace(w::TRACE_TURN_OFF_NOW);
        self.inner.manager.turn_off_now();
    }

    /// `_before_power_off` (tests and the hook).
    pub fn before_power_off(&self) -> Option<Arc<dyn PowerOffWait>> {
        self.inner.before_power_off()
    }

    /// `_after_input` (S23): the first counted input enables again what the journal lists.
    pub fn after_input(&self) {
        self.inner.disabler.enable_pending();
    }
}

fn before_hook(inner: &Arc<Inner>) -> gremlin_core::screen_saver::BeforePowerOff {
    let weak: Weak<Inner> = Arc::downgrade(inner);
    Box::new(move || weak.upgrade().and_then(|inner| inner.before_power_off()))
}

fn after_hook(inner: &Arc<Inner>) -> gremlin_core::screen_saver::AfterInput {
    let weak: Weak<Inner> = Arc::downgrade(inner);
    Box::new(move || {
        if let Some(inner) = weak.upgrade() {
            inner.disabler.enable_pending();
        }
    })
}

#[cfg(test)]
mod tests;
