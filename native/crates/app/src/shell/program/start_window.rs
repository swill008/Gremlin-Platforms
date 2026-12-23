// SPDX-License-Identifier: GPL-3.0-only

//! The main window's `Backend` for the command line: the start calls
//! of `--profile`, `--enable` and the rest go through the Backend's own rules by name. And where
//! a test copy on a named screen places its windows (13 S136) and the main window's one show at
//! the start (01 S79, S194).

use std::sync::Arc;

use super::AppProgram;
use crate::shell::start_steps::{CallFailed, MainWindowShow, StartWindow};
use crate::test_mode::test_home;
use gremlin_ui::window_plumbing::tools::place::PlaceSeam;

/// The main window's `Backend` for the command line: the calls go through the Backend's own
/// rules by name, on the main thread.
pub(super) struct MainBackend {
    /// The `Backend` object's address.
    pub(super) backend: usize,
}

impl MainBackend {
    /// The call's answer; an error is the failure the call raised.
    fn call(&self, name: &str, args: serde_json::Value) -> Result<(), CallFailed> {
        let answer = gremlin_ui::backend_model::call_address(self.backend, name, &args);
        match answer.get("error") {
            None => Ok(()),
            Some(error) => {
                let text = |key: &str| {
                    error
                        .get(key)
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                Err(CallFailed {
                    call: name.to_owned(),
                    what: text("what"),
                    message: text("message"),
                })
            }
        }
    }
}

impl StartWindow for MainBackend {
    fn load_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.call("load_profile", serde_json::json!([path]))
    }

    fn open_last_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.call("open_last_profile", serde_json::json!([path]))
    }

    fn activate_gremlin(&mut self, activate: bool) -> Result<(), CallFailed> {
        self.call("activate_gremlin", serde_json::json!([activate]))
    }
}

/// The main window (its address, not 0), hidden and placed by `Main.qml`, as the start shows it.
pub(super) struct MainShow(pub(super) usize);

impl MainWindowShow for MainShow {
    fn show_placed(&mut self) {
        gremlin_ui::window_placement_model::show_placed_window_at(self.0);
    }

    fn show_minimized(&mut self) {
        gremlin_ui::window_placement_model::show_minimized_window_at(self.0);
    }
}

impl AppProgram {
    /// `--test-screen <name>` (13 S136): in test mode every window is placed by that screen
    /// alone, before `Main.qml` loads. Nothing in normal use; a name no screen has is said once
    /// and the saved places stay.
    pub(super) fn place_on_test_screen(&self) {
        let Some(name) = self.flags.test_screen.as_deref() else {
            return;
        };
        let screens = gremlin_ui::window_plumbing::tools::qt::QtPlace.screens();
        match test_home::test_screen_place(self.test_mode(), Some(name), &screens) {
            Some(place) => {
                ::log::info!(target: "system", "Test mode: windows open on the screen {name}");
                gremlin_ui::window_placement_model::place_by(Arc::new(place));
            }
            None if self.test_mode() => ::log::warn!(
                target: "system",
                "Test mode: no screen is called {name}; windows open at their saved places"
            ),
            None => {}
        }
    }
}
