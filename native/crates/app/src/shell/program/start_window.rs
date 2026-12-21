// SPDX-License-Identifier: GPL-3.0-only

//! The main window's `Backend` for the command line (Python `self.backend`): the start calls
//! of `--profile`, `--enable` and the rest go through the Backend's own rules by name.

use crate::shell::start_steps::{CallFailed, StartWindow};

/// The main window's `Backend` for the command line: the calls go through the Backend's own
/// rules by name, on the main thread (Python `self.backend`).
pub(super) struct MainBackend {
    /// The `Backend` object's address.
    pub(super) backend: usize,
    /// The main window's address (0 when there is none).
    pub(super) window: usize,
}

impl MainBackend {
    /// The call's answer; an error is Python's raised exception (`Backend._call`).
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
                    class: text("class"),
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

    fn minimize(&mut self) -> Result<(), CallFailed> {
        if self.window != 0 {
            gremlin_ui::window_placement_model::minimize_window_at(self.window);
        }
        Ok(())
    }
}
