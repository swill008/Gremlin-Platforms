// SPDX-License-Identifier: GPL-3.0-only
//! Their hardware (S23'): the devices an imported keybinds file uses and the global swap of each
//! of their sticks for one of the user's own devices.
//!
//! The swap is global: every command, every area, button for button. It is kept per imported
//! keybinds in `<data>/keybinds/<id>.hardware.json`. A stick of the same model as one of the
//! user's (same VID and PID) is chosen automatically until the user picks; the keyboard and the
//! mouse need no swap; their vJoy stays vJoy (their own remapping).
//!
//! Elite names a device by a name from `ControlSchemes\DeviceMappings.xml` (which gives its PID
//! and VID) or by 8 hex digits. The digit order (VID then PID) is not proven in the game.

use crate::binds::{Command, Control, Slot};
use crate::commands::AREAS;
use crate::import::{device_key, devices_of};
use crate::keys;
use crate::offer::{self, JoyControl};
use crate::util::{read_text_limited, spaced, write_atomic};
use crate::vjoy_order::VjoyOrder;
use roxmltree::{Document, ParsingOptions};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What kind of device an Elite device name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Stick,
    Keyboard,
    Mouse,
    Vjoy,
    Gamepad,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Stick => "stick",
            Kind::Keyboard => "keyboard",
            Kind::Mouse => "mouse",
            Kind::Vjoy => "vjoy",
            Kind::Gamepad => "gamepad",
        }
    }

    /// The kind in words: "an Xbox-style controller", "a joystick".
    pub fn text(self) -> &'static str {
        match self {
            Kind::Gamepad => "an Xbox-style controller",
            Kind::Stick => "a joystick",
            Kind::Vjoy => "a vJoy device",
            Kind::Keyboard => "a keyboard",
            Kind::Mouse => "a mouse",
        }
    }

    /// Only sticks and pads are swapped.
    pub fn swappable(self) -> bool {
        matches!(self, Kind::Stick | Kind::Gamepad)
    }
}

/// The kind of one of Elite's device names.
pub fn kind_of(device: &str) -> Kind {
    match device {
        "Keyboard" => Kind::Keyboard,
        "Mouse" => Kind::Mouse,
        "vJoy" => Kind::Vjoy,
        d if d.eq_ignore_ascii_case("GamePad") => Kind::Gamepad,
        _ => Kind::Stick,
    }
}

/// One of the user's devices (from the host's `devices()`, passed in by the window).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mine {
    pub guid: String,
    pub name: String,
    /// 4 upper-case hex digits, "" when not known.
    pub vid: String,
    pub pid: String,
}

/// 0x231D, "231d", "0x231D" -> "231D"; anything else -> "".
pub fn hex4(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => n
            .as_u64()
            .filter(|n| *n <= 0xFFFF)
            .map(|n| format!("{n:04X}"))
            .unwrap_or_default(),
        Some(Value::String(s)) => {
            let s = s.trim().trim_start_matches("0x").trim_start_matches("0X");
            if !s.is_empty() && s.len() <= 4 && s.chars().all(|c| c.is_ascii_hexdigit()) {
                format!("{:0>4}", s.to_ascii_uppercase())
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

impl Mine {
    /// `{guid, name, vid, pid}`; None without a guid.
    pub fn from_json(v: &Value) -> Option<Mine> {
        let guid = v.get("guid").and_then(Value::as_str)?.to_string();
        if guid.is_empty() {
            return None;
        }
        Some(Mine {
            guid,
            name: v
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            vid: hex4(v.get("vid")),
            pid: hex4(v.get("pid")),
        })
    }

    pub fn to_json(&self) -> Value {
        json!({"guid": self.guid, "name": self.name, "vid": self.vid, "pid": self.pid})
    }
}

/// The user's devices passed in a call (`devices`), vJoy devices left out.
pub fn mine_of(args: &Value) -> Vec<Mine> {
    args.get("devices")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter(|d| !d.get("isVjoy").and_then(Value::as_bool).unwrap_or(false))
                .filter_map(Mine::from_json)
                .collect()
        })
        .unwrap_or_default()
}

/// What one of their devices becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Swap {
    /// One of the user's devices.
    Device(Mine),
    /// "Nothing: leave these empty".
    Empty,
}

