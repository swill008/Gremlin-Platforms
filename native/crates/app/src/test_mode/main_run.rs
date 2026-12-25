// SPDX-License-Identifier: GPL-3.0-only

//! The engine's side of the main window's Run (MAINWIN-STUDY 2.4).
//!
//! The window asks; it never waits. Run, Stop, the toolbar's mode pick and a profile change
//! go to the input thread as commands (`input_thread.call`, no wait; before the input thread
//! runs, they run on the caller's thread, as `_to_input` does). What the Run did comes back
//! through [`RunEvents`], posted to the main thread in the order it happened: a start's mode
//! change, then `on_run_started`; a Stop's mode change (a temporary mode ending), then
//! `on_run_stopped`. The Run runs the copy the window took of its one open profile
//! (`ProfileHost::snapshot_text`, unsaved edits included), never the file on disk (06 S104).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::mode_notice::{ModeCause, ModeChange};
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, Topic};
use gremlin_core::profile_xml;
use gremlin_core::sync::lock;
use gremlin_core::wiring::Request;

use super::Engine;
use answer::Answer;

mod answer;

/// What the engine tells the main window about its Run.
pub(crate) trait RunEvents: Send + Sync {
    /// `RunControl.runStarted(ok, error)`: the Run started, or it failed and stopped (the
    /// error text, `CodeRunner.last_error`). Main thread.
    fn on_run_started(&self, ok: bool, error: &str);
    /// `RunControl.runStopped`: Stop ran (also when no Run was going). Main thread.
    fn on_run_stopped(&self);
    /// `ModeManager.mode_changed(name)`: the running mode, or the toolbar's mode while
    /// stopped, is now `change.mode`; the record carries the previous mode, whether a
    /// Temporary change holds it and its cause (04 S101). Main thread.
    fn on_mode_changed(&self, change: &ModeChange);
    /// `EventHandler.is_active`: the Run was paused or resumed (Pause, Resume or Toggle
    /// Pause action); the window's footer and the tray follow it (`activityChanged`, 01 S64).
    /// Main thread.
    fn on_activity_changed(&self);
    /// `Backend.run_profile(path)`: a Load Profile action handed to the main window. Main
    /// thread. Called by `Engine::load_requested` when the events are set (port question 10, answered a: through the window; spec 04 row 104).
    fn run_profile(&self, path: &str);
    /// `mode_manager.flush_last_modes`: the last mode kept in memory during the Run is
    /// saved. Called directly (not posted) on the input thread at the end of a Stop that
    /// ended a Run, and at quit (also when the quit's Stop overran its limit).
    fn flush_last_modes(&self) {}
    /// `ModeManager._store_last_mode`: the Run is in `name`, its newest mode that is not
    /// temporary (kept in memory until `flush_last_modes`). Called on the input thread.
    fn note_last_mode(&self, _name: &str) {}
}

/// The program's Health count (`health.broken_count()`); any thread.
pub(crate) type HealthCount = Arc<dyn Fn() -> usize + Send + Sync>;

/// The message of a failed start (shown through `display_error`).
pub(crate) const START_FAILED: &str = "The profile couldn't start.";

/// A Run that failed to start shows its error: `showError(message, details)`
/// through the notice hub (the one owner of `display_error`; the main window's error box
/// listens to it), message "The profile couldn't start." and the error as the details
/// (`RunEvents::on_run_started`'s `error`, `CodeRunner.last_error`). Call it from
/// `on_run_started` when `ok` is false. The wording for a missing script module (06 S12) is
/// not here: the Rust Run has no script imports to fail.
pub(crate) fn show_start_failed(hub: &dyn NoticeHub, error: &str) {
    hub.send(
        Notice::ShowError {
            message: START_FAILED.to_owned(),
            details: error.to_owned(),
        },
        Origin::Rust,
    );
}

