// SPDX-License-Identifier: GPL-3.0-only
//! A heard control in Elite's own words: the `Device`, `DeviceIndex` and `Key` text Rebind in
//! Elite writes into a keybinds file (S27). Elite knowledge only; no I/O.
//!
//! The heard control is the bridge's `controlPressed` JSON: `device` (the device's id),
//! `kind` (`key`, `mouse`, `button`, `axis`, `hat`), `id`, and as the kind needs: `extended`
//! (a key), `direction` (a hat, `north` ... `north-west`), `half` (`pos` / `neg`, half an axis),
//! `isVjoy` + `vjoyId` (a vJoy device), `vid` + `pid` (a stick), `modifiers` (a list of heard
//! controls held with it).
//!
//! The names, and where each comes from:
//! - Keyboard: `Device="Keyboard"`, no `DeviceIndex`, `Key_*` from the key table (keys.rs).
//! - Mouse: `Device="Mouse"`, `Mouse_<n>` (fixture `Custom.4.2.binds`: `Mouse_1` .. `Mouse_3`).
//! - vJoy: `Device="vJoy"` with `DeviceIndex` always written (fixture: every vJoy row carries
//!   it, even 0), or the name the user's file already gives that vJoy device.
//! - A stick: the 8 hex digits vendor id then product id, upper case (`231D0200`; research
//!   editing.md: BindForge, EliteBindings), or the name the user's file already gives it
//!   (fixture: `ThrustMasterWarthogJoystick`). `DeviceIndex` only for two sticks of one model.
//! - Keys: `Joy_<n>` (1-based), `Joy_POV<n>Up/Right/Down/Left`, `Joy_XAxis` .. `Joy_VAxis`,
//!   `Pos_` / `Neg_` for half an axis (fixture and research editing.md, JoystickGobloon).

use crate::keys;
use serde_json::Value;

/// One control in Elite's words: `Device="vJoy" DeviceIndex="1" Key="Joy_5"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub device: String,
    /// Written only when set.
    pub device_index: Option<u32>,
    pub key: String,
}

/// What one slot (Primary, Secondary or Binding) is given: the control and the modifiers held
/// with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlText {
    pub device: String,
    pub device_index: Option<u32>,
    pub key: String,
    pub modifiers: Vec<Part>,
}

/// Elite's text for an empty slot.
pub const NO_DEVICE: &str = "{NoDevice}";
/// Most modifiers Elite keeps with one control (research editing.md, BindForge: cap 3).
pub const MAX_MODIFIERS: usize = 3;

impl ControlText {
    /// An empty slot: `Device="{NoDevice}" Key=""`.
    pub fn none() -> ControlText {
        ControlText {
            device: NO_DEVICE.to_string(),
            device_index: None,
            key: String::new(),
            modifiers: Vec::new(),
        }
    }

    /// True for the empty slot.
    pub fn is_none(&self) -> bool {
        self.device == NO_DEVICE
    }

    /// The main control as a [`Part`].
    pub fn part(&self) -> Part {
        Part {
            device: self.device.clone(),
            device_index: self.device_index,
            key: self.key.clone(),
        }
    }

    fn from_part(main: Part, modifiers: Vec<Part>) -> ControlText {
        ControlText {
            device: main.device,
            device_index: main.device_index,
            key: main.key,
            modifiers,
        }
    }
}

/// One of the user's devices, as the host knows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceId {
    /// The device's id, as `controlPressed`'s `device` gives it.
    pub guid: String,
    pub vid: u16,
    pub pid: u16,
    /// For a vJoy device: Elite's `DeviceIndex` for it (vjoy_order.rs). For a stick: its place
    /// among the sticks of the same model in Elite's order, when known.
    pub device_index: Option<u32>,
    /// The `Device` text the user's own file already uses for this device, when it uses a name
    /// rather than the hex form (`ThrustMasterWarthogJoystick`, `vJoy`).
    pub elite_name: Option<String>,
}

fn u64_of(v: &Value, field: &str) -> Option<u64> {
    let item = v.get(field)?;
    item.as_u64().or_else(|| {
        item.as_str()
            .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
    })
}

fn flag(v: &Value, field: &str) -> bool {
    match v.get(field) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_u64().is_some_and(|n| n != 0),
        _ => false,
    }
}

