// SPDX-License-Identifier: GPL-3.0-only

//! Raw input: what one raw input record means (keyboard, mouse, controllers) and the list of raw input devices.

use super::consts::{RI_KEY_BREAK, RI_MOUSE_BUTTONS_DOWN, RI_MOUSE_WHEELS};
use super::text::{from_wide, handle_of};
use crate::sendinput::OWN_KEY_MARK;
use gremlin_core::screen_saver::{RESET_KEYBOARD, RESET_MOUSE};
use std::ffi::c_void;
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::UI::Input::{
    GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUT, RAWINPUTDEVICELIST, RIDI_DEVICENAME,
    RIM_TYPEHID, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};

/// "input" for keyboard or mouse input that counts (S3), "own" for input Gremlin sent
/// itself (marked [`OWN_KEY_MARK`]), "" for anything else (Python `raw_input_kind`).
pub fn raw_input_kind(dw_type: u32, extra_information: u32) -> &'static str {
    if dw_type == RIM_TYPEMOUSE.0 || dw_type == RIM_TYPEKEYBOARD.0 {
        if u64::from(extra_information) == OWN_KEY_MARK as u64 {
            "own"
        } else {
            "input"
        }
    } else {
        ""
    }
}

/// A key down or a mouse button down (S30); key up, movement and the wheel are not.
pub fn raw_input_press(dw_type: u32, key_flags: u16, mouse_button_flags: u16) -> bool {
    if dw_type == RIM_TYPEKEYBOARD.0 {
        key_flags & RI_KEY_BREAK == 0
    } else if dw_type == RIM_TYPEMOUSE.0 {
        mouse_button_flags & RI_MOUSE_BUTTONS_DOWN != 0
    } else {
        false
    }
}

/// A mouse wheel turn (vertical or horizontal).
pub fn raw_input_wheel(dw_type: u32, mouse_button_flags: u16) -> bool {
    dw_type == RIM_TYPEMOUSE.0 && mouse_button_flags & RI_MOUSE_WHEELS != 0
}

/// What one WM_INPUT frame hands on (the window procedure's hand-off, Python `_window_proc`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawNote {
    /// Not counted, not remembered (a HID report with game controllers off, another type).
    Nothing,
    /// A game controller report: only remembered.
    Controller(u64),
    /// Keyboard or mouse input for [`InputClock::note_input`].
    Input {
        own: bool,
        source: Option<u64>,
        kind: &'static str,
        press: bool,
        wheel: bool,
    },
}

/// The hand-off of one raw input record (`controllers`: the game controller usages are on).
pub fn raw_input_note(raw: &RAWINPUT, controllers: bool) -> RawNote {
    let dw_type = raw.header.dwType;
    let source = raw.header.hDevice.0 as usize as u64;
    if dw_type == RIM_TYPEHID.0 {
        return if controllers {
            RawNote::Controller(source)
        } else {
            RawNote::Nothing
        };
    }
    // SAFETY: the type says which union member the system filled; both are plain integers.
    let (extra, key_flags, button_flags) = unsafe {
        if dw_type == RIM_TYPEMOUSE.0 {
            (
                raw.data.mouse.ulExtraInformation,
                0,
                raw.data.mouse.Anonymous.Anonymous.usButtonFlags,
            )
        } else {
            (
                raw.data.keyboard.ExtraInformation,
                raw.data.keyboard.Flags,
                0,
            )
        }
    };
    let kind = raw_input_kind(dw_type, extra);
    if kind.is_empty() {
        return RawNote::Nothing;
    }
    RawNote::Input {
        own: kind == "own",
        source: (source != 0).then_some(source),
        kind: if dw_type == RIM_TYPEMOUSE.0 {
            RESET_MOUSE
        } else {
            RESET_KEYBOARD
        },
        press: raw_input_press(dw_type, key_flags, button_flags),
        wheel: raw_input_wheel(dw_type, button_flags),
    }
}

/// `GetRawInputDeviceInfoW(RIDI_DEVICENAME)`: the device's path, "" when none.
pub fn raw_device_path(handle: u64) -> String {
    let h = handle_of(handle);
    let mut size = 0u32;
    // SAFETY: a size query with no data pointer; `size` is a valid out pointer.
    let _ = unsafe { GetRawInputDeviceInfoW(Some(h), RIDI_DEVICENAME, None, &mut size) };
    if size == 0 || size > 4096 {
        return String::new();
    }
    let mut buf = vec![0u16; size as usize + 1];
    // SAFETY: `buf` holds `size` + 1 characters, which RIDI_DEVICENAME counts in.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            Some(h),
            RIDI_DEVICENAME,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &mut size,
        )
    };
    if got == u32::MAX || got == 0 {
        return String::new();
    }
    from_wide(&buf)
}

/// `GetRawInputDeviceList`: (handle, "keyboard" | "mouse") of each keyboard and mouse part
/// (S28). A device plugged in between the two calls is retried (three tries).
pub fn raw_input_device_list() -> Result<Vec<(u64, String)>, String> {
    let item = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0u32;
    // SAFETY: a count query with no list pointer; `count` is a valid out pointer.
    let first = unsafe { GetRawInputDeviceList(None, &mut count, item) };
    if first == u32::MAX {
        return Err(windows::core::Error::from_thread().to_string());
    }
    for _ in 0..3 {
        let mut items = vec![RAWINPUTDEVICELIST::default(); count.max(1) as usize];
        count = items.len() as u32;
        // SAFETY: `items` holds `count` entries and `count` is a valid in/out pointer.
        let got = unsafe { GetRawInputDeviceList(Some(items.as_mut_ptr()), &mut count, item) };
        if got != u32::MAX {
            return Ok(items
                .iter()
                .take(got as usize)
                .filter(|d| !d.hDevice.is_invalid())
                .filter_map(|d| {
                    let kind = if d.dwType == RIM_TYPEKEYBOARD {
                        RESET_KEYBOARD
                    } else if d.dwType == RIM_TYPEMOUSE {
                        RESET_MOUSE
                    } else {
                        return None;
                    };
                    Some((d.hDevice.0 as usize as u64, kind.to_owned()))
                })
                .collect());
        }
        let error = windows::core::Error::from_thread();
        if error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult() {
            return Err(error.to_string());
        }
    }
    Err(windows::core::Error::from(ERROR_INSUFFICIENT_BUFFER).to_string())
}
