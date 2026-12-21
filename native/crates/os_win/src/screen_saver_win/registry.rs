// SPDX-License-Identifier: GPL-3.0-only

//! The HKCU `Control Panel\Desktop` reads: Windows' screen saver file and its wait.

use super::text::{from_wide, wide};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
};

pub(super) enum RegData {
    Text(String),
    Number(u32),
}

/// A value of `HKCU\Control Panel\Desktop`; None when it is missing or unreadable.
pub(super) fn desktop_value(name: &str) -> Option<RegData> {
    let sub = wide(r"Control Panel\Desktop");
    let mut key = HKEY::default();
    // SAFETY: `sub` is a NUL-ended wide string that lives for the call; `key` is a valid out
    // pointer.
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            KEY_READ,
            &mut key,
        )
    };
    if rc.0 != 0 {
        return None;
    }
    let value = read_value(key, name);
    // SAFETY: `key` was opened above and is closed once.
    let _ = unsafe { RegCloseKey(key) };
    value
}

fn read_value(key: HKEY, name: &str) -> Option<RegData> {
    let wname = wide(name);
    let mut kind = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: asks for the type and size only; the out pointers are valid for the call.
    let rc = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if rc.0 != 0 || size == 0 || size > 1 << 20 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` holds `size` bytes, which the call is told.
    let rc = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if rc.0 != 0 {
        return None;
    }
    buf.truncate(size as usize);
    if kind == REG_DWORD && buf.len() >= 4 {
        return Some(RegData::Number(u32::from_le_bytes([
            buf[0], buf[1], buf[2], buf[3],
        ])));
    }
    if kind == REG_SZ || kind == REG_EXPAND_SZ {
        let units: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        return Some(RegData::Text(from_wide(&units)));
    }
    None
}

/// The timeout value as `int(value)` reads it: a number or text with a number in it;
/// anything else 0.
pub(super) fn timeout_seconds(value: Option<RegData>) -> i64 {
    match value {
        Some(RegData::Number(n)) => i64::from(n),
        Some(RegData::Text(t)) => gremlin_core::pyfloat::python_int(&t).unwrap_or(0).max(0),
        None => 0,
    }
}
