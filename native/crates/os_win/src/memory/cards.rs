// SPDX-License-Identifier: GPL-3.0-only

//! Names of the graphics cards, without creating a graphics device: the adapter list of
//! DXGI (a factory only, so no vendor driver is loaded) for the performance counters' adapter
//! ids, and the display list of `EnumDisplayDevicesW` for each screen's card.

use windows::core::PCWSTR;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP,
};

use gremlin_core::trace_memory::ScreenCard;

use super::gpu::Luid;

/// The text of a fixed UTF-16 field, up to its first NUL.
pub(super) fn text_of(field: &[u16]) -> String {
    let end = field.iter().position(|c| *c == 0).unwrap_or(field.len());
    String::from_utf16_lossy(&field[..end])
}

/// Every adapter DXGI lists, with its id and name (empty when DXGI can't be asked).
pub(super) fn adapters() -> Vec<(Luid, String)> {
    // SAFETY: creating the factory loads dxgi.dll only; the interface is released on drop.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for index in 0.. {
        // SAFETY: a plain COM call on a live factory.
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
            break;
        };
        // SAFETY: a plain COM call on a live adapter.
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        let luid = (desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart);
        found.push((luid, text_of(&desc.Description)));
    }
    found
}

/// Each screen on the desktop (its device name, as Qt's `QScreen::name`) and its card.
pub(super) fn screens() -> Vec<ScreenCard> {
    let mut found = Vec::new();
    for index in 0.. {
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: a null device name lists the display outputs; `device` outlives the call.
        let more = unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) };
        if !more.as_bool() {
            break;
        }
        if !device
            .StateFlags
            .contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP)
        {
            continue;
        }
        found.push(ScreenCard {
            screen: text_of(&device.DeviceName),
            card: text_of(&device.DeviceString),
        });
    }
    found
}
