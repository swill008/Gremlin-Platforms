// SPDX-License-Identifier: GPL-3.0-only

//! Driver state reads for the doctor (01 S237): each driver's Windows service state, its
//! device's problem code and whether Windows waits for a restart.
//!
//! Read only, through the Service Control Manager, the PnP manager and the registry. This
//! never opens a device handle and never touches vJoy's control device (a raw open
//! blue-screens this PC, vJoy issue #12): the devices are found by their service name
//! (`CM_Get_Device_ID_List` with the service filter) and only their status is asked.
//! The reads go through [`StateSeams`], so tests pass fakes; [`WindowsSeams`] is the real one
//! and answers nothing under any cargo test or while real mode is off.

use gremlin_core::real_mode;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_Status, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW, CM_Locate_DevNodeW,
    CM_DEVNODE_STATUS_FLAGS, CM_GETIDLIST_FILTER_SERVICE, CM_LOCATE_DEVNODE_NORMAL, CM_PROB,
};
use windows::Win32::Foundation::ERROR_SERVICE_DOES_NOT_EXIST;
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START_PENDING, SERVICE_STATUS_PROCESS, SERVICE_STOPPED, SERVICE_STOP_PENDING,
};

#[cfg(test)]
mod tests;

/// Windows' "this device has a problem" status bit (DN_HAS_PROBLEM).
const DN_HAS_PROBLEM: u32 = 0x0000_0400;

const CBS_PARENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing";
const CBS_KEY: &str = "RebootPending";
const WU_PARENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update";
const WU_KEY: &str = "RebootRequired";
const SESSION_MANAGER: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";
const PENDING_RENAMES: &str = "PendingFileRenameOperations";

/// The Windows service name of the driver with this key (`gremlin_helper::drivers::DRIVERS`
/// keys); `None` for a key this module does not know.
pub fn service_of(key: &str) -> Option<&'static str> {
    match key {
        "vjoy" => Some("vjoy"),
        "vigembus" => Some("ViGEmBus"),
        "hidhide" => Some("HidHide"),
        _ => None,
    }
}

/// What one driver's Windows state gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriverState {
    /// `running`, `stopped`, `starting`, `stopping`; `None` when it has no service or could
    /// not be read.
    pub service: Option<String>,
    /// The device's problem code (0 for none); `None` when no device was found or it could
    /// not be read.
    pub problem_code: Option<u32>,
}

/// The reads, as one seam so tests pass fakes.
pub trait StateSeams {
    /// The service's state text; `None` when the service does not exist or can't be read.
    fn service_state(&self, service: &str) -> Option<String>;
    /// The problem code of each device node that uses the service (0 for none); empty when
    /// there is none or it can't be read.
    fn problem_codes(&self, service: &str) -> Vec<u32>;
    /// Whether the key `name` exists under HKLM\`parent`.
    fn key_exists(&self, parent: &str, name: &str) -> Option<bool>;
    /// The value `name` under HKLM\`path`, `None` when missing.
    fn value(&self, path: &str, name: &str) -> Option<String>;
}

/// The first problem code among the device nodes; 0 when all are fine; `None` with no node.
pub fn pick_problem(codes: &[u32]) -> Option<u32> {
    if codes.is_empty() {
        return None;
    }
    Some(codes.iter().copied().find(|c| *c != 0).unwrap_or(0))
}

/// One driver's state, by its key.
pub fn read_driver(seams: &dyn StateSeams, key: &str) -> DriverState {
    let Some(service) = service_of(key) else {
        return DriverState::default();
    };
    DriverState {
        service: seams.service_state(service),
        problem_code: pick_problem(&seams.problem_codes(service)),
    }
}

/// Whether Windows waits for a restart: the Component Based Servicing `RebootPending` key,
/// the Windows Update `RebootRequired` key, or `PendingFileRenameOperations`. `Some(true)` as
/// soon as one says yes; `None` when none could be read.
pub fn restart_pending(seams: &dyn StateSeams) -> Option<bool> {
    let keys = [
        seams.key_exists(CBS_PARENT, CBS_KEY),
        seams.key_exists(WU_PARENT, WU_KEY),
    ];
    let renames = seams
        .value(SESSION_MANAGER, PENDING_RENAMES)
        .map(|text| !matches!(text.trim(), "" | "[]"));
    let answers = [keys[0], keys[1], renames];
    if answers.iter().flatten().any(|yes| *yes) {
        return Some(true);
    }
    answers.iter().flatten().next().map(|_| false)
}

