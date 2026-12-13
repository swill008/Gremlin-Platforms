// SPDX-License-Identifier: GPL-3.0-only

//! What the Sensitivity window reads of the engine's input cache (J3 PACK-SENS piece F):
//! `input_cache.Joystick.devices[...].axis(id)` with its `seen` flag, behind the input
//! module's claim.

use gremlin_core::wiring::{ControlId, InputState};

use super::*;

#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Sensitivity window (feature qt)")
)]
impl Engine {
    /// An axis's last cached value (`_SensitivityBackend.c_cached_live`): `Some` only when its
    /// input module claims it and it has had a value since the program started (`Axis.seen`).
    pub(crate) fn cached_axis(&self, device_guid: &str, axis: u32) -> Option<f64> {
        let id = InputId::Index(axis);
        if !self
            .modules
            .allows(device_guid, InputType::JoystickAxis, &id)
            || !self.modules.axis_seen(device_guid, axis)
        {
            return None;
        }
        Some(self.table.axis_value(device_guid, &ControlId::Index(axis)))
    }

    /// `inputs.button_pressed(guid, id)`, or `button_switched_on` when `switched` (the
    /// Precision button's state; the input module's claim applies).
    pub(crate) fn stick_button_state(&self, device_guid: &str, id: u32, switched: bool) -> bool {
        let inputs = self.app_inputs();
        let id = ControlId::Index(id);
        if switched {
            inputs.button_switched_on(device_guid, &id)
        } else {
            inputs.button_pressed(device_guid, &id)
        }
    }

    /// `inputs.key_pressed(key)`, or `key_switched_on` when `switched`.
    pub(crate) fn key_state(&self, scan_code: u32, extended: bool, switched: bool) -> bool {
        let inputs = self.app_inputs();
        if switched {
            inputs.key_switched_on(scan_code, extended)
        } else {
            inputs.key_pressed(scan_code, extended)
        }
    }
}
