// SPDX-License-Identifier: GPL-3.0-only
//! What Gremlin can offer for a command (S17): decides, per command, from the game's controls.
//!
//! Offered: a keyboard key (with its modifier keys), a vJoy button (with a vJoy button as
//! modifier), a vJoy hat direction (05 S185) and one half of a vJoy axis (05 S186). Not offered,
//! each with its reason: a mouse button (not in step 1), a physical stick, nothing, a key Gremlin
//! can't send, a modifier on another kind of device.

use crate::binds::{Command, Control, Slot};
use crate::keys::{self, KeyLookup};
use crate::vjoy_order::VjoyOrder;
use serde_json::{json, Value};

/// What kind of control the user must press for the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// A button, or a hat direction counted as a button.
    Button,
    /// An axis (the command is a whole vJoy axis).
    Axis,
}

/// One output Gremlin makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Key {
        scan: u8,
        extended: bool,
    },
    Button {
        vjoy: u32,
        id: u32,
    },
    Hat {
        vjoy: u32,
        id: u32,
        direction: &'static str,
    },
    Axis {
        vjoy: u32,
        id: u32,
        end: Option<&'static str>,
    },
}

/// What can be offered for one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The slot it was made from: "primary", "secondary" or "binding".
    pub slot: &'static str,
    pub need: Need,
    pub steps: Vec<Step>,
}

impl Plan {
    /// "keyboard" or "vjoy" (the `offer` of list_commands).
    pub fn offer(&self) -> &'static str {
        if self.steps.iter().all(|s| matches!(s, Step::Key { .. })) {
            "keyboard"
        } else {
            "vjoy"
        }
    }

    /// The `actions` of the binding request (CONTRACT section 3).
    pub fn actions(&self) -> Vec<Value> {
        if self.offer() == "keyboard" {
            let keys: Vec<Value> = self
                .steps
                .iter()
                .filter_map(|s| match s {
                    Step::Key { scan, extended } => {
                        Some(json!({"scanCode": scan, "extended": extended}))
                    }
                    _ => None,
                })
                .collect();
            return vec![json!({"type": "map-to-keyboard", "keys": keys})];
        }
        self.steps
            .iter()
            .filter_map(|s| match s {
                Step::Button { vjoy, id } => {
                    Some(json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "button", "id": id}))
                }
                Step::Hat { vjoy, id, direction } => Some(
                    json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "hat", "id": id, "direction": direction}),
                ),
                Step::Axis { vjoy, id, end: None } => {
                    Some(json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "axis", "id": id}))
                }
                Step::Axis { vjoy, id, end: Some(end) } => Some(
                    json!({"type": "map-to-vjoy", "vjoy": vjoy, "kind": "axis", "id": id, "buttonEnd": end}),
                ),
                Step::Key { .. } => None,
            })
            .collect()
    }
}

/// What a joystick key name of the game's file means (vJoy and physical sticks use the same names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoyControl {
    Button(u32),
    Hat(u32, &'static str),
    Half(u32, &'static str),
    Axis(u32),
}

/// `XAxis` .. `VAxis` -> 1 .. 8.
pub fn axis_number(name: &str) -> Option<u32> {
    match name {
        "XAxis" => Some(1),
        "YAxis" => Some(2),
        "ZAxis" => Some(3),
        "RXAxis" => Some(4),
        "RYAxis" => Some(5),
        "RZAxis" => Some(6),
        "UAxis" => Some(7),
        "VAxis" => Some(8),
        _ => None,
    }
}

/// `Joy_5`, `Joy_POV1Up`, `Joy_XAxis`, `Pos_Joy_RXAxis` -> what it is; None for any other name.
pub fn parse_joy_key(key: &str) -> Option<JoyControl> {
    let (half, rest) = if let Some(r) = key.strip_prefix("Pos_") {
        (Some("upper"), r)
    } else if let Some(r) = key.strip_prefix("Neg_") {
        (Some("lower"), r)
    } else {
        (None, key)
    };
    let tail = rest.strip_prefix("Joy_")?;
    if let Some(pov) = tail.strip_prefix("POV") {
        if half.is_some() {
            return None;
        }
        let mut chars = pov.chars();
        let n = chars.next()?.to_digit(10)?;
        if !(1..=4).contains(&n) {
            return None;
        }
        let direction = match chars.as_str() {
            "Up" => "north",
            "Right" => "east",
            "Down" => "south",
            "Left" => "west",
            _ => return None,
        };
        return Some(JoyControl::Hat(n, direction));
    }
    if let Some(n) = axis_number(tail) {
        return Some(match half {
            Some(end) => JoyControl::Half(n, end),
            None => JoyControl::Axis(n),
        });
    }
    if half.is_some() {
        return None;
    }
    let id = tail.parse::<u32>().ok().filter(|n| (1..=128).contains(n))?;
    Some(JoyControl::Button(id))
}

fn device_text(c: &Control) -> String {
    format!("\"{}\"", c.device)
}

fn plan_keys(slot: &Slot) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for m in &slot.modifiers {
        if m.device != "Keyboard" {
            return Err(format!(
                "The key is held with a modifier on {}, which Gremlin can't combine with a key.",
                device_text(m)
            ));
        }
        steps.push(one_key(&m.key)?);
    }
    steps.push(one_key(&slot.control.key)?);
    Ok(steps)
}

