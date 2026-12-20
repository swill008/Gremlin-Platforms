// SPDX-License-Identifier: GPL-3.0-only
//! Move a device's binds in Elite's own keybinds (gripe list 2 items 5 and 12; page 15 S23).
//!
//! The Hardware section lists the devices the keybinds use; the user picks, per device, which of
//! their own devices should hold those binds. `move_plan` turns the choices into a write plan:
//! every slot of a moved device, in every command of every file Elite reads, is written again
//! through `patch::set_slot` with the same control on the chosen device (or emptied for
//! "Nothing"). A slot that holds no moved device is never touched, so a device that was not
//! moved keeps all its binds and its `DeviceIndex` (two sticks of one model). The plan is checked
//! by reading every changed slot back; nothing is written here (the host writes, with backup,
//! Undo and History, as for Rebind).

use crate::binds::{self, Control, Slot as FileSlot};
use crate::commands::{self, AREAS};
use crate::control_text::{self, ControlText, DeviceId, Part};
use crate::dispatch::{err, file_plan, is_active_name, text_arg, Plugin, PluginError};
use crate::hardware::{self, Mine, Swap, TheirDevice};
use crate::import::key_of;
use crate::{offer, patch, store};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

/// Most moves one call may carry.
pub const MAX_MOVES: usize = 64;

/// How many buttons, axes and hats a device of the user's has (from the host's `devices()`).
#[derive(Debug, Clone, Copy)]
struct Counts {
    buttons: u64,
    axes: u64,
    hats: u64,
}

fn count_of(d: &Value, key: &str) -> Option<u64> {
    let v = d.get(key)?;
    v.as_u64().or_else(|| v.as_array().map(|a| a.len() as u64))
}

/// The counts of each device in the call, by id. A device without all three counts is left out
/// (its controls are then not checked).
fn counts_of(args: &Value) -> HashMap<String, Counts> {
    let mut out = HashMap::new();
    for d in args
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(guid), Some(buttons), Some(axes), Some(hats)) = (
            d.get("guid").and_then(Value::as_str),
            count_of(d, "buttons"),
            count_of(d, "axes"),
            count_of(d, "hats"),
        ) else {
            continue;
        };
        out.insert(
            guid.to_string(),
            Counts {
                buttons,
                axes,
                hats,
            },
        );
    }
    out
}

/// True when the heard control exists on a device with these counts.
fn exists_on(heard: &Value, counts: &Counts) -> bool {
    let id = heard.get("id").and_then(Value::as_u64).unwrap_or(0);
    match heard.get("kind").and_then(Value::as_str).unwrap_or("") {
        "button" => id <= counts.buttons,
        "hat" => id <= counts.hats,
        "axis" => id <= counts.axes,
        _ => true,
    }
}

/// The same target (the same device of the user's, or both "nothing").
fn same_target(a: &Swap, b: &Swap) -> bool {
    match (a, b) {
        (Swap::Device(x), Swap::Device(y)) => x.guid == y.guid,
        (Swap::Empty, Swap::Empty) => true,
        _ => false,
    }
}

/// The moves that change something: device key -> where its binds go. A move to `{same: true}`
/// or to the device's own default (the user's same model) changes nothing and is left out.
fn parse_moves(
    args: &Value,
    devices: &[TheirDevice],
    mine: &[Mine],
) -> Result<BTreeMap<String, Swap>, PluginError> {
    let list = args
        .get("moves")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if list.len() > MAX_MOVES {
        return Err(err(
            "bad_request",
            format!("At most {MAX_MOVES} devices can be moved at once."),
        ));
    }
    let mut out = BTreeMap::new();
    for item in &list {
        let from = item.get("from").and_then(Value::as_str).unwrap_or("");
        let Some(dev) = devices.iter().find(|d| d.key == from) else {
            return Err(err(
                "not_found",
                format!("Your keybinds use no device {from}."),
            ));
        };
        if !dev.kind.swappable() {
            return Err(err(
                "refused",
                "The keyboard, the mouse and vJoy need no move.",
            ));
        }
        let to = item.get("to").unwrap_or(&Value::Null);
        if to.get("same").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let swap = Swap::from_json(to).ok_or_else(|| {
            err(
                "bad_request",
                "to must be one of your devices {guid, name} or {empty: true}.",
            )
        })?;
        let default = hardware::default_of(dev, devices, mine, true);
        if default.as_ref().is_some_and(|d| same_target(d, &swap)) {
            continue;
        }
        out.insert(dev.key.clone(), swap);
    }
    Ok(out)
}

