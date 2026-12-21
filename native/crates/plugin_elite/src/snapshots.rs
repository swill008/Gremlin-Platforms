// SPDX-License-Identifier: GPL-3.0-only
//! Watching Elite's keybinds files and the dated snapshots (gripe list 2, item 9).
//!
//! The host calls `tick {}` every few seconds while the plugin is enabled (and `files_changed`
//! when the Bindings folder changes); both run [`tick`]. It compares a fingerprint (SHA-256) of
//! `StartPreset.4.start` and of the active `.binds` files in the Bindings folder with the last one
//! seen. Three outcomes for a file that differs:
//! - its new hash is one the plugin planned ([`note_plan`]): written by Gremlin ("ours"), no
//!   snapshot, only `changed: true` so the window reads again; that planned hash is then
//!   forgotten, so the same bytes written later by someone else count as an outside change;
//! - otherwise it changed outside Gremlin (Elite saving in the game, an update, an editor): the
//!   previous state, kept as a copy of the last file seen, is saved as a dated snapshot, and the
//!   reply carries a notice;
//! - a file seen for the first time is only remembered (the very first call of all also keeps a
//!   "first seen" snapshot, so there is always something to restore).
//!
//! A change not planned by Gremlin counts only when the file reads whole (a `.binds` file parses,
//! `StartPreset.4.start` names a preset) and has the same hash on two calls in a row (Q11): a
//! file Elite is half-way through writing is never taken as the new state or kept as "before".
//!
//! Folders in the plugin's data folder: `watch.json` (fingerprints, planned hashes, changes
//! waiting for their second call, the next creation number), `snapshots/_last/<file>` (the last
//! copy of each watched file) and `snapshots/<stamp>/` (the snapshots). Each snapshot's
//! `snapshot.json` has its creation number `n` (the order, newest first) and `firstOf`, the files
//! it holds the first copy of. Those first copies (the user's original keybinds) are never pruned;
//! of the rest the newest are kept, [`KEEP`] snapshots in all. A stamp `yyyy-mm-dd_hh-mm-ss` (UTC)
//! is the modified time of the changed file, so the plugin needs no clock; a second snapshot
//! with the same stamp gets `-2`. Every file is written to a temporary file and renamed, and a
//! snapshot folder is made under a temporary name and renamed when complete.
//!
//! Elite writes `StartPreset.4.start` by emptying it first: an empty read is ignored and the
//! previous fingerprint kept. A file that cannot be read in this call counts as unchanged.

use crate::binds::{self, MAX_FILE_BYTES};
use crate::dispatch::{Plugin, PluginError};
use crate::settings::{self, START_PRESET_FILE};
use crate::store::{civil_from_days, read_bytes_limited, sha256_hex, text_of, to_b64};
use crate::util::{read_text_limited, write_atomic, write_atomic_bytes};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const STATE_FILE: &str = "watch.json";
const SNAP_DIR: &str = "snapshots";
const LAST_DIR: &str = "_last";
const META_FILE: &str = "snapshot.json";
/// Snapshots kept (more only when there are more files whose first copy is kept).
pub const KEEP: usize = 30;
/// The start of a snapshot folder's name while it is being made.
const NEW_PREFIX: &str = "_new-";
/// Planned hashes kept.
const MAX_PLANNED: usize = 200;

fn perr(code: &'static str, text: impl Into<String>) -> PluginError {
    PluginError {
        code,
        text: text.into(),
    }
}

// ---- the kept state ----

/// What `watch.json` holds.
#[derive(Debug, Default)]
struct State {
    /// A first call has been made.
    seeded: bool,
    /// File name -> (hash, size) as last seen.
    files: HashMap<String, (String, u64)>,
    /// Hashes of files the plugin planned (new and replaced state), oldest first.
    planned: Vec<String>,
    /// File name -> hash of a change seen once and waiting for a second call with the same hash.
    pending: HashMap<String, String>,
    /// Files whose first copy is in a snapshot already.
    firsts: Vec<String>,
    /// The creation number of the next snapshot.
    next_n: u64,
}