fn one_key(name: &str) -> Result<Step, String> {
    match keys::lookup(name) {
        KeyLookup::Key(k) => Ok(Step::Key {
            scan: k.scan,
            extended: k.extended,
        }),
        KeyLookup::NoCounterpart(why) => Err(format!(
            "{} has no key Gremlin can send. {}",
            keys::display_name(name),
            why
        )),
        KeyLookup::Unknown => Err(format!(
            "Gremlin does not know the key name {name} from the game's file."
        )),
    }
}

fn plan_vjoy(slot: &Slot, axis_slot: bool, order: &VjoyOrder) -> Result<(Need, Vec<Step>), String> {
    let mut steps = Vec::new();
    for m in &slot.modifiers {
        let id = match (m.device.as_str(), parse_joy_key(&m.key)) {
            ("vJoy", Some(JoyControl::Button(id))) => Some(id),
            _ => None,
        };
        let Some(id) = id else {
            return Err(format!(
                "The control is held with a modifier ({} {}) that is not a vJoy button, which Gremlin can't combine with it.",
                m.device, m.key
            ));
        };
        steps.push(Step::Button {
            vjoy: order.vjoy_for(m.device_index),
            id,
        });
    }
    let vjoy = order.vjoy_for(slot.control.device_index);
    let Some(control) = parse_joy_key(&slot.control.key) else {
        return Err(format!(
            "Gremlin does not know the vJoy control {} from the game's file.",
            slot.control.key
        ));
    };
    let need = match control {
        JoyControl::Button(id) => {
            steps.push(Step::Button { vjoy, id });
            Need::Button
        }
        JoyControl::Hat(id, direction) => {
            steps.push(Step::Hat {
                vjoy,
                id,
                direction,
            });
            Need::Button
        }
        JoyControl::Half(id, end) => {
            steps.push(Step::Axis {
                vjoy,
                id,
                end: Some(end),
            });
            Need::Button
        }
        JoyControl::Axis(id) => {
            if !axis_slot {
                return Err(
                    "A button command is bound to a whole axis; Gremlin can't send that."
                        .to_string(),
                );
            }
            steps.push(Step::Axis {
                vjoy,
                id,
                end: None,
            });
            Need::Axis
        }
    };
    Ok((need, steps))
}

/// The plan for one slot of a command (`name` = "primary", "secondary" or "binding").
pub fn plan_slot(slot: &Slot, name: &'static str, order: &VjoyOrder) -> Result<Plan, String> {
    let axis_slot = name == "binding";
    match slot.control.device.as_str() {
        "Keyboard" => Ok(Plan {
            slot: name,
            need: Need::Button,
            steps: plan_keys(slot)?,
        }),
        "Mouse" => Err("A mouse button can't be offered in this version.".to_string()),
        "vJoy" => {
            let (need, steps) = plan_vjoy(slot, axis_slot, order)?;
            Ok(Plan {
                slot: name,
                need,
                steps,
            })
        }
        _ => Err(format!(
            "Only on {}, a physical stick or pad. Gremlin sends only keys and vJoy controls.",
            device_text(&slot.control)
        )),
    }
}

