// SPDX-License-Identifier: GPL-3.0-only
//! Move a device's binds in Elite's own keybinds (gripe list 2 items 5 and 12; page 15 S23).
//!
//! The Hardware section lists the devices the keybinds use; the user picks, per device, which of
//! their own devices should hold those binds. `move_plan` turns the choices into a write plan:
//! every slot of a moved device, in every command of every file Elite reads, is written again
//! through `patch::set_slot` with the same control on the chosen device (or emptied for
//! "Nothing"). A slot that holds no moved device is never touched, so a device that was not
//! moved keeps all its binds and its `DeviceIndex` (two sticks of one model). A slot that can't
//! be moved (no name for that control on the new device, or two sticks of one model whose order
//! isn't known) stays as it was and the plan lists it under "Not moved" with the reason (Q12).
//! The plan lists each clash, a control the moved slot lands on that another command already
//! uses, and still lets the user go ahead (Q13). Each file's slots are changed against one read
//! of it and checked once (M15); nothing is written here (the host writes, with backup, Undo and
//! History, as for Rebind).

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

/// Most "Not moved" and clash rows the plan's text lists one by one.
const LISTED: usize = 12;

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
    /// Left empty: a moved part went to "Nothing".
    cleared: bool,
    /// The moved device keys in the slot.
    froms: Vec<String>,
    /// Controls of the slot the new device does not have (their Elite text).
    missing: Vec<(String, String)>,
    /// True when a moved control could not be checked (no counts for the new device).
    unchecked: bool,
    /// The device the slot's main control moved to (None: the main control stayed).
    target: Option<String>,
}

/// A slot on a moved device: what it becomes, or why it stays as it was.
enum Moved {
    Done(Outcome),
    /// Not moved: the slot is left as it was, for this reason.
    Kept(String),
}

/// The slot after the moves, or None when no part of it is on a moved device.
fn moved_slot(
    slot: &FileSlot,
    moves: &BTreeMap<String, Swap>,
    ids: &[DeviceId],
    counts: &HashMap<String, Counts>,
) -> Option<Moved> {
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
    // Ok(Some): the part as written; Ok(None): moved to "Nothing"; Err: it can't be moved.
    let mut convert = |c: &Control| -> Result<Option<Part>, String> {
        match moves.get(&key_of(c)) {
            None => Ok(Some(kept(c))),
            Some(Swap::Empty) => Ok(None),
            Some(Swap::Device(m)) => {
                let heard = hardware::heard_for(c, m)
                    .ok_or_else(|| format!("Gremlin has no name for {} on {}.", c.key, m.name))?;
                let text = control_text::from_heard(&heard, ids)?;
                match counts.get(&m.guid) {
                    Some(n) if !exists_on(&heard, n) => {
                        missing.push((m.name.clone(), offer::joy_text(&c.key)));
                    }
                    Some(_) => {}
                    None => unchecked = true,
                }
                Ok(Some(text.part()))
            }
        }
    };
    let main = match convert(&slot.control) {
        Ok(p) => p,
        Err(reason) => return Some(Moved::Kept(reason)),
    };
    let mut modifiers = Vec::new();
    let mut whole = main.is_some();
    for m in &slot.modifiers {
        match convert(m) {
            Ok(Some(p)) => modifiers.push(p),
            Ok(None) => whole = false,
            Err(reason) => return Some(Moved::Kept(reason)),
        }
    }
    let target = match moves.get(&key_of(&slot.control)) {
        Some(Swap::Device(m)) => Some(m.name.clone()),
        _ => None,
    };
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
    Some(Moved::Done(Outcome {
        text,
        cleared,
        froms,
        missing,
        unchecked,
        target,
    }))
}

/// A control as Elite tells it apart: device, device index (none = the first) and key, with the
/// modifiers. Two slots with the same one are bound to the same control.
type ControlKey = (String, u32, String, Vec<(String, u32, String)>);

fn part_key(p: &Part) -> (String, u32, String) {
    (
        p.device.to_ascii_lowercase(),
        p.device_index.unwrap_or(0),
        p.key.to_ascii_lowercase(),
    )
}

fn text_key(t: &ControlText) -> ControlKey {
    let (device, index, key) = part_key(&t.part());
    let mut modifiers: Vec<(String, u32, String)> = t.modifiers.iter().map(part_key).collect();
    modifiers.sort();
    (device, index, key, modifiers)
}

fn slot_key(s: &FileSlot) -> ControlKey {
    let (device, index, key) = part_key(&kept(&s.control));
    let mut modifiers: Vec<(String, u32, String)> =
        s.modifiers.iter().map(|m| part_key(&kept(m))).collect();
    modifiers.sort();
    (device, index, key, modifiers)
}

/// One bound slot of a file after the moves, for the clash check.
struct Placed {
    command: String,
    name: String,
    /// What it holds after the moves, and before.
    now: ControlKey,
    before: ControlKey,
    /// The device the slot was moved to (None: it was not moved).
    moved_to: Option<String>,
    /// Elite's text of the control, e.g. "Button 3".
    control: String,
}