fn load_state(data: &Path) -> State {
    // Creation numbers start at 1, also before watch.json exists.
    let mut st = State {
        next_n: 1,
        ..State::default()
    };
    let Ok(text) = read_text_limited(&data.join(STATE_FILE), 1024 * 1024) else {
        return st;
    };
    let Ok(root) = serde_json::from_str::<Value>(&text) else {
        return st;
    };
    st.seeded = root.get("seeded").and_then(Value::as_bool).unwrap_or(false);
    if let Some(map) = root.get("files").and_then(Value::as_object) {
        for (name, v) in map {
            if let Some(hash) = v.get("hash").and_then(Value::as_str) {
                let size = v.get("size").and_then(Value::as_u64).unwrap_or(0);
                st.files.insert(name.clone(), (hash.to_string(), size));
            }
        }
    }
    let texts = |key: &str| -> Vec<String> {
        root.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect()
    };
    st.planned = texts("planned");
    st.firsts = texts("firsts");
    if let Some(map) = root.get("pending").and_then(Value::as_object) {
        for (name, v) in map {
            if let Some(hash) = v.as_str() {
                st.pending.insert(name.clone(), hash.to_string());
            }
        }
    }
    st.next_n = root
        .get("nextN")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1);
    st
}

fn save_state(data: &Path, st: &State) -> Result<(), String> {
    let mut files = Map::new();
    for (name, (hash, size)) in &st.files {
        files.insert(name.clone(), json!({"hash": hash, "size": size}));
    }
    let text = serde_json::to_string_pretty(&json!({
        "seeded": st.seeded,
        "files": files,
        "planned": st.planned,
        "pending": st.pending,
        "firsts": st.firsts,
        "nextN": st.next_n,
    }))
    .map_err(|e| e.to_string())?;
    write_atomic(&data.join(STATE_FILE), &text)
}

/// Remembers the hashes of a file plan (`{files:[{newHash, expectHash, ...}]}`) the plugin is
/// handing to the host, so that a file with one of them is "ours" when it shows up changed: the
/// new bytes, and the old ones (an Undo or a History restore writes those back). A hash is
/// forgotten once it is seen; a plan that is never applied adds hashes that never appear, and
/// the oldest go after [`MAX_PLANNED`].
pub fn note_plan(data: &Path, plan: &Value) {
    let mut st = load_state(data);
    for f in plan
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for key in ["newHash", "expectHash"] {
            let Some(h) = f.get(key).and_then(Value::as_str).filter(|h| !h.is_empty()) else {
                continue;
            };
            if !st.planned.iter().any(|p| p == h) {
                st.planned.push(h.to_string());
            }
        }
    }
    let extra = st.planned.len().saturating_sub(MAX_PLANNED);
    st.planned.drain(..extra);
    let _ = save_state(data, &st);
}

// ---- stamps ----

/// `yyyy-mm-dd_hh-mm-ss` (UTC) for seconds since 1970.
fn stamp_from_secs(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let (y, m, d) = civil_from_days(days);
    let rem = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The stamp of a file's modified time (1970 when it can't be read).
fn stamp_of(path: &Path) -> String {
    let secs = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    stamp_from_secs(secs)
}

/// A snapshot folder name: a stamp, then maybe `-<n>`.
fn is_stamp(name: &str) -> bool {
    let b = name.as_bytes();
    if b.len() < 19 {
        return false;
    }
    let shape_ok = b[..19].iter().enumerate().all(|(i, c)| match i {
        4 | 7 | 13 | 16 => *c == b'-',
        10 => *c == b'_',
        _ => c.is_ascii_digit(),
    });
    let rest = &b[19..];
    shape_ok
        && (rest.is_empty()
            || (rest[0] == b'-' && rest.len() > 1 && rest[1..].iter().all(u8::is_ascii_digit)))
}

/// `2026-12-19_18-43-10` -> `2026-12-19T18:43:10Z`.
fn iso_of(stamp: &str) -> String {
    match stamp.get(..19) {
        Some(s) => format!("{}T{}:{}:{}Z", &s[..10], &s[11..13], &s[14..16], &s[17..19]),
        None => String::new(),
    }
}

