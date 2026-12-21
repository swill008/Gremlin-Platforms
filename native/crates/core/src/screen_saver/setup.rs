// SPDX-License-Identifier: GPL-3.0-only

//! Setting up the mode: hooks, the main timer, controllers, wake devices, listeners, detection, apply and stop. Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    /// `before_power_off`: just before the Power off displays timer's first power-off of an
    /// idle period (S21); returns None (nothing to wait for) or the time away's record.
    /// `after_input`: once at the first counted input after it (S23). Both run on the main
    /// thread under the mode's lock: they must return fast and never call the mode.
    pub fn set_device_hooks(
        &self,
        before_power_off: Option<BeforePowerOff>,
        after_input: Option<AfterInput>,
    ) {
        self.with(|i| {
            i.before_power_off = before_power_off;
            i.after_input = after_input;
        });
    }

    /// The 1 s main-thread timer the mode arms while it is on (Python `_arm`).
    pub fn set_main_timer(&self, timer: Option<Arc<dyn MainTimer>>) {
        self.with(|i| i.main_timer = timer);
    }

    /// Python `_arm`: one shot of [`TICK_S`]; the call runs after the lock is let go.
    pub(super) fn arm(i: &mut Inner) {
        if let Some(timer) = i.main_timer.clone() {
            i.timer_armed = true;
            i.deferred.push(Box::new(move || timer.arm(TICK_S)));
        }
    }

    /// The main timer fired (Python `_on_timer`): ticks, then arms again while the mode is
    /// on. A panic in the tick is logged and the timer goes on.
    pub fn on_timer(&self) {
        let running = self.with(|i| {
            i.timer_armed = false;
            i.running
        });
        if !running {
            return;
        }
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.tick())) {
            log::error!(
                target: "system",
                "Screen Saver Mode tick failed\n{}",
                crate::log::panic_text(payload.as_ref())
            );
            self.trace("tick failed (see the log)");
        }
        self.with(|i| {
            if i.running && !i.timer_armed {
                Self::arm(i);
            }
        });
    }

    /// Python `_call_hook`: runs a device hook; a panic is logged and traced, never passed on.
    pub(super) fn call_hook<R>(&self, name: &str, hook: impl FnOnce() -> R) -> Option<R> {
        self.trace(&format!("device hook: {name}"));
        match catch_unwind(AssertUnwindSafe(hook)) {
            Ok(out) => Some(out),
            Err(payload) => {
                log::error!(
                    target: "system",
                    "Screen Saver Mode: device hook {name} failed\n{}",
                    crate::log::panic_text(payload.as_ref())
                );
                self.trace(&format!("device hook {name} failed (see the log)"));
                None
            }
        }
    }

    /// The saved Devices list's instance ids (S27): those controllers never hold (S7b).
    pub fn set_controller_ignored(&self, instance_ids: &[String]) {
        let ids: Vec<String> = instance_ids
            .iter()
            .filter(|i| !i.is_empty())
            .cloned()
            .collect();
        if let Some(t) = &self.tracker {
            t.set_ignored(&ids);
        }
        self.with(|i| i.controller_ignored = ids);
    }

    pub(super) fn apply_controller(&self, i: &Inner, settings: &Settings) {
        let Some(t) = &self.tracker else { return };
        t.configure(settings.controller_movement_pct, settings.controller_hold_s);
        t.set_ignored(&i.controller_ignored);
        if settings.enabled && settings.hold_controller {
            t.attach();
        } else {
            t.detach();
            t.clear();
        }
    }

    pub(super) fn detach_controller(&self) {
        if let Some(t) = &self.tracker {
            t.detach();
            t.clear();
        }
    }

    /// The ticked devices (S28): keyboard and mouse input from any other device doesn't
    /// count; program input always does. None ticked holds both timers (S31).
    pub fn set_wake_devices(&self, physical_ids: &[String]) {
        let ids: HashSet<String> = physical_ids
            .iter()
            .filter(|i| !i.is_empty())
            .map(|i| i.to_uppercase())
            .collect();
        let n = ids.len();
        self.input.set_wake_ids(Some(ids.clone()));
        self.with(|i| i.wake = Some(ids));
        self.trace(&format!("wake devices: {n} ticked"));
    }

    /// Each key or button press from any device reaches `listener(physical_id, kind)` on
    /// the main thread, at most once a second per device and kind (S30).
    pub fn set_press_listener(&self, listener: Option<PressListener>) {
        self.input.set_report_presses(listener.is_some());
        self.with(|i| i.press_listener = listener);
    }

    /// Any keyboard or mouse input from a device reaches `listener(physical_id)` at most
    /// once per device every [`ACTIVITY_GAP_S`] (S33). Not traced.
    pub fn set_activity_listener(&self, listener: Option<ActivityListener>) {
        self.input.set_report_activity(listener.is_some());
        self.with(|i| i.activity_listener = listener);
    }

    /// While the mode is off and a listener is set, the program drains device events every
    /// [`PRESS_DRAIN_S`] with [`ScreenSaverMode::drain`] (the tick drains while on).
    #[cfg(test)]
    pub fn wants_drain(&self) -> bool {
        self.with(|i| !i.running && (i.press_listener.is_some() || i.activity_listener.is_some()))
    }

    pub fn drain(&self) {
        self.with(|i| self.drain_events(i));
    }

    /// Listens for presses while the mode is off too (no timers run).
    pub fn start_detection(&self) -> bool {
        let already = self.with(|i| {
            let already = i.detecting || i.running;
            i.detecting = true;
            already
        });
        if already {
            return self.listener.listening();
        }
        // The listener starts with the mode's lock let go: its thread may call the mode
        // (LOCK-AUDIT item 3). Python's order of effects is kept.
        self.input.restart();
        match self.listener.start() {
            Ok(()) => {
                self.trace("listener started for Wake PC");
                true
            }
            Err(reason) => {
                let reason = if reason.is_empty() {
                    "unknown reason".into()
                } else {
                    reason
                };
                self.trace(&format!("listener for Wake PC not started: {reason}"));
                false
            }
        }
    }

    pub fn stop_detection(&self) {
        let stop = self.with(|i| {
            if !i.detecting {
                return false;
            }
            i.detecting = false;
            !i.running
        });
        // With the mode's lock let go (LOCK-AUDIT item 3).
        if stop {
            self.listener.stop();
            self.trace("listener for Wake PC stopped");
        }
    }

    pub fn settings(&self) -> Settings {
        self.with(|i| i.settings.clone())
    }

    /// The program's 1 s timer calls [`ScreenSaverMode::tick`] while this is true.
    pub fn running(&self) -> bool {
        self.with(|i| i.running)
    }

    /// Takes the settings; on/off starts or stops the listener.
    pub fn apply(&self, settings: &Settings) {
        let mut settings = settings.clone();
        settings.devices_wait_s = settings
            .devices_wait_s
            .clamp(DEVICES_WAIT_MIN_S, DEVICES_WAIT_MAX_S);
        // Under the lock up to the listener's start; the start runs with the lock let go (its
        // thread may call the mode, LOCK-AUDIT item 3), then the rest under the lock again.
        // Python's order of effects is kept.
        let start = self.with(|i| {
            i.settings = settings.clone();
            i.off_read = None;
            let s = &settings;
            self.trace(&format!(
                "settings applied: {}, screen saver {}, power off displays {}, hold full screen {}, \
                 hold game controller {}, movement {}%, hold {}",
                if s.enabled { "on" } else { "off" },
                timer_text(s.screen_saver_on, s.screen_saver_wait_s),
                timer_text(s.power_off_on, s.power_off_wait_s),
                if s.hold_fullscreen { "on" } else { "off" },
                if s.hold_controller { "on" } else { "off" },
                s.controller_movement_pct,
                minutes_text(s.controller_hold_s),
            ));
            self.apply_controller(i, s);
            if s.enabled && !i.running {
                i.running = true;
                i.last_hold.clear();
                i.last_problems = Default::default();
                i.wakes = 0;
                i.wakes_total = 0;
                i.events.clear();
                return true;
            }
            if !s.enabled && i.running {
                self.stop(i);
            } else if i.running {
                if !s.power_off_on {
                    i.power_wait = None;
                    self.end_keep_off(i, "power off displays switched off", None);
                }
                self.read_waits(i);
                self.trace_countdown(i);
            }
            self.apply_end(i);
            false
        });
        if !start {
            return;
        }
        self.input.restart();
        let started = self.listener.start();
        self.with(|i| {
            match started {
                Ok(()) => {
                    i.listening = true;
                    self.trace("listener started");
                    let notify = self.listener.notify_error();
                    if !notify.is_empty() {
                        self.error(&format!("{notify}: the displays can't be kept off"));
                    }
                }
                Err(reason) => {
                    i.listening = false;
                    let reason = if reason.is_empty() {
                        "unknown reason".into()
                    } else {
                        reason
                    };
                    if self.listener.hooks_enabled() {
                        self.error(&format!("listener failed: {reason}"));
                    } else {
                        self.trace(&format!("listener not started: {reason}"));
                    }
                }
            }
            let now = self.mono();
            self.new_period(i, self.input.last_input(), now, false);
            Self::arm(i);
            self.apply_end(i);
        });
    }

    /// The end of [`Self::apply`]: the status, and the problems while on.
    pub(super) fn apply_end(&self, i: &mut Inner) {
        self.update_status(i, None, "", None);
        if i.running {
            let problems = self.problems(i);
            self.note_problems(i, problems);
        }
    }

    pub fn shutdown(&self) {
        self.with(|i| {
            if i.running {
                self.stop(i);
            }
            self.update_status(i, None, "", None);
        });
    }

    pub(super) fn stop(&self, i: &mut Inner) {
        self.end_keep_off(i, "Screen Saver Mode switched off", None);
        i.hooked = false;
        i.power_wait = None;
        if i.test_at != 0.0 {
            i.test_at = 0.0;
            self.trace("Test now: cancelled");
        }
        i.quiet = None;
        i.running = false;
        if i.timer_armed {
            i.timer_armed = false;
            if let Some(timer) = i.main_timer.clone() {
                i.deferred.push(Box::new(move || timer.cancel()));
            }
        }
        if i.detecting {
            self.trace("listener kept for Wake PC");
        } else {
            // Runs once the mode's lock is let go: the stop waits for the listener thread,
            // which may be waiting on that lock (LOCK-AUDIT item 3).
            let listener = self.listener.clone();
            i.deferred.push(Box::new(move || listener.stop()));
        }
        i.listening = false;
        let held = !i.last_hold.is_empty();
        i.last_hold.clear();
        i.last_problems = Default::default();
        i.hold_program.clear();
        i.hold_device.clear();
        i.controller_device.clear();
        self.detach_controller();
        i.last_reset_traced = None;
        self.trace("listener stopped");
        if held {
            self.snapshot_changed();
        }
    }
}