impl Engine {
    /// Who hears the Run from now on (the main window).
    pub(crate) fn set_run_events(&self, events: Arc<dyn RunEvents>) {
        *lock(&self.run_events) = Some(events);
    }

    /// The program's notice hub: what the module layer tells (a vJoy another program holds,
    /// the Logical Device Loop notice, what can't be sent) is shown through it, and the
    /// program's own notices that decide what can't be sent ask for the can't-send notice
    /// (`_CantSendNotice.listen`). Called once, when the program builds the engine.
    pub(crate) fn set_notice_hub(&self, hub: &Arc<dyn NoticeHub>) {
        self.told.set_hub(Arc::clone(hub));
        // The Monitor's and Trace's device names follow a setting, the profile and a rename.
        self.sources.follow_name_changes(hub);
        let me = self.me.clone();
        // The subscriptions last as long as the hub does (it closes at the program's end).
        let _ = crate::module_sources::follow_cant_send_triggers(
            hub,
            Arc::new(move || {
                if let Some(engine) = me.upgrade() {
                    engine.output.notify_cant_send();
                }
            }),
        );
    }

    /// `Engine::state().health` reads `count` from now on instead of the engine's own copy.
    pub(crate) fn set_health_count(&self, count: HealthCount) {
        if self.health_count.set(count).is_err() {
            log::warn!(target: "system", "The Health count was handed over twice; the first stays.");
        }
    }

    /// Posts `f` to the main thread with the events, when they are set.
    pub(super) fn tell(&self, f: impl FnOnce(&dyn RunEvents) + Send + 'static) {
        let Some(events) = lock(&self.run_events).clone() else {
            return;
        };
        self.main.post(Box::new(move || f(&*events)));
    }

    /// The events' last-mode note, here and now (input thread).
    pub(super) fn note_last_mode(&self, name: &str) {
        let events = lock(&self.run_events).clone();
        if let Some(events) = events {
            events.note_last_mode(name);
        }
    }

    /// The events' flush, here and now (input thread, or the quitting thread).
    pub(super) fn flush_last_modes(&self) {
        let events = lock(&self.run_events).clone();
        if let Some(events) = events {
            events.flush_last_modes();
        }
    }

    /// `_to_input(fn)`: on the input thread without waiting; before it runs (or inline),
    /// here. An error (logged) when the input thread refused it (its queue full, or it is
    /// stopping): the job will not run, so no answer comes and the window must not wait for
    /// one (06 THR-QUICK-STOP).
    fn to_input(&self, job: impl FnOnce(&Engine) + Send + 'static) -> gremlin_core::Result<()> {
        if self.input.is_running() || self.input.is_inline() {
            let weak = self.me.clone();
            let queued = self.input.call(move || {
                if let Some(engine) = weak.upgrade() {
                    job(&engine);
                }
            });
            if let Err(error) = &queued {
                log::warn!(target: "system", "A Run command was not queued: {error}");
            }
            queued
        } else {
            job(self);
            Ok(())
        }
    }

    /// `RunControl.start(snapshot, mode)`: runs `snapshot` (the window's copy of its open
    /// profile, as text) in `mode` (the toolbar mode, 06 Q3), then `on_run_started`. A Run
    /// still going ends first. Queued on the input thread; returns at once (an error when it
    /// was not queued: then no answer comes).
    pub(crate) fn run_snapshot(
        &self,
        snapshot: String,
        path: Option<PathBuf>,
        mode: String,
    ) -> gremlin_core::Result<()> {
        self.to_input(move |engine| engine.run_snapshot_here(&snapshot, path.as_deref(), &mode))
    }

    /// `RunControl.stop()`: ends the Run (nothing to end is fine), then `on_run_stopped`.
    /// Queued on the input thread; returns at once (an error when it was not queued: then
    /// no answer comes).
    pub(crate) fn run_stop(&self) -> gremlin_core::Result<()> {
        self.to_input(|engine| {
            // Answers when it goes out of scope, also when Stop panics.
            let _answer = Answer::stopped(engine);
            engine.stop_here();
        })
    }