/// The heard input's number: `id`, or the first of `identifier`.
fn number(heard: &Value) -> Option<u64> {
    heard.get("id").and_then(Value::as_u64).or_else(|| {
        heard
            .get("identifier")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_u64)
    })
}

/// A key's extended flag: `extended`, or the second of `identifier`.
fn extended(heard: &Value) -> bool {
    flag(heard, "extended")
        || heard
            .get("identifier")
            .and_then(Value::as_array)
            .and_then(|a| a.get(1))
            .and_then(Value::as_u64)
            .is_some_and(|n| n != 0)
}

/// Axis 1..8 in DirectInput's order -> Elite's axis name (the reverse of offer.rs `axis_number`).
fn axis_name(id: u64) -> Option<&'static str> {
    Some(match id {
        1 => "XAxis",
        2 => "YAxis",
        3 => "ZAxis",
        4 => "RXAxis",
        5 => "RYAxis",
        6 => "RZAxis",
        7 => "UAxis",
        8 => "VAxis",
        _ => return None,
    })
}

/// The `Joy_*` key of a stick or vJoy control.
fn joy_key(heard: &Value, kind: &str) -> Result<String, String> {
    let id = number(heard).ok_or("The pressed control has no number.")?;
    match kind {
        // ASSUMED, check in the game: Gremlin's button numbers start at 1, as Elite's Joy_N do
        // (offer.rs writes Joy_<id> for vJoy buttons with the same numbers).
        "button" => {
            if id == 0 || id > 128 {
                return Err(format!("Button {id} has no name in Elite."));
            }
            Ok(format!("Joy_{id}"))
        }
        "axis" => {
            let name = axis_name(id).ok_or(format!("Axis {id} has no name in Elite."))?;
            let half = heard.get("half").and_then(Value::as_str).unwrap_or("");
            let prefix = match half {
                "" => "",
                "pos" | "high" => "Pos_",
                "neg" | "low" => "Neg_",
                other => return Err(format!("\"{other}\" is not half of an axis.")),
            };
            Ok(format!("{prefix}Joy_{name}"))
        }
        "hat" => {
            if id == 0 || id > 4 {
                return Err(format!("Hat {id} has no name in Elite."));
            }
            let direction = heard
                .get("direction")
                .and_then(Value::as_str)
                .ok_or("Press the hat in one direction.")?;
            let side = match direction.to_ascii_lowercase().as_str() {
                "north" | "up" => "Up",
                "east" | "right" => "Right",
                "south" | "down" => "Down",
                "west" | "left" => "Left",
                _ => {
                    return Err(
                        "Elite has no name for a diagonal: press the hat straight up, down, left or right."
                            .to_string(),
                    )
                }
            };
            Ok(format!("Joy_POV{id}{side}"))
        }
        other => Err(format!("A {other} can't be written to Elite.")),
    }
}

fn keyboard_part(heard: &Value) -> Result<Part, String> {
    let scan = number(heard).ok_or("The pressed key has no scan code.")?;
    let scan = u8::try_from(scan).map_err(|_| format!("Scan code {scan} is not a key."))?;
    let name = keys::elite_name_of_scan(scan, extended(heard))
        .ok_or("Elite has no name for this key Gremlin can send.")?;
    Ok(Part {
        device: "Keyboard".to_string(),
        device_index: None,
        key: name.to_string(),
    })
}

fn mouse_part(heard: &Value) -> Result<Part, String> {
    let id = number(heard).ok_or("The pressed mouse button has no number.")?;
    // Gremlin's mouse numbers (core output.rs MouseButton): Left 1, Right 2, Middle 3,
    // Forward 4, Back 5, WheelUp 10, WheelDown 11. Elite's Mouse_1..3 are left, right, middle
    // (fixture). UNVERIFIED in the game: whether Elite's Mouse_4 is Gremlin's Forward (4) or
    // Back (5); written as the same number until checked. The wheel's name in Elite is not
    // known, so it is refused rather than guessed.
    match id {
        1..=5 => Ok(Part {
            device: "Mouse".to_string(),
            device_index: None,
            key: format!("Mouse_{id}"),
        }),
        10 | 11 => Err("Elite's name for the mouse wheel isn't known yet.".to_string()),
        other => Err(format!("Mouse button {other} has no name in Elite.")),
    }
}

