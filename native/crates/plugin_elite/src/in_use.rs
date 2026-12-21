// SPDX-License-Identifier: GPL-3.0-only
//! "Already used" (U7): is a control already used by another command in the keybinds?
//!
//! The control comes in one of two shapes:
//! - what Map to Control would send: a `map-to-keyboard` or `map-to-vjoy` action (the key or the
//!   vJoy control the game hears), or
//! - a control the user pressed for Rebind (the host's `controlPressed`: a key, a vJoy control,
//!   or a stick button with its VID and PID).
//!
//! Both are reduced to one "sign" and compared with every bound slot of the keybinds. A command
//! counts when it is in the same area, or when either of the two is in General (General is
//! heard everywhere). The answer names the command, its area and the control in words, for the
//! amber box "Button 5 is already used by Cargo Scoop in Ship."

use crate::binds::{Command, Slot};
use crate::commands::{self, AREAS};
use crate::hardware::{self, hex4, Kind, Mappings};
use crate::offer::{self, JoyControl};
use crate::vjoy_order::VjoyOrder;
use serde_json::{json, Value};

/// The sign of a list of binding actions: `key:<scan>:<ext>` for each key (in order, joined with
/// '+'), `vjoy:<n>:<kind>:<id>:<direction>:<end>` for a vJoy control.
fn sign_of_actions(actions: &[Value]) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for a in actions {
        let text = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match a.get("type").and_then(Value::as_str) {
            Some("map-to-keyboard") => {
                for k in a
                    .get("keys")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let scan = k.get("scanCode").and_then(Value::as_u64)?;
                    let ext = k.get("extended").and_then(Value::as_bool).unwrap_or(false);
                    parts.push(format!("key:{scan}:{ext}"));
                }
            }
            Some("map-to-vjoy") => parts.push(format!(
                "vjoy:{}:{}:{}:{}:{}",
                a.get("vjoy").and_then(Value::as_u64)?,
                text("kind"),
                a.get("id").and_then(Value::as_u64)?,
                text("direction"),
                text("buttonEnd"),
            )),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("+"))
}

/// The sign of a pressed control (`controlPressed`).
fn sign_of_heard(heard: &Value) -> Option<String> {
    let kind = heard.get("kind").and_then(Value::as_str)?;
    let text = |k: &str| {
        heard
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    if kind == "key" {
        let scan = heard
            .get("scanCode")
            .or_else(|| heard.get("id"))
            .and_then(Value::as_u64)?;
        let ext = heard
            .get("extended")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        return Some(format!("key:{scan}:{ext}"));
    }
    let id = heard.get("id").and_then(Value::as_u64)?;
    if heard.get("isVjoy").and_then(Value::as_bool) == Some(true) {
        let vjoy = heard.get("vjoyId").and_then(Value::as_u64)?;
        return Some(format!(
            "vjoy:{vjoy}:{kind}:{id}:{}:{}",
            text("direction"),
            text("half")
        ));
    }
    let (vid, pid) = (hex4(heard.get("vid")), hex4(heard.get("pid")));
    if vid.is_empty() || pid.is_empty() {
        return None;
    }
    Some(format!(
        "stick:{vid}{pid}:{kind}:{id}:{}:{}",
        text("direction"),
        text("half")
    ))
}

/// The sign of the `control` argument, whichever shape it has.
pub fn sign_of_control(control: &Value) -> Option<String> {
    if control.get("type").is_some() {
        return sign_of_actions(std::slice::from_ref(control));
    }
    if let Some(list) = control.as_array() {
        return sign_of_actions(list);
    }
    sign_of_heard(control)
}

/// The sign of one bound slot of the keybinds.
pub(crate) fn sign_of_slot(
    slot: &Slot,
    name: &'static str,
    order: &VjoyOrder,
    mappings: &Mappings,
) -> Option<String> {
    if let Ok(plan) = offer::plan_slot(slot, name, order) {
        return sign_of_actions(&plan.actions());
    }
    // A mouse button (the conflict list compares them; "Already used" never asks about one).
    if slot.control.device == "Mouse" {
        let mut sign = format!("mouse:{}", slot.control.key);
        for m in &slot.modifiers {
            sign.push_str(&format!("+{}:{}", m.device, m.key));
        }
        return Some(sign);
    }
    // A stick of the file: by VID and PID (no modifier support: Elite stick combinations are rare).
    let c = &slot.control;
    if !matches!(hardware::kind_of(&c.device), Kind::Stick | Kind::Gamepad)
        || !slot.modifiers.is_empty()
    {
        return None;
    }
    let (vid, pid) = hardware::vid_pid(&c.device, mappings)?;
    let (kind, id, direction, half) = match offer::parse_joy_key(&c.key)? {
        JoyControl::Button(id) => ("button", id, "", ""),
        JoyControl::Hat(id, d) => ("hat", id, d, ""),
        JoyControl::Axis(id) => ("axis", id, "", ""),
        JoyControl::Half(id, end) => ("axis", id, "", if end == "upper" { "pos" } else { "neg" }),
    };
    Some(format!("stick:{vid}{pid}:{kind}:{id}:{direction}:{half}"))
}

/// Can two commands of these areas be active together? General is heard everywhere, so it
/// overlaps every area; an empty area means "any". Used by "Already used" (the conflict list has
/// its own rule, `conflicts::situation`, S34).
pub(crate) fn overlap(a: &str, b: &str) -> bool {
    a.is_empty() || b.is_empty() || a == b || a == "general" || b == "general"
}

pub(crate) fn area_shown(area: &str) -> String {
    AREAS
        .iter()
        .find(|(id, _)| *id == area)
        .map_or(area.to_string(), |(_, shown)| (*shown).to_string())
}

/// The `in_use` reply: `{used:[{command, name, area, control}]}`, same area first.
/// `commands` are every command of the keybinds (all areas); `area` is the area of the command
/// being bound ("" = any); `except` is that command.
pub fn in_use(
    control: &Value,
    area: &str,
    except: &str,
    commands: &[&Command],
    order: &VjoyOrder,
    mappings: &Mappings,
) -> Value {
    let Some(want) = sign_of_control(control) else {
        return json!({"used": []});
    };
    let table = commands::table();
    let mut used: Vec<(bool, Value)> = Vec::new();
    for cmd in commands {
        if cmd.id == except {
            continue;
        }
        let info = table.info(&cmd.id);
        if !overlap(area, &info.area) {
            continue;
        }
        for (name, slot) in cmd.bound_slots() {
            if sign_of_slot(slot, name, order, mappings).as_deref() == Some(want.as_str()) {
                let text = match hardware::kind_of(&slot.control.device) {
                    Kind::Stick | Kind::Gamepad => offer::joy_text(&slot.control.key),
                    _ => offer::slot_text(slot, order),
                };
                used.push((
                    info.area == area,
                    json!({
                        "command": cmd.id, "name": info.name,
                        "area": area_shown(&info.area), "control": text,
                    }),
                ));
                break;
            }
        }
    }
    used.sort_by_key(|(same, _)| !*same);
    json!({"used": used.into_iter().map(|(_, v)| v).collect::<Vec<_>>()})
}
