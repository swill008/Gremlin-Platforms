// SPDX-License-Identifier: GPL-3.0-only

//! The real [`KeyLayout`]: the layout-dependent keyboard calls on this PC's current keyboard
//! layout (Python `gremlin/keyboard.py`: `_get_keyboard_layout(0)`, `_map_virtual_key_ex`,
//! `_to_unicode_ex`, `_vk_key_scan_ex`). Core owns the key tables and the lookups; this is
//! only the Windows side.

use std::ffi::c_void;

use gremlin_core::keys::KeyLayout;

#[link(name = "user32")]
extern "system" {
    fn GetKeyboardLayout(thread_id: u32) -> *mut c_void;
    fn MapVirtualKeyExW(code: u32, map_type: u32, layout: *mut c_void) -> u32;
    fn VkKeyScanExW(character: u16, layout: *mut c_void) -> i16;
    fn ToUnicodeEx(
        virtual_key: u32,
        scan_code: u32,
        key_state: *const u8,
        buffer: *mut u16,
        buffer_len: i32,
        flags: u32,
        layout: *mut c_void,
    ) -> i32;
}

/// `MAPVK_VSC_TO_VK_EX`.
const MAPVK_VSC_TO_VK_EX: u32 = 3;
/// `MAPVK_VK_TO_VSC_EX`.
const MAPVK_VK_TO_VSC_EX: u32 = 4;

/// The keyboard layout of the calling thread, read on every call as Python does (the user
/// may switch layouts while the program runs).
#[derive(Debug, Default, Clone, Copy)]
pub struct WinKeyLayout;

fn current_layout() -> *mut c_void {
    // SAFETY: GetKeyboardLayout takes only an integer (0 = the calling thread) and returns a
    // handle value; it reads no memory of ours.
    unsafe { GetKeyboardLayout(0) }
}

impl KeyLayout for WinKeyLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        // SAFETY: MapVirtualKeyExW only reads its integer arguments and the layout handle
        // just returned.
        unsafe { MapVirtualKeyExW(value, MAPVK_VSC_TO_VK_EX, current_layout()) }
    }

    fn virtual_to_scan(&self, virtual_code: u32) -> u32 {
        // SAFETY: as for `scan_to_virtual`.
        unsafe { MapVirtualKeyExW(virtual_code, MAPVK_VK_TO_VSC_EX, current_layout()) }
    }

    fn vk_key_scan(&self, character: char) -> i16 {
        // ctypes' c_wchar is one UTF-16 unit on Windows; a character outside the BMP has no key.
        let Ok(unit) = u16::try_from(u32::from(character)) else {
            return -1;
        };
        // SAFETY: VkKeyScanExW only reads its two by-value arguments.
        unsafe { VkKeyScanExW(unit, current_layout()) }
    }

    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        let layout = current_layout();
        let state = [0u8; 256];
        let mut buffer = [0u16; 8];
        let mut result = 0;
        // Three times, to get past dead keys (Python `_virtual_input_to_unicode`).
        for _ in 0..3 {
            // SAFETY: `state` is a live 256-byte key state (the size ToUnicodeEx reads);
            // `buffer` is a live writable array of the 8 UTF-16 units passed as its length.
            result = unsafe {
                ToUnicodeEx(
                    virtual_code,
                    0,
                    state.as_ptr(),
                    buffer.as_mut_ptr(),
                    buffer.len() as i32,
                    0,
                    layout,
                )
            };
        }
        if result == 0 {
            return None;
        }
        let end = buffer.iter().position(|&u| u == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // These only read the keyboard layout; no input is sent. The expected values hold on
    // any layout that has the letter A where the scan code set 1 puts it (0x1E), and were
    // compared with `keyboard.key_from_code` run through Python on this PC.

    #[test]
    fn scan_code_1e_is_the_a_key() {
        let layout = WinKeyLayout;
        assert_eq!(layout.scan_to_virtual(0x1E), 0x41);
        assert_eq!(layout.virtual_to_scan(0x41), 0x1E);
    }

    #[test]
    fn extended_scan_codes_use_the_e0_prefix() {
        // Right Control (0xE0 0x1D) and Left Control (0x1D) are told apart.
        let layout = WinKeyLayout;
        assert_eq!(layout.scan_to_virtual(0xE01D), 0xA3);
        assert_eq!(layout.scan_to_virtual(0x1D), 0xA2);
    }

    #[test]
    fn a_character_maps_to_its_virtual_key() {
        let layout = WinKeyLayout;
        assert_eq!(layout.vk_key_scan('a') & 0xFF, 0x41);
        assert_eq!(layout.vk_key_scan('\u{1F600}'), -1);
    }

    #[test]
    fn the_a_key_has_text() {
        let text = WinKeyLayout.to_unicode(0x41).unwrap_or_default();
        assert_eq!(text.to_uppercase(), "A");
    }
}
