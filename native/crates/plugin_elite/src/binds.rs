// SPDX-License-Identifier: GPL-3.0-only
//! Reads one Elite `.binds` file (XML) and `StartPreset.4.start` (S14). Read only.
//!
//! Safe by construction: a file with a DTD is refused, the file size, the number of XML nodes and
//! the number of commands are limited, and nothing in the file is ever followed as a path.

use crate::util::read_text_limited;
use roxmltree::{Document, ParsingOptions};
use std::path::Path;

/// Largest `.binds` file read (the user's own has 422 commands in about 200 KiB).
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Most XML nodes accepted.
pub const MAX_NODES: u32 = 200_000;
/// Most commands accepted.
pub const MAX_COMMANDS: usize = 5_000;

/// One control in the file: `Device="vJoy" DeviceIndex="1" Key="Joy_5"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub device: String,
    pub device_index: u32,
    /// True when the file wrote a `DeviceIndex` (twin sticks need it kept as it was).
    pub has_index: bool,
    pub key: String,
}

/// A Primary, Secondary or Binding with the modifiers held with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub control: Control,
    pub modifiers: Vec<Control>,
    /// `<Hold Value="1" />`: the command acts while the control is held, not on a tap. Elite
    /// tells a tap and a hold of one control apart (the conflict list, S34).
    pub hold: bool,
}

/// What a command takes: a button command has `Primary` / `Secondary` elements, an axis command a
/// `Binding` element. Kept even when nothing is bound (Elite writes `{NoDevice}` rows), so an
/// unbound axis command is still known as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Button,
    Axis,
}

impl Shape {
    pub fn as_str(self) -> &'static str {
        match self {
            Shape::Button => "button",
            Shape::Axis => "axis",
        }
    }
}

/// One command of the file. A button command has `primary` / `secondary`, an axis command `binding`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    pub shape: Shape,
    pub primary: Option<Slot>,
    pub secondary: Option<Slot>,
    pub binding: Option<Slot>,
}

impl Command {
    /// The bound slots in the order Primary, Secondary, Binding, each with its name.
    pub fn bound_slots(&self) -> Vec<(&'static str, &Slot)> {
        let mut out = Vec::new();
        if let Some(s) = &self.primary {
            out.push(("primary", s));
        }
        if let Some(s) = &self.secondary {
            out.push(("secondary", s));
        }
        if let Some(s) = &self.binding {
            out.push(("binding", s));
        }
        out
    }
}

/// A parsed keybinds file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindsFile {
    pub preset_name: String,
    pub commands: Vec<Command>,
}

/// Why a file could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindsError(pub String);

fn control_of(node: roxmltree::Node<'_, '_>) -> Option<Control> {
    let device = node.attribute("Device")?;
    let key = node.attribute("Key").unwrap_or("");
    if device == "{NoDevice}" || key.is_empty() {
        return None;
    }
    let parsed = node
        .attribute("DeviceIndex")
        .and_then(|d| d.trim().parse::<u32>().ok());
    Some(Control {
        device: device.to_string(),
        device_index: parsed.unwrap_or(0),
        has_index: parsed.is_some(),
        key: key.to_string(),
    })
}

fn slot_of(node: roxmltree::Node<'_, '_>) -> Option<Slot> {
    let control = control_of(node)?;
    let modifiers = node
        .children()
        .filter(|c| c.is_element() && c.has_tag_name("Modifier"))
        .filter_map(control_of)
        .collect();
    let hold = node
        .children()
        .any(|c| c.is_element() && c.has_tag_name("Hold") && c.attribute("Value") == Some("1"));
    Some(Slot {
        control,
        modifiers,
        hold,
    })
}

/// Parses the text of a `.binds` file.
pub fn parse(text: &str) -> Result<BindsFile, BindsError> {
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    let doc = Document::parse_with_options(text, options)
        .map_err(|e| BindsError(format!("the keybinds file is not usable XML ({e})")))?;
    let root = doc.root_element();
    let preset_name = root.attribute("PresetName").unwrap_or("").to_string();
    let mut commands: Vec<Command> = Vec::new();
    for node in root.children().filter(|n| n.is_element()) {
        let is_button = node
            .children()
            .any(|c| c.is_element() && (c.has_tag_name("Primary") || c.has_tag_name("Secondary")));
        let has_binding = node
            .children()
            .any(|c| c.is_element() && c.has_tag_name("Binding"));
        if !is_button && !has_binding {
            continue; // a setting (Value=...), the layout name, ...
        }
        let id = node.tag_name().name().to_string();
        if commands.iter().any(|c| c.id == id) {
            continue; // the game writes MouseGUI twice: the first one counts
        }
        if commands.len() >= MAX_COMMANDS {
            return Err(BindsError(format!(
                "the keybinds file has more than {MAX_COMMANDS} commands"
            )));
        }
        let child = |tag: &str| {
            node.children()
                .find(|c| c.is_element() && c.has_tag_name(tag))
                .and_then(slot_of)
        };
        commands.push(Command {
            id,
            shape: if is_button {
                Shape::Button
            } else {
                Shape::Axis
            },
            primary: child("Primary"),
            secondary: child("Secondary"),
            binding: child("Binding"),
        });
    }
    Ok(BindsFile {
        preset_name,
        commands,
    })
}

/// Reads and parses a `.binds` file.
pub fn read_file(path: &Path) -> Result<BindsFile, BindsError> {
    let text = read_text_limited(path, MAX_FILE_BYTES)
        .map_err(|e| BindsError(format!("the keybinds file could not be read ({e})")))?;
    parse(&text)
}

/// The four preset names of `StartPreset.4.start`: General, Ship, SRV, On Foot. A name that could
/// be a path (a separator, a colon, "..") is dropped, because it is used to build a file name.
pub fn parse_start_preset(text: &str) -> [Option<String>; 4] {
    let mut out: [Option<String>; 4] = [None, None, None, None];
    for (slot, line) in out.iter_mut().zip(text.lines()) {
        let name = line.trim().trim_start_matches('\u{feff}');
        let unsafe_name = name.is_empty()
            || name.contains(['/', '\\', ':'])
            || name.contains("..")
            || name.len() > 100;
        if !unsafe_name {
            *slot = Some(name.to_string());
        }
    }
    out
}

/// Reads `StartPreset.4.start`.
pub fn read_start_preset(path: &Path) -> Result<[Option<String>; 4], BindsError> {
    let text = read_text_limited(path, 64 * 1024)
        .map_err(|e| BindsError(format!("StartPreset.4.start could not be read ({e})")))?;
    Ok(parse_start_preset(&text))
}

/// The version part of a file name like `Custom.4.2.binds` -> Some((4, 2)); `Custom.binds` -> Some((0, 0)).
fn version_of(file_name: &str, preset: &str) -> Option<(u32, u32)> {
    let lower = file_name.to_ascii_lowercase();
    let want = preset.to_ascii_lowercase();
    let rest = lower.strip_prefix(&want)?.strip_suffix(".binds")?;
    if rest.is_empty() {
        return Some((0, 0));
    }
    let mut parts = rest.strip_prefix('.')?.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor))
}

/// The file for a preset name in one folder: `<name>.<major>.<minor>.binds` (the highest version)
/// or `<name>.binds`.
pub fn find_preset_file(folder: &Path, preset: &str) -> Option<std::path::PathBuf> {
    let mut best: Option<((u32, u32), std::path::PathBuf)> = None;
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(version) = version_of(&name, preset) {
            if best.as_ref().is_none_or(|(v, _)| version > *v) {
                best = Some((version, entry.path()));
            }
        }
    }
    best.map(|(_, p)| p)
}
