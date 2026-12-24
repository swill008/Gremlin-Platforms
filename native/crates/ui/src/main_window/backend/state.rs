// SPDX-License-Identifier: GPL-3.0-only

//! The state the model reads and writes.

use super::*;

impl BackendRules {
    /// `_starting`: Run was pressed and `runStarted` is not back yet.
    pub fn starting(&self) -> bool {
        self.starting.get()
    }

    /// The UIState's rules; a borrow is held only for the one call made on it, never across a
    /// call out to the host, so a handler may read or change it from inside a signal.
    pub fn ui(&self) -> std::cell::RefMut<'_, UiStateRules> {
        self.ui_state.borrow_mut()
    }

    /// `Backend.currentMode` and the control API's `state.mode` (01 S63): the mode the toolbar's
    /// Mode box shows, which is the UIState's, and which the Run starts in. The Run's own copy
    /// (the engine's mode, the stopped mode) is not read: it kept the old value after a
    /// profile load or a deleted mode.
    pub fn window_mode(&self) -> String {
        self.ui_state.borrow().current_mode().to_owned()
    }

    /// `_wanted_active`: what the last Run or Stop asked for.
    pub fn wanted_active(&self) -> bool {
        self.wanted_active.get()
    }

    /// A test sets the Run state it starts from.
    pub fn set_starting(&self, value: bool) {
        self.starting.set(value);
    }

    /// A test sets what auto-load already said.
    pub fn set_autoload(&self, held: Option<String>, missing: Vec<String>) {
        *self.autoload_held.borrow_mut() = held;
        *self.autoload_missing.borrow_mut() = missing.into_iter().collect();
    }

    pub fn set_wanted_active(&self, value: bool) {
        self.wanted_active.set(value);
    }

    /// `takeRecoveryOffer()`: the offer, once.
    pub fn take_recovery_offer(&self) -> Option<Value> {
        self.recovery_offer.borrow_mut().take()
    }

    /// `_recovery_offer`: the recovery copy waiting to be offered.
    pub fn recovery_offer(&self) -> Option<Value> {
        self.recovery_offer.borrow().clone()
    }

    pub fn autoload_held(&self) -> Option<String> {
        self.autoload_held.borrow().clone()
    }

    pub fn autoload_missing(&self) -> Vec<String> {
        self.autoload_missing.borrow().iter().cloned().collect()
    }

    /// `_load_problem`: why the last profile load failed (set by the profile loading).
    pub fn load_problem(&self) -> String {
        self.load_problem.borrow().clone()
    }

    pub fn set_load_problem(&self, text: &str) {
        *self.load_problem.borrow_mut() = text.to_owned();
    }

    pub fn save_failure(&self) -> String {
        self.save_failure.borrow().clone()
    }

    /// `saveProfile` starts with both cleared; its failure texts are set through these.
    #[cfg(test)]
    pub fn set_save_texts(&self, problem: &str, failure: &str) {
        *self.save_problem.borrow_mut() = problem.to_owned();
        *self.save_failure.borrow_mut() = failure.to_owned();
    }

    /// `setCommandBridge(list_fn, run_fn)`: whether each function was handed over.
    pub fn set_command_bridge(&self, list_set: bool, run_set: bool) {
        self.command_list_set.set(list_set);
        self.command_run_set.set(run_set);
    }

    /// `setActionBridge(list_fn, run_fn)`: whether each function was handed over (13 S118).
    pub fn set_action_bridge(&self, list_set: bool, run_set: bool) {
        self.action_list_set.set(list_set);
        self.action_run_set.set(run_set);
    }

    /// `setOpenIdBridge(list_fn, run_fn)`: whether each function was handed over (13 S143).
    pub fn set_open_id_bridge(&self, list_set: bool, run_set: bool) {
        self.open_id_list_set.set(list_set);
        self.open_id_run_set.set(run_set);
    }

    /// Hands the UIState's signals to the host in order, as the Backend's own methods
    /// send them.
    pub fn flush_ui(&self, host: &mut dyn BackendHost) {
        let emits = self.ui_state.borrow_mut().take_emits();
        for emit in emits {
            let name = match emit {
                UiEmit::DeviceChanged => "ui:deviceChanged",
                UiEmit::InputChanged => "ui:inputChanged",
                UiEmit::ModeChanged => "ui:modeChanged",
                UiEmit::TabChanged => "ui:tabChanged",
                UiEmit::RoomChanged => "ui:roomChanged",
            };
            host.emit(name, &[]);
            if emit == UiEmit::ModeChanged {
                super::super::ui_state::tell_mode_followers();
            }
        }
    }
}