/// `2026-12-19T18:43:10Z` -> `2026-12-19 18:43:10 UTC`.
fn shown_when(iso: &str) -> String {
    format!("{} UTC", iso.replace('T', " ").trim_end_matches('Z'))
}

// ---- the files ----

/// One watched file as read now.
struct Seen {
    name: String,
    path: PathBuf,
    bytes: Vec<u8>,
    hash: String,
}

fn seen(name: String, path: PathBuf, bytes: Vec<u8>) -> Seen {
    Seen {
        hash: sha256_hex(&bytes),
        name,
        path,
        bytes,
    }
}

/// The file reads whole: `StartPreset.4.start` names a preset, a `.binds` file parses.
fn reads_whole(s: &Seen) -> bool {
    let Ok(text) = text_of(&s.bytes) else {
        return false;
    };
    if s.name == START_PRESET_FILE {
        binds::parse_start_preset(text).iter().any(Option::is_some)
    } else {
        binds::parse(text).is_ok()
    }
}

/// `StartPreset.4.start` and the active `.binds` files that are in the Bindings folder. None when
/// StartPreset can't be read or is empty (Elite is rewriting it): nothing is compared then.
fn read_current(folder: &Path) -> Option<Vec<Seen>> {
    let start = folder.join(START_PRESET_FILE);
    let bytes = read_bytes_limited(&start, 64 * 1024).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let names = binds::parse_start_preset(text_of(&bytes).ok()?);
    let mut out = vec![seen(START_PRESET_FILE.to_string(), start, bytes)];
    for preset in names.iter().flatten() {
        let Some(path) = binds::find_preset_file(folder, preset) else {
            continue; // Elite's own preset in the game folder: not watched
        };
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if out.iter().any(|s| s.name == name) {
            continue;
        }
        let Ok(bytes) = read_bytes_limited(&path, MAX_FILE_BYTES) else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        out.push(seen(name, path, bytes));
    }
    Some(out)
}

/// A free snapshot folder name with this stamp (`-2`, `-3`, ... when the stamp is taken).
fn free_snapshot_name(root: &Path, stamp: &str) -> Option<String> {
    (1..100)
        .map(|n| {
            if n == 1 {
                stamp.to_string()
            } else {
                format!("{stamp}-{n}")
            }
        })
        .find(|name| !root.join(name).exists())
}

/// Writes one snapshot folder: the files and `snapshot.json`, in a folder with a temporary name
/// that is renamed when it is complete. Files whose first copy this is are recorded in
/// `firstOf` and in `st.firsts`; the creation number comes from `st.next_n`. Returns the name.
fn write_snapshot(
    root: &Path,
    st: &mut State,
    stamp: &str,
    reason: &str,
    files: &[(String, Vec<u8>)],
) -> Result<String, String> {
    let name = free_snapshot_name(root, stamp)
        .ok_or_else(|| "the snapshot folder could not be made".to_string())?;
    let tmp = root.join(format!("{NEW_PREFIX}{name}"));
    let _ = fs::remove_dir_all(&tmp);
    let first_of: Vec<String> = files
        .iter()
        .map(|(file, _)| file.clone())
        .filter(|file| !st.firsts.contains(file))
        .collect();
    let meta = json!({
        "when": iso_of(&name), "reason": reason, "n": st.next_n, "firstOf": first_of,
    });
    let made = fill_snapshot_dir(&tmp, meta, files)
        .and_then(|()| fs::rename(&tmp, root.join(&name)).map_err(|e| e.to_string()));
    if let Err(e) = made {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    st.next_n += 1;
    st.firsts.extend(first_of);
    Ok(name)
}

/// Writes the files and `snapshot.json` (`meta` with the file list added) into `dir`.
fn fill_snapshot_dir(
    dir: &Path,
    mut meta: Value,
    files: &[(String, Vec<u8>)],
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut list: Vec<Value> = Vec::new();
    for (file, bytes) in files {
        write_atomic_bytes(&dir.join(file), bytes)?;
        list.push(json!({"name": file, "hash": sha256_hex(bytes), "size": bytes.len()}));
    }
    meta["files"] = Value::Array(list);
    let text = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(META_FILE), &text)
}

