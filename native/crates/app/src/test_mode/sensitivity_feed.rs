// SPDX-License-Identifier: GPL-3.0-only

//! What the Sensitivity window reads of the engine's input cache (J3 PACK-SENS piece F):
//! `input_cache.Joystick.devices[...].axis(id)` with its `seen` flag, behind the input
//! module's claim.

use gremlin_core::wiring::ControlId;

use super::*;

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
}
