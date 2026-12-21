// SPDX-License-Identifier: GPL-3.0-only

//! Parsing a raw input device's path: its instance id, part, VID and PID, and its maker.

use super::consts::{MAKER_VIGEM, MAKER_VJOY, XBOX_360_IDS};

/// `\\?\HID#VID_1&PID_2#7&abc#{guid}` -> `HID\VID_1&PID_2\7&abc`.
pub fn instance_id_from_path(path: &str) -> String {
    let mut text = path;
    for prefix in ["\\\\?\\", "\\??\\", "\\\\.\\"] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest;
            break;
        }
    }
    if let Some(at) = text.rfind("#{") {
        text = &text[..at];
    }
    text.replace('#', "\\")
}

fn hex_at(bytes: &[u8], from: usize, count: usize) -> bool {
    bytes.len() >= from + count && bytes[from..from + count].iter().all(u8::is_ascii_hexdigit)
}

/// "Col01" from a device path with `&COL` or `&Col` and two hex digits, "" when it has none.
pub fn device_part_of_path(path: &str) -> String {
    let bytes = path.as_bytes();
    for at in 0..bytes.len() {
        if bytes.len() >= at + 4
            && bytes[at] == b'&'
            && bytes[at + 1..at + 4].eq_ignore_ascii_case(b"COL")
            && hex_at(bytes, at + 4, 2)
        {
            return format!("Col{}", path[at + 4..at + 6].to_ascii_uppercase());
        }
    }
    String::new()
}

/// "VID_046D PID_C52B" from a device path, "" when it has none.
pub fn vid_pid_text(path: &str) -> String {
    let bytes = path.as_bytes();
    // VID_xxxx.*?PID_xxxx (the dot does not cross a line end).
    for at in 0..bytes.len() {
        if !bytes[at..].starts_with(b"VID_") || !hex_at(bytes, at + 4, 4) {
            continue;
        }
        let mut j = at + 8;
        while j < bytes.len() {
            if bytes[j] == b'\n' {
                break;
            }
            if bytes[j..].starts_with(b"PID_") && hex_at(bytes, j + 4, 4) {
                return format!(
                    "VID_{} PID_{}",
                    path[at + 4..at + 8].to_ascii_uppercase(),
                    path[j + 4..j + 8].to_ascii_uppercase()
                );
            }
            j += 1;
        }
    }
    // VID&xxxx_PID&xxxx: 4 to 8 hex digits for the vendor.
    for at in 0..bytes.len() {
        if !bytes[at..].starts_with(b"VID&") {
            continue;
        }
        let start = at + 4;
        let run = bytes[start..]
            .iter()
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        let after = start + run;
        if (4..=8).contains(&run)
            && bytes[after..].starts_with(b"_PID&")
            && hex_at(bytes, after + 5, 4)
        {
            return format!(
                "VID_{} PID_{}",
                path[start..after].to_ascii_uppercase(),
                path[after + 5..after + 9].to_ascii_uppercase()
            );
        }
    }
    String::new()
}

/// The maker from a device's instance id and the driver services of it and the devices
/// above it: "vjoy", "vigem" (an Xbox 360 pad on ViGEmBus) or "".
pub fn maker_of(instance_id: &str, services: &[String]) -> &'static str {
    let found: Vec<String> = services.iter().map(|s| s.to_lowercase()).collect();
    if found.iter().any(|s| s == MAKER_VJOY) {
        return MAKER_VJOY;
    }
    if found.iter().any(|s| s == "vigembus") && instance_id.to_uppercase().contains(XBOX_360_IDS) {
        return MAKER_VIGEM;
    }
    ""
}

/// A HID collection or a USB interface: part of a physical device.
pub fn is_part(instance_id: &str) -> bool {
    let upper = instance_id.to_uppercase();
    let (enumerator, rest) = upper.split_once('\\').unwrap_or((upper.as_str(), ""));
    let hardware_id = rest.split('\\').next().unwrap_or("");
    enumerator == "HID" || hardware_id.contains("&MI_")
}

/// The physical device of a raw input device's path ("" when it has no path).
pub fn physical_id_of_path(path: &str, physical: impl FnOnce(&str) -> String) -> String {
    if path.is_empty() {
        return String::new();
    }
    physical(&instance_id_from_path(path))
}
