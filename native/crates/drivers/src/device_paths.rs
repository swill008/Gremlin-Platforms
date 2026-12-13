// SPDX-License-Identifier: GPL-3.0-only

//! Which Windows device a DirectInput device is: its HID instance path (Python
//! `gremlin/device_paths.py`).
//!
//! Twins (identical sticks) share a name, VID and PID, and DirectInput hands out instance
//! GUIDs per process, so the HID instance path is the one identity the program, the Input
//! Tester and HidHide's hidden list agree on. The pure parts are here ([`instance_id`],
//! [`guid_of`], the call's gate and lock in [`hid_instance`]); the DirectInput call itself
//! is [`crate::tester_probe::directinput_instance_path`], handed in as the reader. Reading
//! only; nothing here fails: "" means "could not be read".
//!
//! Golden: `test/golden_files/device_paths_expected.json` (`make_device_paths_expected.py`).

use std::sync::Mutex;

use gremlin_core::trace::DeviceKey;

use crate::abi::Guid;

/// One DirectInput call at a time (Python's `_lock`).
static READ_LOCK: Mutex<()> = Mutex::new(());

/// HID instance path from a device interface path:
/// `\\?\hid#vid_045e&pid_02ff&ig_00#8&325ecaab&0&0000#{...}` becomes
/// `HID\VID_045E&PID_02FF&IG_00\8&325ECAAB&0&0000`. Upper case, as compared everywhere; ""
/// when it isn't one (Python `instance_id`).
pub fn instance_id(interface_path: &str) -> String {
    let mut text = interface_path.trim();
    if text.starts_with("\\\\?\\") || text.starts_with("\\\\.\\") {
        text = &text[4..];
    }
    let parts: Vec<&str> = text.split('#').collect();
    if parts.len() < 3 || parts[0].is_empty() || parts[1].is_empty() || parts[2].is_empty() {
        return String::new();
    }
    parts[..3].join("\\").to_uppercase()
}

/// The GUID whose 128 bits, most significant first, are `value` (a `uuid.UUID`'s int).
pub fn guid_of(value: u128) -> Guid {
    let bytes = value.to_be_bytes();
    let mut data4 = [0u8; 8];
    data4.copy_from_slice(&bytes[8..]);
    Guid {
        data1: u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        data2: u16::from_be_bytes([bytes[4], bytes[5]]),
        data3: u16::from_be_bytes([bytes[6], bytes[7]]),
        data4,
    }
}

/// The HID instance path of this DirectInput device (upper case), or "" (Python
/// `hid_instance`; the device is its GUID as a number, as the program keeps it). `reader` is
/// the DirectInput call; it is `None` when the device list comes from a fake reader (tests),
/// where the GUIDs are made up and DirectInput is never asked. Asked every time, never
/// remembered: after a plug or unplug DirectInput may hand the same GUID to the other twin.
/// Text that is not a GUID gives "" in Python; the program passes only parsed keys.
pub fn hid_instance(device: DeviceKey, reader: Option<&dyn Fn(Guid) -> String>) -> String {
    let Some(read) = reader else {
        return String::new();
    };
    let _one_at_a_time = READ_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    read(guid_of(device))
}

#[cfg(test)]
mod tests;
