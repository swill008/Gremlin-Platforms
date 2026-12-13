// SPDX-License-Identifier: GPL-3.0-only

//! The program's `gremlin_ui::profile_qml::ProfilePort` (WIRE-ACT; permanent): what the
//! `Gremlin.Profile` models and the action editors' backend need of the rest of the program,
//! answered over the program's one open profile ([`ProfileHost`]), the settings and the
//! engine. It is built once ([`AppProfileQmlPort::new`]); the action editors take it through
//! `editor_install::install_program`, and the main window's `Gremlin.Profile` models take the
//! same value through `profile_qml::install` (TMP-83's line "profile_qml::install").
//!
//! Python: `profile_qml.py`'s `shared_state.current_profile`, `signal.<name>.emit`,
//! `binding_summary.editing_locked()`, `profile.options_macro_delay()`, `output.vjoy_axes()`,
//! `EventListener.instance.gremlin_active` and the `ModeManager` calls of a mode rename.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::config::Config;
use gremlin_core::modules::Kind;
use gremlin_core::notices::Notice;
use gremlin_core::profile_model::ProfileModel;
use gremlin_ui::profile_qml::ProfilePort;

use crate::profile_host::ProfileHost;
use crate::test_mode::Engine;

/// The profile port over the program's owners.
pub(crate) struct AppProfileQmlPort {
    host: Arc<ProfileHost>,
    config: Arc<Config>,
    engine: Weak<Engine>,
}

impl AppProfileQmlPort {
    pub(crate) fn new(host: Arc<ProfileHost>, config: Arc<Config>, engine: &Arc<Engine>) -> Self {
        Self {
            host,
            config,
            engine: Arc::downgrade(engine),
        }
    }
}

/// Says once, on the system log, that a piece has no Rust owner yet (the default answer is
/// "nothing to follow").
// TEMP (TMP-661): removed at the Rust mode manager (running stack, stored last mode) and the
// main window's mode follow
fn todo(what: &str) {
    static SAID: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said
        .get_or_insert_with(HashSet::new)
        .insert(what.to_owned())
    {
        ::log::error!(
            target: "system",
            "TODO (TMP-661): {what} is not wired to a Rust owner yet (no mode manager, no main window mode)"
        );
    }
}

impl ProfilePort for AppProfileQmlPort {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        self.host.with_open(|model| f(model));
        true
    }

    fn send(&self, notice: Notice) {
        self.host.send_notice(notice);
    }

    fn editing_locked(&self) -> bool {
        self.host.editing_locked()
    }

    fn options_macro_delay(&self) -> f64 {
        crate::test_mode::macro_delay(&self.config)
    }

    /// `output.vjoy_axes()`: each vJoy the program has, with the axis ids the driver gives it.
    fn vjoy_axes(&self) -> Vec<(i64, Vec<i64>)> {
        let Some(engine) = self.engine.upgrade() else {
            return Vec::new();
        };
        engine
            .output_vjoy_ids()
            .into_iter()
            .map(|id| {
                let axes = engine
                    .vjoy_driver_ids(id, Kind::Axis)
                    .into_iter()
                    .map(i64::from)
                    .collect();
                (i64::from(id), axes)
            })
            .collect()
    }

    fn run_active(&self) -> bool {
        self.engine.upgrade().is_some_and(|e| e.run_active())
    }

    // TEMP (TMP-661): removed at the Rust mode manager (the running stack and the
    // stored last mode of the profile follow a rename; edits are refused while a Run is on, so
    // only the stored last mode is lost until then)
    fn rename_running_mode(&self, _old: &str, _new: &str) {
        todo("the running mode stack's and stored last mode's rename");
    }

    // TEMP (TMP-661): removed at the Rust mode manager
    fn drop_running_mode(&self, _name: &str) {
        todo("the running mode stack's and stored last mode's drop of a deleted mode");
    }

    // TEMP (TMP-661): removed at the main window's mode follow (MAIN-HOSTS)
    fn follow_editor(&self, _old: &str, _new: &str) {
        todo("the main window's mode follow of a renamed or deleted mode");
    }
}

#[cfg(test)]
mod tests;
