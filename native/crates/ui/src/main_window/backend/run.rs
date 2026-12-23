// SPDX-License-Identifier: GPL-3.0-only

//! Run and Stop (01 S95).

use super::*;

/// Where a command sent by `send` went.
enum Sent {
    /// On the running input thread's queue: its answer comes later.
    Queued,
    /// Done already, inline or here.
    Done,
    /// The running input thread refused it (its queue full, or it is stopping): it will not
    /// run and no answer comes.
    Refused(MainError),
}

impl BackendRules {
    /// `_to_input(fn, *args)`: to the input thread as a command (no wait); before it runs
    /// (start-up, a test without it), here. True when it was queued on the running thread
    /// (its answer comes later).
    pub(super) fn to_input(
        host: &mut dyn BackendHost,
        command: &InputCommand,
    ) -> Result<bool, MainError> {
        match Self::send(host, command)? {
            Sent::Queued => Ok(true),
            Sent::Done => Ok(false),
            Sent::Refused(error) => Err(error),
        }
    }

    /// [`Self::to_input`], telling a refusal by the running thread apart from an error of a
    /// command done here.
    fn send(host: &mut dyn BackendHost, command: &InputCommand) -> Result<Sent, MainError> {
        if host.input_is_running() {
            return Ok(match host.input_call(command) {
                Ok(()) => Sent::Queued,
                Err(error) => Sent::Refused(error),
            });
        }
        if host.input_is_inline() {
            host.input_call(command)?;
        } else {
            host.run_direct(command)?;
        }
        Ok(Sent::Done)
    }

    /// The input thread refused a Run or Stop: no answer will come, so the status and the
    /// input highlighting follow what runs now. Logged, not an error box (06 THR-QUICK-STOP).
    fn refused(&self, host: &mut dyn BackendHost, what: &str, error: &MainError) {
        log::warn!(
            target: "system",
            "The {what} command was not sent to the input thread: {}",
            error.detail()
        );
        self.refused.set(true);
        self.starting.set(false);
        let running = host.runner_is_running();
        self.wanted_active.set(running);
        Self::sync_run_highlight_hold(host);
    }

    /// The input thread refused the last Run or Stop `activate_gremlin` asked for.
    pub fn last_run_command_refused(&self) -> bool {
        self.refused.get()
    }

    /// A Run or Stop went to the input thread: one more answer to wait for.
    fn note_queued(&self, queued: bool) {
        if queued {
            self.queued_runs
                .set(self.queued_runs.get().saturating_add(1));
        }
    }

    /// A Run or Stop answer arrived: true when a later command is still queued, so this
    /// answer is stale (the status waits for the last one; 06 THR-QUICK-STOP).
    fn answer_is_stale(&self) -> bool {
        let left = self.queued_runs.get().saturating_sub(1);
        self.queued_runs.set(left);
        left > 0
    }

    /// `_sync_run_highlight_hold(runner)`: Run holds input highlighting off while it runs.
    fn sync_run_highlight_hold(host: &mut dyn BackendHost) {
        if host.runner_is_running() {
            host.hold_highlight("run");
        } else {
            host.release_highlight("run");
        }
    }

    /// `toggleActiveState` (slot).
    pub fn toggle_active_state(&self, host: &mut dyn BackendHost) -> Result<(), MainError> {
        self.activate_gremlin(host, !self.wanted_active.get())
    }

    /// `activate_gremlin(activate)`: Run (true) or Stop (false), sent to the input thread
    /// without waiting. The `finally` block runs even when the body raised.
    pub fn activate_gremlin(
        &self,
        host: &mut dyn BackendHost,
        activate: bool,
    ) -> Result<(), MainError> {
        host.assert_main("Backend.activate_gremlin");
        self.refused.set(false);
        let body = self.activate_body(host, activate);
        if !host.input_is_running() || host.input_is_inline() {
            // Done already, on this thread: show it now (nothing is left queued).
            self.queued_runs.set(0);
            self.starting.set(false);
            let running = host.runner_is_running();
            self.wanted_active.set(running);
            Self::sync_run_highlight_hold(host);
        }
        host.emit("activityChanged", &[]);
        body
    }

    fn activate_body(&self, host: &mut dyn BackendHost, activate: bool) -> Result<(), MainError> {
        if activate {
            host.hold_highlight("run");
            // A copy taken now: edits apply at the next Run (answer 6a).
            let snapshot = host.profile_snapshot()?;
            self.starting.set(true);
            self.wanted_active.set(true);
            let mode = self.ui_state.borrow().current_mode().to_owned();
            match Self::send(host, &InputCommand::Start { snapshot, mode }) {
                Ok(Sent::Queued) => self.note_queued(true),
                Ok(Sent::Refused(error)) => self.refused(host, "Run", &error),
                // Inline or here: logged and shown by the runner, which has stopped.
                Ok(Sent::Done) | Err(_) => {}
            }
            Ok(())
        } else {
            self.starting.set(false);
            self.wanted_active.set(false);
            match Self::send(host, &InputCommand::Stop)? {
                Sent::Queued => self.note_queued(true),
                Sent::Refused(error) => self.refused(host, "Stop", &error),
                Sent::Done => {}
            }
            Ok(())
        }
    }

    /// `_on_run_started(ok, error)`: the input thread has started the Run, or it failed and
    /// stopped.
    /// Returns whether the start-failed error box is to be shown: not for an auto-load start
    /// that fails again with the same profile, program and error text (gripe 22).
    /// A stale answer (a Stop or Run pressed after it is still queued) leaves the status to
    /// the last answer (06 THR-QUICK-STOP); a stale failed start is logged, not shown in a box
    /// (06 section 12, question 12 a).
    pub fn on_run_started(&self, host: &mut dyn BackendHost, ok: bool, error: &str) -> bool {
        host.assert_main("Backend._on_run_started");
        let stale = self.answer_is_stale();
        if !ok && stale {
            log::warn!(
                target: "system",
                "Starting the profile failed (a later start or stop replaced it): {error}"
            );
        }
        if !ok && self.starting.get() && !stale {
            self.wanted_active.set(false);
        }
        let by_auto_load = self.autoload_start.borrow_mut().take();
        let repeat = !ok
            && by_auto_load.as_ref().is_some_and(|key| {
                self.autoload_failed
                    .borrow()
                    .as_ref()
                    .is_some_and(|(k, e)| k == key && e == error)
            });
        *self.autoload_failed.borrow_mut() = if ok {
            None
        } else {
            by_auto_load.map(|key| (key, error.to_owned()))
        };
        if !stale {
            self.starting.set(false);
            Self::sync_run_highlight_hold(host);
            host.emit("activityChanged", &[]);
        }
        host.emit(
            "runStartHandled",
            &[py_bool(ok).to_owned(), error.to_owned()],
        );
        !repeat && !stale
    }

    /// `_on_run_stopped()`.
    pub fn on_run_stopped(&self, host: &mut dyn BackendHost) {
        host.assert_main("Backend._on_run_stopped");
        let stale = self.answer_is_stale();
        if self.starting.get() || stale {
            // Stop then Run pressed quickly: the Stop's answer came first; the Run's
            // runStarted still follows. Or a later Run or Stop is still queued.
            host.emit("runStopHandled", &[]);
            return;
        }
        Self::sync_run_highlight_hold(host);
        host.emit("activityChanged", &[]);
        host.emit("runStopHandled", &[]);
    }
}