/// Each moved slot that lands on a control another command of the same file already holds
/// (and did not share with it before the move): `[{command, name, control, target, other,
/// otherName}]`.
fn clashes_in(placed: &[Placed]) -> Vec<Value> {
    let mut by_control: HashMap<&ControlKey, Vec<&Placed>> = HashMap::new();
    for p in placed {
        by_control.entry(&p.now).or_default().push(p);
    }
    let mut out = Vec::new();
    for p in placed {
        let Some(target) = &p.moved_to else {
            continue;
        };
        for other in by_control.get(&p.now).into_iter().flatten() {
            // The same command, a control they already shared, or a pair of moved slots
            // already listed the other way round.
            if other.command == p.command
                || other.before == p.before
                || (other.moved_to.is_some() && other.command < p.command)
            {
                continue;
            }
            out.push(json!({
                "command": p.command, "name": p.name, "control": p.control, "target": target,
                "other": other.command, "otherName": other.name,
            }));
        }
    }
    out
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
/// `axes`, `hats` when known. `check` is `{moved, slots, missing, cleared, unchecked, perDevice,
/// notMoved, clashes}`: `notMoved` `[{command, name, area, slot, reason}]` (left as they were),
/// `clashes` `[{command, name, control, target, other, otherName}]` (listed, not refused).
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
        "notMoved": [], "clashes": [],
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
    let mut not_moved: Vec<Value> = Vec::new();
    let mut clashes: Vec<Value> = Vec::new();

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
        let mut changes: Vec<patch::Change> = Vec::new();
        let mut placed: Vec<Placed> = Vec::new();
        for cmd in &file.commands {
            let info = table.info(&cmd.id);
            for (slot_name, slot) in cmd.bound_slots() {
                let mut place = |now: ControlKey, moved_to: Option<String>, control: String| {
                    placed.push(Placed {
                        command: cmd.id.clone(),
                        name: info.name.clone(),
                        now,
                        before: slot_key(slot),
                        moved_to,
                        control,
                    });
                };
                let out = match moved_slot(slot, &moves, &ids, &counts) {
                    None => {
                        place(slot_key(slot), None, offer::joy_text(&slot.control.key));
                        continue;
                    }
                    Some(Moved::Kept(reason)) => {
                        place(slot_key(slot), None, offer::joy_text(&slot.control.key));
                        not_moved.push(json!({
                            "command": cmd.id, "name": info.name, "area": info.area,
                            "slot": slot_name, "reason": reason,
                        }));
                        continue;
                    }
                    Some(Moved::Done(out)) => out,
                };
                let Some(which) = patch::Slot::parse(slot_name) else {
                    continue;
                };
                if !out.cleared {
                    place(
                        text_key(&out.text),
                        out.target.clone(),
                        offer::joy_text(&out.text.key),
                    );
                }
                changes.push(patch::Change {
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
        clashes.extend(clashes_in(&placed));
        if changes.is_empty() {
            continue;
        }
        // Every slot against one read of the file, checked once (M15).
        let bytes = patch::set_slots(&raw, &changes).map_err(|e| match e {
            patch::PatchError::SelfCheck => err(
                "patch_failed",
                "The change did not read back as wanted; nothing was changed.",
            ),
            other => {
                let shown = match &other {
                    patch::PatchError::NoCommand(c)
                    | patch::PatchError::NoSlot { command: c, .. } => {
                        format!("{}: ", table.info(c).name)
                    }
                    _ => String::new(),
                };
                err("patch_failed", format!("{shown}{other}"))
            }
        })?;
        if bytes == raw {
            continue;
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
    if !not_moved.is_empty() {
        lines.push(format!(
            "Not moved ({}), left as they were:",
            not_moved.len()
        ));
        for m in not_moved.iter().take(LISTED) {
            lines.push(format!(
                "  {}: {}",
                m["name"].as_str().unwrap_or(""),
                m["reason"].as_str().unwrap_or("")
            ));
        }
        if not_moved.len() > LISTED {
            lines.push(format!("  and {} more.", not_moved.len() - LISTED));
        }
    }
    if !clashes.is_empty() {
        lines.push(format!(
            "Clashes ({}): you can still go ahead; both commands then share the control.",
            clashes.len()
        ));
        for c in clashes.iter().take(LISTED) {
            lines.push(format!(
                "  {} on {} ({}) is also bound to {}.",
                c["control"].as_str().unwrap_or(""),
                c["target"].as_str().unwrap_or(""),
                c["name"].as_str().unwrap_or(""),
                c["otherName"].as_str().unwrap_or("")
            ));
        }
        if clashes.len() > LISTED {
            lines.push(format!("  and {} more.", clashes.len() - LISTED));
        }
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
            "notMoved": not_moved,
            "clashes": clashes,
        },
        "text": lines.join("\n"),
        "lines": lines,
    }))
}
