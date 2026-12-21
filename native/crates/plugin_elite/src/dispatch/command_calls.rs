// SPDX-License-Identifier: GPL-3.0-only
//! The command calls: `list_commands`, `find`, `make_binding`, the vJoy Order and `changes`.

use super::{area_index, err, text_arg, Cache, Plugin, Res, Set, Swaps};
use crate::binds::{Command, Shape};
use crate::commands::{self, CommandInfo, AREAS};
use crate::hardware;
use crate::offer::{self, Need};
use crate::vjoy_order::VjoyOrder;
use crate::{recommend, PLUGIN_ID};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

impl Plugin {
    /// `list_commands {area, keybinds?, devices?, linked?, recommended?}`. Rows of imported
    /// keybinds carry `theirs`, `mine` and `mineFrom` ("swap", "you", "empty", "recommended");
    /// rows of Elite's own keybinds carry them as null.
    pub(super) fn list_commands(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let order = self.order()?;
        let set = self.set_of(args)?;
        let swaps = match &set {
            Set::Imported(entry, _) => Some(self.swaps_of(entry, args)?),
            Set::Game(_) => None,
        };
        let accepted = self.accepted_unbound_ids()?;
        let mut cache = Cache::new();
        let (_, items) = self.area_commands(&set, idx, &mut cache)?;
        let table = commands::table();
        let area = AREAS[idx].0;

        // Groups: the table's order, "Other" last, groups it does not know by first appearance.
        let mut group_names: Vec<(usize, usize, String)> = Vec::new();
        for (pos, info, _) in &items {
            if !group_names.iter().any(|(_, _, g)| *g == info.group) {
                group_names.push((
                    table.group_rank(area, &info.group),
                    *pos,
                    info.group.clone(),
                ));
            }
        }
        group_names.sort();

        let mut groups = Vec::new();
        for (_, _, group) in group_names {
            let mut members: Vec<&(usize, CommandInfo, &Command)> =
                items.iter().filter(|(_, i, _)| i.group == group).collect();
            members.sort_by_key(|(pos, info, _)| {
                (
                    if info.order == 0 {
                        u32::MAX
                    } else {
                        info.order
                    },
                    *pos,
                )
            });
            let list: Vec<Value> = members
                .iter()
                .map(|(_, info, cmd)| {
                    let mut row = command_json(info, cmd, &order, swaps.as_ref());
                    let (t, m, from) = match &swaps {
                        Some(s) => theirs_row(cmd, &order, s, args),
                        None => (Value::Null, Value::Null, Value::Null),
                    };
                    row["theirs"] = t;
                    row["mine"] = m;
                    row["mineFrom"] = from;
                    row["acceptedUnbound"] =
                        json!(cmd.bound_slots().is_empty() && accepted.contains(&info.id));
                    row
                })
                .collect();
            groups.push(json!({"name": group, "commands": list}));
        }
        Ok(json!({"groups": groups}))
    }

