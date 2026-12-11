// SPDX-License-Identifier: GPL-3.0-only

//! Read-only HKLM reads (64-bit view, then 32-bit view) and file versions, for the
//! Device Helper's driver checks (Python `gremlin.drivers.WindowsRegistry`).

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ, REG_QWORD, REG_SZ,
    REG_VALUE_TYPE,
};

const VIEWS: [windows::Win32::System::Registry::REG_SAM_FLAGS; 2] =
    [KEY_WOW64_64KEY, KEY_WOW64_32KEY];

struct Key(HKEY);

impl Key {
    fn open(path: &str, view: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<Self> {
        let mut hkey = HKEY::default();
        // SAFETY: `hkey` is a valid out pointer; the path string lives for the call.
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(path),
                None,
                KEY_READ | view,
                &mut hkey,
            )
        };
        (rc == ERROR_SUCCESS).then_some(Self(hkey))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key is owned by this value and closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn utf16_text(bytes: &[u8]) -> String {
    let (pairs, _rest) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|b| u16::from_le_bytes(*b)).collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn value_in(key: &Key, name: &str) -> Option<String> {
    let wname = HSTRING::from(name);
    let mut kind = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: asks for the type and size only; the out pointers are valid.
    let rc =
        unsafe { RegQueryValueExW(key.0, &wname, None, Some(&mut kind), None, Some(&mut size)) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let mut data = vec![0u8; size as usize + 2];
    let mut got = size;
    // SAFETY: `data` has `size` + 2 bytes; `got` says how many may be written.
    let rc = unsafe {
        RegQueryValueExW(
            key.0,
            &wname,
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut got),
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    data.truncate(got as usize);
    match kind {
        REG_SZ | REG_EXPAND_SZ => Some(utf16_text(&data)),
        REG_DWORD if data.len() >= 4 => {
            Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]).to_string())
        }
        REG_QWORD if data.len() >= 8 => {
            let mut b = [0u8; 8];
            b.copy_from_slice(&data[..8]);
            Some(u64::from_le_bytes(b).to_string())
        }
        _ => None,
    }
}

/// The value `name` under HKLM\`path`, the 64-bit view first; None when missing or when
/// its type is not text or a number.
pub fn value(path: &str, name: &str) -> Option<String> {
    VIEWS
        .iter()
        .find_map(|view| Key::open(path, *view).and_then(|key| value_in(&key, name)))
}

/// The subkey names under HKLM\`path` in both views, without duplicates.
pub fn subkeys(path: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for view in VIEWS {
        let Some(key) = Key::open(path, view) else {
            continue;
        };
        let mut index = 0u32;
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` holds `len` UTF-16 units; the other pointers are None.
            let rc = unsafe {
                RegEnumKeyExW(
                    key.0,
                    index,
                    Some(PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            let name = String::from_utf16_lossy(&buf[..len as usize]);
            if !names.contains(&name) {
                names.push(name);
            }
            index += 1;
        }
    }
    names
}

/// "a.b.c.d" of the file's fixed version block; "" when it can't be read.
pub fn file_version(path: &str) -> String {
    if !std::path::Path::new(path).is_file() {
        return String::new();
    }
    let wpath = HSTRING::from(path);
    // SAFETY: reads the version resource size of an existing file.
    let size = unsafe { GetFileVersionInfoSizeW(&wpath, None) };
    if size == 0 {
        return String::new();
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: `block` has `size` bytes.
    if unsafe { GetFileVersionInfoW(&wpath, None, size, block.as_mut_ptr().cast()) }.is_err() {
        return String::new();
    }
    let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `block` is a filled version block; ptr and len are valid out pointers.
    let found = unsafe {
        VerQueryValueW(
            block.as_ptr().cast(),
            PCWSTR(windows::core::w!("\\").as_ptr()),
            &mut ptr,
            &mut len,
        )
    };
    if !found.as_bool() || ptr.is_null() || len < 16 {
        return String::new();
    }
    // SAFETY: VS_FIXEDFILEINFO is at least 16 bytes (checked); its words 2 and 3 are the
    // file version. The pointer points into `block`, which lives until the end.
    let (ms, ls) = unsafe {
        let words = ptr.cast::<u32>();
        (words.add(2).read_unaligned(), words.add(3).read_unaligned())
    };
    format!("{}.{}.{}.{}", ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_known_value_and_misses_an_unknown_one() {
        let path = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(value(path, "ProductName").is_some());
        assert!(value(path, "NoSuchValueHere").is_none());
        assert!(value(r"SOFTWARE\NoSuchKeyHere", "x").is_none());
        assert!(!subkeys(r"SOFTWARE\Microsoft").is_empty());
        assert!(subkeys(r"SOFTWARE\NoSuchKeyHere").is_empty());
    }

    #[test]
    fn file_version_of_a_system_file_is_four_numbers() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let v = file_version(&format!(r"{root}\System32\kernel32.dll"));
        assert_eq!(v.split('.').count(), 4, "{v}");
        assert_eq!(file_version(r"C:\no\such\file.dll"), "");
    }
}
