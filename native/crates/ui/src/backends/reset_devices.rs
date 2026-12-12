// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the Reset Devices window (02, D-02-RESET-DEVICES): [`RustResetBackend`] is
//! [`ResetBackend`] over the J1-G owners, as `gremlin.ui.rust_install._ResetDevicesBackend`
//! was over `gremlin.device_reset` and `gremlin.device_reset_log`.
//!
//! The rules are `gremlin_os_win::device_reset` (the listing, the elevated restart with its
//! bounded waits, the results text and the log of a reset) and `process_paths` (the running
//! games); this file does what the Python class did on top of them: the argument and result
//! shapes, the profile's device names for the listing, the log line a failed listing leaves.
//! What stays behind a port: the raw HID rows (the HidHide driver client walk,
//! [`HidRows`]), the open profile's device names ([`ProfileDevices`]), the restart
//! ([`Runner`]), the presence check, the clock, the process list and the log, trace and
//! expected.json writes ([`ReportEnv`]). The real restart refuses under any test run
//! (`RunError::Blocked`), and no test here touches a device.
//!
//! Python's `device_change_event` that makes the open windows list again is
//! `reset_devices_model::devices_changed()`; the app calls it from its device watch (J3).

use std::collections::HashMap;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_os_win::device_reset::report::{self, LoggedResult, ReportEnv};
use gremlin_os_win::device_reset::{
    self, Env, ResetDevice, ResetResult, Row, RunError, Runner, Target,
};
use gremlin_os_win::process_paths::ProcessSource;

use crate::reset_devices::{Device, Entry, ResetBackend};

/// The raw rows of the plugged-in game controllers, one per HID collection with its USB
/// parent (`device_reset._real_enumerate`: the HidHide driver's `list_hid_devices(True)`
/// through `drivers::hidhide_setup::reset_rows`). `Err` is the walk's failure text.
pub trait HidRows: Send + Sync {
    fn rows(&self) -> Result<Vec<Row>, String>;
}

/// The raw rows from the HidHide driver's device walk: the rows of
/// `drivers::hidhide_setup::reset_rows` over the full list (`device_reset._real_enumerate`).
pub struct HidWalkRows {
    pub driver: Arc<dyn gremlin_drivers::hidhide::HidHide>,
    pub system: Arc<dyn gremlin_drivers::hidhide::HidSystem>,
}

impl HidRows for HidWalkRows {
    fn rows(&self) -> Result<Vec<Row>, String> {
        let groups = self.driver.list_hid_devices(true);
        Ok(reset_rows_of(gremlin_drivers::hidhide_setup::reset_rows(
            &groups,
            self.system.as_ref(),
        )))
    }
}

/// The drivers crate's rows as the Reset Devices owner's (the crates share no type).
pub fn reset_rows_of(rows: Vec<gremlin_drivers::hidhide_setup::ResetRow>) -> Vec<Row> {
    rows.into_iter()
        .map(|r| Row {
            hid_id: r.hid_id,
            usb_id: r.usb_id,
            bus_id: r.bus_id,
            bus_desc: r.bus_desc,
            name: r.name,
            windows_name: r.windows_name,
            vid: r.vid,
            pid: r.pid,
        })
        .collect()
}

/// Names of the devices the open profile has actions on (`_profile_device_names`).
pub trait ProfileDevices: Send + Sync {
    fn names(&self) -> Vec<String>;
}

/// Is this device instance plugged in now (`device_reset._present`).
pub type Presence = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// [`ResetBackend`] over the Reset Devices owners and their ports.
pub struct RustResetBackend {
    rows: Arc<dyn HidRows>,
    profile: Arc<dyn ProfileDevices>,
    processes: Arc<dyn ProcessSource + Send + Sync>,
    runner: Arc<dyn Runner + Send + Sync>,
    present: Presence,
    clock: Arc<dyn Clock>,
    log: Arc<dyn ReportEnv + Send + Sync>,
}

