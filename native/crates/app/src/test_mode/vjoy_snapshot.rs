// SPDX-License-Identifier: GPL-3.0-only

//! What the vJoy driver has of a list of devices, asked as one question (the vJoy picker's
//! build): the driver's device list once and each listed device's buttons once.

use std::collections::BTreeMap;

use gremlin_core::output_devices::DriverIds;

use super::*;

impl Engine {
    /// The ids the driver gives each of `vjoy_ids`: 8 axes, the device's buttons and 2 hats
    /// (as [`Engine::vjoy_driver_ids`] answers one kind); a device the driver doesn't list is
    /// missing from the answer. One `ids()` and one button count per listed device.
    pub(crate) fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds> {
        let listed = self.vjoy.ids();
        vjoy_ids
            .iter()
            .filter(|id| listed.contains(id))
            .map(|&id| {
                (
                    id,
                    DriverIds {
                        axes: (1..=AXIS_COUNT).collect(),
                        buttons: (1..=self.vjoy.button_count(id)).collect(),
                        hats: (1..=HATS).collect(),
                    },
                )
            })
            .collect()
    }
}
