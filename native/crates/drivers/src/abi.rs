// SPDX-License-Identifier: GPL-3.0-only

//! The structures dill and ViGEm exchange, laid out as in `driver_abi.json` (64-bit Windows).

use core::ffi::c_char;
use core::mem::{align_of, size_of};

/// Win32 `BOOL`: 4 bytes, not Rust `bool`. Non-zero is true.
pub type Bool = i32;

/// Win32 `GUID` (dill `_GUID`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// One input event from dill (`_JoystickInputData`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JoystickInputData {
    pub device_guid: Guid,
    pub input_type: u8,
    pub input_index: u8,
    pub value: i32,
}

/// Linear axis index to DirectInput axis index (`_AxisMap`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AxisMap {
    pub linear_index: u32,
    pub axis_index: u32,
}

/// One device as dill describes it (`_DeviceSummary`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DeviceSummary {
    pub device_guid: Guid,
    pub vendor_id: u32,
    pub product_id: u32,
    pub joystick_id: u32,
    /// NUL-terminated, in the system code page.
    pub name: [c_char; 260],
    pub axis_count: u32,
    pub button_count: u32,
    pub hat_count: u32,
    pub axis_map: [AxisMap; 8],
}

/// ViGEm `XUSB_REPORT`: one Xbox 360 pad state.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XusbReport {
    pub w_buttons: u16,
    pub b_left_trigger: u8,
    pub b_right_trigger: u8,
    pub s_thumb_lx: i16,
    pub s_thumb_ly: i16,
    pub s_thumb_rx: i16,
    pub s_thumb_ry: i16,
}

const _: () = {
    assert!(size_of::<Bool>() == 4);
    assert!(size_of::<Guid>() == 16 && align_of::<Guid>() == 4);
    assert!(size_of::<JoystickInputData>() == 24 && align_of::<JoystickInputData>() == 4);
    assert!(size_of::<AxisMap>() == 8 && align_of::<AxisMap>() == 4);
    assert!(size_of::<DeviceSummary>() == 364 && align_of::<DeviceSummary>() == 4);
    assert!(size_of::<XusbReport>() == 12 && align_of::<XusbReport>() == 2);
};
