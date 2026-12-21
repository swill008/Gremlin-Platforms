// SPDX-License-Identifier: GPL-3.0-only
//! The missing devices check (gripe list 2, item 8): "my binds vanished" is Elite not loading a
//! keybinds file because a device it uses is not plugged in. This says which devices the keybinds
//! use that are not plugged in (and how many commands, per area), and reads Elite's own
//! `BindingLoadingErrors.log` in plain words.
//!
//! Plugged or not comes from the call's `devices` (the host's device list). Where the list cannot
//! answer (no VID and PID known for the name, no vJoy information, an empty list) the device is
//! reported as "can't tell" (`plugged: null`), never as missing.

use crate::commands::AREAS;
use crate::dispatch::{Plugin, PluginError};
use crate::hardware::{self, hex4, Kind, Mappings};
use crate::settings;
use crate::util::read_text_limited;
use crate::vjoy_order::VjoyOrder;
use serde_json::{json, Map, Value};
use std::path::Path;

/// The file Elite writes beside the keybinds when it could not load one.
pub const LOG_FILE: &str = "BindingLoadingErrors.log";
/// Largest log read; a bigger one is not read.
const MAX_LOG_BYTES: u64 = 256 * 1024;
/// Most log lines returned.
const MAX_LOG_LINES: usize = 200;

/// How much older the log may be than the keybinds file before it counts as out of date.
const STALE_TOLERANCE_SECS: u64 = 2;

