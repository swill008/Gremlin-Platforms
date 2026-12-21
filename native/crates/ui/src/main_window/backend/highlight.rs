// SPDX-License-Identifier: GPL-3.0-only

//! The input highlight decision.

use super::*;

impl BackendRules {
    /// `_highlight_input(event)`: the device page that is open moves its highlight to the
    /// input the stick moved.
    pub fn highlight_input(&self, host: &mut dyn BackendHost, event: &HighlightEvent) {
        host.assert_main("Backend._highlight_input");
        if !py_truthy(&host.config_value("ui.general.input-highlighting"))
            || host.suspend_highlight()
        {
            return;
        }
        if guid_key(&event.device_guid) == guid_key(UUID_OSC) {
            return;
        }
        // Events the program makes (macro steps, refresh axes, Hat as Buttons) are not the
        // hardware moving (GL-244).
        if event.synthetic {
            return;
        }
        if !host.should_process(event) {
            return;
        }
        if self.ui_state.borrow().current_room() == "status" {
            return;
        }
        // Highlighting stays on the device page that is open.
        let same_device = matches!(self.ui_state.borrow().current_input(), CurrentInput::Set(_))
            && self
                .ui_state
                .borrow()
                .current_input_guid()
                .is_some_and(|g| guid_key(g) == guid_key(&event.device_guid));
        if self.ui_state.borrow().current_tab() != "physical" || !same_device {
            return;
        }
        let identifier = InputIdentifier::new(
            Some(&event.device_guid),
            Some(event.event_type),
            Some(event.identifier.clone()),
        );
        if let Ok(index) = identifier.linear_index(host) {
            host.emit("setInputIndex", &[index.to_string()]);
        }
    }
}