impl Swap {
    pub fn to_json(&self) -> Value {
        match self {
            Swap::Device(m) => m.to_json(),
            Swap::Empty => json!({"empty": true}),
        }
    }

    /// `{guid, name, vid?, pid?}` or `{empty: true}`; None for anything else (= no choice).
    pub fn from_json(v: &Value) -> Option<Swap> {
        if v.get("empty").and_then(Value::as_bool) == Some(true) {
            return Some(Swap::Empty);
        }
        Mine::from_json(v).map(Swap::Device)
    }
}

/// The swaps the user chose for one imported keybinds: device key -> swap.
pub type Saved = HashMap<String, Swap>;

/// Reads the kept swaps; none or a damaged file is no choice.
pub fn load_saved(path: &Path) -> Saved {
    let Ok(text) = read_text_limited(path, 256 * 1024) else {
        return Saved::new();
    };
    let Ok(root) = serde_json::from_str::<Value>(&text) else {
        return Saved::new();
    };
    root.get("swaps")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Swap::from_json(v).map(|s| (k.clone(), s)))
                .collect()
        })
        .unwrap_or_default()
}

/// Keeps the swaps.
pub fn save_saved(path: &Path, saved: &Saved) -> Result<(), String> {
    let mut keys: Vec<&String> = saved.keys().collect();
    keys.sort();
    let mut map = Map::new();
    for k in keys {
        if let Some(s) = saved.get(k) {
            map.insert(k.clone(), s.to_json());
        }
    }
    let text = serde_json::to_string_pretty(&json!({ "swaps": Value::Object(map) }))
        .map_err(|e| e.to_string())?;
    write_atomic(path, &text)
}

/// Elite device name -> (VID, PID) from `DeviceMappings.xml` in the game's ControlSchemes folders.
pub type Mappings = HashMap<String, (String, String)>;

/// Reads `DeviceMappings.xml` from each folder (first one wins per name). Any element with `PID`
/// and `VID` children counts; damaged files are skipped.
pub fn read_mappings(dirs: &[PathBuf]) -> Mappings {
    let mut out = Mappings::new();
    for dir in dirs {
        let Ok(text) = read_text_limited(&dir.join("DeviceMappings.xml"), 1024 * 1024) else {
            continue;
        };
        let options = ParsingOptions {
            allow_dtd: false,
            nodes_limit: 100_000,
            ..ParsingOptions::default()
        };
        let Ok(doc) = Document::parse_with_options(&text, options) else {
            continue;
        };
        for node in doc.descendants().filter(|n| n.is_element()) {
            let child = |tag: &str| {
                node.children()
                    .find(|c| c.is_element() && c.has_tag_name(tag))
                    .and_then(|c| c.text())
                    .map(|t| hex4(Some(&Value::String(t.to_string()))))
            };
            if let (Some(pid), Some(vid)) = (child("PID"), child("VID")) {
                if !pid.is_empty() && !vid.is_empty() {
                    out.entry(node.tag_name().name().to_string())
                        .or_insert((vid, pid));
                }
            }
        }
    }
    out
}

/// VID and PID of an Elite device name: 8 hex digits (VID first, not proven) or a known name.
pub fn vid_pid(device: &str, mappings: &Mappings) -> Option<(String, String)> {
    if device.len() == 8 && device.chars().all(|c| c.is_ascii_hexdigit()) {
        let up = device.to_ascii_uppercase();
        return Some((up[..4].to_string(), up[4..].to_string()));
    }
    mappings.get(device).cloned()
}

/// How their device reads: "Thrust Master Warthog Joystick", "Device 231D 0200", "Keyboard".
pub fn device_name(device: &str) -> String {
    if device.len() == 8 && device.chars().all(|c| c.is_ascii_hexdigit()) {
        let up = device.to_ascii_uppercase();
        return format!("Device {} {}", &up[..4], &up[4..]);
    }
    spaced(device)
}

/// One of their devices, as `hardware` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TheirDevice {
    pub key: String,
    pub device: String,
    pub index: u32,
    pub kind: Kind,
    pub vid: String,
    pub pid: String,
    pub commands: usize,
    pub per_area: [usize; 4],
}