    pub(super) fn find(&self, args: &Value) -> Res {
        let text = text_arg(args, "text").unwrap_or("").to_lowercase();
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            return Ok(json!({"matches": []}));
        }
        let set = self.set_of(args)?;
        let mut cache = Cache::new();
        let mut matches = Vec::new();
        for (idx, (area, _)) in AREAS.iter().enumerate() {
            let Ok((_, items)) = self.area_commands(&set, idx, &mut cache) else {
                continue;
            };
            for (_, info, _) in items {
                let hay = format!("{} {} {}", info.name, info.id, info.group).to_lowercase();
                if words.iter().all(|w| hay.contains(w)) {
                    matches.push(json!({
                        "area": area, "group": info.group, "id": info.id, "name": info.name,
                    }));
                }
            }
        }
        Ok(json!({"matches": matches}))
    }

    pub(super) fn make_binding(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let Some(command) = text_arg(args, "command") else {
            return Err(err("bad_request", "make_binding needs a command."));
        };
        let Some(input) = args.get("input").filter(|i| i.is_object()) else {
            return Err(err(
                "bad_request",
                "make_binding needs the control that was pressed.",
            ));
        };
        let order = self.order()?;
        let set = self.set_of(args)?;
        let mut cache = Cache::new();
        let (_, items) = self.area_commands(&set, idx, &mut cache)?;
        let Some((_, info, cmd)) = items.iter().find(|(_, i, _)| i.id == command) else {
            return Err(err(
                "not_found",
                format!(
                    "The command {command} is not in the {} keybinds.",
                    AREAS[idx].1
                ),
            ));
        };
        let plan = match offer::plan_command(cmd, &order) {
            Ok(plan) => plan,
            Err(reason) => return Ok(json!({"offer": "none", "reason": reason})),
        };
        let request = match binding_request(info, &plan, input, args) {
            Ok(r) => r,
            Err(reason) => return Ok(json!({"offer": "none", "reason": reason})),
        };
        Ok(request)
    }

    pub(super) fn vjoy_order_reply(&self) -> Res {
        let data = self.data()?;
        let stored = VjoyOrder::load(data);
        let mut seen: Vec<u32> = Vec::new();
        if let Ok(set) = self.set_named("") {
            for (_, cmd) in self.all_commands(&set) {
                for (_, slot) in cmd.bound_slots() {
                    for c in std::iter::once(&slot.control).chain(slot.modifiers.iter()) {
                        if c.device == "vJoy" && !seen.contains(&c.device_index) {
                            seen.push(c.device_index);
                        }
                    }
                }
            }
        }
        Ok(stored.with_seen(&seen).to_json())
    }

    pub(super) fn set_vjoy_order(&self, args: &Value) -> Res {
        let data = self.data()?;
        let order = VjoyOrder::from_args(args.get("devices")).map_err(|t| err("bad_order", t))?;
        order.save(data).map_err(|e| {
            err(
                "save_failed",
                format!("The vJoy order could not be saved ({e})."),
            )
        })?;
        Ok(order.to_json())
    }

    /// For each linked binding of the open profile: what it should send with these keybinds
    /// (S20; with `keybinds` also the "what changes in the open profile" of Make Active, S26).
    pub(super) fn changes(&self, args: &Value) -> Res {
        let linked = args
            .get("linked")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let order = self.order()?;
        let set = self.set_of(args)?;
        let found: HashMap<String, (CommandInfo, Command)> = self
            .all_commands(&set)
            .into_iter()
            .map(|(i, c)| (i.id.clone(), (i, c)))
            .collect();
        let mut changed = Vec::new();
        for item in &linked {
            let link = item.get("link");
            if link.and_then(|l| l.get("plugin")).and_then(Value::as_str) != Some(PLUGIN_ID) {
                continue;
            }
            let Some(command) = link.and_then(|l| l.get("command")).and_then(Value::as_str) else {
                continue;
            };
            let old_actions: Vec<Value> = item
                .get("actions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let was = offer::describe_actions(&old_actions);
            let Some((info, cmd)) = found.get(command) else {
                changed.push(json!({
                    "command": command, "name": crate::util::spaced(command),
                    "now": "The command is no longer in the game's keybinds.",
                    "was": was, "binding": Value::Null,
                }));
                continue;
            };
            let input = item.get("input").cloned().unwrap_or(Value::Null);
            let outcome = offer::plan_command(cmd, &order)
                .and_then(|plan| binding_request(info, &plan, &input, item).map(|b| (plan, b)));
            match outcome {
                Err(reason) => changed.push(json!({
                    "command": command, "name": info.name,
                    "now": reason, "was": was, "binding": Value::Null,
                })),
                Ok((plan, mut binding)) => {
                    let new_actions = plan.actions();
                    if normalise(&new_actions) == normalise(&old_actions) {
                        continue;
                    }
                    binding["replace"] = json!(true);
                    changed.push(json!({
                        "command": command, "name": info.name,
                        "now": offer::describe_actions(&new_actions), "was": was, "binding": binding,
                    }));
                }
            }
        }
        Ok(json!({"changed": changed}))
    }
}

/// (theirs, mine, mineFrom) of one command of imported keybinds. `args` may carry `linked` (the
/// open profile's linked bindings: a command the user mapped keeps its control, "you") and
/// `recommended` (`{command: text}` from `recommend`).
fn theirs_row(
    cmd: &Command,
    order: &VjoyOrder,
    swaps: &Swaps,
    args: &Value,
) -> (Value, Value, Value) {
    let slots = cmd.bound_slots();
    let theirs: Vec<String> = slots
        .iter()
        .map(|(_, s)| hardware::their_slot_text(s, order))
        .collect();
    let theirs = json!(theirs.join(", "));
    let linked = args
        .get("linked")
        .and_then(Value::as_array)
        .and_then(|list| {
            list.iter().find(|l| {
                let link = l.get("link");
                link.and_then(|k| k.get("plugin")).and_then(Value::as_str) == Some(PLUGIN_ID)
                    && link.and_then(|k| k.get("command")).and_then(Value::as_str)
                        == Some(cmd.id.as_str())
            })
        });
    if let Some(l) = linked {
        let input = l.get("input").cloned().unwrap_or(Value::Null);
        return (theirs, json!(recommend::input_text(&input)), json!("you"));
    }
    let mine: Vec<String> = slots
        .iter()
        .filter_map(|(_, s)| hardware::mine_slot_text(s, order, swaps))
        .collect();
    if !mine.is_empty() {
        return (theirs, json!(mine.join(", ")), json!("swap"));
    }
    if let Some(text) = args
        .get("recommended")
        .and_then(|r| r.get(&cmd.id))
        .and_then(Value::as_str)
    {
        return (theirs, json!(text), json!("recommended"));
    }
    (theirs, json!(""), json!("empty"))
}

