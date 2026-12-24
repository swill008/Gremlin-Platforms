// SPDX-License-Identifier: GPL-3.0-only

//! BACKEND-WIRING group 4 (WIRE-4): the program's side of the Reset Devices, Drivers,
//! HidHide and Update windows. Each window's backend lives in `gremlin_ui::backends`; this
//! module builds it over the Rust owners (the HidHide driver client, `os_win`, the helper
//! crate's driver facts, the settings, the data folders, the trace and the system log) and, in
//! test mode, over fakes that never touch a device, a driver, HidHide, the registry, a
//! program's start or the network.
//!
//! [`ToolBackends::build`] makes the four; [`ToolBackends::install`] hands them to their
//! windows. [`devices_changed`] is what the program's device watch calls when a stick comes or
//! goes (the Reset Devices and HidHide windows list again).

#![cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the program (feature qt)")
)]

mod drivers_tool;
mod hidhide_tool;
pub(crate) mod placement;
mod reset;
mod update_tool;
pub(crate) use reset::NoProcesses;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_ui::backends::drivers::RustDriversBackend;
use gremlin_ui::backends::hidhide::RustHidHideBackend;
use gremlin_ui::backends::reset_devices::RustResetBackend;
use gremlin_ui::update::UpdateBackend;

use crate::profile_host::ProfileHost;
use crate::runtime::devices::DeviceInfo;

/// What the four backends are built from.
pub(crate) struct ToolEnv {
    /// Test mode: every part that could touch the machine is a fake.
    pub test_mode: bool,
    pub config: Arc<Config>,
    pub clock: Arc<dyn Clock>,
    pub folders: Arc<DataFolders>,
    /// The joystick list now (`joystick_devices()`).
    pub joysticks: Arc<dyn Fn() -> Vec<DeviceInfo> + Send + Sync>,
    /// The running version (`util.get_code_version()`).
    pub version: String,
    /// The folder of the program's exe.
    pub exe_dir: PathBuf,
    /// The program's one HidHide driver, watch and Input Tester link.
    pub tester: crate::tester_wiring::TesterWiring,
    /// The Device Mapping Editor's host: the HidHide rows' module pictures (`None` while the
    /// program has none).
    pub hardware: Option<Arc<gremlin_ui::backends::hardware_host::RustHardwareHost>>,
}

/// What Reset Devices reads from the open profile.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct OpenDevices {
    /// (device id, has at least one binding), one per input, in the profile's order.
    pub inputs: Vec<(String, bool)>,
    /// (device id, name) of the profile's device list.
    pub names: Vec<(String, String)>,
}

/// The open profile as Reset Devices asks of it (the current profile).
pub(crate) trait OpenProfile: Send + Sync {
    fn open_devices(&self) -> OpenDevices;
}

impl OpenProfile for ProfileHost {
    fn open_devices(&self) -> OpenDevices {
        self.with_open(|model| {
            let document = model.document();
            OpenDevices {
                inputs: document
                    .inputs
                    .iter()
                    .map(|i| (i.device_id.clone(), !i.bindings.is_empty()))
                    .collect(),
                names: document
                    .devices
                    .iter()
                    .map(|d| (d.device_id.clone(), d.device_name.clone()))
                    .collect(),
            }
        })
    }
}

/// The four backends.
pub(crate) struct ToolBackends {
    pub reset: Arc<RustResetBackend>,
    pub drivers: Arc<RustDriversBackend>,
    pub hidhide: Arc<RustHidHideBackend>,
    pub update: Arc<dyn UpdateBackend>,
}

impl ToolBackends {
    /// Builds them; `profile` is the open profile (`None` while the program has none, which
    /// Reset Devices reads as no profile devices). `Err` is the settings file refusing the
    /// Update window's two settings.
    pub(crate) fn build(
        env: &ToolEnv,
        profile: Option<Arc<dyn OpenProfile>>,
    ) -> gremlin_core::Result<Self> {
        Ok(Self {
            reset: reset::build(env, profile),
            drivers: drivers_tool::build(env, (!env.test_mode).then(|| env.exe_dir.clone())),
            hidhide: hidhide_tool::build(env),
            update: update_tool::build(env)?,
        })
    }

    /// Hands each backend to its window. With the program's ViGEmBus answer (`xbox`), each
    /// time Drivers reads the drivers it also reads that check again (05, fix 2).
    #[cfg(feature = "qt")]
    pub(crate) fn install(&self, xbox: Option<Arc<crate::xbox_wiring::XboxBusState>>) {
        use gremlin_ui::backends;
        backends::reset_devices::install(&self.reset);
        match xbox {
            Some(state) => gremlin_ui::drivers_window::set_backend(Arc::new(
                crate::xbox_wiring::FollowDrivers::new(self.drivers.clone(), state),
            )),
            None => backends::drivers::install(&self.drivers),
        }
        backends::hidhide::install(&self.hidhide);
        gremlin_ui::update::set_backend(Arc::clone(&self.update));
    }
}

/// A stick came or went (`device_change_event`, any thread): the Reset Devices and HidHide
/// windows and every open Trace tab list the devices again (01 S146 (3)).
#[cfg(feature = "qt")]
pub(crate) fn devices_changed() {
    gremlin_ui::reset_devices_model::devices_changed();
    gremlin_ui::hidhide_model::devices_changed();
    gremlin_ui::trace_model::devices_changed();
}
