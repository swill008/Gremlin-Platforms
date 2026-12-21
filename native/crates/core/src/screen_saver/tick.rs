// SPDX-License-Identifier: GPL-3.0-only

//! The one-second tick: firing the screen saver and the power-off, and the power-off wait. Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    /// Once a second on the main thread: fires each timer once per idle period when idle >=
    /// its wait, with no hold and no problem; ends keeping the displays off on counted
    /// input; retries a held-back re-send; traces what the listener thread noted.
    pub fn tick(&self) {
        self.with(|i| self.tick_inner(i));
    }

    pub(super) fn tick_inner(&self, i: &mut Inner) {
        if !i.running {
            return;
        }
        let now = self.mono();
        let last = self.input.last_input();
        if i.test_at != 0.0 && self.input.last_press() != i.test_input_at {
            i.test_at = 0.0;
            self.trace("Test now: cancelled");
        }
        if self.counted_since(i, i.period.input_at) {
            i.quiet = None;
            let after_action = i.period.saver.fired || i.period.off.fired;
            if after_action {
                let (name, kind) = self.reset_source(i);
                let by = if kind == RESET_PROGRAM {
                    "input sent by a program".to_owned()
                } else {
                    format!(
                        "{} ({kind})",
                        if name.is_empty() { "a device" } else { &name }
                    )
                };
                self.trace(&format!("input after action: countdown restarts (by {by})"));
            }
            self.end_keep_off(i, "keyboard or mouse input", Some(last));
            if i.power_wait.take().is_some() {
                self.trace("input while switching devices off: power off cancelled");
            }
            if i.hooked {
                i.hooked = false;
                if let Some(hook) = &i.after_input {
                    // LOCK-OK: Python runs it here, before the new period and the hold, and its
                    // trace line sits between theirs; contract: fast, never calls the mode.
                    self.call_hook("after input", hook);
                }
            }
            self.new_period(i, last, last, !after_action);
        }
        self.poll_power_wait(i, now, false);
        let hold = self.hold(i);
        let program = if hold == HOLD_FULLSCREEN {
            self.api.foreground_program()
        } else {
            String::new()
        };
        let device = if hold == HOLD_CONTROLLER {
            i.controller_device.clone()
        } else {
            String::new()
        };
        let hold_changed =
            hold != i.last_hold || program != i.hold_program || device != i.hold_device;
        if hold != i.last_hold {
            if !i.last_hold.is_empty() {
                let was = if i.last_hold == HOLD_CONTROLLER {
                    i.hold_device.clone()
                } else {
                    String::new()
                };
                let suffix = if was.is_empty() {
                    String::new()
                } else {
                    format!(" ({was})")
                };
                self.trace(&format!("hold ended: {}{suffix}", i.last_hold));
            }
            if !hold.is_empty() {
                let who = if program.is_empty() {
                    &device
                } else {
                    &program
                };
                let suffix = if who.is_empty() {
                    String::new()
                } else {
                    format!(" ({who})")
                };
                self.trace(&format!("hold began: {hold}{suffix}"));
            }
            i.last_hold = hold.into();
        } else if hold == HOLD_FULLSCREEN && !program.is_empty() && program != i.hold_program {
            self.trace(&format!("hold program: {program}"));
        } else if hold == HOLD_CONTROLLER && !device.is_empty() && device != i.hold_device {
            self.trace(&format!("hold device: {device}"));
        }
        i.hold_program = program;
        i.hold_device = device;
        if hold_changed {
            self.snapshot_changed();
        }
        self.trace_reset(i);
        if !hold.is_empty() {
            i.period.held = true;
            i.period.start = now;
        } else if i.period.held {
            i.period.held = false;
            self.read_waits(i);
            self.trace_countdown(i);
        }
        let problems = self.problems(i);
        self.note_problems(i, problems.clone());
        let (both, saver_problem, off_problem) = &problems;
        if hold.is_empty() && both.is_empty() {
            let elapsed = now - i.period.start;
            let s = &i.settings;
            if s.screen_saver_on
                && saver_problem.is_empty()
                && !i.period.saver.fired
                && elapsed >= i.period.saver.wait_s as f64
            {
                self.fire_screen_saver(i);
                i.period.saver.fired = true;
            }
            let s = &i.settings;
            if s.power_off_on
                && off_problem.is_empty()
                && !i.period.off.fired
                && elapsed >= i.period.off.wait_s as f64
            {
                i.period.off.fired = self.fire_power_off(i);
            }
        }
        if i.test_at != 0.0 && now >= i.test_at {
            i.test_at = 0.0;
            self.trace("Test now: sequence started");
            if !self.run_sequence(i) {
                i.test_at = now;
            }
        }
        self.retry_keep_off(i, now);
        self.drain_events(i);
        self.update_status(i, Some(now), hold, Some(problems));
    }

    pub(super) fn screen_saver_running(&self) -> bool {
        self.api.screen_saver_running()
            || self
                .api
                .foreground_program()
                .to_lowercase()
                .ends_with(".scr")
    }

    pub(super) fn device_name(&self, i: &mut Inner, handle: u64) -> String {
        if let Some(n) = i.names.get(&handle) {
            return n.clone();
        }
        let name = self.api.device_name(handle);
        i.names.insert(handle, name.clone());
        name
    }

    pub(super) fn device_part(&self, i: &mut Inner, handle: u64) -> String {
        if let Some(p) = i.parts.get(&handle) {
            return p.clone();
        }
        let part = self.api.device_part(handle);
        i.parts.insert(handle, part.clone());
        part
    }

    pub(super) fn device_output(&self, i: &mut Inner, handle: u64) -> (String, u32) {
        if let Some(o) = i.outputs.get(&handle) {
            return o.clone();
        }
        let found = self.api.device_output(handle);
        i.outputs.insert(handle, found.clone());
        found
    }

    /// (device name, kind) of the last counted input.
    pub(super) fn reset_source(&self, i: &mut Inner) -> (String, String) {
        let (handle, kind) = self.input.last_source();
        match handle {
            Some(h) if kind != RESET_PROGRAM => (self.device_name(i, h), kind),
            _ => (String::new(), kind),
        }
    }

    /// Traces the input source when it changes (never per input).
    pub(super) fn trace_reset(&self, i: &mut Inner) {
        let (name, kind) = self.reset_source(i);
        if kind.is_empty() || i.last_reset_traced.as_ref() == Some(&(name.clone(), kind.clone())) {
            return;
        }
        if kind == RESET_PROGRAM {
            self.trace("last reset by: input sent by a program");
        } else {
            let shown = if name.is_empty() { "a device" } else { &name };
            self.trace(&format!("last reset by: {shown} ({kind})"));
        }
        i.last_reset_traced = Some((name, kind));
    }

    pub(super) fn fire_screen_saver(&self, i: &Inner) {
        let path = &i.period.screen_saver;
        if self.screen_saver_running() {
            // One screen saver at a time (S4a).
            self.trace("screen saver already running: not started again");
            return;
        }
        match self.api.start_screen_saver(path) {
            Ok(true) => {
                log::info!(target: "system", "Screen Saver Mode: screen saver started ({path})");
                self.trace(&format!("action fired: screen saver {path}: started"));
            }
            Ok(false) => self.error(&format!(
                "action fired: screen saver {path}: could not start"
            )),
            Err(e) => {
                log::error!(target: "system", "Screen Saver Mode action failed: {e}");
                self.trace(&format!("action fired: screen saver: failed ({e})"));
            }
        }
    }

    /// S21: starts switching the devices off, then powers the displays off once they are
    /// done (at once when there is nothing to wait for). False only when held back by
    /// [`POWER_OFF_GAP_S`] (tried again next tick).
    pub(super) fn fire_power_off(&self, i: &mut Inner) -> bool {
        let now = self.mono();
        if now - i.last_power_off < POWER_OFF_GAP_S {
            self.trace(&format!(
                "action waits: power off displays was sent less than {} s ago",
                fmt_g(POWER_OFF_GAP_S)
            ));
            return false;
        }
        i.hooked = true;
        let record = match &i.before_power_off {
            // LOCK-OK: its record decides the rest of this power-off in the same tick
            // (Python); contract: fast, never calls the mode.
            Some(hook) => self.call_hook("before power off", hook).flatten(),
            None => None,
        };
        if record.is_some() || !i.keeping_off {
            i.device_record = record.clone();
        }
        if let Some(record) = record {
            if record_busy(record.as_ref()) {
                i.power_wait = Some((record.clone(), now, i.period.input_at));
                self.trace(&format!("switching devices off first ({})", record.asked()));
                self.listener.arm_poll_timer(DEVICES_POLL_S);
                return true;
            }
        }
        let input_at = i.period.input_at;
        self.send_power_off(i, input_at, false);
        true
    }

    /// Test now / Turn displays off now: the power-off sequence at once; this idle period's
    /// timers count as fired. False when held back by the gap.
    pub(super) fn run_sequence(&self, i: &mut Inner) -> bool {
        if !self.fire_power_off(i) {
            return false;
        }
        i.period.off.fired = true;
        i.period.saver.fired = true;
        true
    }

    /// Counted input since `input_at`. After Turn displays off now (S40), until the
    /// displays are off and [`TURN_OFF_QUIET_S`] after, only a press counts.
    pub(super) fn counted_since(&self, i: &Inner, input_at: f64) -> bool {
        let last = self.input.last_input();
        if last == input_at {
            return false;
        }
        let Some((press_at, until)) = i.quiet else {
            return true;
        };
        if self.input.last_press() != press_at {
            return true;
        }
        until != 0.0 && last > until
    }

    /// The device-wait poll timer fired (listener thread). Seconds to the next poll, None
    /// when done.
    pub fn on_power_wait_timer(&self) -> Option<f64> {
        let now = self.mono();
        self.with(|i| self.poll_power_wait(i, now, true))
    }

    pub(super) fn poll_power_wait(&self, i: &mut Inner, now: f64, listener: bool) -> Option<f64> {
        let (record, started, input_at) = i.power_wait.clone()?;
        if self.counted_since(i, input_at) {
            return None; // counted input: the tick cancels it
        }
        let busy = record_busy(record.as_ref());
        let took = now - started;
        let limit = i.settings.devices_wait_s;
        if busy && took < limit as f64 {
            return Some(DEVICES_POLL_S);
        }
        i.power_wait = None;
        let text = if busy {
            format!("devices still being switched off after {limit} s: power off sent")
        } else {
            format!("devices switched off in {took:.1} s: power off sent")
        };
        self.note(i, text, listener);
        self.send_power_off(i, input_at, listener);
        None
    }

    /// A trace line: at once on the main thread, queued on the listener thread.
    pub(super) fn note(&self, i: &mut Inner, text: String, listener: bool) {
        if listener {
            push_bounded(&mut i.events, (Ev::Trace(text), self.clock.now()));
        } else {
            self.trace(&text);
        }
    }

    /// Sends the one power-off and starts keeping the displays off.
    pub(super) fn send_power_off(&self, i: &mut Inner, input_at: f64, listener: bool) {
        let now = self.mono();
        i.last_power_off = now;
        i.keeping_off = true;
        i.keep_input_at = input_at;
        i.retry_at = 0.0;
        i.wakes = 0;
        i.off_sent = (now, wall_s(self.clock.now()));
        if let Some((press, 0.0)) = i.quiet {
            i.quiet = Some((press, now + TURN_OFF_QUIET_S));
        }
        match self.api.power_off_displays() {
            Ok(()) => {
                log::info!(target: "system", "Screen Saver Mode: displays powered off");
                self.note(i, "action fired: power off displays: sent".into(), listener);
                self.note(i, "keep off started".into(), listener);
                self.listener.watch_controllers(true);
            }
            Err(e) => {
                i.keeping_off = false;
                log::error!(target: "system", "Screen Saver Mode action failed: {e}");
                self.note(
                    i,
                    format!("action fired: power off displays: failed ({e})"),
                    listener,
                );
            }
        }
    }
}
