// SPDX-License-Identifier: GPL-3.0-only

//! The engine's work on the input thread: after each event, the timers, the Load Profile requests.

use super::*;

impl Engine {
    // ---- On the input thread ----------------------------------------------------------

    /// After the wiring ran: the mode and pause state for `state`; the Load Profile
    /// requests it made.
    pub(super) fn after(&self, wiring: &mut Wiring) -> Vec<String> {
        let mode_changes = wiring.drain_mode_changes();
        let mut state = lock(&self.state);
        state.mode = wiring.current_mode().to_owned();
        let was_paused = std::mem::replace(&mut state.paused, !wiring.is_active());
        let running = state.running;
        let pause_changed = running && state.paused != was_paused;
        drop(state);
        if pause_changed {
            // `EventHandler.is_active` -> `Backend.activityChanged`: the footer reads
            // "(Paused)" again.
            self.tell(|events| events.on_activity_changed());
            // An open Binding Flow Editor draws its Pause gates again (16 S75): the engine is the
            // only sender, so a Run with a window and test mode both send it once.
            crate::flow_editor_host::live::run_state_changed();
        }
        if running && !mode_changes.is_empty() {
            let last = wiring
                .modes()
                .stack()
                .iter()
                .rev()
                .find(|m| !m.is_temporary);
            if let Some(last) = last {
                self.note_last_mode(&last.name);
            }
        }
        // Feedback resends at each mode change of a Run (`_on_mode_changed`); the window
        // hears each one, the whole record (`ModeManager.mode_changed`, queued to
        // `Backend._on_mode_changed`; 04 S101).
        for change in mode_changes {
            if running {
                // `_refresh_on_mode_change`: listened to from the Run's own mode start on.
                self.tracer()
                    .event(&format!("Mode changed to {}", change.mode));
            }
            self.feedback.mode_changed();
            self.tell(move |events| events.on_mode_changed(&change));
        }
        wiring.take_profile_loads()
    }

    /// `after`, then the axes sent again for each mode change the Run made, while the
    /// switch is on (`_refresh_on_mode_change`, 02 S42); a refresh that changes the mode
    /// again refreshes again, a bounded number of times.
    pub(super) fn after_input(&self, wiring: &mut Wiring) -> Vec<String> {
        let mut loads = Vec::new();
        for _ in 0..MODE_REFRESH_ROUNDS {
            let changes = wiring.pending_mode_changes();
            loads.extend(self.after(wiring));
            if changes == 0
                || !axis_refresh::switched_on(self.sources.config(), axis_refresh::ON_MODE_CHANGE)
            {
                return loads;
            }
            for _ in 0..changes {
                self.refresh_axes(wiring);
            }
        }
        loads.extend(self.after(wiring));
        loads
    }

    /// `RefreshPhysicalInputs.refresh_axes`: every input device's axes through the wiring.
    pub(super) fn refresh_axes(&self, wiring: &mut Wiring) {
        let inputs = self.app_inputs();
        for event in axis_refresh::axis_events(&self.sources, &self.modules, &inputs) {
            wiring.process_event(event);
        }
    }

    pub(super) fn handle_event(&self, event: Event) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.process_event(event);
            self.after_input(wiring)
        };
        self.load_requested(loads);
    }

    pub(super) fn on_timers(&self) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.run_due_timers();
            self.after_input(wiring)
        };
        self.load_requested(loads);
    }

    /// Load Profile (06 S16, S105; port question 10, spec 04 row 104): the first request of the Run goes to the
    /// main window (`profile_switch.run_profile` -> `Backend.run_profile`: Stop, open, Run, as
    /// the window's own Load does); later requests of the same Run are dropped (that Stop ended
    /// it). The headless test mode has no window: there the engine opens the file and runs it
    /// itself.
    pub(super) fn load_requested(&self, loads: Vec<String>) {
        let Some(path) = loads.into_iter().next() else {
            return;
        };
        if lock(&self.run_events).is_some() {
            self.tell(move |events| events.run_profile(&path));
            return;
        }
        if let Err(error) = self.open_here(&path) {
            log::warn!(target: "system", "Load Profile: {error}");
            return;
        }
        if let Err(error) = self.start_here(None) {
            log::warn!(target: "system", "Load Profile: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::wiring::Observers;
    use gremlin_ui::backends::flow_editor::{LiveNews, LiveSink};

    use super::super::tests::{behaviour_engine, KEY_LOOPBACK};
    use super::*;
    use crate::flow_editor_host::live::{program_sinks, Watches};

    /// 16 S75, S107, S108 (checkpoint C F7b): `run.pause` and `run.resume` through the API (no
    /// press) tell every open Binding Flow Editor (`LiveNews::RunState`), so it draws its gates
    /// again. Other tests may pause too, so each step asks for at least one. Fails on 29b0aca2b:
    /// no run-state news.
    #[test]
    fn run_pause_and_resume_through_the_api_tell_the_open_editors() {
        let (engine, dir) = behaviour_engine("pause-news", KEY_LOOPBACK);
        let heard = Arc::new(Mutex::new(0_usize));
        let into = Arc::clone(&heard);
        let sink: LiveSink = Arc::new(move |news| {
            if matches!(news, LiveNews::RunState) {
                *lock(&into) += 1;
            }
        });
        let watches = Watches::new(Box::leak(Box::new(Observers::new())), program_sinks());
        let id = watches.watch(sink);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        *lock(&heard) = 0;
        let sent = engine.run_state_calls_on_input();
        assert_eq!(engine.live_set_paused(true).unwrap()["paused"], json!(true));
        assert!(*lock(&heard) >= 1, "run.pause tells the editor");
        assert_eq!(
            engine.run_state_calls_on_input() - sent,
            1,
            "one Pause, one run-state news"
        );
        let sent = engine.run_state_calls_on_input();
        *lock(&heard) = 0;
        assert_eq!(
            engine.live_set_paused(false).unwrap()["paused"],
            json!(false)
        );
        assert!(*lock(&heard) >= 1, "run.resume tells the editor");
        assert_eq!(
            engine.run_state_calls_on_input() - sent,
            1,
            "one Resume, one run-state news"
        );
        watches.unwatch(id);
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