/// The plan for a command: the first slot (Primary, Secondary, then an axis Binding) that Gremlin
/// can send. When none can, the reason of the first bound slot, or "Not bound in the game.".
pub fn plan_command(command: &Command, order: &VjoyOrder) -> Result<Plan, String> {
    let slots = command.bound_slots();
    if slots.is_empty() {
        return Err("Not bound in the game.".to_string());
    }
    let mut first_reason: Option<String> = None;
    for (name, slot) in slots {
        match plan_slot(slot, name, order) {
            Ok(plan) => return Ok(plan),
            Err(reason) => {
                if first_reason.is_none() {
                    first_reason = Some(reason);
                }
            }
        }
    }
    Err(first_reason.unwrap_or_else(|| "Not bound in the game.".to_string()))
}

/// How the game's control reads to the user: "Left Control + L", "vJoy 2 Button 5", "Mouse 1".
pub fn control_text(c: &Control, order: &VjoyOrder) -> String {
    match c.device.as_str() {
        "Keyboard" => keys::display_name(&c.key),
        "vJoy" => {
            let vjoy = order.vjoy_for(c.device_index);
            match parse_joy_key(&c.key) {
                Some(JoyControl::Button(id)) => format!("vJoy {vjoy} Button {id}"),
                Some(JoyControl::Hat(id, d)) => format!("vJoy {vjoy} Hat {id} {d}"),
                Some(JoyControl::Half(id, end)) => format!("vJoy {vjoy} Axis {id} ({end} half)"),
                Some(JoyControl::Axis(id)) => format!("vJoy {vjoy} Axis {id}"),
                None => format!("vJoy {vjoy} {}", c.key),
            }
        }
        "Mouse" => crate::util::spaced(&c.key),
        other => format!("{other} {}", c.key),
    }
}

/// A slot as text: modifiers first, joined with " + ".
pub fn slot_text(slot: &Slot, order: &VjoyOrder) -> String {
    let mut parts: Vec<String> = slot
        .modifiers
        .iter()
        .map(|m| control_text(m, order))
        .collect();
    parts.push(control_text(&slot.control, order));
    parts.join(" + ")
}

/// Describes binding actions in words, for "now" and "was" and the preview lists.
pub fn describe_actions(actions: &[Value]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for a in actions {
        let kind = a.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "map-to-keyboard" {
            let names: Vec<String> = a
                .get("keys")
                .and_then(Value::as_array)
                .map(|ks| {
                    ks.iter()
                        .map(|k| {
                            let scan = k
                                .get("scanCode")
                                .and_then(Value::as_u64)
                                .and_then(|s| u8::try_from(s).ok())
                                .unwrap_or(0);
                            let ext = k.get("extended").and_then(Value::as_bool).unwrap_or(false);
                            keys::name_of_scan(scan, ext)
                                .unwrap_or_else(|| format!("key 0x{scan:02X}"))
                        })
                        .collect()
                })
                .unwrap_or_default();
            parts.push(format!("Map to Keyboard: {}", names.join(" + ")));
        } else if kind == "map-to-vjoy" {
            let n = |k: &str| a.get(k).and_then(Value::as_u64).unwrap_or(0);
            let what = a.get("kind").and_then(Value::as_str).unwrap_or("");
            let mut text = match what {
                "hat" => format!(
                    "vJoy {} Hat {} {}",
                    n("vjoy"),
                    n("id"),
                    a.get("direction").and_then(Value::as_str).unwrap_or("")
                ),
                "axis" => format!("vJoy {} Axis {}", n("vjoy"), n("id")),
                _ => format!("vJoy {} Button {}", n("vjoy"), n("id")),
            };
            if let Some(end) = a.get("buttonEnd").and_then(Value::as_str) {
                text.push_str(&format!(" ({end} half)"));
            }
            parts.push(format!("Map to vJoy: {text}"));
        }
    }
    parts.join("; ")
}

/// A stick control without its device: "Button 12", "Hat 1 north", "Axis 1", "Axis 4 (upper half)".
pub fn joy_text(key: &str) -> String {
    match parse_joy_key(key) {
        Some(JoyControl::Button(id)) => format!("Button {id}"),
        Some(JoyControl::Hat(id, d)) => format!("Hat {id} {d}"),
        Some(JoyControl::Half(id, end)) => format!("Axis {id} ({end} half)"),
        Some(JoyControl::Axis(id)) => format!("Axis {id}"),
        None => crate::util::spaced(key),
    }
}