/// One command row. `keyboard` and `controller` are the two columns: `{possible, items}` with
/// `items` `[{slot, device, control, text}]` (imported keybinds add `theirs` and `mine`).
/// `possible` false = blank cell; possible with no items = a dash. Keys go in `keyboard`, the
/// mouse, vJoy, sticks and pads in `controller`; an axis command takes no key.
fn command_json(
    info: &CommandInfo,
    cmd: &Command,
    order: &VjoyOrder,
    swaps: Option<&Swaps>,
) -> Value {
    let mut keyboard: Vec<Value> = Vec::new();
    let mut controller: Vec<Value> = Vec::new();
    let bound: Vec<Value> = cmd
        .bound_slots()
        .iter()
        .map(|(name, slot)| {
            let modifiers: Vec<&str> = slot.modifiers.iter().map(|m| m.key.as_str()).collect();
            let parts = hardware::slot_parts(slot, order);
            let mut item = json!({
                "slot": name,
                "device": parts.device,
                "control": parts.control,
                "text": parts.text(),
            });
            if let Some(swaps) = swaps {
                item["theirs"] = json!(hardware::their_slot_text(slot, order));
                item["mine"] =
                    json!(hardware::mine_slot_text(slot, order, swaps).unwrap_or_default());
            }
            if parts.controller {
                controller.push(item);
            } else {
                keyboard.push(item);
            }
            json!({
                "slot": name,
                "device": slot.control.device,
                "control": slot.control.key,
                "modifiers": modifiers,
                "text": offer::slot_text(slot, order),
            })
        })
        .collect();
    let keyboard_possible = cmd.shape == Shape::Button || !keyboard.is_empty();
    let mut row = json!({
        "id": info.id, "name": info.name, "bound": bound,
        "shape": cmd.shape.as_str(),
        "keyboard": {"possible": keyboard_possible, "items": keyboard},
        "controller": {"possible": true, "items": controller},
    });
    match offer::plan_command(cmd, order) {
        Ok(plan) => {
            row["offer"] = json!(plan.offer());
            row["reason"] = json!("");
        }
        Err(reason) => {
            row["offer"] = json!("none");
            row["reason"] = json!(reason);
        }
    }
    row
}

/// The binding request (CONTRACT section 3) for a plan and the control the user pressed, or why not.
/// `extra` may carry `mode` and `replace`.
fn binding_request(
    info: &CommandInfo,
    plan: &offer::Plan,
    input: &Value,
    extra: &Value,
) -> Result<Value, String> {
    let kind = input.get("kind").and_then(Value::as_str).unwrap_or("");
    let direction = input.get("direction").and_then(Value::as_str);
    let fits = match plan.need {
        Need::Button => kind == "button" || (kind == "hat" && direction.is_some()),
        Need::Axis => kind == "axis",
    };
    if !fits {
        return Err(match plan.need {
            Need::Button => {
                "This command needs a button or a hat direction, not the control that was pressed."
            }
            Need::Axis => "This command needs an axis, not the control that was pressed.",
        }
        .to_string());
    }
    let mut control = Map::new();
    control.insert(
        "device".into(),
        input.get("device").cloned().unwrap_or(Value::Null),
    );
    control.insert("kind".into(), json!(kind));
    control.insert("id".into(), input.get("id").cloned().unwrap_or(Value::Null));
    if let (true, Some(d)) = (kind == "hat", direction) {
        control.insert("direction".into(), json!(d));
    }
    let mut request = json!({
        "input": Value::Object(control),
        "replace": extra.get("replace").and_then(Value::as_bool).unwrap_or(false),
        "note": info.name,
        "link": {"plugin": PLUGIN_ID, "command": info.id},
        "actions": plan.actions(),
    });
    if let Some(mode) = extra.get("mode").and_then(Value::as_str) {
        request["mode"] = json!(mode);
    }
    Ok(request)
}

/// Binding actions reduced to what the plugin makes, so Gremlin's extra fields don't count as a change.
fn normalise(actions: &[Value]) -> Vec<Value> {
    const KEPT: [&str; 6] = ["type", "vjoy", "kind", "id", "direction", "buttonEnd"];
    actions
        .iter()
        .map(|a| {
            let mut out = Map::new();
            for key in KEPT {
                if let Some(v) = a.get(key) {
                    out.insert(key.to_string(), v.clone());
                }
            }
            if let Some(keys) = a.get("keys").and_then(Value::as_array) {
                let list: Vec<Value> = keys
                    .iter()
                    .map(|k| {
                        json!({
                            "scanCode": k.get("scanCode").cloned().unwrap_or(Value::Null),
                            "extended": k.get("extended").and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect();
                out.insert("keys".into(), Value::Array(list));
            }
            Value::Object(out)
        })
        .collect()
}
