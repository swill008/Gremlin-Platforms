// SPDX-License-Identifier: GPL-3.0-only

//! HID reads: a device's product string and its one input report id.

use super::consts::HIDP_STATUS_SUCCESS;
use super::text::{from_wide, handle_of, wide};
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_GetProductString, HidP_GetButtonCaps, HidP_GetCaps, HidP_GetValueCaps, HidP_Input,
    HIDP_BUTTON_CAPS, HIDP_CAPS, HIDP_VALUE_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::UI::Input::{GetRawInputDeviceInfoW, RIDI_PREPARSEDDATA};

/// The product string the device reports, opened with no access rights.
pub(super) fn hid_product(path: &str) -> String {
    let wpath = wide(path);
    // SAFETY: `wpath` is a NUL-ended wide string that lives for the call; no access rights
    // are asked and nothing is written to the device.
    let opened = unsafe {
        CreateFileW(
            PCWSTR(wpath.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    let Ok(handle) = opened else {
        return String::new();
    };
    if handle == INVALID_HANDLE_VALUE {
        return String::new();
    }
    let mut buf = [0u16; 127];
    // SAFETY: `buf` is 127 characters and the call is told its size in bytes.
    let ok = unsafe {
        HidD_GetProductString(
            handle,
            buf.as_mut_ptr().cast::<c_void>(),
            std::mem::size_of_val(&buf) as u32,
        )
    };
    // SAFETY: `handle` came from CreateFileW and is closed once.
    let _ = unsafe { CloseHandle(handle) };
    if ok {
        from_wide(&buf).trim().to_owned()
    } else {
        String::new()
    }
}

/// The one input report id of a raw input HID device, 0 when it has none or several. From
/// raw input's preparsed data: the device is never opened (vJoy gives device N report id N).
pub fn hid_report_id(handle: u64) -> u8 {
    let h = handle_of(handle);
    let mut size = 0u32;
    // SAFETY: a size query with no data pointer; `size` is a valid out pointer.
    let _ = unsafe { GetRawInputDeviceInfoW(Some(h), RIDI_PREPARSEDDATA, None, &mut size) };
    if size == 0 || size > 1 << 20 {
        return 0;
    }
    // u64 elements: the preparsed data wants 8-byte alignment.
    let mut data = vec![0u64; (size as usize).div_ceil(8)];
    // SAFETY: `data` holds at least `size` bytes.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            Some(h),
            RIDI_PREPARSEDDATA,
            Some(data.as_mut_ptr().cast::<c_void>()),
            &mut size,
        )
    };
    if got == 0 || got == u32::MAX {
        return 0;
    }
    let preparsed = PHIDP_PREPARSED_DATA(data.as_mut_ptr() as isize);
    let mut caps = HIDP_CAPS::default();
    // SAFETY: `preparsed` points at the preparsed data just read; `caps` is a valid out struct.
    if unsafe { HidP_GetCaps(preparsed, &mut caps) }.0 != HIDP_STATUS_SUCCESS {
        return 0;
    }
    let mut ids: Vec<u8> = Vec::new();
    if caps.NumberInputButtonCaps > 0 {
        let mut n = caps.NumberInputButtonCaps;
        let mut list = vec![HIDP_BUTTON_CAPS::default(); usize::from(n)];
        // SAFETY: `list` holds `n` entries, which the call is told; `preparsed` as above.
        let rc = unsafe { HidP_GetButtonCaps(HidP_Input, list.as_mut_ptr(), &mut n, preparsed) };
        if rc.0 == HIDP_STATUS_SUCCESS {
            ids.extend(list.iter().take(usize::from(n)).map(|c| c.ReportID));
        }
    }
    if caps.NumberInputValueCaps > 0 {
        let mut n = caps.NumberInputValueCaps;
        let mut list = vec![HIDP_VALUE_CAPS::default(); usize::from(n)];
        // SAFETY: `list` holds `n` entries, which the call is told; `preparsed` as above.
        let rc = unsafe { HidP_GetValueCaps(HidP_Input, list.as_mut_ptr(), &mut n, preparsed) };
        if rc.0 == HIDP_STATUS_SUCCESS {
            ids.extend(list.iter().take(usize::from(n)).map(|c| c.ReportID));
        }
    }
    ids.sort_unstable();
    ids.dedup();
    match ids.as_slice() {
        [one] if *one != 0 => *one,
        _ => 0,
    }
}
