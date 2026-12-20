// SPDX-License-Identifier: GPL-3.0-only
//! Importing somebody's keybinds (S23'): read a `.binds` file the user picked, with the same
//! limits as Elite's own (no DTD, size, nodes, commands), and list the devices it uses.
//!
//! Nothing in the file is ever used as a path: the kept copy's name is made by the store.

use crate::binds::{self, BindsFile, Command, Control, MAX_FILE_BYTES};
use crate::commands::AREAS;
use crate::store::{read_bytes_limited, text_of};
use roxmltree::{Document, ParsingOptions};
use std::path::Path;

/// A file the user picked, read and checked.
#[derive(Debug, Clone)]
pub struct Imported {
    /// The bytes exactly as on disk.
    pub bytes: Vec<u8>,
    pub file: BindsFile,
    /// `MajorVersion`, `MinorVersion` of the root (4, 0 when absent).
    pub version: (u32, u32),
}

/// Reads and checks a `.binds` file.
pub fn read(path: &Path) -> Result<Imported, String> {
    let bytes = read_bytes_limited(path, MAX_FILE_BYTES)
        .map_err(|e| format!("The keybinds file could not be read ({e})."))?;
    parse(bytes)
}

/// Checks the bytes of a `.binds` file.
pub fn parse(bytes: Vec<u8>) -> Result<Imported, String> {
    let text = text_of(&bytes).map_err(|e| format!("The keybinds file can't be used: {e}."))?;
    let file =
        binds::parse(text).map_err(|e| format!("The keybinds file can't be used: {}.", e.0))?;
    if file.commands.is_empty() {
        return Err(
            "The file has no Elite commands in it: it is not an Elite keybinds file.".to_string(),
        );
    }
    let version = versions(text);
    Ok(Imported {
        bytes,
        file,
        version,
    })
}

/// `MajorVersion` and `MinorVersion` of the root element; (4, 0) when absent.
pub fn versions(text: &str) -> (u32, u32) {
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: binds::MAX_NODES,
        ..ParsingOptions::default()
    };
    let Ok(doc) = Document::parse_with_options(text, options) else {
        return (4, 0);
    };
    let root = doc.root_element();
    let num = |k: &str, d: u32| {
        root.attribute(k)
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(d)
    };
    (num("MajorVersion", 4), num("MinorVersion", 0))
}

/// One device a keybinds file uses: Elite's device name and index, how many commands use it, and
/// how many of those are in each area (General, Ship, SRV, On Foot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceUse {
    pub device: String,
    pub index: u32,
    pub commands: usize,
    pub per_area: [usize; 4],
}

/// The device key used in replies and the swap file: `<Elite device>:<DeviceIndex>`.
pub fn device_key(device: &str, index: u32) -> String {
    format!("{device}:{index}")
}

/// The key of one control.
pub fn key_of(c: &Control) -> String {
    device_key(&c.device, c.device_index)
}

/// Every device the commands use (a modifier counts), with the number of commands on it; most
/// used first, then by name. Each command comes with its area's id (`general`, `ship`, `srv`,
/// `on-foot`), so the same call serves Elite's own keybinds (every area's commands once) and an
/// imported file.
pub fn devices_of(commands: &[(String, Command)]) -> Vec<DeviceUse> {
    let mut out: Vec<DeviceUse> = Vec::new();
    for (area, cmd) in commands {
        let area_at = AREAS.iter().position(|(a, _)| *a == area.as_str());
        let mut seen: Vec<(String, u32)> = Vec::new();
        for (_, slot) in cmd.bound_slots() {
            for c in std::iter::once(&slot.control).chain(slot.modifiers.iter()) {
                let k = (c.device.clone(), c.device_index);
                if !seen.contains(&k) {
                    seen.push(k);
                }
            }
        }
        for (device, index) in seen {
            let at = match out
                .iter()
                .position(|d| d.device == device && d.index == index)
            {
                Some(at) => at,
                None => {
                    out.push(DeviceUse {
                        device,
                        index,
                        commands: 0,
                        per_area: [0; 4],
                    });
                    out.len() - 1
                }
            };
            out[at].commands += 1;
            if let Some(a) = area_at {
                out[at].per_area[a] += 1;
            }
        }
    }
    out.sort_by(|a, b| {
        b.commands
            .cmp(&a.commands)
            .then_with(|| a.device.cmp(&b.device))
            .then_with(|| a.index.cmp(&b.index))
    });
    out
}