/// A control that stays as it is, with its `DeviceIndex` when the file had one (a twin stick).
fn kept(c: &Control) -> Part {
    Part {
        device: c.device.clone(),
        device_index: (c.device == "vJoy" || c.has_index).then_some(c.device_index),
        key: c.key.clone(),
    }
}

/// What one slot became.
struct Outcome {
    text: ControlText,
    /// Left empty: a moved part went to "Nothing" or has no name on the new device.
    cleared: bool,
    /// The moved device keys in the slot.
    froms: Vec<String>,
    /// Controls of the slot the new device does not have (their Elite text).
    missing: Vec<(String, String)>,
    /// True when a moved control could not be checked (no counts for the new device).
    unchecked: bool,
}

/// The slot after the moves, or None when no part of it is on a moved device.
fn moved_slot(
    slot: &FileSlot,
    moves: &BTreeMap<String, Swap>,
    ids: &[DeviceId],
    counts: &HashMap<String, Counts>,
) -> Option<Outcome> {
    let parts: Vec<&Control> = std::iter::once(&slot.control)
        .chain(slot.modifiers.iter())
        .collect();
    let froms: Vec<String> = parts
        .iter()
        .map(|c| key_of(c))
        .filter(|k| moves.contains_key(k))
        .collect();
    if froms.is_empty() {
        return None;
    }
    let mut missing: Vec<(String, String)> = Vec::new();
    let mut unchecked = false;
    let mut convert = |c: &Control| -> Option<Part> {
        match moves.get(&key_of(c)) {
            None => Some(kept(c)),
            Some(Swap::Empty) => None,
            Some(Swap::Device(m)) => {
                let heard = hardware::heard_for(c, m)?;
                let text = control_text::from_heard(&heard, ids).ok()?;
                match counts.get(&m.guid) {
                    Some(n) if !exists_on(&heard, n) => {
                        missing.push((m.name.clone(), offer::joy_text(&c.key)));
                    }
                    Some(_) => {}
                    None => unchecked = true,
                }
                Some(text.part())
            }
        }
    };
    let main = convert(&slot.control);
    let mut modifiers = Vec::new();
    let mut whole = main.is_some();
    for m in &slot.modifiers {
        match convert(m) {
            Some(p) => modifiers.push(p),
            None => whole = false,
        }
    }
    let (text, cleared) = match main {
        Some(main) if whole => (
            ControlText {
                device: main.device,
                device_index: main.device_index,
                key: main.key,
                modifiers,
            },
            false,
        ),
        _ => (ControlText::none(), true),
    };
    Some(Outcome {
        text,
        cleared,
        froms,
        missing,
        unchecked,
    })
}

/// The read-back: every changed slot holds what was planned, and nothing else in the file reads
/// differently.
fn read_back_ok(raw: &[u8], new: &[u8], expects: &[patch::Expect]) -> bool {
    if !expects.iter().all(|e| patch::verify(new, e)) {
        return false;
    }
    let (Ok(old_text), Ok(new_text)) = (store::text_of(raw), store::text_of(new)) else {
        return false;
    };
    let (Ok(before), Ok(after)) = (binds::parse(old_text), binds::parse(new_text)) else {
        return false;
    };
    if before.preset_name != after.preset_name || before.commands.len() != after.commands.len() {
        return false;
    }
    let changed: HashSet<(&str, &str)> = expects
        .iter()
        .map(|e| (e.command.as_str(), e.slot.tag()))
        .collect();
    for (a, b) in before.commands.iter().zip(&after.commands) {
        if a.id != b.id || a.shape != b.shape {
            return false;
        }
        let kept_same = |slot: patch::Slot, x: &Option<FileSlot>, y: &Option<FileSlot>| {
            changed.contains(&(a.id.as_str(), slot.tag())) || x == y
        };
        if !(kept_same(patch::Slot::Primary, &a.primary, &b.primary)
            && kept_same(patch::Slot::Secondary, &a.secondary, &b.secondary)
            && kept_same(patch::Slot::Binding, &a.binding, &b.binding))
        {
            return false;
        }
    }
    true
}

