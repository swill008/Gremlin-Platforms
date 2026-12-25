// SPDX-License-Identifier: GPL-3.0-only

//! Rename and Clear Name of a control on the map (LG19, the user 2026-12-25: "it should show the
//! the system name unless its been renamed, then the custom name." / "so this wuld need one
//! owner."). The name is the one the Device Bindings page's Rename sets: held by the one owner
//! ([`ControlNames`]) until File > Save Profile writes it into the device's module file, one
//! step on the profile's Undo list (`Rename <system name>`) which Undo plays back through the
//! Device Bindings place's restore. Every view reads the name from the same owner, so the map,
//! Device Bindings, Keyboard and Configure Module show it at once.

use gremlin_core::profile_model::{normalize_uuid, StepPlace};

use super::setup::{control_label, device_name, held_name, owned_control, parse_control};
use super::FlowEditor;
use crate::backends::hardware_layout::NamedControl;

/// Said when the control is none the owner keeps a name for (a Logical Device or OSC control).
pub const CANT_NAME: &str = "This control can't be renamed.";

impl FlowEditor {
    /// Rename… (LG19): the control `control` ("button 3") of `device` gets the name `text`; a
    /// blank text, or its system name, clears it (Device Bindings' rule). "" when done (no step
    /// when the name is as it was), else the refusal.
    pub fn rename_control(&mut self, device: &str, control: &str, text: &str) -> String {
        let Some((names, control)) = self.owned(device, control) else {
            return self.refuse(CANT_NAME.to_owned());
        };
        let Some((part, restore)) = names.rename(&control, text) else {
            self.refusal.clear();
            return String::new();
        };
        let label = format!("Rename {}", control.system);
        self.read(|m| {
            m.set_page_restore(StepPlace::DeviceBindings, Some(restore));
            m.push_page_step(
                StepPlace::DeviceBindings,
                part.device,
                &label,
                part.modes,
                part.before,
                part.after,
                false,
            );
        });
        self.refusal.clear();
        self.refresh();
        String::new()
    }

    /// Clear Name (LG19): the control is called by its system name again.
    pub fn clear_control_name(&mut self, device: &str, control: &str) -> String {
        self.rename_control(device, control, "")
    }

    /// The control's own name for the Rename editor to start from ("" when it has none).
    pub fn control_name(&self, device: &str, control: &str) -> String {
        self.owned(device, control)
            .map(|(names, c)| names.name(&c))
            .unwrap_or_default()
    }

    /// The owner and the control as it knows it.
    fn owned(
        &self,
        device: &str,
        control: &str,
    ) -> Option<(
        std::sync::Arc<crate::backends::hardware_layout::ControlNames>,
        NamedControl,
    )> {
        let names = self.env.control_names()?;
        let (kind, id) = parse_control(control)?;
        let known = self.known();
        let guid = normalize_uuid(device);
        let held = self
            .read(|m| held_name(m.document(), &guid))
            .unwrap_or_default();
        let shown = device_name(known.facts(), &guid, &held);
        let system = control_label(known.facts(), &guid, kind, id);
        let control = owned_control(&guid, &shown, kind, id, &system)?;
        Some((names, control))
    }
}
