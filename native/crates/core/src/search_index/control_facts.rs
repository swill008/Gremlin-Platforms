// SPDX-License-Identifier: GPL-3.0-only

//! What the Search index knows about one stick's controls, as neutral facts for a program
//! plugin's recommendations (15 S24): per control of the stick, which keys, vJoy controls and
//! mouse buttons it is bound to, in which place (profile, open profile, Device Library
//! configuration) and mode, which program command the binding is linked to (if any), how
//! often and how recently.
//!
//! The reducer only restates rows. It never reads what a command or a key means: the plugin
//! interprets the facts (S10, S13). A stick is found by its USB vendor and product id: the
//! row's own, or the one a caller can give for a device that is plugged in now, or a guid
//! the caller knows to be that model.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{json, Value};

use super::SearchRow;
use crate::event::UUID_KEYBOARD;
use crate::modules::guid_key;
use crate::references::{IdKey, Target};

/// Uses listed per control, newest first; the rest are only counted (`more`).
pub const MAX_USES: usize = 200;

/// A USB vendor and product id from "VVVVPPPP" (8 hex digits, vendor first, as Elite writes a
/// device it has no name for), or "VVVV:PPPP" / "VVVV/PPPP"; `None` when it is neither.
pub fn parse_vid_pid(text: &str) -> Option<(u16, u16)> {
    let digits: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, ':' | '/' | '-' | '_' | ' '))
        .collect();
    if digits.len() != 8 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        u16::from_str_radix(&digits[..4], 16).ok()?,
        u16::from_str_radix(&digits[4..], 16).ok()?,
    ))
}

/// "VVVVPPPP", upper case.
pub fn vid_pid_text((vendor, product): (u16, u16)) -> String {
    format!("{vendor:04X}{product:04X}")
}

fn kind_name(input_type: i64) -> Option<&'static str> {
    match input_type {
        2 => Some("axis"),
        3 => Some("button"),
        4 => Some("hat"),
        _ => None,
    }
}

/// What the row's action sends: keys, vJoy controls, mouse buttons (other targets are no
/// outputs a recommendation can use).
fn outputs_of(row: &SearchRow) -> Vec<Value> {
    let mut found: Vec<Value> = Vec::new();
    for target in &row.target_keys {
        let output = match target {
            Target::Input(guid, 1, IdKey::Key(scan, extended))
                if guid_key(guid) == guid_key(UUID_KEYBOARD) =>
            {
                json!({"type": "key", "scan": scan, "extended": extended})
            }
            Target::Vjoy(device, input_type, id) => match kind_name(*input_type) {
                Some(kind) => json!({"type": "vjoy", "vjoy": device, "kind": kind, "id": id}),
                None => continue,
            },
            Target::Mouse(name) => json!({"type": "mouse", "name": name}),
            _ => continue,
        };
        if !found.contains(&output) {
            found.push(output);
        }
    }
    found.sort_by_key(Value::to_string);
    found
}

/// One place a control is bound to something: grouped, with how many bindings say so.
struct Use {
    source: String,
    source_name: String,
    source_path: String,
    mode: String,
    link: Option<String>,
    outputs: Vec<Value>,
    stamp_ms: Option<u64>,
    count: u64,
}

/// The facts for the stick `vid_pid`: `{"ok": true, "vidPid", "rows", "controls": [...]}`.
///
/// A row is the stick's when its own `vid_pid` is it, or `plugged(guid)` says so (a device
/// plugged in now, whose ids the rows did not know when they were made), or its guid is
/// one of `known_guids` (guids the caller knows to be this model). Only the stick's axes,
/// buttons and hats count, and only a binding's own mode (a child mode's inherited copy
/// would count the binding twice). Each control is
/// `{"control": {"kind": "axis"|"button"|"hat", "id"}, "count", "newest", "more",
/// "uses": [{"source": "profile"|"open"|"library", "sourceName", "sourcePath", "mode",
/// "link": "plugin:command"|null, "stamp", "count", "outputs": [...]}]}`; `stamp` and
/// `newest` are milliseconds since 1970 (null when unknown); an output is
/// `{"type":"key","scan","extended"}`, `{"type":"vjoy","vjoy","kind","id"}` or
/// `{"type":"mouse","name"}`. Controls are ordered by kind then id, uses newest first.
pub fn control_facts(
    rows: &[Arc<SearchRow>],
    vid_pid: (u16, u16),
    plugged: &dyn Fn(&str) -> Option<(u16, u16)>,
    known_guids: &[String],
) -> Value {
    let known: BTreeSet<String> = known_guids.iter().map(|g| guid_key(g)).collect();
    let mut is_stick: BTreeMap<String, bool> = BTreeMap::new();
    let mut controls: BTreeMap<(&'static str, i64), Vec<Use>> = BTreeMap::new();
    let mut matched = 0usize;
    for row in rows {
        let Some(kind) = kind_name(row.input_type) else {
            continue;
        };
        let IdKey::Num(id) = row.input_id else {
            continue;
        };
        if !row.inherited_from.is_empty() {
            continue;
        }
        let key = guid_key(&row.device_guid);
        let mine = row.vid_pid == Some(vid_pid)
            || *is_stick.entry(key.clone()).or_insert_with(|| {
                known.contains(&key) || plugged(&row.device_guid) == Some(vid_pid)
            });
        if !mine {
            continue;
        }
        let outputs = outputs_of(row);
        if outputs.is_empty() {
            continue;
        }
        matched += 1;
        let link = row.link.as_ref().map(|l| l.property_value());
        let uses = controls.entry((kind, id)).or_default();
        let same = uses.iter_mut().find(|u| {
            u.source == row.source
                && u.source_name == row.source_name
                && u.source_path == row.source_path
                && u.mode == row.mode
                && u.link == link
                && u.outputs == outputs
        });
        match same {
            Some(u) => u.count += 1,
            None => uses.push(Use {
                source: row.source.clone(),
                source_name: row.source_name.clone(),
                source_path: row.source_path.clone(),
                mode: row.mode.clone(),
                link,
                outputs,
                stamp_ms: row.stamp_ms,
                count: 1,
            }),
        }
    }
    let controls: Vec<Value> = controls
        .into_iter()
        .map(|((kind, id), mut uses)| {
            let count: u64 = uses.iter().map(|u| u.count).sum();
            let newest = uses.iter().filter_map(|u| u.stamp_ms).max();
            // Newest first (no time last), then by name so the order never wobbles.
            uses.sort_by(|a, b| {
                b.stamp_ms
                    .cmp(&a.stamp_ms)
                    .then_with(|| a.source_name.cmp(&b.source_name))
                    .then_with(|| a.mode.cmp(&b.mode))
            });
            let more = uses.len().saturating_sub(MAX_USES);
            uses.truncate(MAX_USES);
            json!({
                "control": {"kind": kind, "id": id},
                "count": count,
                "newest": newest,
                "more": more,
                "uses": uses.into_iter().map(|u| json!({
                    "source": u.source,
                    "sourceName": u.source_name,
                    "sourcePath": u.source_path,
                    "mode": u.mode,
                    "link": u.link,
                    "stamp": u.stamp_ms,
                    "count": u.count,
                    "outputs": u.outputs,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "ok": true,
        "vidPid": vid_pid_text(vid_pid),
        "rows": matched,
        "controls": controls,
    })
}