    /// `_switch_mode(name)`: the toolbar's mode pick. Queued on the input thread; returns
    /// at once (an error when it was not queued).
    pub(crate) fn switch_mode(&self, name: String) -> gremlin_core::Result<()> {
        self.to_input(move |engine| engine.switch_mode_here(&name))
    }

    /// The window's open profile changed (loaded, new, restored): the engine follows the
    /// window's copy (`snapshot`, as text; the file is not read again): the profile's vJoy
    /// read-back settings, the input modules, what can't be sent and, while the engine
    /// keeps its own scripts list, the scripts start loading. A Run going is not touched.
    /// Queued on the input thread; returns at once.
    pub(crate) fn follow_open_profile(&self, snapshot: String, path: Option<PathBuf>) {
        // Not queued: logged by `to_input`; the next profile change follows again.
        let _ = self.to_input(move |engine| engine.follow_here(&snapshot, path.as_deref()));
    }

    /// `signal.configChanged` reaches the engine from now on (`InputModuleRuntime` and the
    /// Run's `_listen_to_config`): a setting or a module file saved, also during a Run, is
    /// handed to the input thread without waiting (the sender may be any thread), where the
    /// input modules read again ([`Engine::config_changed`]).
    pub(crate) fn follow_config_changes(&self, hub: &Arc<dyn NoticeHub>) {
        let weak = self.me.clone();
        hub.subscribe(
            Topic::ConfigChanged,
            Delivery::Direct,
            Arc::new(move |_| {
                if let Some(engine) = weak.upgrade() {
                    // Not queued: logged by `to_input`.
                    let _ = engine.to_input(Engine::config_changed);
                }
            }),
        );
    }

    /// Waits (bounded) until every command queued before has run; true when it got there
    /// (`run_direct`: the window's command, done before it goes on).
    pub(crate) fn wait_input(&self, limit: Duration) -> bool {
        !self.input.is_running() || self.input.wait_idle(limit)
    }

    /// `input_thread.is_running()`.
    pub(crate) fn input_is_running(&self) -> bool {
        self.input.is_running()
    }

    /// `not EventHandler().process_callbacks`: the Run is paused (Pause action).
    pub(crate) fn run_paused(&self) -> bool {
        lock(&self.state).paused
    }

    /// The Run's mode (running), or the toolbar's last pick the engine heard (stopped).
    pub(crate) fn run_mode(&self) -> String {
        lock(&self.state).mode.clone()
    }

    // ---- On the input thread ----------------------------------------------------------

    fn run_snapshot_here(&self, snapshot: &str, path: Option<&Path>, mode: &str) {
        // Answers when it goes out of scope, also when the start panics.
        let mut answer = Answer::started(self);
        // `CodeRunner.start`: a Run never stopped (Run pressed twice) ends first; that is
        // not a Stop the window hears.
        let (restarting, was_paused) = {
            let state = lock(&self.state);
            (state.running, state.paused)
        };
        self.stop_with(restarting);
        let started = read_snapshot(snapshot).and_then(|profile| {
            {
                let mut state = lock(&self.state);
                state.profile = Some(profile);
                state.path = path.map(|p| p.display().to_string()).unwrap_or_default();
                state.paused = false;
            }
            self.start_as(Some(mode), restarting)
        });
        if was_paused {
            // Run pressed while paused runs unpaused: the window, the tray and an open Binding
            // Flow Editor follow it as they follow a Resume (01 S64, 16 S75).
            self.tell(|events| events.on_activity_changed());
            crate::flow_editor_host::live::run_state_changed();
        }
        let error = match started {
            Ok(()) => String::new(),
            Err(error) => {
                log::error!(target: "system", "Gremlin start failed: {error}");
                if error.is_empty() {
                    "Error".to_owned()
                } else {
                    error
                }
            }
        };
        answer.finished(error);
    }

