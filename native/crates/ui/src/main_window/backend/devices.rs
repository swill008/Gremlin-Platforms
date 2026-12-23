// SPDX-License-Identifier: GPL-3.0-only

//! Devices and modes.

use super::*;

impl BackendRules {
    /// `_device_change`: what a device change does to a running profile
    /// (D-12-SWITCH-OFF-NO-RELOAD).
    pub fn device_change(&self, host: &mut dyn BackendHost, what: &str) -> Result<(), MainError> {
        if host.devices_switching() {
            host.trace_screen_saver(
                "device change: profile kept running (devices being \
                 switched by Screen Saver Mode)",
            );
            return Ok(());
        }
        let behavior = host.config_value("global.general.device-change-behavior");
        match behavior.as_str() {
            Some("Disable") => {
                // Only a Run that is stopped by it says so, naming the device (06 S42).
                let stops = self.wanted_active.get();
                self.activate_gremlin(host, false)?;
                if stops && !what.is_empty() {
                    host.emit(
                        "notify",
                        &[
                            "Profile Stopped".to_owned(),
                            format!("Profile stopped: {what}"),
                        ],
                    );
                }
            }
            Some("Ignore") => {}
            Some("Reload") if self.wanted_active.get() => {
                self.activate_gremlin(host, false)?;
                self.activate_gremlin(host, true)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// The QML debug server was started in this running copy (13 S157): `qmlDebugOn` is read
    /// again by the footer line and the Debug menu's tick (01 S241).
    pub fn qml_debug_changed(&self, host: &mut dyn BackendHost) {
        host.assert_main("Backend.qml_debug_changed");
        host.emit("propertyChanged", &[]);
    }

    /// `_on_mode_changed(name)`; `None` means no mode name.
    pub fn on_mode_changed(&self, host: &mut dyn BackendHost, name: Option<&str>) {
        host.assert_main("Backend._on_mode_changed");
        self.ui_state
            .borrow_mut()
            .set_current_mode(name.unwrap_or(""));
        self.flush_ui(host);
        host.emit("propertyChanged", &[]);
    }

    /// `profile._follow_editor(old, new)`: the mode shown in the main window follows a renamed
    /// or deleted mode (the new name; for a delete, the profile's first mode). Nothing when
    /// it shows another mode or there is no new name.
    pub fn follow_editor(&self, host: &mut dyn BackendHost, old_name: &str, new_name: &str) {
        let follows = self.ui_state.borrow().current_mode() == old_name && !new_name.is_empty();
        if follows {
            self.ui_state.borrow_mut().set_current_mode(new_name);
            self.flush_ui(host);
        }
    }

    /// `selectMode(mode_name)`: the toolbar's mode pick.
    pub fn select_mode(
        &self,
        host: &mut dyn BackendHost,
        mode_name: Option<&str>,
    ) -> Result<(), MainError> {
        host.assert_main("Backend.selectMode");
        let name = mode_name.unwrap_or("");
        if !host.mode_names().iter().any(|n| n == name) {
            return Ok(());
        }
        self.ui_state.borrow_mut().set_current_mode(name);
        self.flush_ui(host);
        // The stack changes on the input thread; mode_changed comes back. The command may
        // run here; what it raises is not caught.
        Self::to_input(host, &InputCommand::SwitchMode(name.to_owned())).map(|_| ())
    }
}