fn vjoy_part(heard: &Value, kind: &str, devices: &[DeviceId]) -> Result<Part, String> {
    let guid = heard.get("device").and_then(Value::as_str).unwrap_or("");
    let known = devices.iter().find(|d| !guid.is_empty() && d.guid == guid);
    let vjoy = u64_of(heard, "vjoyId");
    let device_index = match known.and_then(|d| d.device_index) {
        Some(i) => i,
        // The default order (vjoy_order.rs): Elite's device index N is vJoy N + 1.
        None => {
            let n = vjoy.ok_or("The vJoy device's number is not known.")?;
            let n = u32::try_from(n).map_err(|_| format!("vJoy {n} is not a vJoy device."))?;
            n.checked_sub(1)
                .ok_or(format!("vJoy {n} is not a vJoy device."))?
        }
    };
    let device = known
        .and_then(|d| d.elite_name.clone())
        .unwrap_or_else(|| "vJoy".to_string());
    Ok(Part {
        device,
        device_index: Some(device_index),
        key: joy_key(heard, kind)?,
    })
}

fn stick_part(heard: &Value, kind: &str, devices: &[DeviceId]) -> Result<Part, String> {
    let guid = heard.get("device").and_then(Value::as_str).unwrap_or("");
    let known = devices.iter().find(|d| !guid.is_empty() && d.guid == guid);
    let (vid, pid) = match known {
        Some(d) if d.vid != 0 || d.pid != 0 => (d.vid, d.pid),
        _ => {
            let vid = u64_of(heard, "vid").and_then(|v| u16::try_from(v).ok());
            let pid = u64_of(heard, "pid").and_then(|v| u16::try_from(v).ok());
            match (vid, pid) {
                (Some(v), Some(p)) => (v, p),
                _ => return Err("This stick's vendor and product ids are not known.".to_string()),
            }
        }
    };
    let same_model = devices
        .iter()
        .filter(|d| d.vid == vid && d.pid == pid)
        .count();
    // Elite tells two sticks of one model apart with DeviceIndex (research editing.md,
    // JoystickGobloon). UNVERIFIED in the game: whether a lone stick may leave it off (written
    // without it, as BindForge and EliteBindings write a lone stick).
    let device_index =
        if same_model > 1 {
            Some(known.and_then(|d| d.device_index).ok_or(
                "Two sticks of the same model: which one Elite counts first isn't known yet.",
            )?)
        } else {
            None
        };
    let device = known
        .and_then(|d| d.elite_name.clone())
        .unwrap_or_else(|| format!("{vid:04X}{pid:04X}"));
    Ok(Part {
        device,
        device_index,
        key: joy_key(heard, kind)?,
    })
}

fn part_of(heard: &Value, devices: &[DeviceId]) -> Result<Part, String> {
    let kind = heard
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("The pressed control has no kind.")?;
    match kind {
        "key" => keyboard_part(heard),
        "mouse" => mouse_part(heard),
        "button" | "axis" | "hat" => {
            if flag(heard, "isVjoy") {
                vjoy_part(heard, kind, devices)
            } else {
                stick_part(heard, kind, devices)
            }
        }
        other => Err(format!("A {other} can't be written to Elite.")),
    }
}

/// A heard control (the bridge's `controlPressed` JSON, with `modifiers` for the held ones) in
/// Elite's words. `devices` are the user's devices with their ids.
pub fn from_heard(heard: &Value, devices: &[DeviceId]) -> Result<ControlText, String> {
    let main = part_of(heard, devices)?;
    let mut modifiers = Vec::new();
    if let Some(list) = heard.get("modifiers").and_then(Value::as_array) {
        if list.len() > MAX_MODIFIERS {
            return Err(format!(
                "Elite keeps at most {MAX_MODIFIERS} controls held with another."
            ));
        }
        for m in list {
            let part = part_of(m, devices)?;
            if part == main || modifiers.contains(&part) {
                continue;
            }
            modifiers.push(part);
        }
    }
    Ok(ControlText::from_part(main, modifiers))
}