fn names(list: &[String], most: usize) -> String {
    let rest = list.len().saturating_sub(most);
    let tail = format!("and {rest} more");
    let mut shown: Vec<&str> = list.iter().take(most).map(String::as_str).collect();
    if rest > 0 {
        shown.push(&tail);
    }
    shown.join(", ")
}

/// `move_plan {keybinds, moves:[{from, to}], devices?}` -> `{files, label, check, text, lines}`.
/// `from` is a device key of `hardware`; `to` is one of the user's devices `{guid, name, ...}`,
/// `{empty: true}` or `{same: true}`. Only the keybinds Elite uses now, and only files directly
/// in the Bindings folder. `devices` (the host's `devices()`) are the user's, with `buttons`,
/// `axes`, `hats` when known. `check` is `{moved, slots, missing, cleared, unchecked, perDevice}`.
pub fn move_plan(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError> {
    if !is_active_name(text_arg(args, "keybinds").unwrap_or("")) {
        return Err(err(
            "refused",
            "Apply changes only the keybinds Elite uses now. For imported keybinds the choice is kept for Make Active.",
        ));
    }
    let plugin: &Plugin = plugin;
    let devices = plugin.own_devices()?;
    let mine = hardware::mine_of(args);
    let moves = parse_moves(args, &devices, &mine)?;
    let empty_check = json!({
        "moved": 0, "slots": 0, "missing": [], "cleared": [], "unchecked": false, "perDevice": [],
    });
    if moves.is_empty() {
        return Ok(json!({
            "files": [], "label": "", "check": empty_check,
            "text": "Nothing to move: every device is on its default.",
            "lines": ["Nothing to move: every device is on its default."],
        }));
    }

    // Every file Elite reads for the four areas, once; all must be in the Bindings folder.
    let set = plugin.set_named("")?;
    let folder = plugin.bindings_folder();
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut first_error: Option<PluginError> = None;
    for idx in 0..AREAS.len() {
        match plugin.area_file(&set, idx) {
            Ok(p) => {
                if !paths.contains(&p) {
                    paths.push(p);
                }
            }
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    if paths.is_empty() {
        return Err(first_error.unwrap_or_else(|| err("no_preset", "Elite names no keybinds.")));
    }
    if paths.iter().any(|p| p.parent() != folder.as_deref()) {
        return Err(err(
            "not_in_bindings",
            "These keybinds are one of Elite's own presets, kept with the game. Apply changes only keybinds in your Bindings folder: change any control in Elite once so it saves your own copy.",
        ));
    }

    let ids = plugin.device_ids(args)?;
    let counts = counts_of(args);
    let table = commands::table();
    let mut plans: Vec<Value> = Vec::new();
    // device key -> (distinct commands, slots)
    let mut per_device: BTreeMap<String, (HashSet<String>, usize)> = BTreeMap::new();
    let mut moved_commands: HashSet<String> = HashSet::new();
    let mut slots = 0usize;
    let mut cleared: Vec<String> = Vec::new();
    let mut missing: Vec<Value> = Vec::new();
    let mut missing_seen: HashSet<(String, String)> = HashSet::new();
    let mut unchecked = false;

    for path in &paths {
        let raw = store::read_bytes_limited(path, binds::MAX_FILE_BYTES).map_err(|t| {
            err(
                "bad_file",
                format!("{} could not be read: {t}", path.display()),
            )
        })?;
        let text = store::text_of(&raw)
            .map_err(|t| err("bad_file", format!("{}: {t}", path.display())))?;
        let file = binds::parse(text).map_err(|e| {
            err(
                "bad_file",
                format!("{} could not be used: {}", path.display(), e.0),
            )
        })?;
        let mut bytes = raw.clone();
        let mut expects: Vec<patch::Expect> = Vec::new();
        for cmd in &file.commands {
            let info = table.info(&cmd.id);
            for (slot_name, slot) in cmd.bound_slots() {
                let Some(out) = moved_slot(slot, &moves, &ids, &counts) else {
                    continue;
                };
                let Some(which) = patch::Slot::parse(slot_name) else {
                    continue;
                };
                bytes = patch::set_slot(&bytes, &cmd.id, which, &out.text)
                    .map_err(|e| err("patch_failed", format!("{}: {e}", info.name)))?;
                expects.push(patch::Expect {
                    command: cmd.id.clone(),
                    slot: which,
                    text: out.text.clone(),
                });
                slots += 1;
                for from in &out.froms {
                    let entry = per_device.entry(from.clone()).or_default();
                    entry.0.insert(cmd.id.clone());
                    entry.1 += 1;
                }
                unchecked |= out.unchecked;
                if out.cleared {
                    if !cleared.contains(&info.name) {
                        cleared.push(info.name.clone());
                    }
                } else {
                    moved_commands.insert(cmd.id.clone());
                }
                for (target, control) in out.missing {
                    if missing_seen.insert((cmd.id.clone(), control.clone())) {
                        missing.push(json!({
                            "command": cmd.id, "name": info.name,
                            "area": info.area, "control": control, "target": target,
                        }));
                    }
                }
            }
        }
        if bytes == raw {
            continue;
        }
        if !read_back_ok(&raw, &bytes, &expects) {
            return Err(err(
                "patch_failed",
                "The change did not read back as wanted; nothing was changed.",
            ));
        }
        plans.push(file_plan(path, &raw, &bytes, false));
    }

    // The plain-words check.
    let target_name = |s: &Swap| match s {
        Swap::Device(m) => m.name.clone(),
        Swap::Empty => "nothing".to_string(),
    };
    let from_name = |key: &str| {
        devices
            .iter()
            .find(|d| d.key == key)
            .map_or_else(|| key.to_string(), |d| hardware::device_name(&d.device))
    };
    let mut lines: Vec<String> = Vec::new();
    let mut per_device_json: Vec<Value> = Vec::new();
    for (key, swap) in &moves {
        let (n_commands, n_slots) = per_device
            .get(key)
            .map_or((0, 0), |(set, n)| (set.len(), *n));
        per_device_json.push(json!({
            "from": key, "fromName": from_name(key),
            "to": swap.to_json(), "toName": target_name(swap),
            "commands": n_commands, "slots": n_slots,
        }));
        if n_commands == 0 {
            lines.push(format!(
                "{} is in none of the keybinds files Elite reads; nothing to change for it.",
                from_name(key)
            ));
        } else if matches!(swap, Swap::Empty) {
            lines.push(format!(
                "{n_commands} commands lose their {} controls (left empty).",
                from_name(key)
            ));
        } else {
            lines.push(format!(
                "{n_commands} commands move from {} to {}.",
                from_name(key),
                target_name(swap)
            ));
        }
    }
    if !missing.is_empty() {
        let shown: Vec<String> = missing
            .iter()
            .map(|m| {
                format!(
                    "{} ({})",
                    m["name"].as_str().unwrap_or(""),
                    m["control"].as_str().unwrap_or("")
                )
            })
            .collect();
        lines.push(format!(
            "{} controls don't exist on the new device but are still written: {}.",
            missing.len(),
            names(&shown, 8)
        ));
    }
    if !cleared.is_empty() {
        lines.push(format!(
            "{} commands end up with that slot empty: {}.",
            cleared.len(),
            names(&cleared, 8)
        ));
    }
    if unchecked {
        lines.push(
            "Gremlin could not tell how many buttons the new device has, so it did not check them."
                .to_string(),
        );
    }
    if plans.is_empty() {
        lines.push("Nothing in Elite's files needs to change.".to_string());
    } else {
        lines.push(
            "A backup is kept and Undo is in History. Open the Controls screen in Elite to load the change."
                .to_string(),
        );
    }

    let label = match moves.iter().collect::<Vec<_>>().as_slice() {
        [(key, swap)] => format!(
            "Move {} binds to {} in Elite",
            from_name(key),
            target_name(swap)
        ),
        many => format!("Move the binds of {} devices in Elite", many.len()),
    };
    Ok(json!({
        "files": plans,
        "label": label,
        "check": {
            "moved": moved_commands.len(),
            "slots": slots,
            "missing": missing,
            "cleared": cleared,
            "unchecked": unchecked,
            "perDevice": per_device_json,
        },
        "text": lines.join("\n"),
        "lines": lines,
    }))
}