/// Every device of these commands (each with its area id, see `devices_of`): most used first, but
/// the vJoy lines sit together at the place of the first one, in Elite's vJoy number order (vJoy 1
/// before vJoy 2), as the approved pictures show (S50, S35).
pub fn their_devices(commands: &[(String, Command)], mappings: &Mappings) -> Vec<TheirDevice> {
    let all: Vec<TheirDevice> = devices_of(commands)
        .into_iter()
        .map(|d| {
            let (vid, pid) = vid_pid(&d.device, mappings).unwrap_or_default();
            TheirDevice {
                key: device_key(&d.device, d.index),
                kind: kind_of(&d.device),
                device: d.device,
                index: d.index,
                vid,
                pid,
                commands: d.commands,
                per_area: d.per_area,
            }
        })
        .collect();
    let first_vjoy = all.iter().position(|d| d.kind == Kind::Vjoy);
    let (mut vjoys, mut rest): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|d| d.kind == Kind::Vjoy);
    vjoys.sort_by_key(|d| d.index);
    if let Some(at) = first_vjoy {
        // Everything before the first vJoy line is not a vJoy line, so `at` is its place in `rest`.
        rest.splice(at..at, vjoys);
    }
    rest
}

/// The swap chosen for the user when nothing is saved: a device of the same model (same VID and
/// PID). With two of that model on both sides, the n-th of theirs goes to the n-th of the user's.
pub fn auto_choice(dev: &TheirDevice, all: &[TheirDevice], mine: &[Mine]) -> Option<Mine> {
    if !dev.kind.swappable() || dev.vid.is_empty() {
        return None;
    }
    let same: Vec<&Mine> = mine
        .iter()
        .filter(|m| m.vid == dev.vid && m.pid == dev.pid)
        .collect();
    let mut twins: Vec<&TheirDevice> = all
        .iter()
        .filter(|d| d.vid == dev.vid && d.pid == dev.pid && d.kind.swappable())
        .collect();
    twins.sort_by_key(|d| (d.index, d.device.clone()));
    let nth = twins.iter().position(|d| d.key == dev.key).unwrap_or(0);
    same.get(nth).or_else(|| same.first()).map(|m| (*m).clone())
}

/// The swap in force for each of their devices: the saved one, else the automatic one.
/// Returns (key -> (swap, chosen automatically)).
pub fn effective(
    devices: &[TheirDevice],
    saved: &Saved,
    mine: &[Mine],
) -> HashMap<String, (Swap, bool)> {
    let mut out = HashMap::new();
    for d in devices.iter().filter(|d| d.kind.swappable()) {
        if let Some(s) = saved.get(&d.key) {
            out.insert(d.key.clone(), (s.clone(), false));
        } else if let Some(m) = auto_choice(d, devices, mine) {
            out.insert(d.key.clone(), (Swap::Device(m), true));
        }
    }
    out
}

/// What a device's drop-down shows: one of the user's devices, "Nothing: leave these empty", or
/// (own keybinds only) "leave this device's lines as they are".
pub fn target_json(target: Option<&Swap>) -> Value {
    match target {
        Some(s) => s.to_json(),
        None => json!({"same": true}),
    }
}

/// The choice a device starts with. Imported keybinds: the user's same model, else Nothing. Own
/// keybinds (`own`): the user's same model (the n-th twin for the n-th twin), else None = leave the
/// device's lines as they are. None for devices that need no choice (keyboard, mouse, vJoy).
pub fn default_of(
    dev: &TheirDevice,
    all: &[TheirDevice],
    mine: &[Mine],
    own: bool,
) -> Option<Swap> {
    if !dev.kind.swappable() {
        return None;
    }
    match auto_choice(dev, all, mine) {
        Some(m) => Some(Swap::Device(m)),
        None if own => None,
        None => Some(Swap::Empty),
    }
}