/// A file's modified time in whole seconds since 1970; None when it can't be read.
fn modified_secs(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// One device of the keybinds with the commands that use it.
struct Used {
    device: String,
    index: u32,
    per_area: [usize; 4],
}

impl Used {
    fn commands(&self) -> usize {
        self.per_area.iter().sum()
    }
}

/// `device_check {keybinds?, devices}` -> `{missing:[{key, name, kind, vid, pid, commands,
/// perArea}], unknown:[...same rows], missingNow:[{raw, kind, kindText, matched, count, examples,
/// row, sentence, used_now, name, commands, perArea}] (the current check, most commands first),
/// log:[{raw, plain, kind, params}], logPresent, logModified, keybindsModified, stale,
/// notFoundRows:[raw], text}`.
///
/// `logModified` and `keybindsModified` are whole seconds since 1970 (null when there is no log or
/// no keybinds file); `keybindsModified` is the newest of the files the keybinds read. `stale` is
/// true when the log is more than 2 s older than that (JACoB's rule). `notFoundRows` are the
/// devices the log names that the keybinds still use: the only ones offered for Show in Hardware.
pub fn run(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError> {
    let ctx = plugin.ctx()?;
    let folder = settings::bindings_folder(&ctx);
    let order = plugin.order()?;
    let set = plugin.set_of(args)?;
    let all = plugin.all_commands(&set);
    let mappings = hardware::read_mappings(&plugin.schemes_dirs());
    let devices: Vec<Value> = args
        .get("devices")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // Every device the keybinds use, with the commands per area (a modifier counts).
    let mut used: Vec<Used> = Vec::new();
    let mut ctx_log = LogCtx {
        mine: hardware::mine_of(args),
        mappings: mappings.clone(),
        users: Vec::new(),
    };
    for (info, cmd) in &all {
        let Some(area) = AREAS.iter().position(|(id, _)| *id == info.area) else {
            continue;
        };
        let mut seen: Vec<(String, u32)> = Vec::new();
        for (_, slot) in cmd.bound_slots() {
            for c in std::iter::once(&slot.control).chain(slot.modifiers.iter()) {
                let k = (c.device.clone(), c.device_index);
                if !seen.contains(&k) {
                    seen.push(k);
                }
            }
        }
        let mut names_seen: Vec<String> = Vec::new();
        for (device, _) in &seen {
            let low = device.to_ascii_lowercase();
            if !names_seen.contains(&low) {
                ctx_log.add_user(device, &info.name);
                names_seen.push(low);
            }
        }
        for (device, index) in seen {
            let at = match used
                .iter()
                .position(|u| u.device == device && u.index == index)
            {
                Some(p) => p,
                None => {
                    used.push(Used {
                        device,
                        index,
                        per_area: [0; 4],
                    });
                    used.len() - 1
                }
            };
            used[at].per_area[area] += 1;
        }
    }

    let mut missing: Vec<Value> = Vec::new();
    let mut missing_now: Vec<Value> = Vec::new();
    let mut unknown: Vec<Value> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for u in &used {
        let kind = hardware::kind_of(&u.device);
        match plugged(kind, u, &order, &mappings, &devices) {
            Some(true) => {}
            Some(false) => {
                parts.push(format!("{} ({})", name_of(kind, u, &order), count_text(u)));
                missing.push(row_of(kind, u, &order, &mappings));
                let mut entry = ctx_log.describe(&u.device);
                entry["name"] = json!(name_of(kind, u, &order));
                entry["commands"] = json!(u.commands());
                entry["perArea"] = row_of(kind, u, &order, &mappings)["perArea"].clone();
                missing_now.push(entry);
            }
            None => unknown.push(row_of(kind, u, &order, &mappings)),
        }
    }
    missing.sort_by_key(|r| std::cmp::Reverse(r["commands"].as_u64().unwrap_or(0)));
    missing_now.sort_by_key(|r| std::cmp::Reverse(r["commands"].as_u64().unwrap_or(0)));

    let (log_present, log) = match folder.as_deref() {
        Some(f) => read_log(f, &ctx_log),
        None => (false, Vec::new()),
    };
    let mut not_found_rows: Vec<String> = Vec::new();
    for line in &log {
        for d in line["params"].as_array().into_iter().flatten() {
            if d["used_now"].as_bool() == Some(true) {
                if let Some(r) = d["row"].as_str() {
                    if !not_found_rows.iter().any(|x| x == r) {
                        not_found_rows.push(r.to_string());
                    }
                }
            }
        }
    }
    let log_modified = folder
        .as_deref()
        .and_then(|f| modified_secs(&f.join(LOG_FILE)));
    let keybinds_modified = (0..AREAS.len())
        .filter_map(|i| plugin.area_file(&set, i).ok())
        .filter_map(|f| modified_secs(&f))
        .max();
    let stale = match (log_modified, keybinds_modified) {
        (Some(l), Some(k)) => k > l + STALE_TOLERANCE_SECS,
        _ => false,
    };
    let text = if parts.is_empty() {
        String::new()
    } else {
        format!(
            "Elite will not load these keybinds while this is not plugged in: {}.",
            parts.join("; ")
        )
    };
    Ok(json!({
        "missing": missing,
        "missingNow": missing_now,
        "unknown": unknown,
        "log": log,
        "logPresent": log_present,
        "logModified": log_modified,
        "keybindsModified": keybinds_modified,
        "stale": stale,
        "notFoundRows": not_found_rows,
        "text": text,
    }))
}

/// "41 commands: Ship 38, General 3".
fn count_text(u: &Used) -> String {
    let n = u.commands();
    let areas: Vec<String> = AREAS
        .iter()
        .zip(u.per_area)
        .filter(|(_, c)| *c > 0)
        .map(|((_, shown), c)| format!("{shown} {c}"))
        .collect();
    let noun = if n == 1 { "command" } else { "commands" };
    format!("{n} {noun}: {}", areas.join(", "))
}

/// How the device is named to the user: "vJoy 2", "Gamepad", "Thrust Master Warthog Joystick".
fn name_of(kind: Kind, u: &Used, order: &VjoyOrder) -> String {
    match kind {
        Kind::Vjoy => format!("vJoy {}", order.vjoy_for(u.index)),
        Kind::Gamepad => "Gamepad".to_string(),
        _ => hardware::device_name(&u.device),
    }
}

fn row_of(kind: Kind, u: &Used, order: &VjoyOrder, mappings: &Mappings) -> Value {
    let (vid, pid) = hardware::vid_pid(&u.device, mappings).unwrap_or_default();
    let mut per_area = Map::new();
    for ((id, _), n) in AREAS.iter().zip(u.per_area) {
        per_area.insert((*id).to_string(), json!(n));
    }
    json!({
        "key": crate::import::device_key(&u.device, u.index),
        "name": name_of(kind, u, order),
        "kind": kind.as_str(),
        "vid": vid,
        "pid": pid,
        "commands": u.commands(),
        "perArea": per_area,
    })
}

/// Is the device plugged in? None = can't tell. Keyboard and mouse are always there.
fn plugged(
    kind: Kind,
    u: &Used,
    order: &VjoyOrder,
    mappings: &Mappings,
    devices: &[Value],
) -> Option<bool> {
    let is_vjoy = |d: &Value| d.get("isVjoy").and_then(Value::as_bool).unwrap_or(false);
    match kind {
        Kind::Keyboard | Kind::Mouse => Some(true),
        Kind::Vjoy => {
            // The host's list names its vJoy devices with `isVjoy`; without that field there is
            // no vJoy information to compare.
            if !devices.iter().any(|d| d.get("isVjoy").is_some()) {
                return None;
            }
            let number = u64::from(order.vjoy_for(u.index));
            Some(
                devices
                    .iter()
                    .any(|d| is_vjoy(d) && d.get("vjoyId").and_then(Value::as_u64) == Some(number)),
            )
        }
        Kind::Stick => {
            let (vid, pid) = hardware::vid_pid(&u.device, mappings)?;
            if devices.is_empty() {
                return None;
            }
            // Twins of one model: only "none of this model is plugged in" counts as missing (the
            // twin order is not proven, see hardware.rs).
            Some(
                devices
                    .iter()
                    .any(|d| !is_vjoy(d) && hex4(d.get("vid")) == vid && hex4(d.get("pid")) == pid),
            )
        }
        Kind::Gamepad => {
            if devices.is_empty() {
                return None;
            }
            // UNVERIFIED: how Elite names an Xbox pad is not confirmed; a device whose name says
            // gamepad, controller or xbox counts as the pad.
            Some(devices.iter().any(|d| {
                let name = d
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                !is_vjoy(d)
                    && ["xbox", "gamepad", "controller"]
                        .iter()
                        .any(|w| name.contains(w))
            }))
        }
    }
}

/// Reads `BindingLoadingErrors.log` in the Bindings folder: whether it is there, and its lines
/// in plain words (`{raw, plain, kind, params}`; unknown lines keep their raw text).
fn read_log(folder: &Path, ctx: &LogCtx) -> (bool, Vec<Value>) {
    let path = folder.join(LOG_FILE);
    if !path.is_file() {
        return (false, Vec::new());
    }
    let text = match read_text_limited(&path, MAX_LOG_BYTES) {
        Ok(t) => t,
        Err(e) => {
            let plain = format!("Elite's {LOG_FILE} could not be read ({e}).");
            return (
                true,
                vec![json!({"raw": "", "plain": plain, "kind": "unreadable", "params": []})],
            );
        }
    };
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(MAX_LOG_LINES)
        .map(|l| plain_line(l, ctx))
        .collect();
    (true, lines)
}

/// What a log line needs to describe a device Elite did not find: the user's own devices, the
/// game's names for devices, and who uses each device name (by the command's shown name).
struct LogCtx {
    mine: Vec<hardware::Mine>,
    mappings: Mappings,
    /// (device name as Elite writes it, shown names of the commands that use it).
    users: Vec<(String, Vec<String>)>,
}

impl LogCtx {
    fn add_user(&mut self, device: &str, command: &str) {
        match self
            .users
            .iter_mut()
            .find(|(d, _)| d.eq_ignore_ascii_case(device))
        {
            Some((_, list)) => list.push(command.to_string()),
            None => self
                .users
                .push((device.to_string(), vec![command.to_string()])),
        }
    }

    /// `{raw, kind, kindText, matched, count, examples, row, sentence}` for one name of the log.
    fn describe(&self, raw: &str) -> Value {
        let kind = hardware::kind_of(raw);
        let ids = hardware::vid_pid(raw, &self.mappings);
        let matched = match (&ids, kind) {
            (Some((vid, pid)), Kind::Stick) => self
                .mine
                .iter()
                .find(|m| &m.vid == vid && &m.pid == pid)
                .map(|m| m.name.clone()),
            _ => None,
        };
        let kind_text = match kind {
            Kind::Gamepad => "an Xbox-style controller",
            Kind::Stick => "a joystick",
            Kind::Vjoy => "a vJoy device",
            Kind::Keyboard => "a keyboard",
            Kind::Mouse => "a mouse",
        };
        let who = match (kind, &matched) {
            (Kind::Stick, Some(name)) => format!("{name} (Elite: {raw})"),
            (Kind::Stick, None) => format!("a joystick (Elite: {raw}), not connected now"),
            _ => kind_text.to_string(),
        };
        let names: Vec<&String> = self
            .users
            .iter()
            .find(|(d, _)| d.eq_ignore_ascii_case(raw))
            .map(|(_, l)| l.iter().collect())
            .unwrap_or_default();
        let count = names.len();
        let examples: Vec<&String> = names.into_iter().take(3).collect();
        let used_now = count > 0;
        let used = match count {
            0 => "your keybinds no longer use it".to_string(),
            1 => format!("1 command uses it (e.g. {})", examples[0]),
            n => {
                let list = examples
                    .iter()
                    .map(|e| e.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{n} commands use it (e.g. {list})")
            }
        };
        json!({
            "raw": raw, "kind": kind.as_str(), "kindText": kind_text,
            "matched": matched, "count": count, "examples": examples,
            "row": raw, "used_now": used_now,
            "sentence": if used_now { format!("{who}: {used}.") } else { format!("{kind_text}: {used}.") },
        })
    }
}

/// One log line in plain words. Known wordings (the first three were seen in a real log; the game's
/// own typo "There where" is matched, and "There were" too):
/// - `There where errors when loading preset file: X`
/// - `There are multiple entries of binding "X" Only the first will be used`
/// - `Missing devices: A, B`
///
/// Any other line is kept raw (`kind: "other"`).
fn plain_line(raw: &str, ctx: &LogCtx) -> Value {
    let lower = raw.to_ascii_lowercase();
    for lead in [
        "there where errors when loading preset file:",
        "there were errors when loading preset file:",
    ] {
        if lower.starts_with(lead) {
            let file = raw[lead.len()..].trim();
            return json!({
                "raw": raw, "kind": "header", "params": [file],
                "plain": format!("Elite had errors loading the keybinds file {file}."),
            });
        }
    }
    let dup = "there are multiple entries of binding \"";
    if lower.starts_with(dup) {
        let rest = &raw[dup.len()..];
        let name = rest.split('"').next().unwrap_or("").trim();
        return json!({
            "raw": raw, "kind": "duplicate", "params": [name],
            "plain": format!("{name} is in the keybinds file more than once. Elite uses the first one; this is harmless."),
        });
    }
    let miss = "missing devices:";
    if lower.starts_with(miss) {
        let devices: Vec<Value> = raw[miss.len()..]
            .split(',')
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
            .map(|n| ctx.describe(n))
            .collect();
        let who: Vec<&str> = devices
            .iter()
            .filter_map(|d| d["sentence"].as_str())
            .collect();
        let any_used = devices.iter().any(|d| d["used_now"] == json!(true));
        let advice = if any_used {
            " Plug it in, or use Hardware to move its binds to another device."
        } else {
            ""
        };
        return json!({
            "raw": raw, "kind": "missing_devices", "params": devices,
            "plain": format!("Elite did not find: {}{advice}", who.join(" ")),
        });
    }
    json!({"raw": raw, "kind": "other", "params": [], "plain": raw})
}