    fn switch_mode_here(&self, name: &str) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let running = lock(&self.state).running;
            match slot.as_mut().filter(|_| running) {
                Some(wiring) => {
                    if wiring.current_mode() == name {
                        return;
                    }
                    // `switch_to(Mode(name, current))`; the wiring refuses a mode the
                    // running profile does not have. The pill names the Mode box (04 S102).
                    wiring.apply_with_cause(
                        Request::SwitchMode(name.to_owned()),
                        ModeCause::ModeList,
                    );
                    self.after_input(wiring)
                }
                None => {
                    drop(slot);
                    self.switch_stopped(name);
                    return;
                }
            }
        };
        self.load_requested(loads);
    }

    /// The toolbar's pick while stopped: the mode the next Run starts in (06 Q3); a mode the
    /// open profile does not have is refused, as `ModeManager.switch_to` does.
    fn switch_stopped(&self, name: &str) {
        let mut state = lock(&self.state);
        if state.mode == name {
            return;
        }
        let known = state
            .profile
            .as_ref()
            .is_none_or(|p| p.modes.is_empty() || p.modes.iter().any(|m| m.name == name));
        if !known {
            drop(state);
            log::warn!(
                target: "system",
                "Mode '{name}' is not in the profile: the mode was not changed."
            );
            return;
        }
        let previous = std::mem::replace(&mut state.mode, name.to_owned());
        drop(state);
        // Not running: no cause, so no pill (04 S102).
        let change = ModeChange {
            mode: name.to_owned(),
            previous,
            held: false,
            cause: None,
            at_ms: gremlin_core::mode_notice::now_ms(),
        };
        self.tell(move |events| events.on_mode_changed(&change));
    }

    fn follow_here(&self, snapshot: &str, path: Option<&Path>) {
        let profile = match read_snapshot(snapshot) {
            Ok(profile) => profile,
            Err(error) => {
                log::warn!(target: "system", "The open profile could not be followed: {error}");
                return;
            }
        };
        self.profile_changed(&profile);
        let shown = path.map(|p| p.display().to_string()).unwrap_or_default();
        // The scripts start loading at profile load, without waiting for them (the engine's
        // own list; the program's Scripts list follows the open profile itself).
        if let Some(own) = lock(&self.own_scripts).as_ref() {
            own.open(snapshot.trim_start_matches('\u{feff}'), &shown);
        }
        let mut state = lock(&self.state);
        if !state.running {
            state.mode = super::startup_mode(&profile);
            state.paused = false;
        }
        state.path = shown;
        state.profile = Some(profile);
    }
}

#[cfg(test)]
impl Engine {
    /// Tests: holds the input thread and fills its queue, so the next command is refused.
    /// Sending on the returned gate (or dropping it) lets the thread go on.
    ///
    /// The queue is filled only once the thread runs the hold: a hold still queued behind
    /// other work (a busy machine) would be taken off the queue after the fill, which frees a
    /// place, so the next command would be queued instead of refused.
    pub(crate) fn fill_input_queue(&self) -> std::sync::mpsc::Sender<()> {
        let (open, gate) = std::sync::mpsc::channel::<()>();
        let (holding, taken) = std::sync::mpsc::channel::<()>();
        let held = self.input.call(move || {
            let _ = holding.send(());
            let _ = gate.recv_timeout(Duration::from_secs(10));
        });
        assert!(held.is_ok(), "the input thread is not running");
        assert!(
            taken.recv_timeout(Duration::from_secs(10)).is_ok(),
            "the input thread never took the hold"
        );
        for _ in 0..=gremlin_core::input_thread::QUEUE_LIMIT {
            if self.input.call(|| {}).is_err() {
                return open;
            }
        }
        panic!("the input thread's queue never filled");
    }
}

/// The window's copy, read as the Run reads a profile.
fn read_snapshot(snapshot: &str) -> Result<profile_xml::Profile, String> {
    profile_xml::read(snapshot.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