/// The `hardware` reply's `devices`: `{key, name, kind, vid, pid, commands, perArea, target,
/// default, isDefault}`. `swaps` is what is in force (imported keybinds: the saved choice else the
/// automatic one; own keybinds: nothing); a device without an entry shows its default.
pub fn rows(
    devices: &[TheirDevice],
    swaps: &HashMap<String, (Swap, bool)>,
    mine: &[Mine],
    own: bool,
) -> Vec<Value> {
    devices
        .iter()
        .map(|d| {
            let name = match d.kind {
                Kind::Keyboard => "Keyboard".to_string(),
                Kind::Mouse => "Mouse".to_string(),
                Kind::Vjoy => format!("vJoy (Elite's vJoy {})", d.index + 1),
                _ => device_name(&d.device),
            };
            let default = default_of(d, devices, mine, own);
            let target = swaps
                .get(&d.key)
                .map(|(s, _)| s.clone())
                .or_else(|| default.clone());
            let per_area: Map<String, Value> = AREAS
                .iter()
                .zip(d.per_area)
                .map(|((id, _), n)| ((*id).to_string(), json!(n)))
                .collect();
            json!({
                "key": d.key,
                "name": name,
                "vid": d.vid, "pid": d.pid,
                "commands": d.commands,
                "perArea": Value::Object(per_area),
                "kind": d.kind.as_str(),
                "target": target_json(target.as_ref()),
                "default": target_json(default.as_ref()),
                "isDefault": target == default,
            })
        })
        .collect()
}

/// One of their controls in words, naming their device: "Thrust Master Warthog Joystick Button 5".
pub fn their_control_text(c: &Control, order: &VjoyOrder) -> String {
    match kind_of(&c.device) {
        Kind::Stick | Kind::Gamepad => {
            format!("{} {}", device_name(&c.device), offer::joy_text(&c.key))
        }
        _ => offer::control_text(c, order),
    }
}

/// One slot split for the command list's two columns (Keyboard, Controller): which column it
/// belongs in, the device named once, and the control without the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotParts {
    /// True for the Controller column (a stick, a pad, vJoy, the mouse); false for the Keyboard
    /// column (every part is a key).
    pub controller: bool,
    /// "vJoy 1", "Thrust Master Warthog Joystick"; "" for keys and the mouse.
    pub device: String,
    /// "Button 4 + Button 12", "Left Control + L", "Mouse 1".
    pub control: String,
}

impl SlotParts {
    /// "vJoy 1 · Button 4 + Button 12"; the control alone when there is no device to name.
    pub fn text(&self) -> String {
        if self.device.is_empty() {
            self.control.clone()
        } else {
            format!("{} \u{b7} {}", self.device, self.control)
        }
    }
}

/// (device, control) of one control, each in words.
fn part_texts(c: &Control, order: &VjoyOrder) -> (String, String) {
    match kind_of(&c.device) {
        Kind::Keyboard => (String::new(), keys::display_name(&c.key)),
        Kind::Mouse => (String::new(), spaced(&c.key)),
        Kind::Vjoy => (
            format!("vJoy {}", order.vjoy_for(c.device_index)),
            offer::joy_text(&c.key),
        ),
        Kind::Gamepad => ("Gamepad".to_string(), offer::joy_text(&c.key)),
        Kind::Stick => (device_name(&c.device), offer::joy_text(&c.key)),
    }
}

/// A slot split into column, device (named once, however many parts it has) and control.
pub fn slot_parts(slot: &Slot, order: &VjoyOrder) -> SlotParts {
    let mut devices: Vec<String> = Vec::new();
    let mut controls: Vec<String> = Vec::new();
    let mut controller = false;
    for c in slot.modifiers.iter().chain(std::iter::once(&slot.control)) {
        controller |= kind_of(&c.device) != Kind::Keyboard;
        let (device, control) = part_texts(c, order);
        if !device.is_empty() && !devices.contains(&device) {
            devices.push(device);
        }
        controls.push(control);
    }
    SlotParts {
        controller,
        device: devices.join(" + "),
        control: controls.join(" + "),
    }
}

/// What one of their controls becomes: the same control on the user's device, the same key or
/// vJoy control, or None when it is left empty (or their stick has no swap yet).
pub fn mine_control_text(
    c: &Control,
    order: &VjoyOrder,
    swaps: &HashMap<String, (Swap, bool)>,
) -> Option<String> {
    match kind_of(&c.device) {
        Kind::Stick | Kind::Gamepad => match swaps.get(&device_key(&c.device, c.device_index)) {
            Some((Swap::Device(m), _)) => {
                Some(format!("{} on {}", offer::joy_text(&c.key), m.name))
            }
            _ => None,
        },
        _ => Some(offer::control_text(c, order)),
    }
}

