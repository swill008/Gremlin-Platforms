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

/// A stable name for the log as it is now (S52): its modified time in whole seconds and a hash of
/// its bytes, e.g. `1766200000-3fa9...`. None when there is no log. A new report differs in time or
/// bytes, so the signature changes.
fn log_signature(path: &Path) -> Option<String> {
    let modified = modified_secs(path)?;
    let hash = match crate::store::read_bytes_limited(path, MAX_LOG_BYTES) {
        Ok(bytes) => crate::store::sha256_hex(&bytes),
        // Too big or unreadable: still a stable name, from the size.
        Err(_) => format!("size{}", std::fs::metadata(path).map_or(0, |m| m.len())),
    };
    Some(format!("{modified}-{}", &hash[..hash.len().min(32)]))
}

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
                entry["row"] = json!(crate::import::device_key(&u.device, u.index));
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
    // The log names a device without its index: its `row` is the Hardware key of the first device
    // the keybinds use under that name, a missing one first.
    let mut log = log;
    for line in &mut log {
        for d in line["params"].as_array_mut().into_iter().flatten() {
            let Some(raw) = d.get("raw").and_then(Value::as_str).map(str::to_string) else {
                continue;
            };
            let same = |u: &&Used| u.device.eq_ignore_ascii_case(&raw);
            let missing_one = used.iter().filter(same).find(|u| {
                let kind = hardware::kind_of(&u.device);
                plugged(kind, u, &order, &mappings, &devices) == Some(false)
            });
            if let Some(u) = missing_one.or_else(|| used.iter().find(same)) {
                d["row"] = json!(crate::import::device_key(&u.device, u.index));
            }
        }
    }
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
    let log_signature = folder
        .as_deref()
        .and_then(|f| log_signature(&f.join(LOG_FILE)));
    let log_seen = log_signature
        .as_deref()
        .is_some_and(|sig| settings::Settings::load(ctx.data).seen_report == sig);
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
    // The vJoy numbers that have a "not plugged in" card: never listed as present.
    let missing_vjoys: Vec<u32> = used
        .iter()
        .filter(|u| {
            hardware::kind_of(&u.device) == Kind::Vjoy
                && plugged(Kind::Vjoy, u, &order, &mappings, &devices) == Some(false)
        })
        .map(|u| order.vjoy_for(u.index))
        .collect();
    let sticks = feeds_check(args.get("feeds"), &all, &order, &missing_vjoys);
    let mut reply = json!({
        "missing": missing,
        "missingNow": missing_now,
        "unknown": unknown,
        "log": log,
        "logPresent": log_present,
        "logModified": log_modified,
        "logSignature": log_signature,
        "logSeen": log_seen,
        "keybindsModified": keybinds_modified,
        "stale": stale,
        "notFoundRows": not_found_rows,
        "text": text,
    });
    if let Some((missing_sticks, present)) = sticks {
        reply["missingSticks"] = Value::Array(missing_sticks);
        reply["presentChecked"] = json!(present);
    }
    Ok(reply)
}

/// One vJoy output a keybinds control names, in the shape of the host's `vjoyFeeds` outputs.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Output {
    Button(u32),
    /// Upper-case axis name without "Axis": "X", "RZ", "U".
    Axis(String),
    Hat(u32, String),
}

const AXIS_ORDER: [&str; 8] = ["X", "Y", "Z", "RX", "RY", "RZ", "U", "V"];

fn axis_name(text: &str) -> String {
    let mut t = text.trim();
    for p in ["Pos_", "Neg_"] {
        t = t.strip_prefix(p).unwrap_or(t);
    }
    t = t.strip_prefix("Joy_").unwrap_or(t);
    let upper = t.to_ascii_uppercase();
    let name = upper
        .strip_suffix("AXIS")
        .unwrap_or(&upper)
        .trim()
        .to_string();
    match name.parse::<usize>() {
        Ok(n) if (1..=AXIS_ORDER.len()).contains(&n) => AXIS_ORDER[n - 1].to_string(),
        _ => name,
    }
}

