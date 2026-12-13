// SPDX-License-Identifier: GPL-3.0-only

//! What the out-of-step watch reads from the program (`gremlin/trace_watch.py`, 01 S150,
//! 06 S87): the connected devices, the driver's axes with the input module's calibration,
//! the vJoy output's read-back and the Trace tab's control names. Reading only; layer rule:
//! the driver through its source, vJoy through the output module.

use std::sync::Arc;

use gremlin_core::event::{InputType, InputValue};
use gremlin_core::modules::{default_calibration, InputModules, OutputModule};
use gremlin_core::trace::{DeviceKey, Kind};
use gremlin_core::trace_watch::{WatchDevice, WatchEnv};
use gremlin_drivers::fakes::vjoy_guid;
use gremlin_drivers::source::JoystickSource;

use crate::module_sources::ModuleSources;
use crate::test_mode::guid_text;

/// The program's [`WatchEnv`].
pub struct AppWatchEnv {
    pub source: Arc<dyn JoystickSource>,
    pub sources: ModuleSources,
    pub modules: InputModules,
    pub output: OutputModule,
}

impl WatchEnv for AppWatchEnv {
    fn device(&self, device: DeviceKey) -> Option<WatchDevice> {
        let summary = self.sources.summary_of(device)?;
        let count = usize::try_from(summary.axis_count).unwrap_or(0);
        // `_axis_indices`: the axis map's indices above 0.
        let axes = summary
            .axis_map
            .iter()
            .take(count)
            .map(|map| map.axis_index)
            .filter(|&index| index > 0)
            .collect();
        Some(WatchDevice {
            name: crate::test_mode::device_name(&summary),
            axes,
        })
    }

    fn polled_axis(&self, device: DeviceKey, axis: u32) -> Option<f64> {
        let summary = self.sources.summary_of(device)?;
        let raw = self.source.axis_raw(&summary.device_guid, axis)?;
        Some(
            self.modules
                .calibrated(&guid_text(&summary.device_guid), axis, i64::from(raw)),
        )
    }

    fn vjoy_read_back(&self, vjoy_id: u32, axis_id: u32) -> Option<f64> {
        let guid = vjoy_guid(vjoy_id);
        let listed = self
            .sources
            .summary_of(gremlin_core::trace::parse_uuid(&guid_text(&guid))?)
            .is_some();
        if listed {
            // The vJoy as Windows sees it (its joystick in the driver's list).
            let raw = self.source.axis_raw(&guid, axis_id)?;
            return Some(default_calibration(i64::from(raw)));
        }
        match self
            .output
            .vjoy_value(vjoy_id, InputType::JoystickAxis, axis_id)
        {
            InputValue::Axis(v) => Some(v),
            _ => None,
        }
    }

    fn control_label(&self, device: DeviceKey, kind: Kind, index: u32) -> String {
        self.sources.control_label(device, kind, index)
    }
}
