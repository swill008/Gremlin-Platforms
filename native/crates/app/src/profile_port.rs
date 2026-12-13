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
//! `EventListener.instance.gremlin_active` and the `ModeManager` calls of a mode rename
//! (stopped only: mode edits are refused while a Run goes, 04 S49; they reach
//! [`ModeManager`]'s stored last mode and the window's mode follow).

use std::sync::{Arc, Weak};

use gremlin_core::config::Config;
use gremlin_core::modules::Kind;
use gremlin_core::notices::Notice;
use gremlin_core::profile_model::ProfileModel;
use gremlin_ui::profile_qml::ProfilePort;

use crate::mode_manager::ModeManager;
use crate::profile_host::ProfileHost;
use crate::test_mode::Engine;

/// The profile port over the program's owners.
pub(crate) struct AppProfileQmlPort {
    host: Arc<ProfileHost>,
    config: Arc<Config>,
    engine: Weak<Engine>,
    modes: Arc<ModeManager>,
}

impl AppProfileQmlPort {
    pub(crate) fn new(
        host: Arc<ProfileHost>,
        config: Arc<Config>,
        engine: &Arc<Engine>,
        modes: Arc<ModeManager>,
    ) -> Self {
        Self {
            host,
            config,
            engine: Arc::downgrade(engine),
            modes,
        }
    }

    /// The open profile's file, as the stored last modes name it.
    fn open_path(&self) -> String {
        self.host
            .profile_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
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

    /// A mode was renamed (only while stopped, 04 S49): the stored last mode follows (S44).
    fn rename_running_mode(&self, old: &str, new: &str) {
        self.modes.rename_stored(&self.open_path(), old, new);
    }

    /// A mode was deleted (only while stopped): the stored last mode is dropped (S46).
    fn drop_running_mode(&self, name: &str) {
        self.modes.drop_stored(&self.open_path(), name);
    }

    fn follow_editor(&self, old: &str, new: &str) {
        self.modes.follow_editor(old, new);
    }
}

#[cfg(test)]
mod tests;