impl RustResetBackend {
    pub fn new(
        rows: Arc<dyn HidRows>,
        profile: Arc<dyn ProfileDevices>,
        processes: Arc<dyn ProcessSource + Send + Sync>,
        runner: Arc<dyn Runner + Send + Sync>,
        present: Presence,
        clock: Arc<dyn Clock>,
        log: Arc<dyn ReportEnv + Send + Sync>,
    ) -> Self {
        Self {
            rows,
            profile,
            processes,
            runner,
            present,
            clock,
            log,
        }
    }
}

/// `_device_tuple` and `_reset_device`: the window's device as the owner's.
fn owner_device(d: &Device) -> ResetDevice {
    ResetDevice {
        usb_id: d.usb_id.clone(),
        hid_ids: d.hid_ids.clone(),
        name: d.name.clone(),
        windows_name: d.windows_name.clone(),
        vid: i64::from(d.vid),
        pid: i64::from(d.pid),
        plugged: true,
        hidden: d.hidden,
        in_profile: d.in_profile,
    }
}

fn window_device(d: ResetDevice) -> Device {
    Device {
        usb_id: d.usb_id,
        hid_ids: d.hid_ids,
        name: d.name,
        windows_name: d.windows_name,
        vid: u32::try_from(d.vid).unwrap_or(0),
        pid: u32::try_from(d.pid).unwrap_or(0),
        hidden: d.hidden,
        in_profile: d.in_profile,
    }
}

impl ResetBackend for RustResetBackend {
    fn list_devices(
        &self,
        hidden: &[String],
        names: &HashMap<String, String>,
    ) -> Option<Vec<Device>> {
        let rows = match self.rows.rows() {
            Ok(rows) => rows,
            Err(e) => {
                log::error!("Reset Devices: device list failed: {e}");
                return None;
            }
        };
        let profile = self.profile.names();
        let hidden: Vec<&str> = hidden.iter().map(String::as_str).collect();
        let profile: Vec<&str> = profile.iter().map(String::as_str).collect();
        let found = device_reset::list_devices(&rows, &hidden, &profile, names);
        Some(found.into_iter().map(window_device).collect())
    }

    fn running_games(&self, games: &[String]) -> Option<Vec<String>> {
        let games: Vec<&str> = games.iter().map(String::as_str).collect();
        Some(device_reset::running_listed_games(
            &games,
            self.processes.as_ref(),
        ))
    }

    fn reset(&self, devices: &[Device]) -> Result<Vec<Entry>, String> {
        let chosen: Vec<ResetDevice> = devices.iter().map(owner_device).collect();
        let targets: Vec<Target> = chosen.iter().map(Target::from).collect();
        let present = Arc::clone(&self.present);
        let env = Env {
            clock: self.clock.as_ref(),
            present: &*present,
        };
        let done: Vec<ResetResult> = device_reset::reset(&targets, self.runner.as_ref(), &env)
            .map_err(|e: RunError| e.to_string())?;
        // system.log, Trace HIDHIDE lines and expected.json.
        let logged: Vec<LoggedResult> = done.iter().map(LoggedResult::from).collect();
        report::report(&logged, &chosen, self.log.as_ref());
        Ok(done
            .iter()
            .map(|r| Entry {
                usb_id: r.usb_id.clone(),
                text: r.text(),
                outcome: r.outcome.as_str().to_owned(),
                back_after: r.back_after,
            })
            .collect())
    }

    fn report_back(&self, device: &Device) {
        report::report_back(&owner_device(device), self.log.as_ref());
    }
}

/// The program's wiring: installs `backend` as the Reset Devices window's backend. The
/// app calls `reset_devices_model::devices_changed()` when its device watch sees a plug or
/// unplug.
#[cfg(feature = "qt_base")]
pub fn install(backend: &Arc<RustResetBackend>) {
    crate::reset_devices::set_backend(backend.clone());
}

#[cfg(test)]
mod tests;