/// The real reads.
pub struct WindowsSeams;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Closes the Service Control Manager or service handle when dropped.
struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this value and closed once.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn state_text(state: u32) -> String {
    match state {
        s if s == SERVICE_RUNNING.0 => "running",
        s if s == SERVICE_STOPPED.0 => "stopped",
        s if s == SERVICE_START_PENDING.0 => "starting",
        s if s == SERVICE_STOP_PENDING.0 => "stopping",
        _ => "paused",
    }
    .to_owned()
}

fn read_service_state(service: &str) -> Option<String> {
    // SAFETY: null machine and database names mean this PC's active database.
    let manager = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
        .ok()
        .map(Handle)?;
    let name = wide(service);
    // SAFETY: `name` is a NUL-ended wide string; the manager handle is open.
    let opened = unsafe { OpenServiceW(manager.0, PCWSTR(name.as_ptr()), SERVICE_QUERY_STATUS) };
    let handle = match opened {
        Ok(h) => Handle(h),
        Err(e) => {
            if e.code() != ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() {
                log::debug!("driver service {service}: open failed: {e}");
            }
            return None;
        }
    };
    let mut buf = [0u8; std::mem::size_of::<SERVICE_STATUS_PROCESS>()];
    let mut needed = 0u32;
    // SAFETY: `buf` is the size of the structure asked for; `needed` is a valid out pointer.
    unsafe {
        QueryServiceStatusEx(
            handle.0,
            SC_STATUS_PROCESS_INFO,
            Some(&mut buf),
            &mut needed,
        )
    }
    .ok()?;
    // SAFETY: the call filled `buf` with a SERVICE_STATUS_PROCESS; read without alignment.
    let status = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<SERVICE_STATUS_PROCESS>()) };
    Some(state_text(status.dwCurrentState.0))
}

fn read_problem_codes(service: &str) -> Vec<u32> {
    let filter = wide(service);
    let mut len = 0u32;
    // SAFETY: `filter` is a NUL-ended wide string; `len` is a valid out pointer.
    let rc = unsafe {
        CM_Get_Device_ID_List_SizeW(
            &mut len,
            PCWSTR(filter.as_ptr()),
            CM_GETIDLIST_FILTER_SERVICE,
        )
    };
    if rc.0 != 0 || len == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: the call takes the buffer's length from the slice.
    let rc = unsafe {
        CM_Get_Device_ID_ListW(
            PCWSTR(filter.as_ptr()),
            &mut buf,
            CM_GETIDLIST_FILTER_SERVICE,
        )
    };
    if rc.0 != 0 {
        return Vec::new();
    }
    buf.split(|unit| *unit == 0)
        .filter(|id| !id.is_empty())
        .filter_map(|id| {
            let mut wid = id.to_vec();
            wid.push(0);
            let mut node = 0u32;
            // SAFETY: `wid` is a NUL-ended wide string; `node` is a valid out pointer.
            let rc = unsafe {
                CM_Locate_DevNodeW(&mut node, PCWSTR(wid.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
            };
            if rc.0 != 0 {
                return None;
            }
            let mut status = CM_DEVNODE_STATUS_FLAGS(0);
            let mut problem = CM_PROB(0);
            // SAFETY: both are valid out pointers; `node` came from CM_Locate_DevNodeW.
            let rc = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) };
            if rc.0 != 0 {
                return None;
            }
            Some(if status.0 & DN_HAS_PROBLEM != 0 {
                problem.0
            } else {
                0
            })
        })
        .collect()
}

/// Real reads are off under test and while real mode is off.
fn refused() -> bool {
    cfg!(test) || real_mode::refused()
}

impl StateSeams for WindowsSeams {
    fn service_state(&self, service: &str) -> Option<String> {
        if refused() {
            return None;
        }
        read_service_state(service)
    }

    fn problem_codes(&self, service: &str) -> Vec<u32> {
        if refused() {
            return Vec::new();
        }
        read_problem_codes(service)
    }

    fn key_exists(&self, parent: &str, name: &str) -> Option<bool> {
        if refused() {
            return None;
        }
        Some(crate::registry::subkeys(parent).iter().any(|k| k == name))
    }

    fn value(&self, path: &str, name: &str) -> Option<String> {
        if refused() {
            return None;
        }
        crate::registry::value(path, name)
    }
}