/// `Joy_5`, `Joy_YAxis`, `Pos_Joy_RXAxis`, `Joy_POV1Up` -> the vJoy output; None for other keys.
fn output_of(key: &str) -> Option<Output> {
    if let Some(n) = key.strip_prefix("Joy_").and_then(|r| r.parse::<u32>().ok()) {
        return Some(Output::Button(n));
    }
    if let Some(rest) = key.strip_prefix("Joy_POV") {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let dir = rest[digits.len()..].to_ascii_lowercase();
        return Some(Output::Hat(digits.parse().ok()?, dir));
    }
    if key.to_ascii_lowercase().ends_with("axis") {
        return Some(Output::Axis(axis_name(key)));
    }
    None
}

fn id_text(id: &Value) -> String {
    match id {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Does one `vjoyFeeds` output (kind, id) name this output?
fn output_matches(o: &Value, out: &Output) -> bool {
    let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
    let id = id_text(o.get("id").unwrap_or(&Value::Null));
    match out {
        Output::Button(n) => kind == "button" && id.trim().parse::<u32>() == Ok(*n),
        Output::Axis(a) => kind == "axis" && axis_name(&id) == *a,
        Output::Hat(h, dir) => {
            if kind != "hat" {
                return false;
            }
            let digits: String = id.chars().filter(char::is_ascii_digit).collect();
            let low = id.to_ascii_lowercase();
            let id_dir = ["up", "down", "left", "right"]
                .iter()
                .find(|d| low.contains(**d));
            digits.parse::<u32>() == Ok(*h) && id_dir.is_none_or(|d| d == dir)
        }
    }
}

/// A physical stick behind vJoy, collected while counting.
struct Behind {
    guid: String,
    name: String,
    vid: String,
    pid: String,
    plugged: bool,
    vjoys: Vec<u32>,
    /// (index of the command in the list, its shown name), once per command.
    commands: Vec<(usize, String)>,
    row: Option<(u32, String)>,
}

/// The physical sticks behind the vJoy outputs the commands use. Per stick, only the commands
/// bound to the buttons, axes and hats that stick feeds count (a modifier counts). None when the
/// call carried no usable `feeds`.
fn behind_sticks(
    feeds: &Value,
    all: &[(crate::commands::CommandInfo, crate::binds::Command)],
    order: &VjoyOrder,
) -> Vec<Behind> {
    let outputs = feeds.get("outputs").and_then(Value::as_array);
    let mut sticks: Vec<Behind> = Vec::new();
    for (at, (info, cmd)) in all.iter().enumerate() {
        for (_, slot) in cmd.bound_slots() {
            for c in std::iter::once(&slot.control).chain(slot.modifiers.iter()) {
                if hardware::kind_of(&c.device) != Kind::Vjoy {
                    continue;
                }
                let Some(out) = output_of(&c.key) else {
                    continue;
                };
                let vjoy = order.vjoy_for(c.device_index);
                for o in outputs.into_iter().flatten() {
                    if o.get("vjoy").and_then(Value::as_u64) != Some(u64::from(vjoy))
                        || !output_matches(o, &out)
                    {
                        continue;
                    }
                    for f in o
                        .get("feeds")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        let text = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
                        let (guid, name) = (text("device"), text("deviceName"));
                        let id = if guid.is_empty() { name } else { guid };
                        let pos = sticks.iter().position(|s| {
                            if guid.is_empty() {
                                s.name == id
                            } else {
                                s.guid == id
                            }
                        });
                        let pos = pos.unwrap_or_else(|| {
                            sticks.push(Behind {
                                guid: guid.to_string(),
                                name: name.to_string(),
                                vid: hex4(f.get("vid")),
                                pid: hex4(f.get("pid")),
                                plugged: f.get("plugged").and_then(Value::as_bool).unwrap_or(true),
                                vjoys: Vec::new(),
                                commands: Vec::new(),
                                row: None,
                            });
                            sticks.len() - 1
                        });
                        let s = &mut sticks[pos];
                        if !s.vjoys.contains(&vjoy) {
                            s.vjoys.push(vjoy);
                        }
                        if s.row.is_none() {
                            s.row =
                                Some((vjoy, crate::import::device_key(&c.device, c.device_index)));
                        }
                        if !s.commands.iter().any(|(i, _)| *i == at) {
                            s.commands.push((at, info.name.clone()));
                        }
                    }
                }
            }
        }
    }
    sticks
}

/// `(missingSticks, presentChecked)` for the call's `feeds`; None without `feeds`. A vJoy in
/// `missing_vjoys` (it has a "not plugged in" card) is left out of `presentChecked` (S48).
fn feeds_check(
    feeds: Option<&Value>,
    all: &[(crate::commands::CommandInfo, crate::binds::Command)],
    order: &VjoyOrder,
    missing_vjoys: &[u32],
) -> Option<(Vec<Value>, Vec<String>)> {
    let feeds = feeds.filter(|f| f.is_object())?;
    let sticks = behind_sticks(feeds, all, order);
    let mut present: Vec<String> = Vec::new();
    let (mut keyboard, mut mouse) = (false, false);
    let mut vjoys: Vec<u32> = Vec::new();
    for (_, cmd) in all {
        for (_, slot) in cmd.bound_slots() {
            for c in std::iter::once(&slot.control).chain(slot.modifiers.iter()) {
                match hardware::kind_of(&c.device) {
                    Kind::Keyboard => keyboard = true,
                    Kind::Mouse => mouse = true,
                    Kind::Vjoy => {
                        let n = order.vjoy_for(c.device_index);
                        if !vjoys.contains(&n) {
                            vjoys.push(n);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    vjoys.retain(|n| !missing_vjoys.contains(n));
    vjoys.sort_unstable();
    if keyboard {
        present.push("Keyboard".to_string());
    }
    if mouse {
        present.push("Mouse".to_string());
    }
    present.extend(vjoys.iter().map(|n| format!("vJoy {n}")));
    let mut missing: Vec<Value> = Vec::new();
    for mut s in sticks {
        if s.plugged {
            if !present.contains(&s.name) {
                present.push(s.name.clone());
            }
            continue;
        }
        s.vjoys.sort_unstable();
        let examples: Vec<&String> = s.commands.iter().take(3).map(|(_, n)| n).collect();
        missing.push(json!({
            "name": s.name, "guid": s.guid, "vid": s.vid, "pid": s.pid,
            "vjoys": s.vjoys, "commands": s.commands.len(), "examples": examples,
            "row": s.row.map(|(_, k)| k),
        }));
    }
    missing.sort_by_key(|r| std::cmp::Reverse(r["commands"].as_u64().unwrap_or(0)));
    Some((missing, present))
}

/// S49: adds `feedsFrom` (the names of the sticks the open profile sends to it, plugged or not)
/// to each vJoy row of a `hardware` reply, when the call carries `feeds`.
pub fn add_feeds_from(rows: &mut [Value], args: &Value, order: &VjoyOrder) {
    let Some(outputs) = args
        .get("feeds")
        .and_then(|f| f.get("outputs"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for row in rows.iter_mut() {
        if row["kind"] != json!("vjoy") {
            continue;
        }
        let index = row["key"]
            .as_str()
            .and_then(|k| k.rsplit(':').next())
            .and_then(|i| i.parse::<u32>().ok());
        let Some(index) = index else { continue };
        let vjoy = u64::from(order.vjoy_for(index));
        let mut names: Vec<String> = Vec::new();
        for o in outputs {
            if o.get("vjoy").and_then(Value::as_u64) != Some(vjoy) {
                continue;
            }
            for f in o
                .get("feeds")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(n) = f.get("deviceName").and_then(Value::as_str) {
                    if !names.iter().any(|x| x == n) {
                        names.push(n.to_string());
                    }
                }
            }
        }
        row["feedsFrom"] = json!(names);
    }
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
        let kind_text = kind.text();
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