/// A slot of theirs in words, modifiers first.
pub fn their_slot_text(slot: &Slot, order: &VjoyOrder) -> String {
    let mut parts: Vec<String> = slot
        .modifiers
        .iter()
        .map(|m| their_control_text(m, order))
        .collect();
    parts.push(their_control_text(&slot.control, order));
    parts.join(" + ")
}

/// A slot after the swap, or None when any part of it is left empty.
pub fn mine_slot_text(
    slot: &Slot,
    order: &VjoyOrder,
    swaps: &HashMap<String, (Swap, bool)>,
) -> Option<String> {
    let mut parts = Vec::new();
    for c in slot.modifiers.iter().chain(std::iter::once(&slot.control)) {
        parts.push(mine_control_text(c, order, swaps)?);
    }
    Some(parts.join(" + "))
}

/// The control the user's device would report for one of their stick controls, in the shape of
/// the host's `controlPressed` (for `control_text::from_heard`). None for a key name that is not a
/// stick control.
pub fn heard_for(c: &Control, mine: &Mine) -> Option<Value> {
    let mut heard = json!({
        "device": mine.guid, "deviceName": mine.name, "vid": mine.vid, "pid": mine.pid,
        "isVjoy": false,
    });
    match offer::parse_joy_key(&c.key)? {
        JoyControl::Button(id) => {
            heard["kind"] = json!("button");
            heard["id"] = json!(id);
        }
        JoyControl::Hat(id, direction) => {
            heard["kind"] = json!("hat");
            heard["id"] = json!(id);
            heard["direction"] = json!(direction);
        }
        JoyControl::Axis(id) => {
            heard["kind"] = json!("axis");
            heard["id"] = json!(id);
        }
        JoyControl::Half(id, end) => {
            heard["kind"] = json!("axis");
            heard["id"] = json!(id);
            heard["half"] = json!(if end == "upper" { "pos" } else { "neg" });
        }
    }
    Some(heard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_names_and_kinds() {
        let m = Mappings::new();
        assert_eq!(
            vid_pid("231d0200", &m),
            Some(("231D".to_string(), "0200".to_string()))
        );
        assert_eq!(vid_pid("ThrustMasterWarthogJoystick", &m), None);
        assert_eq!(kind_of("vJoy"), Kind::Vjoy);
        assert_eq!(kind_of("GamePad"), Kind::Gamepad);
        assert_eq!(hex4(Some(&json!(0x44f))), "044F");
        assert_eq!(hex4(Some(&json!("0x231d"))), "231D");
        assert_eq!(hex4(Some(&json!("zz"))), "");
    }

    /// Fails on the old code: `their_devices` (and so Properties) listed most used first, so the
    /// vJoy with more commands came first and a stick could sit between the two vJoy lines
    /// (here [vJoy:1, stick, vJoy:0]); the approved pictures keep them together, vJoy 1 first.
    #[test]
    fn vjoy_lines_sit_together_in_number_order_at_the_first_ones_place() {
        let button = |id: &str, device: &str, index: Option<u32>| {
            let at = index.map_or(String::new(), |i| format!(" DeviceIndex=\"{i}\""));
            format!("<{id}><Primary Device=\"{device}\"{at} Key=\"Joy_1\" /></{id}>")
        };
        let mut xml = String::from("<Root PresetName=\"T\">");
        for id in ["CmdA", "CmdB", "CmdC"] {
            xml += &button(id, "vJoy", Some(1)); // vJoy 2: 3 commands
        }
        for id in ["CmdD", "CmdE"] {
            xml += &button(id, "ThrustMasterWarthogJoystick", None); // a stick: 2
        }
        xml += &button("CmdF", "vJoy", Some(0)); // vJoy 1: 1 command
        xml += "</Root>";
        let file = crate::binds::parse(&xml).unwrap();
        let commands: Vec<(String, Command)> = file
            .commands
            .into_iter()
            .map(|c| ("ship".to_string(), c))
            .collect();
        let keys: Vec<String> = their_devices(&commands, &Mappings::new())
            .into_iter()
            .map(|d| d.key)
            .collect();
        assert_eq!(
            keys,
            ["vJoy:0", "vJoy:1", "ThrustMasterWarthogJoystick:0"],
            "{keys:?}"
        );
    }
}