/// The snapshot folders with their `snapshot.json`, newest first (by creation number, then name).
fn snapshot_dirs(root: &Path) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = fs::read_dir(root)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| is_stamp(n))
                .filter_map(|n| read_meta(&root.join(&n)).map(|m| (n, m)))
                .collect()
        })
        .unwrap_or_default();
    let n_of = |m: &Value| m.get("n").and_then(Value::as_u64).unwrap_or(0);
    out.sort_by(|(a, ma), (b, mb)| n_of(mb).cmp(&n_of(ma)).then_with(|| b.cmp(a)));
    out
}

/// A snapshot that holds the first copy of a file (never pruned).
fn holds_a_first(meta: &Value) -> bool {
    meta.get("firstOf")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
}

/// Keeps every snapshot that holds a file's first copy and the newest of the rest, [`KEEP`] in
/// all; removes folders left half-made. Other folders (`_last`) are never touched.
fn prune(root: &Path) {
    if let Ok(read) = fs::read_dir(root) {
        for e in read.flatten() {
            if e.file_name().to_string_lossy().starts_with(NEW_PREFIX) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
    let all = snapshot_dirs(root);
    let firsts = all.iter().filter(|(_, m)| holds_a_first(m)).count();
    let room = KEEP.saturating_sub(firsts);
    for (name, _) in all.iter().filter(|(_, m)| !holds_a_first(m)).skip(room) {
        let _ = fs::remove_dir_all(root.join(name));
    }
}

/// A file changed outside Gremlin.
struct Outside {
    name: String,
    /// What the file was before (the last copy), when there is one.
    before: Option<Vec<u8>>,
    stamp: String,
}

// ---- the methods ----

/// `tick {}` and `files_changed {paths?}` -> `{changed, snapshot?, notices?, skipped?}`.
/// `changed` is true when a watched file differs from the last time (written by Gremlin or not),
/// so the window reads again. `skipped: true` when the `watch` setting is off.
pub fn tick(plugin: &mut Plugin, _args: &Value) -> Result<Value, PluginError> {
    let ctx = plugin.ctx()?;
    if !ctx.watch_on() {
        return Ok(json!({"changed": false, "skipped": true}));
    }
    let Some(folder) = settings::bindings_folder(&ctx).filter(|f| f.is_dir()) else {
        return Ok(json!({"changed": false}));
    };
    Ok(check(ctx.data, &folder))
}

/// Compares the folder with the last state seen; see the module text.
pub fn check(data: &Path, folder: &Path) -> Value {
    let Some(current) = read_current(folder) else {
        return json!({"changed": false});
    };
    let mut st = load_state(data);
    let first = !st.seeded;
    let root = data.join(SNAP_DIR);
    let last = root.join(LAST_DIR);
    let _ = fs::create_dir_all(&last);

    let mut ours = false;
    let mut new_files = false;
    let mut outside: Vec<Outside> = Vec::new();
    // The files whose state now is taken as seen (the others wait for a whole, steady read).
    let mut taken: Vec<&Seen> = Vec::new();
    for s in &current {
        let known = st.files.get(&s.name).map(|(h, _)| h.clone());
        if known.as_deref() == Some(s.hash.as_str()) {
            st.pending.remove(&s.name);
            taken.push(s);
            continue;
        }
        if let Some(i) = st.planned.iter().position(|p| *p == s.hash) {
            st.planned.remove(i); // seen once: the same bytes later are not ours
            st.pending.remove(&s.name);
            ours = true;
            taken.push(s);
            continue;
        }
        // Not ours: only a whole file, with the same hash as on the last call (Q11).
        if !reads_whole(s) {
            st.pending.remove(&s.name);
            continue;
        }
        if !first && st.pending.get(&s.name) != Some(&s.hash) {
            st.pending.insert(s.name.clone(), s.hash.clone());
            continue;
        }
        st.pending.remove(&s.name);
        taken.push(s);
        if known.is_none() {
            new_files = !first; // a file seen for the first time is only remembered
        } else {
            outside.push(Outside {
                name: s.name.clone(),
                before: fs::read(last.join(&s.name)).ok(),
                stamp: stamp_of(&s.path),
            });
        }
    }

    let mut notices: Vec<Value> = Vec::new();
    let mut snapshot: Option<String> = None;
    if first {
        let files: Vec<(String, Vec<u8>)> = taken
            .iter()
            .map(|s| (s.name.clone(), s.bytes.clone()))
            .collect();
        let stamp = taken
            .iter()
            .map(|s| stamp_of(&s.path))
            .max()
            .unwrap_or_default();
        if !files.is_empty() {
            snapshot = write_snapshot(&root, &mut st, &stamp, "first seen", &files).ok();
        }
    } else if !outside.is_empty() {
        let files: Vec<(String, Vec<u8>)> = outside
            .iter()
            .filter_map(|o| o.before.clone().map(|b| (o.name.clone(), b)))
            .collect();
        let names: Vec<&str> = outside.iter().map(|o| o.name.as_str()).collect();
        let mut text = format!(
            "Elite's keybinds changed outside Gremlin ({}).",
            names.join(", ")
        );
        let mut level = "info";
        if !files.is_empty() {
            let stamp = outside
                .iter()
                .map(|o| o.stamp.clone())
                .max()
                .unwrap_or_default();
            match write_snapshot(&root, &mut st, &stamp, "changed outside Gremlin", &files) {
                Ok(name) => {
                    text.push_str(" The earlier state was kept as a snapshot.");
                    snapshot = Some(name);
                }
                Err(e) => {
                    level = "warning";
                    text.push_str(&format!(" The earlier state could not be kept ({e})."));
                }
            }
        }
        notices.push(json!({"level": level, "text": text}));
    }

    // Remember what is there now, and keep a copy of every file for the next change.
    for s in taken {
        let known = st.files.get(&s.name).map(|(h, _)| h.as_str());
        if known != Some(s.hash.as_str()) || !last.join(&s.name).is_file() {
            let _ = write_atomic_bytes(&last.join(&s.name), &s.bytes);
        }
        st.files
            .insert(s.name.clone(), (s.hash.clone(), s.bytes.len() as u64));
    }
    st.seeded = true;
    let _ = save_state(data, &st);
    prune(&root);

    let mut reply = Map::new();
    reply.insert(
        "changed".to_string(),
        json!(ours || new_files || !outside.is_empty()),
    );
    if let Some(name) = snapshot {
        reply.insert("snapshot".to_string(), json!(name));
    }
    if !notices.is_empty() {
        reply.insert("notices".to_string(), Value::Array(notices));
    }
    Value::Object(reply)
}

/// `snapshots {}` -> `{items:[{name, when, whenText, reason, files:[{name, size, sameAsCurrent}]}]}`,
/// newest first (by creation number). `when` is ISO time in UTC; `sameAsCurrent` is true when the file in the Bindings
/// folder already equals the snapshot's copy.
pub fn list(plugin: &mut Plugin, _args: &Value) -> Result<Value, PluginError> {
    let ctx = plugin.ctx()?;
    let folder = settings::bindings_folder(&ctx);
    let root = ctx.data.join(SNAP_DIR);
    let mut items: Vec<Value> = Vec::new();
    for (name, meta) in snapshot_dirs(&root) {
        let files: Vec<Value> = meta_files(&meta)
            .into_iter()
            .map(|(file, hash, size)| {
                let same = folder
                    .as_deref()
                    .and_then(|f| read_bytes_limited(&f.join(&file), MAX_FILE_BYTES).ok())
                    .is_some_and(|b| sha256_hex(&b) == hash);
                json!({"name": file, "size": size, "sameAsCurrent": same})
            })
            .collect();
        let when = iso_of(&name);
        items.push(json!({
            "name": name,
            "when": when,
            "whenText": shown_when(&when),
            "reason": meta.get("reason").and_then(Value::as_str).unwrap_or(""),
            "files": files,
        }));
    }
    Ok(json!({"items": items}))
}

/// `delete_snapshot {snapshot}` -> the new `snapshots` answer. Removes that one snapshot folder
/// from the plugin's own snapshot folder; nothing else. Errors: `bad_snapshot` (not a snapshot
/// name: no path, no `_last`, no temporary folder), `no_snapshot` (no such snapshot).
pub fn delete_snapshot(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError> {
    let ctx = plugin.ctx()?;
    let name = args.get("snapshot").and_then(Value::as_str).unwrap_or("");
    if !is_stamp(name) {
        return Err(perr("bad_snapshot", "That is not the name of a snapshot."));
    }
    let root = ctx.data.join(SNAP_DIR);
    let dir = root.join(name);
    if !dir.is_dir() || read_meta(&dir).is_none() {
        return Err(perr("no_snapshot", "That snapshot was not found."));
    }
    fs::remove_dir_all(&dir).map_err(|e| {
        perr(
            "delete_failed",
            format!("The snapshot could not be deleted ({e})."),
        )
    })?;
    list(plugin, &json!({}))
}

fn read_meta(dir: &Path) -> Option<Value> {
    let text = read_text_limited(&dir.join(META_FILE), 1024 * 1024).ok()?;
    serde_json::from_str(&text).ok()
}

/// (name, hash, size) of each file a `snapshot.json` lists.
fn meta_files(meta: &Value) -> Vec<(String, String, u64)> {
    meta.get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let name = f.get("name").and_then(Value::as_str)?.to_string();
            let hash = f.get("hash").and_then(Value::as_str)?.to_string();
            let size = f.get("size").and_then(Value::as_u64).unwrap_or(0);
            Some((name, hash, size))
        })
        .collect()
}

/// A file name that may be written back: one name inside the Bindings folder, `StartPreset.4.start`
/// or a `.binds` file. (`snapshot.json` is read from the data folder; its names are not trusted.)
fn restorable(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
        && (name == START_PRESET_FILE || name.to_ascii_lowercase().ends_with(".binds"))
}

/// `restore_plan {name}` -> `{files:[{path, bytes_b64, expectHash, newHash, create}], label,
/// text}`: the plan that puts the snapshot's files back in the Bindings folder, for the host to
/// carry out (it backs up what is there now, so a restore can be undone). Files that already equal
/// the snapshot are left out. Errors: `bad_snapshot`, `no_snapshot`, `refused`, `bad_file`.
pub fn restore_plan(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError> {
    let ctx = plugin.ctx()?;
    let folder = settings::bindings_check(settings::bindings_folder(&ctx).as_deref())?;
    let name = args.get("name").and_then(Value::as_str).unwrap_or("");
    if !is_stamp(name) {
        return Err(perr("bad_snapshot", "That is not the name of a snapshot."));
    }
    let dir = ctx.data.join(SNAP_DIR).join(name);
    let Some(meta) = read_meta(&dir) else {
        return Err(perr("no_snapshot", "That snapshot was not found."));
    };
    let mut files: Vec<Value> = Vec::new();
    for (file, _, _) in meta_files(&meta) {
        if !restorable(&file) {
            return Err(perr(
                "refused",
                format!("The snapshot names a file that is not restored: {file}."),
            ));
        }
        let new = read_bytes_limited(&dir.join(&file), MAX_FILE_BYTES).map_err(|e| {
            perr(
                "bad_file",
                format!("The snapshot's copy of {file} could not be read ({e})."),
            )
        })?;
        let target = folder.join(&file);
        let old = read_bytes_limited(&target, MAX_FILE_BYTES).ok();
        if old.as_deref() == Some(new.as_slice()) {
            continue;
        }
        files.push(json!({
            "path": target.to_string_lossy(),
            "bytes_b64": to_b64(&new),
            "expectHash": old.as_deref().map(sha256_hex).unwrap_or_default(),
            "newHash": sha256_hex(&new),
            "create": old.is_none(),
        }));
    }
    let when = shown_when(&iso_of(name));
    let plan = json!({
        "files": files,
        "label": format!("Restore the Elite keybinds from {when}"),
        "text": if files.is_empty() {
            "Elite's keybinds already match this snapshot."
        } else {
            "Open the Controls screen in Elite to load the restored keybinds."
        },
    });
    note_plan(ctx.data, &plan);
    Ok(plan)
}
