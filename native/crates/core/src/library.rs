// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's operations, without a window (Python
//! `gremlin/device_library.py`, `gremlin/library_undo.py`; spec
//! `claude/program-map/10-device-library.md`).
//!
//! Built here: the list (`library.json`, kept whole through
//! [`LibraryFile`]) and every change of it that needs no profile: the rows of
//! the Library joined with the sticks set up and plugged in (S6), device
//! matching and keys (the recipes of [`crate::fingerprint`]), names and
//! descriptions (S7, S13), keeping configurations and autosaves with the
//! autosave limit (S16-S20, S19), delete / Remove from Library / Delete Saved
//! Setups / Keep (S15, S49, S52), Tidy (S38), search (S5), the library size
//! (S4), when sticks were seen (S8), the settings (S36), the last change
//! Undo uses (S41) and the Undo / Redo steps (S53).
//!
//! History (S51, 08 S12a): each change is one History entry ([`record`]: Python's
//! `_action`, `_finish`), written through the Library's one write path; `restore_history`
//! puts one back. Every result carries `titles`, what Python passes to `_name_action`; they
//! name the change's entry. Building a `.gmap`, Copy, Swap, Change vJoy Output and Make
//! Active are in `library_build`, `library_copy` and `library_swap`.
//!
//! Files are reached through [`LibraryFs`] (a folder; atomic writes), what the
//! program knows about sticks through [`LibraryEnv`], so tests use a temporary
//! folder and a fake environment.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use time::macros::format_description;
use time::{Duration as TimeDuration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

use crate::clock::Clock;
use crate::device_pack::xml_error::{plain_read_reason, FileKind};
use crate::fingerprint::{library_device_key, stored_guid_key};
use crate::history::KeptFiles;
use crate::library_profiles::background;
use crate::search_tags;
use crate::stores::{DevicePack, LibraryFile, PackMembers};
use crate::sync::lock;

mod move_to;
mod record;
pub use record::{HistoryRecorder, LibraryRecorder};
use record::{NameChange, RecordingFs};

/// The parts a configuration can hold, in the order Copy and Swap list them.
pub const PARTS: [&str; 5] = [
    "setup",
    "device_map",
    "appearance",
    "calibration",
    "bindings",
];
/// A damaged module file kept as it was (S20a).
pub const DAMAGED_PART: &str = "setup_damaged";
/// The order holds are listed in.
pub const HOLDS: [&str; 6] = [
    "setup",
    DAMAGED_PART,
    "device_map",
    "appearance",
    "calibration",
    "bindings",
];
/// What Copy and Swap tick to start (S23, S36).
pub const DEFAULT_PARTS: [&str; 4] = ["setup", "device_map", "appearance", "bindings"];
/// The reasons an autosave is kept.
pub const TRIGGERS: [&str; 6] = ["deleted", "module_file", "copy", "swap", "output", "pack"];
/// Autosaves kept per stick by default (S19).
pub const DEFAULT_KEEP: i64 = 10;

/// How many profile renames the Library keeps (`note_profile_renamed`).
pub const MAX_PROFILE_RENAMES: usize = 50;
/// The list's file name.
pub const LIST_NAME: &str = "library.json";
/// A configuration's file extension.
pub const GMAP_EXT: &str = ".gmap";
/// The longest folder or file name the Library makes from a name (S57).
pub const NAME_MAX: usize = 80;
/// The longest name of a configuration (S73).
pub const NAME_LIMIT: usize = 40;
const FORMAT: i64 = 1;
const GONE: &str = "That's no longer in the Device Library.";

// ---- helpers ---------------------------------------------------------------

/// Whitespace collapsed to single spaces, trimmed, lower-cased (`_collapsed`).
fn collapsed(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whitespace collapsed, case kept (`_clean`).
pub fn clean(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A device name as a file name: characters files can't hold become spaces
/// (`store.pack_file_name`).
fn pack_file_name(name: &str) -> String {
    let raw = clean(name);
    let raw = if raw.is_empty() {
        "device".to_owned()
    } else {
        raw
    };
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 {
                ' '
            } else {
                c
            }
        })
        .collect();
    let name = clean(&cleaned);
    let name = name.trim_matches(|c| c == ' ' || c == '.').to_owned();
    if name.is_empty() {
        "device".to_owned()
    } else {
        name
    }
}

/// A folder or file name the Library builds from `text`, cut to 80
/// characters (`_file_name`, S57).
pub fn file_name(text: &str) -> String {
    let name: String = pack_file_name(text).chars().take(NAME_MAX).collect();
    let name = name.trim_end_matches([' ', '.']).to_owned();
    if name.is_empty() {
        "device".to_owned()
    } else {
        name
    }
}

/// A few characters of a device id, to tell twins apart (`short_id`).
pub fn short_id(guid: &str) -> String {
    crate::pytext::upper(
        &guid
            .chars()
            .filter(|c| crate::pytext::is_alnum(*c))
            .take(8)
            .collect::<String>(),
    )
}

/// Python truthiness of a JSON value.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// A string field, "" when absent or not a string.
fn st(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

/// `rec.get(key) or fallback` for a string field.
fn st_or(rec: Option<&Value>, key: &str, fallback: &str) -> String {
    match rec.and_then(|r| r.get(key)).and_then(Value::as_str) {
        Some(s) if !s.is_empty() => s.to_owned(),
        _ => fallback.to_owned(),
    }
}

fn is_list_or_falsy(v: Option<&Value>) -> bool {
    !truthy(v) || v.is_some_and(Value::is_array)
}

fn is_dict_or_falsy(v: Option<&Value>) -> bool {
    !truthy(v) || v.is_some_and(Value::is_object)
}

// ---- the file system and the program, as the Library sees them -------------

/// A folder the Library keeps its files in; paths are relative to it, with
/// `/` as the separator.
pub trait LibraryFs: Send + Sync {
    /// The file's bytes, `None` when there is no such file.
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>>;
    /// Writes the whole file safely (a temporary file, then a swap).
    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()>;
    fn remove_file(&self, rel: &str) -> io::Result<()>;
    fn exists(&self, rel: &str) -> bool;
    /// A file's size in bytes, 0 when it can't be read.
    fn size(&self, rel: &str) -> u64;
    /// The folders directly in the library folder (names).
    fn dirs(&self) -> Vec<String>;
    /// Every file below a folder, as paths relative to the library folder.
    fn files_below(&self, dir: &str) -> Vec<String>;
    /// Removes a folder when it is empty; anything else is left.
    fn remove_dir_if_empty(&self, dir: &str);
    /// The full path of a file, for display.
    fn display(&self, rel: &str) -> String;
}

/// The Library's folder, shared by whoever reads or moves it (`device_library.folder()`, which
/// Python read from the settings on every call): Move… (10 S36) switches it for them all.
#[derive(Debug, Clone)]
pub struct LibraryRoot(Arc<RwLock<PathBuf>>);

impl LibraryRoot {
    pub fn new(folder: impl Into<PathBuf>) -> LibraryRoot {
        LibraryRoot(Arc::new(RwLock::new(folder.into())))
    }

    /// The folder now.
    pub fn get(&self) -> PathBuf {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set(&self, folder: &Path) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = folder.to_path_buf();
    }
}

/// [`LibraryFs`] over a real folder.
#[derive(Debug, Clone)]
pub struct DiskFs {
    root: LibraryRoot,
}

impl DiskFs {
    pub fn new(root: impl Into<PathBuf>) -> DiskFs {
        DiskFs {
            root: LibraryRoot::new(root),
        }
    }

    /// The folder, for whoever else reads it or moves the Library ([`Library::move_to`]).
    pub fn root(&self) -> &LibraryRoot {
        &self.root
    }

    fn path(&self, rel: &str) -> PathBuf {
        let mut p = self.root.get();
        for part in rel.split('/').filter(|s| !s.is_empty()) {
            p.push(part);
        }
        p
    }
}

impl LibraryFs for DiskFs {
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
        match std::fs::read(self.path(rel)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let path = self.path(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut name = path.as_os_str().to_owned();
        name.push(format!(
            ".{}-{}.tmp",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let tmp = PathBuf::from(name);
        let done = std::fs::write(&tmp, data).and_then(|()| std::fs::rename(&tmp, &path));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    }

    fn remove_file(&self, rel: &str) -> io::Result<()> {
        std::fs::remove_file(self.path(rel))
    }

    fn exists(&self, rel: &str) -> bool {
        self.path(rel).exists()
    }

    fn size(&self, rel: &str) -> u64 {
        std::fs::metadata(self.path(rel)).map_or(0, |m| m.len())
    }

    fn dirs(&self) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(self.root.get()) else {
            return Vec::new();
        };
        let mut out: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        out.sort();
        out
    }

    fn files_below(&self, dir: &str) -> Vec<String> {
        fn walk(base: &PathBuf, cur: &PathBuf, out: &mut Vec<String>) {
            let Ok(rd) = std::fs::read_dir(cur) else {
                return;
            };
            for entry in rd.filter_map(|e| e.ok()) {
                let p = entry.path();
                if p.is_dir() {
                    walk(base, &p, out);
                } else if let Ok(rel) = p.strip_prefix(base) {
                    let parts: Vec<String> = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    out.push(parts.join("/"));
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root.get(), &self.path(dir), &mut out);
        out.sort();
        out
    }

    fn remove_dir_if_empty(&self, dir: &str) {
        let _ = std::fs::remove_dir(self.path(dir));
    }

    fn display(&self, rel: &str) -> String {
        self.path(rel).to_string_lossy().into_owned()
    }
}

/// A stick set up here: one input module file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUp {
    pub name: String,
    pub guid: String,
    pub slug: String,
    pub built_in: bool,
}

/// One of the program's own inputs (Keyboard, OSC, the Logical Device).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalInput {
    pub guid: String,
    pub name: String,
    pub kind: String,
}

/// What the Library asks the rest of the program (the module store, the
/// device list, the Home cards' names).
pub trait LibraryEnv: Send + Sync {
    /// `(name, guid)` of each stick plugged in now (`_connected`).
    fn connected(&self) -> Vec<(String, String)>;
    /// Each input module file here, built-in inputs too (`_modules`).
    fn set_up(&self) -> Vec<SetUp>;
    /// True for the device id of a built-in input (`is_built_in_guid`).
    fn is_built_in_guid(&self, guid: &str) -> bool;
    /// The internal inputs always listed, those the Library lists only
    /// (`device_class.INTERNAL_INPUTS` filtered by `can("library_builtin")`).
    fn internal_inputs(&self) -> Vec<InternalInput>;
    /// The kind of a device (`device_class.device_kind`).
    fn device_kind(&self, guid: &str, own_name: &str) -> String;
    /// The name the Home card shows (`_alias`).
    fn alias(&self, guid: &str, default: &str) -> String;
    /// Sets the Home card's name; "" when done, else why it was refused.
    fn set_alias(&self, guid: &str, name: &str) -> String;
    /// Removes the device's folder whole; "" when done or it has none, else
    /// why not (`_remove_folder`). Only a folder that holds this device's id: one
    /// found by its name can be another stick's (S70).
    fn remove_device_folder(&self, name: &str, guid: &str) -> String;
}

// ---- results and rows -------------------------------------------------------

/// What an operation answers (Python `_result`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibResult {
    pub ok: bool,
    pub error: String,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    /// What Python names the action (`_name_action`): the caller's History
    /// entry title, the last one being the most specific.
    pub titles: Vec<String>,
    pub keys: Vec<String>,
    pub device: String,
    pub paths: Vec<String>,
    pub removed: Vec<String>,
    pub refused: Vec<(String, String)>,
    /// Remove from Library: the device still has a module file here.
    pub module_file: bool,
    pub setups: Vec<SetupRow>,
    pub removal: Option<RemovalPlan>,
}

impl LibResult {
    fn good() -> LibResult {
        LibResult {
            ok: true,
            ..LibResult::default()
        }
    }

    fn bad(error: impl Into<String>) -> LibResult {
        LibResult {
            ok: false,
            error: error.into(),
            ..LibResult::default()
        }
    }
}

/// What Remove from Library… would remove (`removal_plan`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalPlan {
    pub name: String,
    pub shown: String,
    pub setups: usize,
    pub module_file: bool,
    pub connected: bool,
}

/// A configuration as the list shows it (`_setup_out`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetupRow {
    pub key: String,
    pub device: String,
    /// The user's name for it, "" when it has none ([`setup_title`]).
    pub name: String,
    pub description: String,
    /// Who made it, "" for the user's own (S73).
    pub made_by: String,
    /// When it was saved; an imported one's is the file's.
    pub made: String,
    /// When it came into this Library: the list's order.
    pub created: String,
    pub origin: String,
    /// What it holds came as a device file, also when an autosave keeps it now.
    pub from_file: bool,
    pub own: bool,
    pub reason: String,
    pub holds: Vec<String>,
    pub profiles: Vec<Value>,
    pub vjoys: Map<String, Value>,
    pub pack: String,
    pub history: Vec<Value>,
    pub covers: Option<Vec<String>>,
    pub module_file: String,
}

/// A device row (`_view`).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub key: String,
    pub name: String,
    pub description: String,
    /// "connected", "not_connected", "deleted" or "builtin".
    pub state: String,
    pub guid: String,
    /// The module file's slug, "" when the stick has none here.
    pub module: String,
    pub built_in: bool,
    pub own_name: String,
    /// True when the user has given the device a name of their own (the one owner of
    /// aliases says so; 10 S68 shows Reset Name only then).
    pub renamed: bool,
    pub seen: String,
    pub setups: Vec<SetupRow>,
    /// The configuration the stick has now (S81), "active" in its record.
    pub active: Option<Active>,
}

/// One Save Profile As of the open profile ([`Library::note_profile_renamed`]): its old path
/// ("" for a first save), its new one, and for a first save which loaded profile it was
/// (`ProfilePort::open_model`; "" when not known).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileRename {
    pub from: String,
    pub to: String,
    pub model: String,
}

/// The active configuration of a device: which one, the profile its bindings are in ("" or
/// ".": the open one, never saved) and the digests of the stick at that moment (S82).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Active {
    pub setup: String,
    pub profile: String,
    pub module: String,
    pub bindings: String,
    /// Which loaded profile `profile` "." was (`ProfilePort::open_model`): another never-saved
    /// one opened since is not it. "" for a saved profile.
    pub model: String,
}

/// A configuration to keep: what `_keep` builds for one profile. `pack` is the
/// `.gmap` already built; the caller works out `holds`, `profiles` and
/// `vjoys` from it as `_contents` does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetupDraft {
    /// An autosave's reason; the user's name for the configuration ("": none).
    pub name: String,
    pub description: String,
    pub made_by: String,
    /// When it was saved ("": now).
    pub made: String,
    /// "user" or "autosave".
    pub origin: String,
    pub own: bool,
    pub reason: String,
    pub holds: Vec<String>,
    pub profiles: Vec<Value>,
    pub vjoys: Map<String, Value>,
    /// An autosave: the parts it was asked to keep and the module file kept
    /// exactly ("damaged", a file name, or "").
    pub covers: Option<Vec<String>>,
    pub module_file: String,
    pub pack: Vec<u8>,
    /// The module file's entry the pack must hold byte for byte once written
    /// (`_keep`'s `entry`: the damaged file or the exact copy): (entry, bytes).
    pub entry: Option<(String, Vec<u8>)>,
}

/// What the import page was filled in with (S76).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportTexts {
    pub name: String,
    pub made_by: String,
    pub description: String,
    /// The stick to add it to: (device name, guid); None: a separate device.
    pub onto: Option<(String, String)>,
}

/// What a device file holds, for the import page (S76).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackLook {
    pub name: String,
    pub made_by: String,
    pub description: String,
    pub made: String,
    pub device: String,
    /// The id in the file as the list stores it, "" when it has none.
    pub guid: String,
    pub holds: Vec<String>,
    pub modes: Vec<String>,
    pub actions: i64,
    /// The key of the one stick set up here with that id or, else, that model name.
    pub suggested: String,
}

/// What the label of a device file (`gmap.json`) says of the configuration (S73).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LabelTexts {
    pub name: String,
    pub made_by: String,
    pub description: String,
    pub made: String,
}

impl LabelTexts {
    pub fn of(head: &Value) -> LabelTexts {
        let said = |key: &str| head.get(key).and_then(Value::as_str).unwrap_or("");
        // A file without the date it was saved has the date it was exported.
        let made = if said("savedAt").is_empty() {
            said("exportedAt")
        } else {
            said("savedAt")
        };
        LabelTexts {
            name: limited_name(said("name")),
            made_by: clean(said("madeBy")),
            description: said("note").trim().to_owned(),
            made: parse_iso(made)
                .map(|_| made.chars().take(19).collect())
                .unwrap_or_default(),
        }
    }
}

/// The list's settings (S36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub keep: i64,
    pub default_parts: Vec<String>,
}

enum Fail {
    /// `library.json` exists but can't be read: never written over.
    Damaged(String),
    Io(String),
}

fn fail_text(f: &Fail) -> String {
    match f {
        Fail::Damaged(s) | Fail::Io(s) => s.clone(),
    }
}

/// Why a change of the list was not kept.
fn not_saved(f: &Fail) -> String {
    format!(
        "The Device Library list couldn't be saved ({}). Close any program that has it open, \
         then try again.",
        fail_text(f)
    )
}

fn empty_doc() -> Map<String, Value> {
    let mut doc = Map::new();
    doc.insert("format".into(), json!(FORMAT));
    doc.insert(
        "settings".into(),
        json!({"keep": DEFAULT_KEEP, "default_parts": DEFAULT_PARTS}),
    );
    doc.insert("devices".into(), json!([]));
    doc.insert("lastChange".into(), Value::Null);
    doc
}

fn devices_of(doc: &Map<String, Value>) -> &[Value] {
    doc.get("devices")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn devices_mut(doc: &mut Map<String, Value>) -> &mut Vec<Value> {
    if !doc.get("devices").is_some_and(Value::is_array) {
        doc.insert("devices".into(), json!([]));
    }
    match doc.get_mut("devices") {
        Some(Value::Array(a)) => a,
        _ => unreachable!("devices was just made a list"),
    }
}

fn setups_of(rec: &Value) -> &[Value] {
    rec.get("setups")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn setups_mut(rec: &mut Value) -> &mut Vec<Value> {
    if !rec.get("setups").is_some_and(Value::is_array) {
        if let Some(o) = rec.as_object_mut() {
            o.insert("setups".into(), json!([]));
        }
    }
    match rec.get_mut("setups") {
        Some(Value::Array(a)) => a,
        _ => unreachable!("setups was just made a list"),
    }
}

/// `_find_setup`: `(device index, setup index)`.
fn find_setup(doc: &Map<String, Value>, key: &str) -> Option<(usize, usize)> {
    for (d, rec) in devices_of(doc).iter().enumerate() {
        for (s, setup) in setups_of(rec).iter().enumerate() {
            if setup.get("key").and_then(Value::as_str) == Some(key) {
                return Some((d, s));
            }
        }
    }
    None
}

/// `_find_record`: the device's index.
fn find_record(doc: &Map<String, Value>, key: &str) -> Option<usize> {
    devices_of(doc)
        .iter()
        .position(|r| r.get("key").and_then(Value::as_str) == Some(key))
}

/// `_match`: the record for a device by id, else by name (S7). The device of a device file is
/// a stick only by its id, never by its name (S70).
fn match_record(records: &[Value], name: &str, guid: &str) -> Option<usize> {
    let want = stored_guid_key(guid);
    if !want.is_empty() {
        for (i, rec) in records.iter().enumerate() {
            if rec.is_object() && stored_guid_key(&st(rec, "guid")) == want {
                return Some(i);
            }
        }
    }
    let named = collapsed(name);
    if named.is_empty() {
        return None;
    }
    for (i, rec) in records.iter().enumerate() {
        if !rec.is_object() {
            continue;
        }
        let rg = st(rec, "guid");
        if !want.is_empty() && !rg.is_empty() && stored_guid_key(&rg) != want {
            continue;
        }
        if st(rec, "kind") == "pack" && want.is_empty() != rg.is_empty() {
            continue;
        }
        if collapsed(&st(rec, "name")) == named || collapsed(&st(rec, "ownName")) == named {
            return Some(i);
        }
    }
    None
}

fn readable_setup(setup: &Value) -> bool {
    let Some(o) = setup.as_object() else {
        return false;
    };
    let key_ok = o
        .get("key")
        .and_then(Value::as_str)
        .is_some_and(|k| !k.is_empty());
    let file_ok = o.get("file").is_none_or(Value::is_string);
    key_ok
        && file_ok
        && ["holds", "profiles", "history", "covers"]
            .iter()
            .all(|k| is_list_or_falsy(o.get(*k)))
        && is_dict_or_falsy(o.get("vjoys"))
}

fn readable_record(rec: &Value) -> bool {
    let Some(o) = rec.as_object() else {
        return false;
    };
    o.get("key")
        .and_then(Value::as_str)
        .is_some_and(|k| !k.is_empty())
        && ["name", "ownName", "guid", "description", "seen", "kind"]
            .iter()
            .all(|k| !truthy(o.get(*k)) || o.get(*k).is_some_and(Value::is_string))
}

/// A configuration's name as it is stored: one line, at most [`NAME_LIMIT`] characters.
fn limited_name(text: &str) -> String {
    let name: String = clean(text).chars().take(NAME_LIMIT).collect();
    name.trim_end().to_owned()
}

/// The name, or without one the date it was saved (else came in), "2026-12-05".
fn name_or_date(name: &str, made: &str, created: &str) -> String {
    if !name.is_empty() {
        return name.to_owned();
    }
    let date = if made.is_empty() { created } else { made };
    date.chars().take(10).collect()
}

/// What a configuration is called everywhere it is shown (S73).
pub fn setup_title(setup: &SetupRow) -> String {
    name_or_date(&setup.name, &setup.made, &setup.created)
}

/// [`setup_title`] of a setup in the list.
fn title_of(setup: &Value) -> String {
    name_or_date(
        &clean(&st(setup, "name")),
        &st(setup, "made"),
        &st(setup, "created"),
    )
}

/// The active configuration of a record, None when it has none.
fn active_of(rec: &Value) -> Option<Active> {
    let active = rec.get("active")?;
    let setup = st(active, "setup");
    (!setup.is_empty()).then(|| Active {
        setup,
        profile: st(active, "profile"),
        module: st(active, "module"),
        bindings: st(active, "bindings"),
        model: st(active, "model"),
    })
}

/// The `active` record of a mark; `model` only for a never-saved profile.
pub(crate) fn active_json(a: &Active) -> Value {
    let mut v = json!({"setup": a.setup, "profile": a.profile,
                       "module": a.module, "bindings": a.bindings});
    if !a.model.is_empty() {
        v["model"] = json!(a.model);
    }
    v
}

/// The record has no active configuration any more: `gone` was deleted (None: whichever).
fn drop_active(rec: &mut Value, gone: Option<&str>) {
    let hit = active_of(rec).is_some_and(|a| gone.is_none_or(|k| a.setup == k));
    if let (true, Some(o)) = (hit, rec.as_object_mut()) {
        o.remove("active");
    }
}

/// What a setup holds, from a draft whose pack is the file `file`.
fn put_contents(setup: &mut Map<String, Value>, draft: &SetupDraft, file: &str) {
    setup.insert("holds".into(), json!(draft.holds));
    setup.insert("profiles".into(), Value::Array(draft.profiles.clone()));
    setup.insert("vjoys".into(), Value::Object(draft.vjoys.clone()));
    setup.insert("file".into(), json!(file));
    if let Some(covers) = &draft.covers {
        setup.insert("covers".into(), json!(covers));
        setup.insert("moduleFile".into(), json!(draft.module_file));
    } else {
        setup.remove("covers");
        setup.remove("moduleFile");
    }
}

/// What a configuration holds, with the date it was saved: what replacing it changes.
const CONTENTS: [&str; 7] = [
    "holds",
    "profiles",
    "vjoys",
    "file",
    "covers",
    "moduleFile",
    "made",
];
/// Whose a configuration is; an autosave of its earlier contents keeps these in "replaced".
const WHOSE: [&str; 3] = ["origin", "own", "reason"];

/// These fields of `from` in `to`, gone from `to` when `from` lacks them.
fn copy_fields(to: &mut Map<String, Value>, from: &Value, keys: &[&str]) {
    for key in keys {
        match from.get(*key) {
            Some(value) => {
                to.insert((*key).to_owned(), value.clone());
            }
            None => {
                to.remove(*key);
            }
        }
    }
}

/// `_newest_first`: newest first; kept in the same second, the later one first.
fn newest_first(setups: &[Value]) -> Vec<&Value> {
    let mut order: Vec<(usize, &Value)> = setups.iter().enumerate().collect();
    order.sort_by_key(|a| (st(a.1, "created"), a.0));
    order.into_iter().rev().map(|(_, s)| s).collect()
}

fn setup_out(fs: &dyn LibraryFs, device_key: &str, setup: &Value) -> SetupRow {
    let holds_set: Vec<&str> = setup
        .get("holds")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let list = |k: &str| -> Vec<Value> {
        setup
            .get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let has_covers = setup.get("covers").is_some();
    SetupRow {
        key: st(setup, "key"),
        device: device_key.to_owned(),
        name: st(setup, "name"),
        description: st(setup, "description"),
        made_by: st(setup, "madeBy"),
        made: st(setup, "made"),
        created: st(setup, "created"),
        origin: st_or(Some(setup), "origin", "user"),
        from_file: [Some(setup), setup.get("replaced")]
            .into_iter()
            .flatten()
            .any(|s| st(s, "origin") == "pack"),
        own: truthy(setup.get("own")),
        reason: st(setup, "reason"),
        holds: HOLDS
            .iter()
            .filter(|p| holds_set.contains(p))
            .map(|p| (*p).to_owned())
            .collect(),
        profiles: list("profiles"),
        vjoys: setup
            .get("vjoys")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        pack: fs.display(&st(setup, "file")),
        history: list("history"),
        covers: has_covers.then(|| {
            list("covers")
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        }),
        module_file: if has_covers {
            st(setup, "moduleFile")
        } else {
            String::new()
        },
    }
}

/// Parses a stored date ("2026-12-11T10:30:00", fractions and a zone cut).
fn parse_iso(text: &str) -> Option<PrimitiveDateTime> {
    let head: Vec<char> = text.chars().take(19).collect();
    if head.len() != 19 {
        return None;
    }
    let num = |from: usize, to: usize, sep: Option<(usize, char)>| -> Option<i32> {
        if let Some((at, c)) = sep {
            if head[at] != c {
                return None;
            }
        }
        let t: String = head[from..to].iter().collect();
        if t.chars().all(|c| c.is_ascii_digit()) {
            t.parse().ok()
        } else {
            None
        }
    };
    let year = num(0, 4, None)?;
    let month = num(5, 7, Some((4, '-')))?;
    let day = num(8, 10, Some((7, '-')))?;
    let hour = num(11, 13, Some((10, 'T')))?;
    let minute = num(14, 16, Some((13, ':')))?;
    let second = num(17, 19, Some((16, ':')))?;
    let date = time::Date::from_calendar_date(
        year,
        time::Month::try_from(u8::try_from(month).ok()?).ok()?,
        u8::try_from(day).ok()?,
    )
    .ok()?;
    let at = time::Time::from_hms(
        u8::try_from(hour).ok()?,
        u8::try_from(minute).ok()?,
        u8::try_from(second).ok()?,
    )
    .ok()?;
    Some(PrimitiveDateTime::new(date, at))
}

/// `_write_pack`'s file work (on a program thread through [`Library::write_pack`]): writes
/// the pack, reads it back (and `entry`'s bytes: `_same_entry`), removes it when it doesn't
/// read back; "" or why it failed.
fn write_and_read_back(
    fs: &dyn LibraryFs,
    rel: &str,
    data: &[u8],
    entry: Option<&(String, Vec<u8>)>,
) -> String {
    let leaf = rel.rsplit('/').next().unwrap_or(rel);
    if let Err(e) = fs.write(rel, data) {
        return format!("{leaf} couldn't be written ({e}).");
    }
    let back = fs.read(rel).ok().flatten();
    let same = |bytes: &[u8]| match entry {
        None => true,
        Some((name, want)) => PackMembers::read(bytes)
            .ok()
            .is_some_and(|m| m.get(name) == Some(want.as_slice())),
    };
    if back
        .as_deref()
        .map(|b| DevicePack::read(b).is_ok() && same(b))
        != Some(true)
    {
        let _ = fs.remove_file(rel);
        return format!("{leaf} was written but couldn't be read back.");
    }
    String::new()
}

// ---- the library ------------------------------------------------------------

/// The Device Library over a folder.
pub struct Library {
    /// The folder; every write is noted into the open change's History entry.
    fs: RecordingFs,
    env: Box<dyn LibraryEnv>,
    clock: Arc<dyn Clock>,
    offset: UtcOffset,
    new_key: Box<dyn Fn(&str) -> String + Send + Sync>,
    lock: Mutex<()>,
    /// The configurations a change going on needs ([`Library::holding`]).
    needed: Mutex<HashSet<String>>,
}

/// While it lives the autosave limit removes none of the configurations it was made with.
pub struct Holding<'a>(&'a Library);

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        lock(&self.0.needed).clear();
    }
}

impl Library {
    /// A library over `fs`; times in the local zone, keys from the clock.
    pub fn new(fs: Box<dyn LibraryFs>, env: Box<dyn LibraryEnv>, clock: Arc<dyn Clock>) -> Library {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let seed_clock = Arc::clone(&clock);
        Library {
            fs: RecordingFs::new(fs),
            env,
            clock,
            offset: UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC),
            new_key: Box::new(move |prefix| {
                let nanos = seed_clock
                    .now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos());
                let n = N.fetch_add(1, Ordering::SeqCst);
                let mut h = Sha1::new();
                h.update(nanos.to_le_bytes());
                h.update(n.to_le_bytes());
                h.update(std::process::id().to_le_bytes());
                let mut hex = hex::encode(h.finalize());
                hex.truncate(8);
                format!("{prefix}-{hex}")
            }),
            lock: Mutex::new(()),
            needed: Mutex::new(HashSet::new()),
        }
    }

    /// The autosaves a change made on the way remove none of `keys` until this is dropped
    /// (changes run one at a time).
    pub fn holding(&self, keys: impl IntoIterator<Item = String>) -> Holding<'_> {
        *lock(&self.needed) = keys.into_iter().collect();
        Holding(self)
    }

    /// Where each change's History entry goes (`history.record`); none: no entries.
    pub fn with_recorder(self, recorder: Arc<dyn LibraryRecorder>) -> Library {
        self.fs.set_recorder(Some(recorder));
        self
    }

    /// `with _action(title, quiet):` `f`'s changes are one History entry, named by `title`
    /// or by the titles of its result (`_name_action`). Nested: part of the outer one.
    fn changing(&self, title: &str, quiet: bool, f: impl FnOnce() -> LibResult) -> LibResult {
        let _action = self.fs.action(title, quiet);
        let out = f();
        self.fs.name(&out.titles);
        out
    }

    /// `f`'s changes to the Library are ONE History entry. `f` answers "" when it went; any
    /// other answer (an error text) puts the list and every file it touched back as they were
    /// (an autosave taken for an action that then failed, older autosaves it pruned too) and
    /// writes no History entry.
    pub fn changing_together(&self, f: impl FnOnce() -> String) -> String {
        let _action = self.fs.action("", false);
        self.fs.undoable();
        let answer = f();
        if !answer.is_empty() {
            self.fs.take_back();
        }
        answer
    }

    /// Tests: the zone times are written in.
    pub fn with_offset(mut self, offset: UtcOffset) -> Library {
        self.offset = offset;
        self
    }

    /// Tests: times written in UTC, so a golden made on another zone's PC reads the same.
    pub fn with_utc(self) -> Library {
        self.with_offset(UtcOffset::UTC)
    }

    /// Tests: where new keys come from (`prefix` is "set" or "dev").
    pub fn with_keys(mut self, keys: impl Fn(&str) -> String + Send + Sync + 'static) -> Library {
        self.new_key = Box::new(keys);
        self
    }

    fn local_now(&self) -> PrimitiveDateTime {
        let t = OffsetDateTime::from(self.clock.now()).to_offset(self.offset);
        PrimitiveDateTime::new(t.date(), t.time())
    }

    /// `_iso`: now as "YYYY-MM-DDTHH:MM:SS".
    pub fn iso(&self) -> String {
        self.local_now()
            .format(format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second]"
            ))
            .unwrap_or_default()
    }

    fn stamp(&self) -> String {
        self.local_now()
            .format(format_description!(
                "[year]-[month]-[day] [hour][minute][second]"
            ))
            .unwrap_or_default()
    }

    // ---- reading and writing the list ----

    /// `_load`: the list, an empty one when there is none; `Damaged` when it
    /// can't be read.
    fn load(&self) -> Result<Map<String, Value>, Fail> {
        let bytes = match self.fs.read(LIST_NAME) {
            Ok(Some(b)) => b,
            Ok(None) => return Ok(empty_doc()),
            Err(e) => return Err(Fail::Damaged(format!("{LIST_NAME} couldn't be read: {e}"))),
        };
        let text = String::from_utf8(bytes)
            .map_err(|e| Fail::Damaged(format!("{LIST_NAME} couldn't be read: {e}")))?;
        let file = LibraryFile::read(&text)
            .map_err(|e| Fail::Damaged(format!("{LIST_NAME} couldn't be read: {e}")))?;
        if file.doc.get("devices").is_some_and(|d| !d.is_array()) {
            return Err(Fail::Damaged(format!("{LIST_NAME} isn't a library list.")));
        }
        let mut base = empty_doc();
        for (k, v) in file.doc {
            base.insert(k, v);
        }
        if !base.get("settings").is_some_and(Value::is_object) {
            base.insert("settings".into(), empty_doc()["settings"].clone());
        }
        Ok(base)
    }

    /// `_load` as `_keep` calls it before reading any profile: "" when the list
    /// reads, else the answer's error.
    pub fn list_error(&self) -> String {
        let _guard = lock(&self.lock);
        match self.load() {
            Ok(_) => String::new(),
            Err(e) => format!("The Device Library list can't be read: {}", fail_text(&e)),
        }
    }

    /// `_read`: the list, an empty one when it can't be read (logged).
    fn read(&self) -> Map<String, Value> {
        self.load().unwrap_or_else(|f| {
            log::warn!("Device Library: {}", fail_text(&f));
            empty_doc()
        })
    }

    fn save(&self, doc: &Map<String, Value>) -> Result<(), Fail> {
        // `_save`'s `with _action():` part of the change open now.
        let _action = self.fs.action("", false);
        let text = LibraryFile { doc: doc.clone() }.write();
        self.fs
            .write(LIST_NAME, text.as_bytes())
            .map_err(|e| Fail::Io(e.to_string()))
    }

    /// `_editing`: the list to change under the lock, written when `f`
    /// answers Ok.
    fn editing<T>(
        &self,
        f: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = lock(&self.lock);
        self.editing_unlocked(f)
    }

    fn gone() -> LibResult {
        LibResult::bad(GONE)
    }

    // ---- settings (S36) ----

    /// `settings()`: the number of autosaves kept and what Copy and Swap tick.
    pub fn settings(&self) -> Settings {
        let doc = self.read();
        let stored = doc.get("settings").and_then(Value::as_object);
        let keep = stored
            .and_then(|s| s.get("keep"))
            .map_or(Some(DEFAULT_KEEP), py_int)
            .map_or(DEFAULT_KEEP, |k| k.max(1));
        let parts = match stored.and_then(|s| s.get("default_parts")) {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .filter(|p| PARTS.contains(p))
                .map(str::to_owned)
                .collect(),
            _ => DEFAULT_PARTS.iter().map(|p| (*p).to_owned()).collect(),
        };
        Settings {
            keep,
            default_parts: parts,
        }
    }

    /// `set_settings` for keep and default_parts (the folder move is the
    /// caller's). The autosaves the new limit drops are taken out of the
    /// list and, once it is written, their files are removed too (S19).
    pub fn set_settings(&self, keep: Option<i64>, default_parts: Option<&[String]>) -> LibResult {
        let title = "Changed the Device Library's settings";
        let mut removed = Vec::new();
        let out = self.changing(title, false, || {
            match self.editing(|doc| {
                if !doc.get("settings").is_some_and(Value::is_object) {
                    doc.insert("settings".into(), json!({}));
                }
                if let Some(Value::Object(s)) = doc.get_mut("settings") {
                    if let Some(k) = keep {
                        s.insert("keep".into(), json!(k.max(1)));
                    }
                    if let Some(p) = default_parts {
                        let kept: Vec<&str> = PARTS
                            .iter()
                            .copied()
                            .filter(|x| p.iter().any(|y| y == x))
                            .collect();
                        s.insert("default_parts".into(), json!(kept));
                    }
                }
                Ok(self.apply_limits(doc, None))
            }) {
                Ok(gone) => {
                    removed = gone;
                    LibResult {
                        titles: vec![title.to_owned()],
                        ..LibResult::good()
                    }
                }
                Err(e) => LibResult::bad(e),
            }
        });
        // Only once the list without them is written (S19); outside the change's entry, as
        // Python removed them after its `_editing` block.
        self.remove_files(&removed);
        out
    }

    // ---- the rows ----

    /// `devices()`: every device (S6, S9).
    pub fn devices(&self) -> Vec<DeviceRow> {
        let _guard = lock(&self.lock);
        self.view(&self.read())
    }

    /// `device(key)`.
    pub fn device(&self, key: &str) -> Option<DeviceRow> {
        self.devices().into_iter().find(|r| r.key == key)
    }

    /// `find_device`: by id, else by name.
    pub fn find_device(&self, name: &str, guid: &str) -> Option<DeviceRow> {
        let rows = self.devices();
        let want = stored_guid_key(guid);
        if !want.is_empty() {
            if let Some(r) = rows.iter().find(|r| stored_guid_key(&r.guid) == want) {
                return Some(r.clone());
            }
        }
        let named = collapsed(name);
        rows.into_iter().find(|r| {
            if !want.is_empty() && !r.guid.is_empty() && stored_guid_key(&r.guid) != want {
                return false;
            }
            !named.is_empty() && collapsed(&r.name) == named
        })
    }

    /// `_view`: the list's records joined with the sticks set up here and the
    /// ones plugged in now.
    fn view(&self, doc: &Map<String, Value>) -> Vec<DeviceRow> {
        struct Build {
            row: DeviceRow,
            rec: Option<usize>,
        }
        let mut records: Vec<&Value> = Vec::new();
        for (index, rec) in devices_of(doc).iter().enumerate() {
            if readable_record(rec) {
                records.push(rec);
            } else {
                log::warn!(
                    "Device Library: device row {} of {LIST_NAME} can't be read and is left out.",
                    index + 1
                );
            }
        }
        let owned: Vec<Value> = records.iter().map(|r| (*r).clone()).collect();
        let mut rows: Vec<Build> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();

        let row_for = |rows: &mut Vec<Build>,
                       by_key: &mut HashMap<String, usize>,
                       rec: Option<usize>,
                       name: &str,
                       guid: &str|
         -> usize {
            let rec_val = rec.map(|i| &owned[i]);
            let key = rec_val
                .map(|r| st(r, "key"))
                .unwrap_or_else(|| library_device_key(name, guid));
            let at = if let Some(&i) = by_key.get(&key) {
                i
            } else {
                let row = DeviceRow {
                    key: key.clone(),
                    name: st_or(rec_val, "name", name),
                    description: st_or(rec_val, "description", ""),
                    state: String::new(),
                    guid: st_or(rec_val, "guid", guid),
                    module: String::new(),
                    built_in: false,
                    own_name: {
                        let own = st_or(rec_val, "ownName", "");
                        if own.is_empty() {
                            st_or(rec_val, "name", name)
                        } else {
                            own
                        }
                    },
                    renamed: false,
                    seen: st_or(rec_val, "seen", ""),
                    setups: Vec::new(),
                    active: None,
                };
                rows.push(Build { row, rec });
                by_key.insert(key, rows.len() - 1);
                rows.len() - 1
            };
            if !guid.is_empty() && rows[at].row.guid.is_empty() {
                rows[at].row.guid = guid.to_owned();
            }
            at
        };

        for m in self.env.set_up() {
            let i = row_for(
                &mut rows,
                &mut by_key,
                match_record(&owned, &m.name, &m.guid),
                &m.name,
                &stored_guid_key(&m.guid),
            );
            let row = &mut rows[i].row;
            row.module = m.slug.clone();
            row.own_name = m.name.clone();
            row.name = self.env.alias(&row.guid, &m.name);
            row.built_in = row.built_in || m.built_in;
            row.state = if row.built_in {
                "builtin".to_owned()
            } else if row.state.is_empty() {
                "not_connected".to_owned()
            } else {
                row.state.clone()
            };
        }
        for (name, guid) in self.env.connected() {
            let want = stored_guid_key(&guid);
            let found = rows
                .iter()
                .position(|b| stored_guid_key(&b.row.guid) == want);
            let i = found.unwrap_or_else(|| {
                row_for(
                    &mut rows,
                    &mut by_key,
                    match_record(&owned, "", &guid),
                    &name,
                    &want,
                )
            });
            let row = &mut rows[i].row;
            if row.module.is_empty() {
                row.own_name = name.clone();
                row.name = self.env.alias(&guid, &name);
            }
            row.state = "connected".to_owned();
            row.seen = "now".to_owned();
        }
        for (ri, rec) in owned.iter().enumerate() {
            let i = row_for(
                &mut rows,
                &mut by_key,
                Some(ri),
                &st(rec, "name"),
                &st(rec, "guid"),
            );
            let row = &mut rows[i].row;
            if self.env.is_built_in_guid(&row.guid) {
                row.built_in = true;
                row.state = "builtin".to_owned();
            }
            if row.state.is_empty() {
                row.state = if st(rec, "kind") == "deleted" {
                    "deleted".to_owned()
                } else {
                    "not_connected".to_owned()
                };
            }
        }
        // _add_empty_built_ins: always listed, display only.
        let listed: HashSet<String> = rows
            .iter()
            .filter(|b| b.row.built_in)
            .map(|b| self.env.device_kind(&b.row.guid, &b.row.own_name))
            .collect();
        for input in self.env.internal_inputs() {
            if listed.contains(&input.kind) {
                continue;
            }
            let text = format!("{{{}}}", input.guid.to_uppercase());
            let i = row_for(&mut rows, &mut by_key, None, &input.name, &text);
            let row = &mut rows[i].row;
            row.name = self.env.alias(&text, &input.name);
            row.built_in = true;
            row.state = "builtin".to_owned();
        }
        let seen_map = doc.get("seen").and_then(Value::as_object);
        let mut out = Vec::new();
        for b in rows {
            let mut row = b.row;
            let alias = self.env.alias(&row.guid, "");
            row.renamed = !row.guid.is_empty() && !alias.is_empty() && alias != row.own_name;
            let noted = if row.guid.is_empty() {
                String::new()
            } else {
                seen_map
                    .and_then(|m| m.get(&stored_guid_key(&row.guid)))
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .unwrap_or_default()
            };
            if row.seen != "now" && noted > row.seen {
                row.seen = noted;
            }
            let held: Vec<Value> = match b.rec.map(|i| &owned[i]) {
                Some(rec) => match rec.get("setups") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(a)) => a.clone(),
                    Some(_) => {
                        log::warn!(
                            "Device Library: the configurations of {} can't be read and are left out.",
                            row.name
                        );
                        Vec::new()
                    }
                },
                None => Vec::new(),
            };
            let mut ok_setups: Vec<Value> = Vec::new();
            for setup in held {
                if readable_setup(&setup) {
                    ok_setups.push(setup);
                } else {
                    let label = setup.get("key").and_then(Value::as_str).unwrap_or("");
                    log::warn!(
                        "Device Library: configuration {} of {} can't be read and is left out.",
                        if label.is_empty() { "(no key)" } else { label },
                        row.name
                    );
                }
            }
            row.setups = newest_first(&ok_setups)
                .into_iter()
                .map(|s| setup_out(&self.fs, &row.key, s))
                .collect();
            let active = b.rec.and_then(|i| active_of(&owned[i]));
            row.active = active.filter(|a| row.setups.iter().any(|s| s.key == a.setup));
            out.push(row);
        }
        out.sort_by_key(|a| (a.built_in, collapsed(&a.name)));
        out
    }

    /// `_record`: the list's record for a device, made when there is none.
    /// Returns its index in `devices`.
    fn record(&self, doc: &mut Map<String, Value>, name: &str, guid: &str) -> usize {
        let at = match_record(devices_of(doc), name, guid);
        let at = at.unwrap_or_else(|| {
            let mut key = library_device_key(name, guid);
            if devices_of(doc).iter().any(|r| st(r, "key") == key) {
                key = (self.new_key)("dev");
            }
            let rec = json!({
                "key": key,
                "name": clean(name),
                "ownName": clean(name),
                "description": "",
                "guid": stored_guid_key(guid),
                "kind": "setup",
                "seen": "",
                "setups": [],
            });
            let list = devices_mut(doc);
            list.push(rec);
            list.len() - 1
        });
        if !guid.is_empty() {
            let rec = &mut devices_mut(doc)[at];
            if !truthy(rec.get("guid")) {
                if let Some(o) = rec.as_object_mut() {
                    o.insert("guid".into(), json!(stored_guid_key(guid)));
                }
            }
        }
        at
    }

    /// `_pack_record`: a Not connected device for a pack whose device isn't in
    /// the Library (S35), a record of its own, known by the id in the file: the sticks of
    /// two people stay apart (S70). `guid` "": the file has none, and the name decides.
    fn pack_record(&self, doc: &mut Map<String, Value>, name: &str, guid: &str) -> usize {
        let existing = devices_of(doc).iter().position(|r| {
            guid.is_empty()
                && st(r, "kind") == "pack"
                && !truthy(r.get("guid"))
                && collapsed(&st(r, "name")) == collapsed(name)
        });
        if let Some(i) = existing {
            return i;
        }
        let mut taken: HashSet<String> = devices_of(doc).iter().map(|r| st(r, "key")).collect();
        taken.extend(self.view(doc).into_iter().map(|r| r.key));
        let key = library_device_key(name, guid);
        let key = if taken.contains(&key) {
            (self.new_key)("dev")
        } else {
            key
        };
        let rec = json!({
            "key": key,
            "name": clean(name),
            "ownName": clean(name),
            "description": "",
            "guid": stored_guid_key(guid),
            "kind": "pack",
            "seen": "",
            "setups": [],
        });
        let list = devices_mut(doc);
        list.push(rec);
        list.len() - 1
    }

    // ---- names ----

    /// `own_name`: the device's own name, which finds its module file.
    pub fn own_name(&self, name: &str, guid: &str) -> String {
        let name = clean(name);
        let want = stored_guid_key(guid);
        if want.is_empty() {
            return name;
        }
        for m in self.env.set_up() {
            if !m.name.is_empty() && stored_guid_key(&m.guid) == want {
                return clean(&m.name);
            }
        }
        for (own, plugged) in self.env.connected() {
            if !own.is_empty() && stored_guid_key(&plugged) == want {
                return own;
            }
        }
        for rec in devices_of(&self.read()) {
            if rec.is_object() && stored_guid_key(&st(rec, "guid")) == want {
                let own = clean(&st_or(
                    Some(rec),
                    "ownName",
                    &st_or(Some(rec), "name", &name),
                ));
                return if own.is_empty() { name } else { own };
            }
        }
        name
    }

    /// `shown`: the name the user reads for a device in autosave names, Undo
    /// labels and messages (S7, S17, S41); a twin with its short id.
    pub fn shown(&self, name: &str, guid: &str) -> String {
        let want = stored_guid_key(guid);
        let label = clean(name);
        if want.is_empty() {
            return label;
        }
        let rows = self.view(&self.read());
        let label = match rows.iter().find(|r| stored_guid_key(&r.guid) == want) {
            Some(r) if !r.name.is_empty() => clean(&r.name),
            _ => {
                let own = self.own_name(name, guid);
                let base = if own.is_empty() { label.clone() } else { own };
                let alias = self.env.alias(guid, &base);
                if alias.is_empty() {
                    label
                } else {
                    alias
                }
            }
        };
        let others: HashSet<String> = rows
            .iter()
            .filter(|r| collapsed(&r.name) == collapsed(&label))
            .map(|r| stored_guid_key(&r.guid))
            .filter(|g| *g != want && !g.is_empty())
            .collect();
        if !others.is_empty() && !short_id(guid).is_empty() {
            format!("{label} [{}]", short_id(guid))
        } else {
            label
        }
    }

    /// `rename` (S7, S13): a device or a configuration. Renaming an autosave makes it
    /// the user's own. A configuration can go without a name (S73), a device can't.
    pub fn rename(&self, key: &str, name: &str) -> LibResult {
        self.rename_or_reset(key, Some(clean(name)))
    }

    /// `reset_name` (10 S68): takes the user's name off a device; it goes back to its own
    /// name through the same path as a rename (folder first, the same refusal, the same
    /// History entry and Undo).
    pub fn reset_name(&self, key: &str) -> LibResult {
        self.rename_or_reset(key, None)
    }

    /// The one path of `rename` and `reset_name`: `name` None is a reset.
    fn rename_or_reset(&self, key: &str, name: Option<String>) -> LibResult {
        let reset = name.is_none();
        let mut name = name.unwrap_or_default();
        // `with _LOCK:` (the Home card's name first), then `with _editing():` the change.
        let _gate = self.fs.gate();
        let _guard = lock(&self.lock);
        let before = match self.load() {
            Ok(d) => d,
            Err(e) => return LibResult::bad(fail_text(&e)),
        };
        // The name the device has now, read before the alias changes it: History's
        // title and the record are found by it.
        let mut old_name = String::new();
        let mut renamed = None;
        if find_setup(&before, key).is_none() {
            if !reset && name.is_empty() {
                return LibResult::bad("Type a name.");
            }
            let rows = self.view(&before);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Self::gone();
            };
            old_name = row.name.clone();
            if !row.guid.is_empty() {
                let alias_before = self.env.alias(&row.guid, "");
                if reset && alias_before.is_empty() {
                    return LibResult::bad(
                        "This device hasn't been renamed, so there's nothing to reset.",
                    );
                }
                // An unplugged device has only its folder to say its name, and the rename gave
                // the folder the user's: it takes the device's own name first (S68).
                let want = stored_guid_key(&row.guid);
                let plugged = self
                    .env
                    .connected()
                    .iter()
                    .any(|(_, guid)| stored_guid_key(guid) == want);
                if reset && !plugged && !row.own_name.is_empty() {
                    let refused = self.env.set_alias(&row.guid, &row.own_name);
                    if !refused.is_empty() {
                        return LibResult::bad(refused);
                    }
                }
                let refused = self.env.set_alias(&row.guid, &name);
                if !refused.is_empty() {
                    return LibResult::bad(refused);
                }
                if reset {
                    // The name it went back to: its module's, else the plugged-in
                    // one, else the record's (the one naming rule, 02 S151).
                    name = self.own_name(&old_name, &row.guid);
                }
                renamed = Some(NameChange {
                    guid: row.guid.clone(),
                    alias_before,
                    name_before: old_name.clone(),
                    alias_after: if reset { String::new() } else { name.clone() },
                    name_after: name.clone(),
                });
            } else if reset {
                return LibResult::bad(
                    "This device hasn't been renamed, so there's nothing to reset.",
                );
            }
        } else if reset {
            return LibResult::bad("Only a device can have its name reset.");
        } else {
            name = limited_name(&name);
        }
        self.changing("", false, || {
            // S67a: the entry holds the name before and after, so Undo puts it back.
            if let Some(change) = renamed {
                self.fs.note_name(change);
            }
            self.rename_unlocked(key, &old_name, &name, reset)
        })
    }

    /// S67a: a rename's name put back (or given again) by History's Restore of its entry:
    /// the user's name as it was on that side, through the one rename owner (`set_alias`:
    /// the folder and its `device.json` first, refused while a file in it is open). With
    /// no user's name on that side the device takes that side's name first (its folder and
    /// `device.json` follow) and the user's name is then removed. Only while the name is
    /// still as the entry's other side left it: a later rename stays. "" when done.
    fn put_name_back(&self, side: &Map<String, Value>, other: &Map<String, Value>) -> String {
        let Some(want) = side.get("name").filter(|v| v.is_object()) else {
            return String::new();
        };
        let guid = st(want, "guid");
        if guid.is_empty() {
            return String::new();
        }
        let alias = clean(&st(want, "alias"));
        let name = clean(&st(want, "name"));
        let was = other.get("name").filter(|v| v.is_object());
        let left = was.map(|o| clean(&st(o, "alias"))).unwrap_or_default();
        let now = clean(&self.env.alias(&guid, ""));
        if now != left || now == alias {
            return String::new();
        }
        let first = if alias.is_empty() { &name } else { &alias };
        if !first.is_empty() {
            let refused = self.env.set_alias(&guid, first);
            if !refused.is_empty() {
                return refused;
            }
        }
        if alias.is_empty() {
            let refused = self.env.set_alias(&guid, "");
            if !refused.is_empty() {
                return refused;
            }
        }
        let shown_now = was.map(|o| clean(&st(o, "name"))).unwrap_or_default();
        self.fs.note_name(NameChange {
            guid,
            alias_before: now,
            name_before: shown_now,
            alias_after: alias,
            name_after: name,
        });
        String::new()
    }

    /// `rename`'s change of the list, the lock held.
    fn rename_unlocked(&self, key: &str, old_name: &str, name: &str, reset: bool) -> LibResult {
        let mut titles = Vec::new();
        let done = self.editing_unlocked(|doc| {
            if let Some((d, s)) = find_setup(doc, key) {
                let setup = &mut setups_mut(&mut devices_mut(doc)[d])[s];
                let old = title_of(setup);
                let (title, line) = if name.is_empty() {
                    (
                        format!("Removed the name of configuration {old}"),
                        "Name removed".to_owned(),
                    )
                } else {
                    (
                        format!("Renamed configuration {old} to {name}"),
                        format!("Renamed to {name}"),
                    )
                };
                titles.push(title);
                if let Some(o) = setup.as_object_mut() {
                    o.insert("name".into(), json!(name));
                    o.insert("own".into(), json!(true));
                }
                self.history_line(setup, &line);
                return Ok(());
            }
            let rows = self.view(doc);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Err(GONE.to_owned());
            };
            titles.push(if reset {
                format!("Reset the name of {old_name} to {name} in the Device Library")
            } else {
                format!("Renamed {old_name} to {name} in the Device Library")
            });
            let at = self.record(doc, old_name, &row.guid);
            if let Some(o) = devices_mut(doc)[at].as_object_mut() {
                o.insert("name".into(), json!(name));
            }
            Ok(())
        });
        match done {
            Ok(()) => LibResult {
                titles,
                ..LibResult::good()
            },
            Err(e) => LibResult::bad(e),
        }
    }

    /// `describe`: a description for a device or a configuration.
    pub fn describe(&self, key: &str, text: &str) -> LibResult {
        self.changing("", false, || self.describe_now(key, text))
    }

    fn describe_now(&self, key: &str, text: &str) -> LibResult {
        let text = text.trim().to_owned();
        let mut titles = Vec::new();
        let done = self.editing(|doc| {
            if let Some((d, s)) = find_setup(doc, key) {
                let setup = &mut setups_mut(&mut devices_mut(doc)[d])[s];
                titles.push(format!(
                    "Edited the description of configuration {}",
                    title_of(setup)
                ));
                if let Some(o) = setup.as_object_mut() {
                    o.insert("description".into(), json!(text));
                    o.insert("own".into(), json!(true));
                }
                self.history_line(setup, "Description edited");
                return Ok(());
            }
            let rows = self.view(doc);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Err(GONE.to_owned());
            };
            titles.push(format!("Edited the description of {}", row.name));
            let at = self.record(doc, &row.name, &row.guid);
            if let Some(o) = devices_mut(doc)[at].as_object_mut() {
                o.insert("description".into(), json!(text));
            }
            Ok(())
        });
        match done {
            Ok(()) => LibResult {
                titles,
                ..LibResult::good()
            },
            Err(e) => LibResult::bad(e),
        }
    }

    /// An autosaved configuration becomes the user's own under the name and description
    /// typed (S75), so the autosave limit never removes it.
    pub fn keep(&self, key: &str, name: &str, description: &str) -> LibResult {
        self.changing("", false, || self.keep_now(key, name, description))
    }

    fn keep_now(&self, key: &str, name: &str, description: &str) -> LibResult {
        let name = limited_name(name);
        let mut titles = Vec::new();
        let done = self.editing(|doc| {
            let Some((d, s)) = find_setup(doc, key) else {
                return Err(GONE.to_owned());
            };
            let setup = &mut setups_mut(&mut devices_mut(doc)[d])[s];
            if st(setup, "origin") != "autosave" {
                return Err("Only an autosaved configuration can be kept for good.".to_owned());
            }
            titles.push(format!(
                "Kept autosaved configuration {} as your own",
                title_of(setup)
            ));
            if let Some(o) = setup.as_object_mut() {
                o.insert("name".into(), json!(name));
                o.insert("description".into(), json!(description.trim()));
                o.insert("own".into(), json!(true));
            }
            self.history_line(setup, "Kept as your own");
            Ok(())
        });
        match done {
            Ok(()) => LibResult {
                titles,
                ..LibResult::good()
            },
            Err(e) => LibResult::bad(e),
        }
    }

    /// Which configuration of a device is the active one (S81), None: none. Part of the change
    /// open now; nothing is written when it is so already.
    pub fn set_active(&self, device_key: &str, active: Option<&Active>) -> LibResult {
        let _action = self.fs.action("", false);
        let _guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => return LibResult::bad(fail_text(&e)),
        };
        let Some(at) = find_record(&doc, device_key) else {
            return if active.is_none() {
                LibResult::good()
            } else {
                Self::gone()
            };
        };
        let rec = &mut devices_mut(&mut doc)[at];
        if active_of(rec).as_ref() == active {
            return LibResult::good();
        }
        match active {
            None => drop_active(rec, None),
            Some(a) => {
                if !setups_of(rec).iter().any(|s| st(s, "key") == a.setup) {
                    return Self::gone();
                }
                if let Some(o) = rec.as_object_mut() {
                    o.insert("active".into(), active_json(a));
                }
            }
        }
        match self.save(&doc) {
            Ok(()) => LibResult::good(),
            Err(e) => LibResult::bad(not_saved(&e)),
        }
    }

    /// The contents of a configuration become those of `draft` (S81, "Replace with my edits").
    /// Its key, name, description, Made by and place in the list stay. What it held stays as an
    /// autosaved configuration, for [`put_replaced_back`](Self::put_replaced_back); `keys` is
    /// the configuration's and that one's.
    pub fn replace_setup(&self, key: &str, draft: &SetupDraft) -> LibResult {
        self.changing("", false, || self.replace_now(key, draft))
    }

    fn replace_now(&self, key: &str, draft: &SetupDraft) -> LibResult {
        let (device_name, name) = {
            let _guard = lock(&self.lock);
            let doc = match self.load() {
                Ok(d) => d,
                Err(e) => return LibResult::bad(fail_text(&e)),
            };
            let Some((d, s)) = find_setup(&doc, key) else {
                return Self::gone();
            };
            let rec = &devices_of(&doc)[d];
            (
                st_or(Some(rec), "ownName", &st(rec, "name")),
                st(&setups_of(rec)[s], "name"),
            )
        };
        // The new pack is written without the Library's lock, as in `keep_setups`.
        let dest = self.unique_pack(&device_name, &name);
        let failed = self.write_pack(&dest, draft.pack.clone(), draft.entry.clone());
        if !failed.is_empty() {
            return LibResult::bad(failed);
        }
        let mut titles = Vec::new();
        let held_key = (self.new_key)("set");
        let done = self.editing(|doc| {
            let Some((d, s)) = find_setup(doc, key) else {
                return Err(GONE.to_owned());
            };
            let rec = &mut devices_mut(doc)[d];
            let device = st(rec, "key");
            let setup = &mut setups_mut(rec)[s];
            let title = title_of(setup);
            titles.push(format!("Replaced configuration {title} with your edits"));
            let held = self.held_contents(setup, key, &held_key, &title);
            let made = if draft.made.is_empty() {
                self.iso()
            } else {
                draft.made.clone()
            };
            if let Some(o) = setup.as_object_mut() {
                put_contents(o, draft, &dest);
                o.insert("made".into(), json!(made));
                // The user's settings now, whoever the file came from: an export hides their
                // paths again (08 S138).
                o.insert("origin".into(), json!(draft.origin));
                o.insert("own".into(), json!(true));
                o.insert("reason".into(), json!(""));
            }
            self.history_line(setup, "Replaced with your edits");
            let row = setup_out(&self.fs, &device, setup);
            setups_mut(rec).push(held);
            Ok(row)
        });
        match done {
            Ok(row) => LibResult {
                titles,
                keys: vec![key.to_owned(), held_key],
                device: row.device.clone(),
                paths: vec![row.pack.clone()],
                setups: vec![row],
                ..LibResult::good()
            },
            Err(e) => {
                self.remove_files(&[dest]);
                LibResult::bad(e)
            }
        }
    }

    /// The autosaved configuration that takes over what `setup` holds, its file too.
    fn held_contents(&self, setup: &Value, key: &str, held_key: &str, title: &str) -> Value {
        let now = self.iso();
        let why = format!("Autosave: before replacing \u{201c}{title}\u{201d}");
        let mut whose = Map::new();
        copy_fields(&mut whose, setup, &WHOSE);
        whose.insert("key".into(), json!(key));
        let mut held = Map::new();
        copy_fields(&mut held, setup, &CONTENTS);
        for (field, value) in [
            ("key", json!(held_key)),
            ("name", json!(why)),
            ("description", json!("")),
            ("madeBy", json!(st(setup, "madeBy"))),
            ("created", json!(now)),
            ("origin", json!("autosave")),
            ("own", json!(false)),
            ("reason", json!(why)),
            ("replaced", Value::Object(whose)),
            ("history", json!([{"at": now, "text": why}])),
        ] {
            held.insert(field.into(), value);
        }
        Value::Object(held)
    }

    /// Undo of [`replace_setup`](Self::replace_setup): the configuration holds again what the
    /// autosaved one `held_key` kept of it, which goes, as the replaced contents do.
    pub fn put_replaced_back(&self, key: &str, held_key: &str) -> LibResult {
        self.changing("", false, || {
            let done = self.editing(|doc| {
                let gone = || {
                    "The autosaved configuration with its earlier contents is no longer in the Device Library."
                        .to_owned()
                };
                let (Some((d, _)), Some((held_d, h))) =
                    (find_setup(doc, key), find_setup(doc, held_key))
                else {
                    return Err(gone());
                };
                let rec = &mut devices_mut(doc)[d];
                let active = active_of(rec).is_some_and(|a| a.setup == held_key);
                let mine = |held: &Value| {
                    !truthy(held.get("own"))
                        && held.get("replaced").is_some_and(|r| st(r, "key") == key)
                };
                if d != held_d || active || !mine(&setups_of(rec)[h]) {
                    return Err(gone());
                }
                let held = setups_mut(rec).remove(h);
                let Some(setup) = setups_mut(rec).iter_mut().find(|s| st(s, "key") == key) else {
                    return Err(gone());
                };
                let edits = st(setup, "file");
                if let Some(o) = setup.as_object_mut() {
                    copy_fields(o, &held, &CONTENTS);
                    copy_fields(o, &held["replaced"], &WHOSE);
                }
                self.history_line(setup, "Put back by Undo");
                Ok(edits)
            });
            match done {
                Ok(edits) => {
                    self.remove_files(&[edits]);
                    LibResult::good()
                }
                Err(e) => LibResult::bad(e),
            }
        })
    }

    /// `add_history`: a line in a configuration's own log (no History entry).
    pub fn add_history(&self, setup_key: &str, text: &str) -> LibResult {
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            if let Some((d, s)) = find_setup(doc, setup_key) {
                self.history_line(&mut setups_mut(&mut devices_mut(doc)[d])[s], text);
            }
            Ok(())
        });
        r.map_or_else(LibResult::bad, |()| LibResult::good())
    }

    fn history_line(&self, setup: &mut Value, text: &str) {
        let entry = json!({"at": self.iso(), "text": text});
        if let Some(o) = setup.as_object_mut() {
            match o.get_mut("history") {
                Some(Value::Array(a)) => a.push(entry),
                _ => {
                    o.insert("history".into(), json!([entry]));
                }
            }
        }
    }

    /// `editing` for a caller that already holds the lock.
    fn editing_unlocked<T>(
        &self,
        f: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut doc = self.load().map_err(|e| fail_text(&e))?;
        let out = f(&mut doc)?;
        self.save(&doc).map_err(|e| not_saved(&e))?;
        Ok(out)
    }

    // ---- when sticks were seen (S8) and the last change (S41) ----

    /// `note_seen`: the sticks plugged in now (and just unplugged) were seen
    /// now, kept by device id; no device is added to the list.
    pub fn note_seen(&self, guids: &[String]) {
        let mut keys: Vec<String> = guids
            .iter()
            .map(|g| stored_guid_key(g))
            .filter(|g| !g.is_empty())
            .collect();
        keys.sort();
        keys.dedup();
        if keys.is_empty() {
            return;
        }
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            let mut seen = match doc.get("seen") {
                Some(Value::Object(o)) => o.clone(),
                _ => Map::new(),
            };
            let now = self.iso();
            for k in &keys {
                seen.insert(k.clone(), json!(now));
            }
            doc.insert("seen".into(), Value::Object(seen));
            Ok(())
        });
        if let Err(e) = r {
            log::warn!("Device Library: when sticks were seen not kept ({e})");
        }
    }

    /// `set_last_change`: what Undo puts back.
    pub fn set_last_change(
        &self,
        op: &str,
        autosave_keys: &[String],
        label: &str,
        detail: Option<Value>,
        undone: bool,
    ) -> LibResult {
        self.set_last_change_open(op, autosave_keys, label, detail, undone, None)
    }

    /// [`set_last_change`](Self::set_last_change) with `open`: the open profile as the change
    /// left it (its path, what its file held, which loaded profile it is; 10 S41).
    pub fn set_last_change_open(
        &self,
        op: &str,
        autosave_keys: &[String],
        label: &str,
        detail: Option<Value>,
        undone: bool,
        open: Option<Value>,
    ) -> LibResult {
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            let mut last = Map::new();
            last.insert("op".into(), json!(op));
            last.insert("autosaves".into(), json!(autosave_keys));
            last.insert("label".into(), json!(label));
            last.insert("at".into(), json!(self.iso()));
            last.insert("undone".into(), json!(undone));
            if let Some(d) = detail.filter(|d| truthy(Some(d))) {
                last.insert("detail".into(), d);
            }
            if let Some(open) = open.clone() {
                last.insert("open".into(), open);
            }
            doc.insert("lastChange".into(), Value::Object(last));
            Ok(())
        });
        r.map_or_else(LibResult::bad, |()| LibResult::good())
    }

    /// The open profile was saved under another path (Save Profile As, also a first save:
    /// `from` is "" then). Undo and Redo of a change made before this follow the profile to
    /// its new path (10 S41). Kept in `library.json` next to `lastChange`; the newest
    /// [`MAX_PROFILE_RENAMES`] stay, older ones are dropped as a new one is written
    /// (a change that old can't be undone by then: the autosaves it needs are gone too).
    /// The active configurations whose bindings are in that profile follow it (S82); for a
    /// first save only those marked with its `model` (`ProfilePort::open_model`), not another
    /// never-saved profile's. Nothing is written when the path stayed the same, and no History
    /// entry is made.
    pub fn note_profile_renamed(&self, from: &str, to: &str, model: &str) -> LibResult {
        if from == to {
            return LibResult::good();
        }
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            let mut list: Vec<Value> = match doc.get("profileRenames") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            let mut record = json!({"from": from, "to": to, "at": self.iso()});
            if from.is_empty() && !model.is_empty() {
                record["model"] = json!(model);
            }
            list.push(record);
            if list.len() > MAX_PROFILE_RENAMES {
                let over = list.len() - MAX_PROFILE_RENAMES;
                list.drain(..over);
            }
            doc.insert("profileRenames".into(), Value::Array(list));
            for rec in devices_mut(doc) {
                let follows = active_of(rec).is_some_and(|a| {
                    let held = if a.profile == "." { "" } else { &a.profile };
                    let same = !held.is_empty() || a.model == model;
                    !a.bindings.is_empty() && same && held.to_lowercase() == from.to_lowercase()
                });
                if let (true, Some(Value::Object(active))) = (follows, rec.get_mut("active")) {
                    active.insert("profile".into(), json!(to));
                    active.remove("model");
                }
            }
            Ok(())
        });
        r.map_or_else(LibResult::bad, |()| LibResult::good())
    }

    /// The profile renames made at or after `since` (a change's "at"), oldest first. An empty
    /// `since` is every record.
    pub fn profile_renames_since(&self, since: &str) -> Vec<ProfileRename> {
        let doc = self.read();
        let Some(Value::Array(list)) = doc.get("profileRenames") else {
            return Vec::new();
        };
        list.iter()
            .filter(|r| st(r, "at").as_str() >= since)
            .map(|r| ProfileRename {
                from: st(r, "from"),
                to: st(r, "to"),
                model: st(r, "model"),
            })
            .collect()
    }

    /// `last_change`.
    pub fn last_change(&self) -> Option<Map<String, Value>> {
        self.read()
            .get("lastChange")
            .and_then(Value::as_object)
            .cloned()
    }

    // ---- keeping configurations (S12, S16-S20) ----

    /// `_unique_pack`: a new file in the device's Library folder, relative.
    fn unique_pack(&self, device_name: &str, setup_name: &str) -> String {
        let base = file_name(device_name);
        let setup_name = if setup_name.is_empty() {
            "Configuration"
        } else {
            setup_name
        };
        let stem = format!("{} {}", file_name(setup_name), self.stamp());
        let mut dest = format!("{base}/{stem}{GMAP_EXT}");
        let mut n = 2;
        while self.fs.exists(&dest) {
            dest = format!("{base}/{stem} {n}{GMAP_EXT}");
            n += 1;
        }
        dest
    }

    /// `_bg("write device file", _write_pack, dest, data, entry)`: writes the pack and reads
    /// it back (and `entry`'s bytes, when given: `_same_entry`); "" or why it failed. Inside
    /// the Device Library's changes the file work runs on a program thread while the window
    /// keeps repainting (10 section 6), so callers never hold the Library's lock here: a
    /// repaint or timer that reads the list on this thread would wait for it (LIB-BG-PACKS).
    fn write_pack(&self, rel: &str, data: Vec<u8>, entry: Option<(String, Vec<u8>)>) -> String {
        let leaf = rel.rsplit('/').next().unwrap_or(rel).to_owned();
        let fs = self.fs.for_step(rel);
        let owned = rel.to_owned();
        background("write device file", move || {
            write_and_read_back(&*fs, &owned, &data, entry.as_ref())
        })
        .unwrap_or_else(|why| format!("{leaf} couldn't be written ({why})."))
    }

    fn remove_files(&self, rels: &[String]) {
        for rel in rels {
            let _ = self.fs.remove_file(rel);
        }
    }

    /// The second half of `_keep`: writes each draft's `.gmap` into the
    /// device's folder, reads it back, lists the configurations, then applies
    /// the autosave limit. Nothing is kept when one fails (S20).
    /// `mark_deleted`: the device becomes Deleted (a "stick deleted" or
    /// "module file deleted" autosave). `title` is the History entry title
    /// (`Autosave: <reason>` or `Saved <device> to the Device Library`).
    pub fn keep_setups(
        &self,
        device_name: &str,
        guid: &str,
        drafts: &[SetupDraft],
        mark_deleted: bool,
        title: &str,
    ) -> LibResult {
        let device_name = self.own_name(device_name, guid);
        if device_name.is_empty() {
            return LibResult::bad("Choose a device.");
        }
        // One History entry: the new packs, the list and any autosave pruned.
        let _action = self.fs.action(title, false);
        // A list that can't be read is reported before any pack is written (`_load` first).
        let unreadable = self.list_error();
        if !unreadable.is_empty() {
            return LibResult::bad(unreadable);
        }
        // The packs are written without the Library's lock (LIB-BG-PACKS): the file work runs
        // on a program thread while this thread keeps the window going, and anything that
        // reads the list meanwhile takes the lock. Changes run one at a time (the action), so
        // the list is read again below rather than kept from before the writes.
        let mut written: Vec<String> = Vec::new();
        let mut kept: Vec<Value> = Vec::new();
        for draft in drafts {
            let dest = self.unique_pack(
                &device_name,
                if draft.origin == "autosave" {
                    "Autosave"
                } else {
                    &draft.name
                },
            );
            let failed = self.write_pack(&dest, draft.pack.clone(), draft.entry.clone());
            if !failed.is_empty() {
                self.remove_files(&written);
                return LibResult::bad(failed);
            }
            written.push(dest.clone());
            let created = self.iso();
            let mut setup = Map::new();
            // LOCK-OK: new_key only makes a random key; takes no lock of its own
            setup.insert("key".into(), json!((self.new_key)("set")));
            // An autosave's name is the program's own and says why it was kept: never cut.
            let name = if draft.own {
                limited_name(&draft.name)
            } else {
                draft.name.clone()
            };
            let made = if draft.made.is_empty() {
                &created
            } else {
                &draft.made
            };
            setup.insert("name".into(), json!(name));
            setup.insert("description".into(), json!(draft.description.trim()));
            setup.insert("madeBy".into(), json!(clean(&draft.made_by)));
            setup.insert("made".into(), json!(made));
            setup.insert("created".into(), json!(created));
            setup.insert("origin".into(), json!(draft.origin));
            setup.insert("own".into(), json!(draft.own));
            setup.insert(
                "reason".into(),
                json!(if draft.own { "" } else { draft.reason.as_str() }),
            );
            put_contents(&mut setup, draft, &dest);
            setup.insert(
                "history".into(),
                json!([{"at": created, "text": if draft.reason.is_empty() { "Saved" } else { draft.reason.as_str() }}]),
            );
            kept.push(Value::Object(setup));
        }
        // Only now the lock: the list as it is now (read again) gets the new configurations.
        let _guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => {
                self.remove_files(&written);
                return LibResult::bad(format!(
                    "The Device Library list can't be read: {}",
                    fail_text(&e)
                ));
            }
        };
        let keys: Vec<String> = kept.iter().map(|s| st(s, "key")).collect();
        let at = self.record(&mut doc, &device_name, guid);
        {
            let rec = &mut devices_mut(&mut doc)[at];
            if !rec.as_object().is_some_and(|o| o.contains_key("ownName")) {
                if let Some(o) = rec.as_object_mut() {
                    o.insert("ownName".into(), json!(device_name));
                }
            }
            if mark_deleted {
                let current = st_or(Some(rec), "name", &device_name);
                let new_name = self.env.alias(&st(rec, "guid"), &current);
                if let Some(o) = rec.as_object_mut() {
                    o.insert("kind".into(), json!("deleted"));
                    o.insert("name".into(), json!(new_name));
                }
                // The stick loses its settings, so it has no configuration now (S82).
                drop_active(rec, None);
            }
            if let Some(o) = rec.as_object_mut() {
                o.insert("seen".into(), json!(self.iso()));
            }
            setups_mut(rec).extend(kept);
        }
        if let Err(e) = self.save(&doc) {
            self.remove_files(&written);
            return LibResult::bad(not_saved(&e));
        }
        let saved = self.read();
        let found: Vec<(usize, usize)> =
            keys.iter().filter_map(|k| find_setup(&saved, k)).collect();
        if found.len() != keys.len() {
            return LibResult::bad("The Device Library list couldn't be read back.");
        }
        let rows: Vec<SetupRow> = found
            .iter()
            .map(|&(d, s)| {
                let rec = &devices_of(&saved)[d];
                setup_out(&self.fs, &st(rec, "key"), &setups_of(rec)[s])
            })
            .collect();
        let device_key = st(&devices_of(&doc)[at], "key");
        let mut warnings = Vec::new();
        // The limit only now, after the new ones are written and read back.
        let removed = match self.load() {
            Ok(mut again) => {
                let keep_keys: HashSet<String> = keys.iter().cloned().collect();
                let gone = self.apply_limits(&mut again, Some(&keep_keys));
                match self.save(&again) {
                    Ok(()) => gone,
                    Err(e) => {
                        warnings.push(format!(
                            "Old autosaves weren't removed ({}).",
                            fail_text(&e)
                        ));
                        Vec::new()
                    }
                }
            }
            Err(e) => {
                warnings.push(format!(
                    "Old autosaves weren't removed ({}).",
                    fail_text(&e)
                ));
                Vec::new()
            }
        };
        self.remove_files(&removed);
        LibResult {
            warnings,
            titles: vec![title.to_owned()],
            keys,
            device: device_key,
            paths: written.iter().map(|w| self.fs.display(w)).collect(),
            setups: rows,
            ..LibResult::good()
        }
    }

    /// A device file read on a program thread inside the Device Library's changes (10 section
    /// 6), or why it can't be read.
    fn read_device_file(file_name: &str, data: &[u8]) -> Result<DevicePack, String> {
        // Not a zip at all: `zipfile.BadZipFile`'s own words, as `_read_pack` shows them.
        if !data.starts_with(b"PK") {
            // Gripe 92: plain words in the window, the exact cause in the log.
            log::warn!(target: "system", "{file_name} could not be read (File is not a zip file).");
            return Err(
                "This file can't be read. Check that it's the right file and try again.".to_owned(),
            );
        }
        let owned = data.to_vec();
        let read = background("read device file", move || {
            crate::device_zip::read_back(&owned)
        })
        .unwrap_or_else(Err);
        read.map_err(|why| {
            // A newer file or a too big one answers with its own text.
            if why.starts_with("This file was made by a newer")
                || why.starts_with("This file is too big to read")
            {
                return why;
            }
            log::warn!(target: "system", "{file_name} could not be read: {why}");
            plain_read_reason(FileKind::DeviceFile, &why)
        })
    }

    /// The device a file was made from: the name it was shown by, else its own, else `stem`;
    /// and its id as the list stores it, "" when the file has none.
    fn made_from(pack: &DevicePack, stem: &str) -> (String, String) {
        let module = pack.module.as_ref();
        let name = [
            pack.gmap.get("device"),
            pack.gmap.get("deviceName"),
            module.and_then(|m| m.get("device")),
        ]
        .into_iter()
        .filter_map(|v| v.and_then(Value::as_str).map(clean))
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| stem.to_owned());
        let id = st(&pack.gmap, "id");
        let guid = if id.starts_with("name:") {
            String::new()
        } else {
            stored_guid_key(&id)
        };
        (name, guid)
    }

    /// What the import page shows of a device file (S76). Nothing is kept.
    pub fn look_at_pack(
        &self,
        file_name: &str,
        stem: &str,
        data: &[u8],
    ) -> Result<PackLook, String> {
        let pack = Self::read_device_file(file_name, data)?;
        let said = LabelTexts::of(&pack.gmap);
        let contents = crate::device_zip::contents(&pack);
        let (device, guid) = Self::made_from(&pack, stem);
        // The user's stick of that id; else the only one of that model (the device's own name,
        // not the one its maker gave it).
        let own = st(&pack.gmap, "deviceName");
        let model = collapsed(if own.trim().is_empty() { &device } else { &own });
        let mut mine = self.devices();
        mine.retain(|r| !r.module.is_empty() && !r.built_in);
        let by_id = mine
            .iter()
            .find(|r| !guid.is_empty() && stored_guid_key(&r.guid) == guid);
        let mut named = mine.iter().filter(|r| collapsed(&r.own_name) == model);
        let suggested = match (by_id, named.next(), named.next()) {
            (Some(row), _, _) | (None, Some(row), None) => row.key.clone(),
            _ => String::new(),
        };
        Ok(PackLook {
            name: said.name,
            made_by: said.made_by,
            description: said.description,
            made: said.made,
            device,
            guid,
            holds: contents.holds,
            modes: contents.modes,
            actions: contents.actions,
            suggested,
        })
    }

    /// `import_pack` (S35, S39, S76), after the file was read: the pack `data` (named
    /// `file_name`, `stem` without its extension) becomes a configuration with the name, Made
    /// by and description of `texts`, under the stick chosen; with none chosen, under the
    /// device the file has the id of, else a Not connected device of its own. It is only
    /// stored: nothing becomes active. `setups[0]` is the new one, `device` its device's key.
    pub fn import_pack(
        &self,
        file_name: &str,
        stem: &str,
        data: &[u8],
        texts: &ImportTexts,
    ) -> LibResult {
        let pack = match Self::read_device_file(file_name, data) {
            Ok(pack) => pack,
            Err(why) => return LibResult::bad(why),
        };
        let (made_from, guid) = Self::made_from(&pack, stem);
        let name = limited_name(&texts.name);
        let author = clean(&texts.made_by);
        let made = LabelTexts::of(&pack.gmap).made;
        let contents = crate::device_zip::contents(&pack);
        let title = format!("Imported {file_name} into the Device Library");
        let _action = self.fs.action(&title, false);
        let target = |doc: &mut Map<String, Value>| -> usize {
            if let Some((name, guid)) = &texts.onto {
                return self.record(doc, &self.own_name(name, guid), guid);
            }
            // Never by the name: a stick of the user's own can have the same one (S70).
            let row = self
                .view(doc)
                .into_iter()
                .find(|each| !guid.is_empty() && stored_guid_key(&each.guid) == guid);
            match &row {
                Some(row) => self.record(doc, &row.name, &row.guid),
                None => self.pack_record(doc, &made_from, &guid),
            }
        };
        // Under the lock only to find the device's folder; the pack is written without it
        // (LIB-BG-PACKS): the file work runs on a program thread while this thread keeps the
        // window going, and anything that reads the list meanwhile takes the lock.
        let device_name = {
            let _guard = lock(&self.lock);
            let mut doc = match self.load() {
                Ok(d) => d,
                Err(e) => return LibResult::bad(fail_text(&e)),
            };
            let at = target(&mut doc);
            st_or(Some(&devices_of(&doc)[at]), "name", &made_from)
        };
        let dest = self.unique_pack(&device_name, &name);
        let failed = self.write_pack(&dest, data.to_vec(), None);
        if !failed.is_empty() {
            return LibResult::bad(failed);
        }
        // The list as it is now (changes run one at a time, so the same device) gets it.
        let _guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => {
                self.remove_files(std::slice::from_ref(&dest));
                return LibResult::bad(fail_text(&e));
            }
        };
        let at = target(&mut doc);
        let created = self.iso();
        let reason = if author.is_empty() {
            "From a device file".to_owned()
        } else {
            format!("From {author}'s device file")
        };
        let profiles = if contents.modes.is_empty() {
            json!([])
        } else {
            json!([{"name": "", "path": "", "modes": contents.modes, "actions": contents.actions}])
        };
        let setup = json!({
            // LOCK-OK: new_key only makes a random key; takes no lock of its own
            "key": (self.new_key)("set"),
            "name": name,
            "description": texts.description.trim(),
            "madeBy": author,
            "made": made,
            "created": created,
            "origin": "pack",
            "own": false,
            "reason": reason,
            "holds": contents.holds,
            "profiles": profiles,
            "vjoys": contents.vjoys,
            "file": dest,
            "history": [{"at": created, "text": format!("Imported from {file_name}")}],
        });
        setups_mut(&mut devices_mut(&mut doc)[at]).push(setup.clone());
        if let Err(e) = self.save(&doc) {
            self.remove_files(std::slice::from_ref(&dest));
            return LibResult::bad(not_saved(&e));
        }
        let device_key = st(&devices_of(&doc)[at], "key");
        LibResult {
            titles: vec![title],
            device: device_key.clone(),
            setups: vec![setup_out(&self.fs, &device_key, &setup)],
            ..LibResult::good()
        }
    }

    /// `autosave`'s checks (S16-S20): the trigger must be known; returns the
    /// parts to keep (`["setup"]` for a module file deleted, else all), the
    /// cleaned reason, whether profiles are used, and whether the device is
    /// marked deleted.
    pub fn autosave_plan(trigger: &str, reason: &str) -> Result<AutosavePlan, String> {
        if !TRIGGERS.contains(&trigger) {
            return Err(format!("Unknown autosave trigger {trigger:?}."));
        }
        let reason = clean(reason);
        Ok(AutosavePlan {
            parts: (trigger == "module_file").then(|| vec!["setup".to_owned()]),
            reason: if reason.is_empty() {
                "Autosave".to_owned()
            } else {
                reason
            },
            with_profiles: trigger != "module_file",
            mark_deleted: trigger == "deleted" || trigger == "module_file",
        })
    }

    /// `_apply_limits`: keeps the newest N autosaves per stick (S19); the
    /// user's own configurations, `keep_keys`, those a change going on needs, the active one and
    /// what the last change's Undo needs (its autosaves, the one that was active before it, the
    /// newest earlier contents of a replaced one) stay. The removed setups' files (relative).
    fn apply_limits(
        &self,
        doc: &mut Map<String, Value>,
        keep_keys: Option<&HashSet<String>>,
    ) -> Vec<String> {
        let keep = match doc.get("settings").and_then(|s| s.get("keep")) {
            None => DEFAULT_KEEP,
            Some(v) => py_int(v).map_or(DEFAULT_KEEP, |k| k.max(1)),
        };
        let keep = usize::try_from(keep).unwrap_or(1);
        let mut kept: HashSet<String> = keep_keys.cloned().unwrap_or_default();
        kept.extend(lock(&self.needed).iter().cloned());
        if let Some(Value::Object(last)) = doc.get("lastChange") {
            if let Some(Value::Array(a)) = last.get("autosaves") {
                kept.extend(
                    a.iter()
                        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned)),
                );
            }
            let was = last
                .get("detail")
                .and_then(|d| d.get("active")?.get("from")?.get("setup")?.as_str());
            kept.extend(was.map(str::to_owned));
        }
        // The active one stays (S82).
        kept.extend(
            devices_of(doc)
                .iter()
                .filter_map(active_of)
                .map(|a| a.setup),
        );
        let mut gone = Vec::new();
        let Some(Value::Array(devs)) = doc.get_mut("devices") else {
            return gone;
        };
        for rec in devs.iter_mut() {
            let setups: Vec<Value> = setups_of(rec).to_vec();
            let autos: Vec<Value> = setups
                .iter()
                .filter(|s| st(s, "origin") == "autosave" && !truthy(s.get("own")))
                .cloned()
                .collect();
            let ordered = newest_first(&autos);
            let held = ordered.iter().find(|s| s.get("replaced").is_some());
            kept.extend(held.map(|s| st(s, "key")));
            let drop: Vec<String> = ordered
                .iter()
                .skip(keep)
                .map(|s| st(s, "key"))
                .filter(|k| !kept.contains(k))
                .collect();
            if drop.is_empty() {
                continue;
            }
            let mut left = Vec::new();
            for setup in setups {
                let is_auto = st(&setup, "origin") == "autosave" && !truthy(setup.get("own"));
                if is_auto && drop.contains(&st(&setup, "key")) {
                    gone.push(st(&setup, "file"));
                } else {
                    left.push(setup);
                }
            }
            if let Some(o) = rec.as_object_mut() {
                o.insert("setups".into(), Value::Array(left));
            }
        }
        gone
    }

    // ---- delete (S15), remove (S52), tidy (S38) ----

    /// `delete`: a configuration, or a device's configurations. A connected
    /// device is refused; a set-up device that isn't plugged in stays.
    pub fn delete(&self, key: &str) -> LibResult {
        self.delete_inner(key, false)
    }

    fn drop_empty_folders(&self, gone: &HashSet<String>) {
        let list = self
            .fs
            .read(LIST_NAME)
            .ok()
            .flatten()
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|t| LibraryFile::read(&t).ok())
            .map(|f| f.doc)
            .unwrap_or_default();
        let mut mine = own_dirs(&list);
        mine.extend(gone.iter().map(|g| g.to_lowercase()));
        for dir in self.fs.dirs() {
            if mine.contains(&dir.to_lowercase()) {
                self.fs.remove_dir_if_empty(&dir);
            }
        }
    }

    /// `_delete`: one History entry (`with _LOCK, _action():`).
    fn delete_inner(&self, key: &str, setups_only: bool) -> LibResult {
        self.changing("", false, || self.delete_now(key, setups_only, None))
    }

    /// `folder`: the device's folder (name, guid) goes too, once the list is written; when it
    /// can't be removed the list is put back and nothing is deleted.
    fn delete_now(
        &self,
        key: &str,
        setups_only: bool,
        folder: Option<(String, String)>,
    ) -> LibResult {
        let guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => return LibResult::bad(fail_text(&e)),
        };
        let before = doc.clone();
        let mut files: Vec<String> = Vec::new();
        let mut notes = Vec::new();
        let mut titles = Vec::new();
        if let Some((d, s)) = find_setup(&doc, key) {
            let rec = &mut devices_mut(&mut doc)[d];
            let setup = setups_mut(rec).remove(s);
            drop_active(rec, Some(key));
            files.push(st(&setup, "file"));
            titles.push(format!("Deleted configuration {}", title_of(&setup)));
        } else {
            let rows = self.view(&doc);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Self::gone();
            };
            if row.built_in {
                return LibResult::bad(built_in_refusal(
                    &row.name,
                    if setups_only {
                        "Delete Configurations"
                    } else {
                        "Remove from Library"
                    },
                ));
            }
            if row.state == "connected" && !setups_only {
                return LibResult::bad(plugged_in(&row.name));
            }
            let label = {
                let s = self.shown(&row.name, &row.guid);
                if s.is_empty() {
                    row.name.clone()
                } else {
                    s
                }
            };
            titles.push(if setups_only || !row.module.is_empty() {
                format!("Deleted the configurations of {label}")
            } else {
                format!("Removed {label} from the Device Library")
            });
            if let Some(at) = find_record(&doc, key) {
                files.extend(
                    setups_of(&devices_of(&doc)[at])
                        .iter()
                        .map(|s| st(s, "file")),
                );
                if setups_only || !row.module.is_empty() {
                    let rec = &mut devices_mut(&mut doc)[at];
                    setups_mut(rec).clear();
                    drop_active(rec, None);
                } else {
                    devices_mut(&mut doc).remove(at);
                }
                if !setups_only && !row.module.is_empty() {
                    notes.push(format!(
                        "{} stays: it is set up here (Delete Device removes it). \
                         Its configurations were removed.",
                        row.name
                    ));
                }
            }
        }
        if let Err(e) = self.save(&doc) {
            return LibResult::bad(not_saved(&e));
        }
        // Without the lock: what removing the folder tells the program may read the list.
        drop(guard);
        if let Some((name, guid)) = folder {
            let refused = self.env.remove_device_folder(&name, &guid);
            if !refused.is_empty() {
                let _guard = lock(&self.lock);
                if let Err(e) = self.save(&before) {
                    log::warn!(
                        "Device Library: the list wasn't put back ({})",
                        fail_text(&e)
                    );
                }
                return LibResult::bad(refused);
            }
        }
        self.remove_files(&files);
        let gone: HashSet<String> = files
            .iter()
            .filter_map(|f| {
                let parts: Vec<&str> = f.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
                (parts.len() > 1).then(|| parts[0].to_owned())
            })
            .collect();
        self.drop_empty_folders(&gone);
        LibResult {
            notes,
            titles,
            ..LibResult::good()
        }
    }

    /// `removal_plan`: what Remove from Library… would remove (S15, S47).
    pub fn removal_plan(&self, key: &str) -> LibResult {
        let Some(row) = self.device(key) else {
            return LibResult::bad("That device is no longer in the Device Library.");
        };
        if row.built_in {
            return LibResult::bad(built_in_refusal(&row.name, "Remove from Library"));
        }
        LibResult {
            removal: Some(RemovalPlan {
                shown: self.shown(&row.name, &row.guid),
                name: row.name.clone(),
                setups: row.setups.len(),
                module_file: !row.module.is_empty(),
                connected: row.state == "connected",
            }),
            ..LibResult::good()
        }
    }

    /// `remove_device` (S15, S52): a device that isn't plugged in, with all its
    /// configurations. Refused while plugged in, and while it still has a
    /// module file here (`module_file`: Delete Device runs first).
    pub fn remove_device(&self, key: &str) -> LibResult {
        let plan = self.removal_plan(key);
        let Some(p) = plan.removal.clone() else {
            return plan;
        };
        if p.connected {
            return LibResult::bad(plugged_in(&p.shown));
        }
        if p.module_file {
            return LibResult {
                module_file: true,
                ..LibResult::bad(format!(
                    "{} still has a module file here: Delete Device removes it first.",
                    p.shown
                ))
            };
        }
        let folder = self.folder_of(key);
        self.changing("", false, || self.delete_now(key, false, folder))
    }

    /// What finds the device's folder (its own name, guid), None for a device with neither.
    fn folder_of(&self, key: &str) -> Option<(String, String)> {
        let row = self.device(key)?;
        let name = if row.own_name.is_empty() {
            row.name
        } else {
            row.own_name
        };
        (!name.is_empty() || !row.guid.is_empty()).then_some((name, row.guid))
    }

    /// `delete_saved_setups` (S15): every configuration of a device plugged in
    /// (or set up here) goes; the device and its settings stay.
    pub fn delete_saved_setups(&self, key: &str) -> LibResult {
        let Some(row) = self.device(key) else {
            return LibResult::bad("That device is no longer in the Device Library.");
        };
        if row.built_in {
            return LibResult::bad(built_in_refusal(&row.name, "Delete Configurations"));
        }
        if row.state != "connected" && row.module.is_empty() {
            return LibResult::bad(format!(
                "{} isn't plugged in, so use Remove from Library… instead.",
                row.name
            ));
        }
        self.delete_inner(key, true)
    }

    /// `delete_many` (S50): each by the rules of delete (a configuration) or
    /// remove_device (a device); configurations first.
    pub fn delete_many(&self, keys: &[String]) -> LibResult {
        // One History entry for the lot (each removal names itself in it).
        self.changing("", false, || self.delete_many_now(keys))
    }

    fn delete_many_now(&self, keys: &[String]) -> LibResult {
        let mut wanted: Vec<String> = Vec::new();
        for k in keys {
            if !wanted.contains(k) {
                wanted.push(k.clone());
            }
        }
        let doc = self.read();
        let (setups, devs): (Vec<String>, Vec<String>) = wanted
            .iter()
            .cloned()
            .partition(|k| find_setup(&doc, k).is_some());
        let mut removed = Vec::new();
        let mut refused: Vec<(String, String)> = Vec::new();
        let mut titles = Vec::new();
        for key in setups.iter().chain(devs.iter()) {
            let out = if setups.contains(key) {
                self.delete(key)
            } else {
                self.remove_device(key)
            };
            if out.ok {
                removed.push(key.clone());
                titles.extend(out.titles);
            } else {
                refused.push((key.clone(), out.error));
            }
        }
        let warnings: Vec<String> = refused.iter().map(|(_, e)| e.clone()).collect();
        if removed.is_empty() {
            let text = warnings.join(" ");
            return LibResult {
                removed,
                refused,
                ..LibResult::bad(if text.is_empty() {
                    "Nothing was chosen.".to_owned()
                } else {
                    text
                })
            };
        }
        LibResult {
            warnings,
            removed,
            refused,
            titles,
            ..LibResult::good()
        }
    }

    /// `tidy_preview` (S38): autosaves older than `months`, and deleted
    /// devices with no configurations: `(key, label, bytes)`.
    pub fn tidy_preview(&self, months: u32) -> Vec<(String, String, u64)> {
        let cutoff =
            self.local_now() - TimeDuration::seconds_f64(30.44 * f64::from(months) * 86_400.0);
        let files: HashMap<String, String> = devices_of(&self.read())
            .iter()
            .flat_map(setups_of)
            .map(|s| (st(s, "key"), st(s, "file")))
            .collect();
        let mut rows = Vec::new();
        for row in self.devices() {
            for setup in &row.setups {
                if !can_tidy(&row, setup) {
                    continue;
                }
                if parse_iso(&setup.created).is_some_and(|made| made < cutoff) {
                    rows.push((
                        setup.key.clone(),
                        format!(
                            "{} › {} ({})",
                            row.name,
                            setup_title(setup),
                            setup.created.chars().take(10).collect::<String>()
                        ),
                        files.get(&setup.key).map_or(0, |rel| self.fs.size(rel)),
                    ));
                }
            }
            if row.state == "deleted" && row.setups.is_empty() {
                rows.push((row.key.clone(), format!("{} (deleted)", row.name), 0));
            }
        }
        rows
    }

    /// `tidy`: removes what `tidy_preview` listed and the user confirmed:
    /// autosaves and deleted devices without configurations only.
    pub fn tidy(&self, keys: &[String]) -> LibResult {
        self.changing("Tidied the Device Library", false, || self.tidy_now(keys))
    }

    fn tidy_now(&self, keys: &[String]) -> LibResult {
        let rows = self.devices();
        let mut warnings = Vec::new();
        let mut removed = 0usize;
        let mut wanted: Vec<&String> = Vec::new();
        for k in keys {
            if !wanted.contains(&k) {
                wanted.push(k);
            }
        }
        for key in wanted {
            let allowed = rows.iter().any(|r| {
                r.setups.iter().any(|s| &s.key == key && can_tidy(r, s))
                    || (&r.key == key && r.state == "deleted" && r.setups.is_empty())
            });
            if !allowed {
                warnings.push(format!(
                    "{key} was left: Tidy removes only old autosaves and empty deleted devices."
                ));
                continue;
            }
            let out = self.delete(key);
            if out.ok {
                removed += 1;
            } else {
                warnings.push(out.error);
            }
        }
        LibResult {
            warnings,
            titles: vec!["Tidied the Device Library".to_owned()],
            notes: vec![removed.to_string()],
            ..LibResult::good()
        }
    }

    /// `restore_history(entry, side)` (S41, D-TESTLIST-1 item 14): only that entry's
    /// change is put back (`which` "before") or done again ("after"): each pack it
    /// touched as it was on that side (the kept copy from History, `keptFile`), and its
    /// change of the list undone in the list as it is now. Later changes stay.
    /// Returns what Python does: (ok, the text History shows). The restore is a Device
    /// Library History entry of its own ("Restored: <title>" / "Reapplied: <title>"), inside
    /// the Restore group History opened.
    pub fn restore_history(
        &self,
        entry: &Map<String, Value>,
        which: &str,
        kept: &dyn KeptFiles,
    ) -> (bool, String) {
        let which = if which == "before" { "before" } else { "after" };
        let side = match entry.get(which) {
            Some(Value::Object(o)) if !o.is_empty() => o,
            _ => return (false, "There's nothing to put back.".to_owned()),
        };
        let other_key = if which == "before" { "after" } else { "before" };
        let other = match entry.get(other_key) {
            Some(Value::Object(o)) => o.clone(),
            _ => Map::new(),
        };
        let mut missing: Vec<String> = Vec::new();
        {
            // `with _LOCK, _action(history.restore_title(entry, which)):` the restore is a
            // Device Library entry of its own (inside History's Restore group).
            let _action = self.fs.action(&self.fs.restore_title(entry, which), false);
            let _guard = lock(&self.lock);
            // A rename's name first: refused, nothing is put back (S67a).
            let refused = self.put_name_back(side, &other);
            if !refused.is_empty() {
                return (false, refused);
            }
            let files = side.get("files").and_then(Value::as_array);
            for item in files.into_iter().flatten() {
                let rel = st(item, "file");
                if rel.is_empty() || rel == LIST_NAME || !inside(&rel) {
                    continue;
                }
                self.fs.note_file(&rel);
                let name = rel.rsplit(['/', '\\']).next().unwrap_or(&rel).to_owned();
                if truthy(item.get("exists")) {
                    let kept_name = st(item, "keptFile");
                    let Some(bytes) = kept.kept_file(&kept_name) else {
                        missing.push(rel);
                        continue;
                    };
                    if let Err(e) = self.fs.write(&rel, &bytes) {
                        let why = os_error_text(&e, &self.fs.display(&rel), OsStyle::Errno);
                        return (false, format!("{name} couldn't be put back. {why}"));
                    }
                } else if self.fs.exists(&rel) {
                    if let Err(e) = self.fs.remove_file(&rel) {
                        let why = os_error_text(&e, &self.fs.display(&rel), OsStyle::WinError);
                        return (false, format!("{name} couldn't be put back. {why}"));
                    }
                }
            }
            if side.contains_key("text") {
                self.fs.note_list();
                let mut text: Option<String> = match side.get("text") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) => Some(s.clone()),
                    Some(other) => Some(other.to_string()),
                };
                if other.contains_key("text") {
                    let now = self
                        .fs
                        .read(LIST_NAME)
                        .ok()
                        .flatten()
                        .and_then(|b| String::from_utf8(b).ok());
                    let was = match other.get("text") {
                        None | Some(Value::Null) => None,
                        Some(Value::String(s)) => Some(s.clone()),
                        Some(v) => Some(v.to_string()),
                    };
                    match merged_list(now.as_deref(), was.as_deref(), text.as_deref()) {
                        Ok(merged) => text = merged,
                        // Nothing to merge into: that version as it was.
                        Err(e) => log::warn!("Device Library: whole list put back ({e})"),
                    }
                }
                let done = match &text {
                    None => {
                        if self.fs.exists(LIST_NAME) {
                            self.fs
                                .remove_file(LIST_NAME)
                                .map_err(|e| (e, OsStyle::WinError))
                        } else {
                            Ok(())
                        }
                    }
                    Some(t) => self
                        .fs
                        .write(LIST_NAME, t.as_bytes())
                        .map_err(|e| (e, OsStyle::Errno)),
                };
                if let Err((e, style)) = done {
                    let why = os_error_text(&e, &self.fs.display(LIST_NAME), style);
                    return (
                        false,
                        format!("The Device Library list couldn't be put back. {why}"),
                    );
                }
            }
        }
        self.drop_empty_folders(&HashSet::new());
        let done = if which == "before" {
            "Restored"
        } else {
            "Reapplied"
        };
        if !missing.is_empty() {
            return (
                true,
                format!(
                    "{done} the Device Library change, without these configurations \
                     (no copy was kept): {}.",
                    missing.join(", ")
                ),
            );
        }
        (
            true,
            format!("{done} the Device Library change; later changes stay."),
        )
    }

    /// `size_bytes` (S4): the library folder's size on disk, its own files
    /// only.
    pub fn size_bytes(&self) -> u64 {
        let doc = self.read();
        let mine = own_dirs(&doc);
        let mut total = if self.fs.exists(LIST_NAME) {
            self.fs.size(LIST_NAME)
        } else {
            0
        };
        for dir in self.fs.dirs() {
            if mine.contains(&dir.to_lowercase()) {
                total += self
                    .fs
                    .files_below(&dir)
                    .iter()
                    .map(|f| self.fs.size(f))
                    .sum::<u64>();
            }
        }
        total
    }

    /// `search` (S5): keys of devices and configurations that match; a configuration's
    /// device is listed too.
    pub fn search(&self, text: &str) -> Vec<String> {
        let asked = search_tags::split(text);
        if asked.is_blank() {
            return Vec::new();
        }
        // Each tag and the typed text, looked for on its own.
        let typed = collapsed(&asked.text);
        let found_in = |hay: &str| -> Vec<bool> {
            let mut found: Vec<bool> = asked
                .tags
                .iter()
                .map(|t| search_tags::has_tag(t, hay))
                .collect();
            if !typed.is_empty() {
                found.push(collapsed(hay).contains(&typed));
            }
            found
        };
        let mut hits = Vec::new();
        for row in self.devices() {
            let in_device = found_in(&format!("{} {}", row.name, row.description));
            let device_hit = in_device.iter().all(|f| *f);
            let mut setup_hits = Vec::new();
            for setup in &row.setups {
                let mut words = vec![
                    setup_title(setup),
                    setup.description.clone(),
                    setup.made_by.clone(),
                    setup.reason.clone(),
                ];
                words.extend(setup.holds.iter().map(|h| part_label(h).to_owned()));
                for profile in &setup.profiles {
                    words.push(st(profile, "name"));
                    if let Some(Value::Array(modes)) = profile.get("modes") {
                        words.extend(
                            modes
                                .iter()
                                .map(|m| m.as_str().map_or_else(|| m.to_string(), str::to_owned)),
                        );
                    }
                }
                words.extend(setup.vjoys.keys().map(|n| format!("vJoy {n}")));
                // With tags, the device may hold one and its setup another.
                let in_setup = found_in(&words.join(" | "));
                if in_setup.contains(&true)
                    && in_setup.iter().zip(&in_device).all(|(s, d)| *s || *d)
                {
                    setup_hits.push(setup.key.clone());
                }
            }
            if device_hit || !setup_hits.is_empty() {
                hits.push(row.key.clone());
                hits.extend(setup_hits);
            }
        }
        hits
    }

    /// A configuration's `.gmap` bytes (`module_bytes` and `folder_files` read
    /// these); `None` when the setup or its file is gone.
    pub fn pack_bytes(&self, setup_key: &str) -> Option<Vec<u8>> {
        let doc = self.read();
        let (d, s) = find_setup(&doc, setup_key)?;
        let file = st(&setups_of(&devices_of(&doc)[d])[s], "file");
        self.fs.read(&file).ok().flatten()
    }

    /// A configuration's pack as `export_setup` reads it: `None` when the setup is gone,
    /// `Err` the `strerror` Python's `read_bytes` gives when the file can't be read.
    pub fn pack_read(&self, setup_key: &str) -> Option<Result<Vec<u8>, String>> {
        let doc = self.read();
        let (d, s) = find_setup(&doc, setup_key)?;
        let file = st(&setups_of(&devices_of(&doc)[d])[s], "file");
        Some(match self.fs.read(&file) {
            Ok(Some(bytes)) => Ok(bytes),
            Ok(None) => Err("No such file or directory".to_owned()),
            Err(e) => Err(os_strerror(&e, OsStyle::Errno)),
        })
    }

    /// `pack_path`: a configuration's file, `None` when it is gone.
    pub fn pack_path(&self, setup_key: &str) -> Option<String> {
        let doc = self.read();
        let (d, s) = find_setup(&doc, setup_key)?;
        Some(
            self.fs
                .display(&st(&setups_of(&devices_of(&doc)[d])[s], "file")),
        )
    }
}

/// What `autosave` works out from its trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosavePlan {
    /// The parts to keep: `Some(["setup"])` for a module file deleted, `None`
    /// for every part.
    pub parts: Option<Vec<String>>,
    pub reason: String,
    /// The bindings of the profiles are kept too (not for module_file).
    pub with_profiles: bool,
    pub mark_deleted: bool,
}

/// Python `int(value)` of a JSON value (numbers cut toward zero, numeric
/// text).
fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    }
}

/// Tidy may remove it: an autosave that is neither the user's own nor the active one.
fn can_tidy(row: &DeviceRow, setup: &SetupRow) -> bool {
    let active = row.active.as_ref().is_some_and(|a| a.setup == setup.key);
    setup.origin == "autosave" && !setup.own && !active
}

/// Why an action isn't offered for a built-in input (S6).
pub fn built_in_refusal(name: &str, what: &str) -> String {
    let who = if name.is_empty() { "This" } else { name };
    format!("{who} is an internal input, so {what} isn't available for it.")
}

fn plugged_in(name: &str) -> String {
    format!("{name} is plugged in, so use Clear Setup… or Delete Configurations… instead.")
}

/// What a part is called (`PART_LABELS`).
pub fn part_label(part: &str) -> &'static str {
    match part {
        DAMAGED_PART => "Setup (damaged file, kept as is)",
        "setup" => "Setup",
        "device_map" => "Device Map",
        "appearance" => "Appearance",
        "calibration" => "Calibration",
        "bindings" => "Bindings",
        _ => "",
    }
}

/// Which way Python raised the error: a C-runtime call such as `open()` (`[Errno 13]
/// Permission denied: 'p'`) or a Windows call such as `os.unlink` (`[WinError 5] Access
/// is denied: 'p'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsStyle {
    Errno,
    WinError,
}

/// An error's `strerror` as Python gives it (no path): for a Windows call the message
/// Windows has for the code, for a C-runtime call the text of the errno Python maps it to
/// (`os_errors`: every code).
pub fn os_strerror(e: &io::Error, style: OsStyle) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    match style {
        OsStyle::WinError => crate::os_errors::win_message(code),
        OsStyle::Errno => crate::os_errors::errno_text(crate::os_errors::win_errno(code)),
    }
}

/// The Windows text of a socket error without its code or final period: Python's
/// `OSError.strerror` for a `WinError` (`Only one usage of each socket address ...`). Rust's
/// own text is `<text>. (os error N)`; an error without an OS code keeps its own text.
pub fn winerror_strerror(e: &io::Error) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    let shown = e.to_string();
    let text = shown
        .strip_suffix(&format!("(os error {code})"))
        .unwrap_or(&shown);
    text.trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .to_owned()
}

/// `str(OSError)` for a socket error: `[WinError 10048] Only one usage ...` (no path).
pub fn winerror_text(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(code) => format!("[WinError {code}] {}", winerror_strerror(e)),
        None => e.to_string(),
    }
}

/// `str(socket.gaierror)` for a name that did not resolve: `[Errno 11001] getaddrinfo failed`.
pub fn getaddrinfo_text(e: &io::Error) -> String {
    format!(
        "[Errno {}] getaddrinfo failed",
        e.raw_os_error().unwrap_or(11001)
    )
}

/// The class Python raises for an error (`OSError` picks its subclass by errno):
/// `FileNotFoundError`, `PermissionError`, `FileExistsError`, ... or plain `OSError`.
pub fn os_error_class(e: &io::Error) -> &'static str {
    match e.raw_os_error() {
        Some(code) => crate::os_errors::errno_class(crate::os_errors::win_errno(code)),
        None => "OSError",
    }
}

/// `str(OSError)` for an error on `path`.
pub fn os_error_text(e: &io::Error, path: &str, style: OsStyle) -> String {
    os_error_text_paths(e, &[path], style)
}

/// `str(OSError)` for an error on no path (`[Errno 13] Permission denied`, as `os.fsync`
/// raises it), one path, or two (`os.replace`: `'a' -> 'b'`).
pub fn os_error_text_paths(e: &io::Error, paths: &[&str], style: OsStyle) -> String {
    let Some(code) = e.raw_os_error() else {
        return e.to_string();
    };
    let errno = crate::os_errors::win_errno(code);
    let shown: Vec<String> = paths
        .iter()
        .map(|path| crate::py_repr::str_repr(path))
        .collect();
    let head = match style {
        OsStyle::WinError => format!("[WinError {code}] {}", crate::os_errors::win_message(code)),
        OsStyle::Errno => format!("[Errno {errno}] {}", crate::os_errors::errno_text(errno)),
    };
    if shown.is_empty() {
        head
    } else {
        format!("{head}: {}", shown.join(" -> "))
    }
}

/// `util.is_inside(path, library folder)` for a relative name: not absolute, no `..`.
fn inside(rel: &str) -> bool {
    let bytes = rel.as_bytes();
    if rel.starts_with(['/', '\\']) || bytes.get(1) == Some(&b':') {
        return false;
    }
    !rel.split(['/', '\\']).any(|p| p == "..")
}

/// `_own_dirs`: the device folders the Library made, lower case.
fn own_dirs(doc: &Map<String, Value>) -> HashSet<String> {
    let mut found = HashSet::new();
    for rec in devices_of(doc) {
        if !rec.is_object() {
            continue;
        }
        found.insert(file_name(&st(rec, "name")).to_lowercase());
        for setup in setups_of(rec) {
            let file = st(setup, "file");
            let parts: Vec<&str> = file.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
            if parts.len() > 1 {
                found.insert(parts[0].to_lowercase());
            }
        }
    }
    found.remove("");
    found
}

// ---- History restore of the list (`_merge`) ---------------------------------

/// The marker for "not there" in a merge (Python `_GONE`).
type Slot = Option<Value>;

fn keyed(v: &Value) -> bool {
    matches!(v, Value::Array(a) if a.iter().all(|i| i.is_object() && truthy(i.get("key"))))
}

fn keyed_slot(v: Option<&Value>) -> bool {
    v.is_some_and(keyed)
}

fn key_of(v: &Value) -> String {
    v.get("key")
        .map(|k| k.as_str().map_or_else(|| k.to_string(), str::to_owned))
        .unwrap_or_default()
}

/// `_merge`: `now` with the change `was` to `to` applied; `None` is "not
/// there". A value changed since (neither `was` nor `to`) stays as it is now.
fn merge(now: &Slot, was: &Slot, to: &Slot) -> Slot {
    if was == to {
        return now.clone();
    }
    if now == was {
        return to.clone();
    }
    if now.is_none() {
        if let Some(Value::Object(t)) = to {
            if keyed_slot(t.get("setups")) {
                let old: Slot = match was {
                    Some(Value::Object(w)) if keyed_slot(w.get("setups")) => {
                        w.get("setups").cloned()
                    }
                    _ => Some(json!([])),
                };
                let back = merge(&Some(json!([])), &old, &t.get("setups").cloned());
                return match back {
                    Some(Value::Array(a)) if !a.is_empty() => {
                        let mut out = t.clone();
                        out.insert("setups".into(), Value::Array(a));
                        Some(Value::Object(out))
                    }
                    _ => None,
                };
            }
        }
        return None;
    }
    match (now, was, to) {
        (Some(Value::Object(n)), Some(Value::Object(w)), Some(Value::Object(t))) => {
            let mut out = n.clone();
            let mut names: Vec<&String> = w.keys().collect();
            names.extend(t.keys().filter(|k| !w.contains_key(*k)));
            for key in names {
                let got = merge(
                    &n.get(key).cloned(),
                    &w.get(key).cloned(),
                    &t.get(key).cloned(),
                );
                match got {
                    None => {
                        out.shift_remove(key);
                    }
                    Some(v) => {
                        out.insert(key.clone(), v);
                    }
                }
            }
            return Some(Value::Object(out));
        }
        (Some(n), Some(w), Some(t)) if keyed(n) && keyed(w) && keyed(t) => {
            let (Value::Array(n), Value::Array(w), Value::Array(t)) = (n, w, t) else {
                return now.clone();
            };
            return Some(Value::Array(merge_keyed(n, w, t)));
        }
        (Some(Value::Object(n)), Some(Value::Object(w)), None) => {
            if keyed_slot(n.get("setups")) && keyed_slot(w.get("setups")) {
                let mine: HashSet<String> = setups_of(&Value::Object(w.clone()))
                    .iter()
                    .map(key_of)
                    .collect();
                let left: Vec<Value> = setups_of(&Value::Object(n.clone()))
                    .iter()
                    .filter(|s| !mine.contains(&key_of(s)))
                    .cloned()
                    .collect();
                if left.is_empty() {
                    return None;
                }
                let mut out = n.clone();
                out.insert("setups".into(), Value::Array(left));
                return Some(Value::Object(out));
            }
            return None;
        }
        _ => {}
    }
    now.clone()
}

fn merge_keyed(now: &[Value], was: &[Value], to: &[Value]) -> Vec<Value> {
    let was_by: HashMap<String, &Value> = was.iter().map(|v| (key_of(v), v)).collect();
    let to_by: HashMap<String, &Value> = to.iter().map(|v| (key_of(v), v)).collect();
    let mut out: Vec<Value> = Vec::new();
    for item in now {
        let key = key_of(item);
        if !was_by.contains_key(&key) && !to_by.contains_key(&key) {
            out.push(item.clone());
            continue;
        }
        let got = merge(
            &Some(item.clone()),
            &was_by.get(&key).map(|v| (*v).clone()),
            &to_by.get(&key).map(|v| (*v).clone()),
        );
        if let Some(v) = got {
            out.push(v);
        }
    }
    let mut have: HashSet<String> = now.iter().map(key_of).collect();
    for (index, item) in to.iter().enumerate() {
        let key = key_of(item);
        if have.contains(&key) {
            continue;
        }
        let got = merge(
            &None,
            &was_by.get(&key).map(|v| (*v).clone()),
            &Some(item.clone()),
        );
        let Some(got) = got else { continue };
        let mut at = 0;
        for prev in to[..index].iter().rev() {
            let pk = key_of(prev);
            if let Some(spot) = out.iter().position(|v| key_of(v) == pk) {
                at = spot + 1;
                break;
            }
        }
        out.insert(at, got);
        have.insert(key);
    }
    out
}

/// `_merged_list`: `library.json` as it is now with the change of an entry
/// (the list `was_text` becoming `to_text`; `None` is "no list") applied. The
/// outer `None` means the list is to be removed. `Err` when a side or the
/// list now can't be read.
fn merged_list(
    now_text: Option<&str>,
    was_text: Option<&str>,
    to_text: Option<&str>,
) -> Result<Option<String>, String> {
    let doc_of = |t: Option<&str>| -> Option<Map<String, Value>> {
        match t {
            None => Some(empty_doc()),
            Some(text) => match crate::pyjson::parse(text) {
                Ok(Value::Object(o)) => Some(o),
                _ => None,
            },
        }
    };
    let (Some(was), Some(to)) = (doc_of(was_text), doc_of(to_text)) else {
        return Err("that version of the list can't be read".to_owned());
    };
    let now = match now_text {
        None => empty_doc(),
        Some(t) => match crate::pyjson::parse(t) {
            Ok(Value::Object(o)) if o.get("devices").is_none_or(Value::is_array) => {
                let mut base = empty_doc();
                for (k, v) in o {
                    base.insert(k, v);
                }
                base
            }
            _ => return Err(format!("{LIST_NAME} couldn't be read")),
        },
    };
    if to_text.is_none() && (now_text.is_none() || now == was) {
        return Ok(None);
    }
    let merged = merge(
        &Some(Value::Object(now)),
        &Some(Value::Object(was)),
        &Some(Value::Object(to)),
    );
    let Some(Value::Object(doc)) = merged else {
        return Ok(None);
    };
    Ok(Some(LibraryFile { doc }.write()))
}

// ---- Undo and Redo steps (S53; library_undo.py) -----------------------------

/// A History entry as the steps need it: its id and the kind that names it.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRef {
    pub id: String,
    pub kind: String,
    pub title: String,
    /// When it was recorded (clock seconds).
    pub at: f64,
}

/// History as the steps use it.
pub trait HistoryPort: Send + Sync {
    /// The entries recorded from `since` on, newest first.
    fn recorded_since(&self, since: f64) -> Vec<HistoryRef>;
    /// History's own Restore of one entry (`which` is "before" or "after");
    /// `Ok(note)` ("" for none) or `Err(message)`.
    fn restore(&self, id: &str, which: &str) -> Result<String, String>;
    /// Several entries put back are one History entry (`history.begin_group(
    /// history.restore_title({"title": title}, which), "modules", extra={"of": ids[0],
    /// "ofAll": ids, "restore": which})`): the group's token ("" for none).
    fn begin_group(&self, _title: &str, _which: &str, _ids: &[String]) -> String {
        String::new()
    }
    /// `history.end_group(token)`, after the last one (or the one that failed).
    fn end_group(&self, _token: &str) {}
}

/// A step's own Undo or Redo (Copy, Swap, Change vJoy Output, Restore).
pub type StepFn = Box<dyn Fn() -> LibResult + Send + Sync>;

struct Step {
    ids: Vec<String>,
    title: String,
    undo: Option<StepFn>,
    redo: Option<StepFn>,
}

/// Done steps and undone steps, newest last.
type StepLists = (Vec<Arc<Step>>, Vec<Arc<Step>>);

/// One session's Undo and Redo steps (`library_undo.Steps`).
pub struct Steps {
    history: Arc<dyn HistoryPort>,
    state: Mutex<StepLists>,
}

impl Steps {
    pub fn new(history: Arc<dyn HistoryPort>) -> Steps {
        Steps {
            history,
            state: Mutex::new((Vec::new(), Vec::new())),
        }
    }

    /// No Undo or Redo any more: History was cleared.
    pub fn clear(&self) {
        let mut s = lock(&self.state);
        s.0.clear();
        s.1.clear();
    }

    /// The action that started at `since` has ended. What History recorded
    /// since then is one step; `undo` / `redo` replace History's Restore
    /// (Copy, Swap, Change vJoy Output, Restore). Nothing recorded and no
    /// undo: no step. A step clears Redo.
    pub fn note(
        &self,
        since: f64,
        title: &str,
        undo: Option<StepFn>,
        redo: Option<StepFn>,
    ) -> bool {
        let found = self.history.recorded_since(since);
        if found.is_empty() && undo.is_none() {
            return false;
        }
        let mut title = title.to_owned();
        if title.is_empty() {
            if let Some(named) = found
                .iter()
                .find(|e| e.kind == "group" || e.kind == "library")
                .or_else(|| found.first())
            {
                title = named.title.clone();
            }
        }
        let step = Arc::new(Step {
            ids: found.iter().map(|e| e.id.clone()).collect(),
            title: clean(&title),
            undo,
            redo,
        });
        let mut s = lock(&self.state);
        s.0.push(step);
        s.1.clear();
        true
    }

    fn text(word: &str, steps: &[Arc<Step>]) -> String {
        match steps.last() {
            None => String::new(),
            Some(s) if s.title.is_empty() => word.to_owned(),
            Some(s) => format!("{word} {}", s.title),
        }
    }

    /// Edit › Undo: "Undo <title>" ("" when there is nothing).
    pub fn undo_text(&self) -> String {
        Self::text("Undo", &lock(&self.state).0)
    }

    /// Edit › Redo: "Redo <title>" ("" when there is nothing).
    pub fn redo_text(&self) -> String {
        Self::text("Redo", &lock(&self.state).1)
    }

    fn run(&self, step: &Step, which: &str) -> LibResult {
        let own = if which == "before" {
            &step.undo
        } else {
            &step.redo
        };
        if let Some(f) = own {
            return f();
        }
        if step.ids.is_empty() {
            return LibResult::bad("That change can't be put back.");
        }
        // "before": newest first as recorded; "after": oldest first.
        let order: Vec<&String> = if which == "before" {
            step.ids.iter().collect()
        } else {
            step.ids.iter().rev().collect()
        };
        let token = if order.len() > 1 {
            self.history.begin_group(&step.title, which, &step.ids)
        } else {
            String::new()
        };
        let mut notes = Vec::new();
        for id in order {
            match self.history.restore(id, which) {
                Ok(note) => {
                    if !note.is_empty() {
                        notes.push(note);
                    }
                }
                Err(message) => {
                    self.history.end_group(&token);
                    return LibResult::bad(message);
                }
            }
        }
        self.history.end_group(&token);
        LibResult {
            notes,
            ..LibResult::good()
        }
    }

    /// The newest step's "before"; it moves to Redo.
    pub fn undo(&self) -> LibResult {
        let step = lock(&self.state).0.last().cloned();
        let Some(step) = step else {
            return LibResult::bad("There's nothing to undo.");
        };
        let out = self.run(&step, "before");
        if out.ok {
            let mut s = lock(&self.state);
            if s.0.last().is_some_and(|l| Arc::ptr_eq(l, &step)) {
                if let Some(done) = s.0.pop() {
                    s.1.push(done);
                }
            }
        }
        out
    }

    /// The last undone step's "after"; it moves back to Undo.
    pub fn redo(&self) -> LibResult {
        let step = lock(&self.state).1.last().cloned();
        let Some(step) = step else {
            return LibResult::bad("There's nothing to redo.");
        };
        let out = self.run(&step, "after");
        if out.ok {
            let mut s = lock(&self.state);
            if s.1.last().is_some_and(|l| Arc::ptr_eq(l, &step)) {
                if let Some(undone) = s.1.pop() {
                    s.0.push(undone);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::VirtualClock;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::{Duration, UNIX_EPOCH};

    const GMAP: &[u8] =
        include_bytes!("../../../../test/golden_files/stores/samples/library/setup1.gmap");
    const GOLDEN_LIST: &str =
        include_str!("../../../../test/golden_files/stores/samples/library/library.json");
    /// 2026-12-11 10:30:00 UTC, the moment the golden list was made at.
    const START: u64 = 1_796_985_000;
    const NAME: &str = "Stick A";
    const GUID: &str = "{AAAAAAAA-1111-2222-3333-444455556666}";
    const TWIN_1: &str = "{EEEEEEEE-0001-2222-3333-444455556666}";
    const TWIN_2: &str = "{EEEEEEEE-0006-2222-3333-444455556666}";

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A fresh temporary folder, removed at the end of the test.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Dir {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir()
                .join(format!("gremlin-library-test-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Default)]
    struct EnvState {
        connected: Vec<(String, String)>,
        set_up: Vec<SetUp>,
        internal: Vec<InternalInput>,
        built_in: Vec<String>,
        aliases: HashMap<String, String>,
        removed_folders: Vec<String>,
        folder_refusal: String,
        alias_refusal: String,
        /// Each `set_alias(guid, name)` asked for, in order.
        alias_calls: Vec<(String, String)>,
    }

    struct FakeEnv(Arc<Mutex<EnvState>>);

    impl LibraryEnv for FakeEnv {
        fn connected(&self) -> Vec<(String, String)> {
            lock(&self.0).connected.clone()
        }
        fn set_up(&self) -> Vec<SetUp> {
            lock(&self.0).set_up.clone()
        }
        fn is_built_in_guid(&self, guid: &str) -> bool {
            let want = stored_guid_key(guid);
            !want.is_empty()
                && lock(&self.0)
                    .built_in
                    .iter()
                    .any(|g| stored_guid_key(g) == want)
        }
        fn internal_inputs(&self) -> Vec<InternalInput> {
            lock(&self.0).internal.clone()
        }
        fn device_kind(&self, guid: &str, _own_name: &str) -> String {
            lock(&self.0)
                .internal
                .iter()
                .find(|i| stored_guid_key(&i.guid) == stored_guid_key(guid))
                .map(|i| i.kind.clone())
                .unwrap_or_default()
        }
        fn alias(&self, guid: &str, default: &str) -> String {
            lock(&self.0)
                .aliases
                .get(&stored_guid_key(guid))
                .cloned()
                .unwrap_or_else(|| default.to_owned())
        }
        fn set_alias(&self, guid: &str, name: &str) -> String {
            let mut s = lock(&self.0);
            if !s.alias_refusal.is_empty() {
                return s.alias_refusal.clone();
            }
            s.alias_calls.push((guid.to_owned(), name.to_owned()));
            // An empty value removes the user's name (S67 step 4).
            if name.is_empty() {
                s.aliases.remove(&stored_guid_key(guid));
            } else {
                s.aliases.insert(stored_guid_key(guid), name.to_owned());
            }
            String::new()
        }
        fn remove_device_folder(&self, name: &str, _guid: &str) -> String {
            let mut s = lock(&self.0);
            if !s.folder_refusal.is_empty() {
                return s.folder_refusal.clone();
            }
            s.removed_folders.push(name.to_owned());
            String::new()
        }
    }

    /// Writes of `.gmap` files fail (a full disk) or are garbled (can't be
    /// read back), as the tests ask.
    struct FlakyFs {
        inner: DiskFs,
        fail: Arc<AtomicBool>,
        garble: Arc<AtomicBool>,
        fail_list: Arc<AtomicBool>,
    }

    impl LibraryFs for FlakyFs {
        fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
            self.inner.read(rel)
        }
        fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
            if rel.ends_with(GMAP_EXT) {
                if self.fail.load(Ordering::SeqCst) {
                    return Err(io::Error::other("No space left on device"));
                }
                if self.garble.load(Ordering::SeqCst) {
                    return self.inner.write(rel, b"not a zip");
                }
            } else if self.fail_list.load(Ordering::SeqCst) {
                return Err(io::Error::other("No space left on device"));
            }
            self.inner.write(rel, data)
        }
        fn remove_file(&self, rel: &str) -> io::Result<()> {
            self.inner.remove_file(rel)
        }
        fn exists(&self, rel: &str) -> bool {
            self.inner.exists(rel)
        }
        fn size(&self, rel: &str) -> u64 {
            self.inner.size(rel)
        }
        fn dirs(&self) -> Vec<String> {
            self.inner.dirs()
        }
        fn files_below(&self, dir: &str) -> Vec<String> {
            self.inner.files_below(dir)
        }
        fn remove_dir_if_empty(&self, dir: &str) {
            self.inner.remove_dir_if_empty(dir);
        }
        fn display(&self, rel: &str) -> String {
            self.inner.display(rel)
        }
    }

    struct Fx {
        lib: Library,
        _dir: Dir,
        env: Arc<Mutex<EnvState>>,
        clock: Arc<VirtualClock>,
        fail: Arc<AtomicBool>,
        garble: Arc<AtomicBool>,
        fail_list: Arc<AtomicBool>,
    }

    /// R7 (J2W8-LIB-IMPORT-TEXT): a file the Library can't read is refused in
    /// `_read_pack`'s own words (and `_too_new`'s), for every kind of unreadable pack.
    #[test]
    fn an_unreadable_pack_is_refused_in_pythons_words() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../../test/golden_files/library_import_text_expected.json"
        ))
        .unwrap();
        assert!(cases.len() >= 19);
        let mut bad = Vec::new();
        for case in &cases {
            let hex = case["hex"].as_str().unwrap();
            let data: Vec<u8> = (0..hex.len() / 2)
                .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
                .collect();
            let got = fx()
                .lib
                .import_pack("case.gmap", "case", &data, &ImportTexts::default());
            // Gripe 92: this golden pins Python's words; the plain sentence stands in for the
            // part after "it can read." (a too-big file keeps its own sentence).
            let python = case["error"].as_str().unwrap();
            let want = match python
                .strip_prefix("case.gmap is not a device file (.gmap) it can read. ")
            {
                Some(rest) if rest.starts_with("This file is too big to read") => rest.to_owned(),
                Some(rest) => plain_read_reason(FileKind::DeviceFile, rest),
                None => python.to_owned(),
            };
            let want = want.as_str();
            if got.ok || got.error != want {
                bad.push(format!(
                    "{}\n  Python {want}\n  Rust   {} (ok {})",
                    case["name"], got.error, got.ok
                ));
            }
        }
        assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    }

    fn fx() -> Fx {
        let dir = Dir::new();
        let env = Arc::new(Mutex::new(EnvState::default()));
        let clock = Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(START),
            Duration::ZERO,
        ));
        let fail = Arc::new(AtomicBool::new(false));
        let garble = Arc::new(AtomicBool::new(false));
        let fail_list = Arc::new(AtomicBool::new(false));
        let counter = Arc::new(AtomicU32::new(1));
        let lib = Library::new(
            Box::new(FlakyFs {
                inner: DiskFs::new(dir.0.clone()),
                fail: Arc::clone(&fail),
                garble: Arc::clone(&garble),
                fail_list: Arc::clone(&fail_list),
            }),
            Box::new(FakeEnv(Arc::clone(&env))),
            Arc::clone(&clock) as Arc<dyn Clock>,
        )
        .with_offset(UtcOffset::UTC)
        .with_keys(move |prefix| {
            format!("{prefix}-{:08x}", counter.fetch_add(1, Ordering::SeqCst))
        });
        Fx {
            lib,
            _dir: dir,
            env,
            clock,
            fail,
            garble,
            fail_list,
        }
    }

    impl Fx {
        fn module(&self, name: &str, guid: &str) {
            lock(&self.env).set_up.push(SetUp {
                name: name.to_owned(),
                guid: guid.to_owned(),
                slug: name.to_owned(),
                built_in: false,
            });
        }
        fn plug(&self, name: &str, guid: &str) {
            lock(&self.env)
                .connected
                .push((name.to_owned(), guid.to_owned()));
        }
        fn unplug_all(&self) {
            lock(&self.env).connected.clear();
        }
        fn row(&self, key: &str) -> DeviceRow {
            self.lib.device(key).expect("device row")
        }
        fn first(&self) -> DeviceRow {
            self.lib
                .devices()
                .into_iter()
                .find(|r| !r.built_in)
                .expect("a device")
        }
        fn write_list(&self, text: &str) {
            self.lib.fs.write(LIST_NAME, text.as_bytes()).unwrap();
        }
        fn gmaps(&self) -> usize {
            self.lib
                .fs
                .dirs()
                .iter()
                .flat_map(|d| self.lib.fs.files_below(d))
                .filter(|f| f.ends_with(GMAP_EXT))
                .count()
        }
        fn add_records(&self, records: Vec<Value>) {
            let mut doc = self.lib.read();
            devices_mut(&mut doc).extend(records);
            self.lib.save(&doc).ok().unwrap();
        }
    }

    fn draft(name: &str, origin: &str, own: bool, reason: &str) -> SetupDraft {
        SetupDraft {
            name: name.to_owned(),
            origin: origin.to_owned(),
            own,
            reason: reason.to_owned(),
            holds: vec!["setup".to_owned(), "calibration".to_owned()],
            profiles: Vec::new(),
            vjoys: Map::new(),
            covers: (origin == "autosave").then(|| vec!["setup".to_owned(), "bindings".to_owned()]),
            module_file: if origin == "autosave" {
                "module.json".to_owned()
            } else {
                String::new()
            },
            pack: GMAP.to_vec(),
            ..SetupDraft::default()
        }
    }

    /// Imported as the file says it, with no stick chosen.
    fn import(fx: &Fx, file: &str, data: &[u8]) -> LibResult {
        let look = fx.lib.look_at_pack(file, "file", data).unwrap();
        let texts = ImportTexts {
            name: look.name,
            made_by: look.made_by,
            description: look.description,
            onto: None,
        };
        fx.lib.import_pack(file, "file", data, &texts)
    }

    fn autosave(fx: &Fx, reason: &str) -> LibResult {
        fx.lib.keep_setups(
            NAME,
            GUID,
            &[draft(reason, "autosave", false, reason)],
            false,
            &format!("Autosave: {reason}"),
        )
    }

    fn save(fx: &Fx, name: &str) -> LibResult {
        fx.lib
            .keep_setups(NAME, GUID, &[draft(name, "user", true, "")], false, "Saved")
    }

    // ---- LIB-BG-PACKS (10 section 6): pack file work runs while the event loop turns ----

    /// The Library's folder with each `.gmap` write noting the thread it ran on and waiting
    /// (bounded) for the event loop's probe to turn (a slow disk).
    struct SlowPacks {
        inner: DiskFs,
        release: Arc<crate::sync::Event>,
        packs_on: Arc<Mutex<Vec<std::thread::ThreadId>>>,
    }

    impl LibraryFs for SlowPacks {
        fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
            self.inner.read(rel)
        }
        fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
            if rel.ends_with(GMAP_EXT) {
                lock(&self.packs_on).push(std::thread::current().id());
                // Bounded: when nothing turns the event loop meanwhile, the write goes on.
                self.release.wait_timeout(Duration::from_secs(2));
            }
            self.inner.write(rel, data)
        }
        fn remove_file(&self, rel: &str) -> io::Result<()> {
            self.inner.remove_file(rel)
        }
        fn exists(&self, rel: &str) -> bool {
            self.inner.exists(rel)
        }
        fn size(&self, rel: &str) -> u64 {
            self.inner.size(rel)
        }
        fn dirs(&self) -> Vec<String> {
            self.inner.dirs()
        }
        fn files_below(&self, dir: &str) -> Vec<String> {
            self.inner.files_below(dir)
        }
        fn remove_dir_if_empty(&self, dir: &str) {
            self.inner.remove_dir_if_empty(dir);
        }
        fn display(&self, rel: &str) -> String {
            self.inner.display(rel)
        }
    }

    struct Pumped<T> {
        out: T,
        /// Event-loop turns while the change ran (each read the list, as a refresh does).
        turns: u32,
        /// The thread the change was called on (the one that turns the loop).
        caller: std::thread::ThreadId,
    }

    /// Runs `change` on a thread of its own that has the event-loop pump installed, inside
    /// responsive() (the Device Library window's change on the Qt thread). Each turn of the
    /// loop reads the list (`devices()`, which takes the Library's lock: a list refresh or a
    /// plan timer) and lets a waiting pack write go on. Bounded: a change that hangs (a turn
    /// waiting for the lock its own thread holds) fails the test after 20 s.
    fn pumped<T: Send + 'static>(
        lib: Arc<Library>,
        release: Arc<crate::sync::Event>,
        change: impl FnOnce(&Library) -> T + Send + 'static,
    ) -> Pumped<T> {
        use crate::library_profiles::{responsive_enter, responsive_exit, set_pump, PUMP_TESTS};
        let _turn = lock(&PUMP_TESTS);
        let (tx, rx) = std::sync::mpsc::channel();
        crate::threads::start(
            "Pump test change",
            move || {
                let turns = Arc::new(AtomicU32::new(0));
                let (refresh, counted) = (Arc::clone(&lib), Arc::clone(&turns));
                set_pump(Some(Arc::new(move || {
                    let _ = refresh.devices();
                    counted.fetch_add(1, Ordering::SeqCst);
                    release.set();
                    true
                })));
                responsive_enter();
                let out = change(&lib);
                responsive_exit();
                set_pump(None);
                let _ = tx.send(Pumped {
                    out,
                    turns: turns.load(Ordering::SeqCst),
                    caller: std::thread::current().id(),
                });
            },
            None,
        )
        .expect("the change's thread starts");
        rx.recv_timeout(Duration::from_secs(20))
            .expect("the change hung: a turn of the event loop waited for the Library's lock")
    }

    /// A Library over `dir` whose pack writes are [`SlowPacks`].
    fn slow_library(
        dir: &Dir,
    ) -> (
        Arc<Library>,
        Arc<crate::sync::Event>,
        Arc<Mutex<Vec<std::thread::ThreadId>>>,
    ) {
        let release = Arc::new(crate::sync::Event::new());
        let packs_on = Arc::new(Mutex::new(Vec::new()));
        let lib = Library::new(
            Box::new(SlowPacks {
                inner: DiskFs::new(dir.0.clone()),
                release: Arc::clone(&release),
                packs_on: Arc::clone(&packs_on),
            }),
            Box::new(FakeEnv(Arc::new(Mutex::new(EnvState::default())))),
            Arc::new(VirtualClock::new(
                UNIX_EPOCH + Duration::from_secs(START),
                Duration::ZERO,
            )) as Arc<dyn Clock>,
        )
        .with_offset(UtcOffset::UTC);
        (Arc::new(lib), release, packs_on)
    }

    // LIB-BG-PACKS (F-PACKBG, 2026-12-13; 10 section 6): Save to Device Library and Import
    // Device write the new `.gmap` and read it back on a program thread while the calling
    // thread turns its event loop, and a turn that reads the list does not wait for the
    // change. The old code wrote inline while it held the Library's lock: the loop never
    // turned (turns 0) and every pack write ran on the calling thread.
    #[test]
    fn a_pack_save_and_import_write_off_the_calling_thread_while_the_loop_turns() {
        let dir = Dir::new();
        let (lib, release, packs_on) = slow_library(&dir);

        let saved = pumped(Arc::clone(&lib), Arc::clone(&release), |lib| {
            lib.keep_setups(
                NAME,
                GUID,
                &[draft("Mine", "user", true, "")],
                false,
                "Saved",
            )
        });
        assert!(saved.out.ok, "{}", saved.out.error);
        assert_eq!(saved.out.setups.len(), 1);
        assert!(
            saved.turns >= 1,
            "the event loop didn't turn while the pack was written"
        );
        {
            let on = lock(&packs_on);
            assert_eq!(on.len(), 1, "one pack written");
            assert!(
                on.iter().all(|t| *t != saved.caller),
                "the pack was written on the calling thread"
            );
        }
        lock(&packs_on).clear();
        release.clear();

        let imported = pumped(Arc::clone(&lib), Arc::clone(&release), |lib| {
            lib.import_pack("shared.gmap", "shared", GMAP, &ImportTexts::default())
        });
        assert!(imported.out.ok, "{}", imported.out.error);
        assert_eq!(imported.out.setups.len(), 1);
        assert!(
            imported.turns >= 1,
            "the event loop didn't turn while the pack was written"
        );
        let on = lock(&packs_on).clone();
        assert_eq!(on.len(), 1, "one pack written");
        assert!(
            on.iter().all(|t| *t != imported.caller),
            "the pack was written on the calling thread"
        );
        // Both are in the list, read back.
        let setups: usize = lib.devices().iter().map(|d| d.setups.len()).sum();
        assert_eq!(setups, 2);
    }

    // LIB-BG-PACKS (F-PACKBG; 10 S36, section 6): Move...'s copy of the Library folder runs on a
    // program thread while the calling thread turns its event loop (each turn reading the
    // list), and the folder is switched. The old code copied inline: the loop never turned.
    #[test]
    fn move_copies_the_library_off_the_calling_thread_while_the_loop_turns() {
        let dir = Dir::new();
        let (lib, release, _) = slow_library(&dir);
        release.set();
        // Enough packs that the copy outlasts the first look at it.
        for n in 0..40 {
            let kept = [draft(&format!("Set {n}"), "user", true, "")];
            let out = lib.keep_setups(NAME, GUID, &kept, false, "Saved");
            assert!(out.ok, "{}", out.error);
        }
        let root = LibraryRoot::new(dir.0.clone());
        let target = dir.0.with_file_name(format!(
            "{}-moved",
            dir.0.file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&target);
        let (to, shared_root) = (target.clone(), root.clone());
        let moved = pumped(Arc::clone(&lib), release, move |lib| {
            lib.move_to(&shared_root, &to, &|_: &Path| Ok(()))
        });
        assert!(moved.out.is_ok(), "{:?}", moved.out);
        assert!(
            moved.turns >= 1,
            "the event loop didn't turn while the Library was copied"
        );
        assert_eq!(root.get(), target);
        assert!(target.join(LIST_NAME).is_file());
        let _ = std::fs::remove_dir_all(&target);
    }

    // ---- keys and names (fingerprint recipes) ----

    #[test]
    fn keys_follow_the_fingerprint_recipes() {
        // test_golden_stores.py "FINGERPRINTS": the golden list's key is the
        // recipe's key for its device.
        let list = LibraryFile::read(GOLDEN_LIST).unwrap();
        let rec = &list.devices()[0];
        assert_eq!(
            st(rec, "key"),
            library_device_key(&st(rec, "name"), &st(rec, "guid"))
        );
        assert_eq!(st(rec, "key"), "dev-6d30b8b5");
        // A device the list doesn't hold gets that key from record().
        let f = fx();
        let mut doc = empty_doc();
        let at = f.lib.record(&mut doc, "  Some   Stick ", "");
        assert_eq!(
            st(&devices_of(&doc)[at], "key"),
            library_device_key("Some Stick", "")
        );
        let at = f.lib.record(&mut doc, NAME, GUID);
        assert_eq!(
            st(&devices_of(&doc)[at], "key"),
            library_device_key(NAME, GUID)
        );
        // Asked again, by name or by id, the same record.
        assert_eq!(f.lib.record(&mut doc, "stick  a", ""), at);
        assert_eq!(f.lib.record(&mut doc, "other", GUID), at);
        assert_eq!(devices_of(&doc).len(), 2);
    }

    #[test]
    fn a_taken_key_gets_a_new_dev_key() {
        let f = fx();
        let mut doc = empty_doc();
        let key = library_device_key("Stick A", "");
        devices_mut(&mut doc).push(json!({"key": key, "name": "Elsewhere", "guid": ""}));
        let at = f.lib.record(&mut doc, "Stick A", "");
        assert_ne!(st(&devices_of(&doc)[at], "key"), key);
        assert!(st(&devices_of(&doc)[at], "key").starts_with("dev-"));
    }

    #[test]
    fn file_names_are_cut_to_80_characters() {
        // test_store_folders.py::test_folder_name_is_cut_to_80_characters
        let long = "x".repeat(200);
        assert_eq!(file_name(&long).chars().count(), 80);
        assert_eq!(file_name("A<B>:C"), "A B C");
        assert_eq!(file_name("  . "), "device");
        assert_eq!(file_name(&format!("{} .", "y".repeat(79))), "y".repeat(79));
    }

    #[test]
    fn short_id_tells_twins_apart() {
        assert_eq!(short_id(TWIN_2), "EEEEEEEE");
        assert_eq!(short_id("{ab-12}"), "AB12");
    }

    // ---- the list on disk ----

    #[test]
    fn the_golden_list_reads_into_rows_newest_first() {
        // test_device_library_LS_store.py::test_set_up_connected_and_deleted_devices_are_listed
        let f = fx();
        f.write_list(GOLDEN_LIST);
        let rows = f.lib.devices();
        let row = rows.iter().find(|r| !r.built_in).unwrap();
        assert_eq!(row.key, "dev-6d30b8b5");
        assert_eq!(row.state, "not_connected");
        assert_eq!(row.seen, "2026-12-11T10:30:00");
        // Both were made in the same second: the later one first.
        let keys: Vec<&str> = row.setups.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["set-00000002", "set-00000001"]);
        let auto = &row.setups[0];
        assert_eq!(auto.origin, "autosave");
        assert_eq!(auto.covers.as_ref().unwrap().len(), 5);
        assert_eq!(auto.module_file, "module.json");
        assert_eq!(row.setups[1].holds, ["setup", "device_map", "calibration"]);
        assert!(row.setups[1].covers.is_none());
        assert!(row.setups[1].pack.ends_with("2026-12-11 103000.gmap"));
        // Reading and writing the list again keeps its meaning.
        let doc = f.lib.load().ok().unwrap();
        let again = LibraryFile::read(&LibraryFile { doc }.write()).unwrap();
        assert_eq!(
            crate::stores::same_json(
                &serde_json::from_str(GOLDEN_LIST).unwrap(),
                &Value::Object(again.doc)
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_damaged_list_is_never_written_over() {
        // test_device_library_LS_store.py::test_a_damaged_library_list_is_never_written_over
        let f = fx();
        f.module(NAME, GUID);
        f.write_list("{ broken");
        let out = autosave(&f, "before Copy");
        assert!(!out.ok);
        assert!(out.error.contains("can't be read"), "{}", out.error);
        assert_eq!(
            f.lib.fs.read(LIST_NAME).unwrap().unwrap(),
            b"{ broken".to_vec()
        );
        assert_eq!(f.gmaps(), 0);
        assert!(!f.lib.rename("x", "Name").ok);
    }

    #[test]
    fn rows_that_cant_be_read_are_left_out_and_kept() {
        // S57: an unreadable library.json row is left out, kept in the file.
        let f = fx();
        f.write_list(
            r#"{"format":1,"devices":[
                {"key":"dev-ok","name":"Fine","guid":"","kind":"setup","setups":[
                    {"key":"set-1","file":"x/a.gmap"},
                    {"key":"","file":"x/b.gmap"},
                    {"key":"set-3","holds":"nope"}]},
                {"key":"","name":"No key"},
                {"key":"dev-bad","name":["list"]},
                "not an object"]}"#,
        );
        let rows = f.lib.devices();
        let rows: Vec<&DeviceRow> = rows.iter().filter(|r| !r.built_in).collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].setups.len(), 1);
        assert_eq!(rows[0].setups[0].key, "set-1");
        assert_eq!(f.lib.read()["devices"].as_array().unwrap().len(), 4);
    }

    // ---- states (test_library_plugged_in.py, test_device_library_DD_delete.py) ----

    #[test]
    fn twin_sticks_one_unplugged_only_the_plugged_one_is_connected() {
        let f = fx();
        f.plug("Twin Stick", TWIN_1);
        f.add_records(vec![json!({
            "key": "dev-twin2", "name": "Twin Stick", "ownName": "Twin Stick",
            "guid": TWIN_2, "kind": "setup", "seen": "", "setups": []})]);
        let rows = f.lib.devices();
        let by = |g: &str| {
            rows.iter()
                .find(|r| stored_guid_key(&r.guid) == stored_guid_key(g))
                .unwrap()
                .clone()
        };
        assert_eq!(by(TWIN_1).state, "connected");
        assert_eq!(by(TWIN_1).seen, "now");
        let gone = by(TWIN_2);
        assert_eq!(gone.state, "not_connected");
        // Remove is refused only for the plugged-in twin.
        let refused = f.lib.remove_device(&by(TWIN_1).key);
        assert!(
            !refused.ok && refused.error.contains("plugged in"),
            "{}",
            refused.error
        );
        assert!(!f.lib.removal_plan(&gone.key).removal.unwrap().connected);
        assert!(f.lib.remove_device(&gone.key).ok);
        assert!(f
            .lib
            .devices()
            .iter()
            .all(|r| stored_guid_key(&r.guid) != stored_guid_key(TWIN_2)));
        // A twin with another id: the short id tells them apart in names.
        f.add_records(vec![
            json!({"key": "dev-twin3", "name": "Twin Stick", "guid": TWIN_2, "kind": "setup"}),
        ]);
        assert_eq!(f.lib.shown("Twin Stick", TWIN_1), "Twin Stick [EEEEEEEE]");
        assert_eq!(f.lib.shown("Stick A", ""), "Stick A");
    }

    #[test]
    fn a_name_with_double_spaces_is_connected_by_its_id() {
        let f = fx();
        f.module("Saitek  X52  Pro", GUID);
        f.plug("Saitek  X52  Pro", GUID);
        let row = f.first();
        assert_eq!(row.state, "connected");
        assert_eq!(row.module, "Saitek  X52  Pro");
        assert!(f.lib.removal_plan(&row.key).removal.unwrap().connected);
        // Unplugged: Not connected, same name.
        f.unplug_all();
        assert_eq!(f.first().state, "not_connected");
    }

    #[test]
    fn a_pack_device_not_on_this_pc_stays_not_connected() {
        let f = fx();
        f.plug("Twin Stick", TWIN_1);
        f.add_records(vec![
            json!({"key": "dev-pack", "name": "Twin Stick", "ownName": "Twin Stick",
                   "guid": "", "kind": "pack", "seen": "", "setups": []}),
            json!({"key": "dev-foreign", "name": "Twin Stick", "ownName": "Twin Stick",
                   "guid": "{FFFFFFFF-0000-0000-0000-000000000000}", "kind": "pack",
                   "seen": "", "setups": []}),
        ]);
        let rows = f.lib.devices();
        let state = |k: &str| rows.iter().find(|r| r.key == k).unwrap().state.clone();
        assert_eq!(state("dev-pack"), "not_connected");
        assert_eq!(state("dev-foreign"), "not_connected");
        let plugged = rows
            .iter()
            .find(|r| stored_guid_key(&r.guid) == stored_guid_key(TWIN_1))
            .unwrap();
        assert_eq!(plugged.state, "connected");
        assert!(plugged.key != "dev-pack" && plugged.key != "dev-foreign");
        assert!(!f.lib.removal_plan("dev-pack").removal.unwrap().connected);
    }

    /// A device file of "Stick A" made on another PC, where the stick has the id `guid`.
    fn device_file(guid: &str) -> Vec<u8> {
        crate::stores::PackMembers {
            members: vec![
                (
                    "gmap.json".to_owned(),
                    json!({"format": "gremlin-device", "version": 1, "device": NAME,
                           "deviceName": NAME, "id": guid, "parts": ["folder"]})
                    .to_string()
                    .into_bytes(),
                ),
                (
                    "module.json".to_owned(),
                    json!({"device": NAME}).to_string().into_bytes(),
                ),
            ],
        }
        .write()
        .unwrap()
    }

    /// S70. Old code: the record kept no id, so two people's files fell together, and the
    /// user's own stick of that name took the record over once it was set up.
    #[test]
    fn device_files_of_two_people_and_the_users_own_stick_stay_apart() {
        let f = fx();
        let mut records = Vec::new();
        for (file, id) in [
            ("no id.gmap", "name:stick_a"),
            ("sam.gmap", TWIN_1),
            ("kim.gmap", TWIN_2),
        ] {
            let out = import(&f, file, &device_file(id));
            assert!(out.ok, "{}", out.error);
            records.push(out.device);
        }
        f.module(NAME, GUID);
        f.plug(NAME, GUID);
        let rows = f.lib.devices();
        let ids: Vec<(String, usize)> = rows
            .iter()
            .filter(|r| r.name == NAME)
            .map(|r| (stored_guid_key(&r.guid), r.setups.len()))
            .collect();
        assert_eq!(ids.len(), 4, "{ids:?}");
        for guid in [TWIN_1, TWIN_2] {
            assert!(ids.contains(&(stored_guid_key(guid), 1)), "{ids:?}");
        }
        assert!(ids.contains(&(stored_guid_key(GUID), 0)), "{ids:?}");
        assert_eq!(f.row(&records[0]).state, "not_connected");
        // Saving the own stick's setup makes its own record.
        let saved = save(&f, "Mine");
        assert_eq!(
            stored_guid_key(&f.row(&saved.device).guid),
            stored_guid_key(GUID)
        );
        // A file of a stick that is here goes under it.
        let out = import(&f, "mine.gmap", &device_file(GUID));
        assert_eq!(out.device, saved.device);
    }

    /// S70. Once the stick itself is here, its id finds the record.
    #[test]
    fn a_device_files_device_becomes_connected_by_its_id() {
        let f = fx();
        let out = import(&f, "sam.gmap", &device_file(TWIN_1));
        assert_eq!(f.row(&out.device).state, "not_connected");
        f.plug("Stick A (Sam)", TWIN_1);
        let row = f.row(&out.device);
        assert_eq!((row.state.as_str(), row.setups.len()), ("connected", 1));
    }

    #[test]
    fn a_deleted_stick_shows_as_deleted() {
        let f = fx();
        f.module(NAME, GUID);
        let out = f.lib.keep_setups(
            NAME,
            GUID,
            &[draft("stick deleted", "autosave", false, "stick deleted")],
            true,
            "Autosave: stick deleted",
        );
        assert!(out.ok, "{}", out.error);
        // Its module file goes: the list says Deleted.
        lock(&f.env).set_up.clear();
        let row = f.first();
        assert_eq!(row.state, "deleted");
        assert_eq!(row.setups.len(), 1);
        assert_eq!(row.setups[0].reason, "stick deleted");
    }

    #[test]
    fn internal_inputs_are_always_listed_after_the_devices() {
        let f = fx();
        {
            let mut s = lock(&f.env);
            s.internal = vec![InternalInput {
                guid: "kbd-guid".into(),
                name: "Keyboard".into(),
                kind: "keyboard".into(),
            }];
            s.built_in = vec!["{KBD-GUID}".into()];
        }
        f.plug("Stick A", GUID);
        let rows = f.lib.devices();
        assert_eq!(rows.len(), 2);
        assert!(!rows[0].built_in && rows[1].built_in);
        assert_eq!(rows[1].state, "builtin");
        assert_eq!(rows[1].name, "Keyboard");
        assert_eq!(rows[1].guid, "{KBD-GUID}");
        // Listing is display only: nothing was written.
        assert!(f.lib.fs.read(LIST_NAME).unwrap().is_none());
        // Never offered Remove from Library.
        let out = f.lib.remove_device(&rows[1].key);
        assert!(
            !out.ok && out.error.contains("internal input"),
            "{}",
            out.error
        );
        assert_eq!(
            built_in_refusal("", "X"),
            "This is an internal input, so X isn't available for it."
        );
    }

    // ---- keeping configurations and autosaves ----

    #[test]
    fn keeping_writes_the_pack_and_lists_it() {
        let f = fx();
        f.module(NAME, GUID);
        let out = save(&f, "My setup");
        assert!(out.ok, "{}", out.error);
        assert_eq!(out.keys, ["set-00000001"]);
        assert_eq!(out.titles, ["Saved"]);
        let row = f.first();
        assert_eq!(out.device, row.key);
        assert_eq!(row.key, library_device_key(NAME, GUID));
        let setup = &row.setups[0];
        assert_eq!(setup.name, "My setup");
        assert!(setup.own);
        assert_eq!(setup.history[0]["text"], "Saved");
        assert_eq!(setup.created, "2026-12-11T10:30:00");
        // "<device folder>/<name> <time>.gmap", written whole and readable.
        let rel = "Stick A/My setup 2026-12-11 103000.gmap";
        assert_eq!(f.lib.fs.read(rel).unwrap().unwrap(), GMAP);
        assert!(out.paths[0].ends_with("My setup 2026-12-11 103000.gmap"));
        // Saved in the same second again: numbered, never overwritten.
        assert!(save(&f, "My setup").ok);
        assert!(f.lib.fs.exists("Stick A/My setup 2026-12-11 103000 2.gmap"));
    }

    #[test]
    fn an_autosave_file_is_named_autosave_and_keeps_its_covers() {
        let f = fx();
        f.module(NAME, GUID);
        let out = autosave(&f, &"a very long reason ".repeat(20));
        assert!(out.ok, "{}", out.error);
        assert!(out.paths[0].ends_with("Autosave 2026-12-11 103000.gmap"));
        let setup = &f.first().setups[0];
        assert_eq!(setup.origin, "autosave");
        assert!(!setup.own);
        assert_eq!(setup.reason, setup.name);
        assert_eq!(setup.covers.as_ref().unwrap(), &["setup", "bindings"]);
        assert_eq!(setup.module_file, "module.json");
    }

    #[test]
    fn the_limit_keeps_the_newest_autosaves_and_never_the_users_own() {
        // test_device_library_LS_store.py::test_the_limit_keeps_the_newest_autosaves_and_never_the_users_own
        let f = fx();
        f.module(NAME, GUID);
        let own = save(&f, "Mine").keys[0].clone();
        let mut keys = Vec::new();
        for n in 0..12 {
            f.clock.step(Duration::from_secs(1));
            let out = autosave(&f, &format!("Autosave: {n}"));
            assert!(out.ok, "{}", out.error);
            keys.push(out.keys[0].clone());
        }
        let setups = f.first().setups;
        let autos: Vec<&str> = setups
            .iter()
            .filter(|s| s.origin == "autosave")
            .map(|s| s.key.as_str())
            .collect();
        let want: Vec<&str> = keys.iter().rev().take(10).map(String::as_str).collect();
        assert_eq!(autos, want);
        assert!(setups.iter().any(|s| s.key == own));
        // The removed autosaves' packs are gone from the folder too.
        assert_eq!(f.gmaps(), 11);
    }

    #[test]
    fn lowering_the_limit_removes_the_dropped_autosaves_files() {
        let f = fx();
        f.module(NAME, GUID);
        assert!(f.lib.set_settings(Some(3), None).ok);
        for n in 0..3 {
            autosave(&f, &format!("a{n}"));
            f.clock.step(Duration::from_secs(1));
        }
        let before = f.gmaps();
        assert!(f.lib.set_settings(Some(1), None).ok);
        assert_eq!(
            f.first()
                .setups
                .iter()
                .filter(|s| s.origin == "autosave")
                .count(),
            1
        );
        assert_eq!(f.gmaps(), before - 2);
    }

    #[test]
    fn the_last_changes_autosaves_survive_the_limit() {
        let f = fx();
        f.module(NAME, GUID);
        assert!(f.lib.set_settings(Some(1), None).ok);
        let first = autosave(&f, "one").keys[0].clone();
        f.lib
            .set_last_change("copy", std::slice::from_ref(&first), "Copy x", None, false);
        f.clock.step(Duration::from_secs(1));
        let second = autosave(&f, "two").keys[0].clone();
        f.clock.step(Duration::from_secs(1));
        let third = autosave(&f, "three").keys[0].clone();
        let keys: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
        assert_eq!(keys, [third, first]);
        assert!(!keys.contains(&second));
    }

    #[test]
    fn a_change_that_failed_leaves_the_list_the_files_and_the_history_as_they_were() {
        // 03 S63: a failed Delete File. The autosave it took also changed the record (seen,
        // ownName) and pruned the older autosave; all of it goes back, with no History line.
        let f = fx();
        f.module(NAME, GUID);
        assert!(f.lib.set_settings(Some(1), None).ok);
        let old = autosave(&f, "a0").keys[0].clone();
        f.clock.step(Duration::from_secs(60));
        let rec = Arc::new(Entries::default());
        f.lib
            .fs
            .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
        let (list, packs) = (list_text(&f), f.gmaps());
        let answer = f.lib.changing_together(|| {
            let made = autosave(&f, "a1");
            assert!(made.ok);
            assert!(
                !setup_keys(&f).contains(&old),
                "the older autosave was pruned"
            );
            "The module file couldn't be deleted.".to_owned()
        });
        assert_eq!(answer, "The module file couldn't be deleted.");
        assert_eq!(list_text(&f), list);
        assert_eq!(f.gmaps(), packs);
        assert_eq!(setup_keys(&f), std::slice::from_ref(&old));
        assert!(lock(&rec.0).is_empty(), "no History line");
        // A change that went keeps its one line.
        f.lib.changing_together(|| {
            autosave(&f, "a2");
            String::new()
        });
        assert_eq!(lock(&rec.0).len(), 1);
        assert!(!setup_keys(&f).contains(&old));
    }

    #[test]
    fn a_renamed_or_described_autosave_becomes_own_and_stays() {
        // test_device_library_LS_store.py::test_a_renamed_or_described_autosave_becomes_own_and_stays
        let f = fx();
        f.module(NAME, GUID);
        assert!(f.lib.set_settings(Some(2), None).ok);
        let first = autosave(&f, "before Swap").keys[0].clone();
        f.clock.step(Duration::from_secs(1));
        let second = autosave(&f, "before Swap").keys[0].clone();
        let renamed = f.lib.rename(&first, "Good bindings");
        assert!(renamed.ok, "{}", renamed.error);
        assert!(renamed.titles[0].starts_with("Renamed configuration "));
        assert!(f.lib.describe(&second, "Before the trip").ok);
        for n in 0..3 {
            f.clock.step(Duration::from_secs(1));
            autosave(&f, &format!("before Change {n}"));
        }
        let setups = f.first().setups;
        let by = |k: &str| setups.iter().find(|s| s.key == k).unwrap();
        assert!(by(&first).own);
        assert_eq!(by(&first).name, "Good bindings");
        assert_eq!(by(&second).description, "Before the trip");
        assert_eq!(setups.iter().filter(|s| !s.own).count(), 2);
        let history: Vec<String> = by(&second).history.iter().map(|h| st(h, "text")).collect();
        assert!(history.contains(&"Description edited".to_owned()));
        // Saved by its button: one step; a user's own one is refused.
        let third = setups.iter().find(|s| !s.own).unwrap().key.clone();
        assert!(f.lib.keep(&third, "", "").ok);
        assert!(
            f.first()
                .setups
                .iter()
                .find(|s| s.key == third)
                .unwrap()
                .own
        );
        let own_row = f.lib.keep(&save(&f, "Plain").keys[0], "", "");
        assert!(!own_row.ok && own_row.error.contains("Only an autosave"));
        assert!(!f.lib.keep("set-nope", "", "").ok);
    }

    #[test]
    fn a_failed_write_refuses_the_autosave() {
        // test_a_failed_write_refuses_the_autosave
        let f = fx();
        f.module(NAME, GUID);
        f.fail.store(true, Ordering::SeqCst);
        let out = autosave(&f, "stick deleted");
        assert!(!out.ok);
        assert!(out.error.contains("couldn't be written"), "{}", out.error);
        assert!(f.lib.devices().iter().all(|r| r.setups.is_empty()));
        assert_eq!(f.gmaps(), 0);
    }

    #[test]
    fn a_pack_that_cant_be_read_back_refuses_the_autosave() {
        // test_a_pack_that_cant_be_read_back_refuses_the_autosave
        let f = fx();
        f.module(NAME, GUID);
        f.garble.store(true, Ordering::SeqCst);
        let out = autosave(&f, "before Copy");
        assert!(!out.ok);
        assert!(out.error.contains("couldn't be read back"), "{}", out.error);
        assert!(f.first().setups.is_empty());
        assert_eq!(f.gmaps(), 0);
        // The second of two profiles failing leaves none of the first.
        f.garble.store(false, Ordering::SeqCst);
        let good = draft("a", "user", true, "");
        let mut bad = draft("b", "user", true, "");
        bad.pack = b"not a zip".to_vec();
        let out = f.lib.keep_setups(NAME, GUID, &[good, bad], false, "Saved");
        assert!(!out.ok);
        assert_eq!(f.gmaps(), 0);
    }

    #[test]
    fn an_unknown_trigger_is_refused_and_the_plan_follows_the_trigger() {
        // test_an_unknown_trigger_is_refused, S16, S20a
        assert!(Library::autosave_plan("nonsense", "x").is_err());
        let plan = Library::autosave_plan("module_file", "  ").unwrap();
        assert_eq!(plan.parts.as_deref(), Some(&["setup".to_owned()][..]));
        assert_eq!(plan.reason, "Autosave");
        assert!(!plan.with_profiles && plan.mark_deleted);
        let plan = Library::autosave_plan("copy", "Autosave:  before   Copy").unwrap();
        assert!(plan.parts.is_none() && plan.with_profiles && !plan.mark_deleted);
        assert_eq!(plan.reason, "Autosave: before Copy");
    }

    // ---- names (S7) ----

    #[test]
    fn renaming_a_set_up_device_renames_its_home_card() {
        // test_renaming_a_set_up_device_renames_its_home_card
        let f = fx();
        f.module(NAME, GUID);
        let key = f.first().key;
        assert!(f.lib.rename(&key, "Left Stick").ok);
        assert_eq!(
            lock(&f.env).aliases.get(&stored_guid_key(GUID)).unwrap(),
            "Left Stick"
        );
        assert_eq!(f.row(&key).name, "Left Stick");
        assert!(f.lib.describe(&key, "  The old one ").ok);
        assert_eq!(f.row(&key).description, "The old one");
        // A refused alias changes nothing.
        lock(&f.env).alias_refusal = "A file is open elsewhere.".into();
        let out = f.lib.rename(&key, "Other");
        assert_eq!(
            (out.ok, out.error.as_str()),
            (false, "A file is open elsewhere.")
        );
        assert_eq!(f.row(&key).name, "Left Stick");
    }

    #[test]
    fn renaming_a_set_up_device_titles_history_with_the_old_name() {
        // Full check 2026-12-14 (3a): the alias was saved first, so the title read
        // "Renamed Ace Stick to Ace Stick".
        let f = fx();
        f.module("Test Stick", GUID);
        let key = f.first().key;
        let out = f.lib.rename(&key, "Ace Stick");
        assert!(out.ok, "{}", out.error);
        assert_eq!(
            out.titles,
            ["Renamed Test Stick to Ace Stick in the Device Library"]
        );
    }

    #[test]
    fn a_record_made_by_a_rename_holds_the_id_in_the_one_stored_form() {
        // Full check 2026-12-14 (5a): the list held "7E57...01" and
        // "7E570002-0002-...". One form: upper case, no braces, no dashes.
        let f = fx();
        f.module(NAME, "7E570002-0002-7E57-7E57-000000000002");
        let key = f.first().key;
        assert!(f.lib.rename(&key, "Ace Stick").ok);
        let doc = f.lib.read();
        let guids: Vec<String> = devices_of(&doc).iter().map(|r| st(r, "guid")).collect();
        assert_eq!(guids, ["7E57000200027E577E57000000000002"]);
        assert_eq!(f.row(&key).guid, "7E57000200027E577E57000000000002");
    }

    #[test]
    fn an_empty_name_is_refused() {
        // test_an_empty_name_is_refused
        let f = fx();
        f.module(NAME, GUID);
        let out = f.lib.rename(&f.first().key, "  ");
        assert_eq!((out.ok, out.error.as_str()), (false, "Type a name."));
    }

    #[test]
    fn renaming_a_device_with_no_card_changes_its_record() {
        let f = fx();
        f.write_list(GOLDEN_LIST);
        let key = f.first().key;
        let out = f.lib.rename(&key, "  Big   Stick ");
        assert!(out.ok, "{}", out.error);
        assert_eq!(f.row(&key).name, "Big Stick");
        assert_eq!(
            out.titles,
            ["Renamed Stick Größe 日本 to Big Stick in the Device Library"]
        );
        let gone = f.lib.rename("dev-nope", "X");
        assert!(!gone.ok);
        assert_eq!(gone.error, "That's no longer in the Device Library.");
    }

    #[test]
    fn renaming_a_library_only_device_saves_the_users_name() {
        // Spec 10 S7/S67, gap RENAME-LIBRARY-ONLY. The golden list's device is only in
        // the Library: not connected, no module file. Old code called set_alias only
        // for a connected device or one with a module, so no alias was saved and Home,
        // Search and Health kept the old name.
        let f = fx();
        f.write_list(GOLDEN_LIST);
        let key = f.first().key;
        let guid = f.first().guid;
        assert!(!guid.is_empty());
        assert!(lock(&f.env).aliases.is_empty());
        assert!(f.lib.rename(&key, "Big Stick").ok);
        assert_eq!(
            lock(&f.env).aliases.get(&stored_guid_key(&guid)).unwrap(),
            "Big Stick"
        );
        // A refused alias changes nothing, here too.
        lock(&f.env).alias_refusal = "A file is open elsewhere.".into();
        let out = f.lib.rename(&key, "Other");
        assert_eq!(
            (out.ok, out.error.as_str()),
            (false, "A file is open elsewhere.")
        );
        assert_eq!(f.row(&key).name, "Big Stick");
    }

    /// Each History entry the Library writes, as History holds it.
    #[derive(Default)]
    struct Entries(Mutex<Vec<Map<String, Value>>>);

    impl LibraryRecorder for Entries {
        fn keep_file(&self, _content: &[u8], _file_name: &str) -> String {
            String::new()
        }
        fn record(&self, title: &str, _subject: Value, before: Value, after: Value) {
            let mut e = Map::new();
            e.insert("title".into(), json!(title));
            e.insert("before".into(), before);
            e.insert("after".into(), after);
            lock(&self.0).push(e);
        }
        fn restore_title(&self, entry: &Map<String, Value>, which: &str) -> String {
            format!("{which}: {}", entry["title"].as_str().unwrap_or(""))
        }
    }

    #[test]
    fn undo_of_a_rename_puts_the_old_name_back_and_redo_renames_again() {
        // Spec 10 S67a (D-UNDO-RENAME). Old code: the rename's History entry held only the
        // list, so its Restore ("before", as Edit > Undo runs it) took the record back and
        // left the user's name (and with it the folder and device.json) on the new name.
        let f = fx();
        let rec = Arc::new(Entries::default());
        f.lib
            .fs
            .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
        f.write_list(GOLDEN_LIST);
        let key = f.first().key;
        let guid = f.first().guid;
        let old = f.first().name;
        assert!(!guid.is_empty());
        let alias = || lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
        assert!(f.lib.rename(&key, "Epsilon Stick").ok);
        let entry = lock(&rec.0).last().cloned().unwrap();
        assert_eq!(alias().as_deref(), Some("Epsilon Stick"));
        lock(&f.env).alias_calls.clear();
        let kept = KeptMap(HashMap::new());
        let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
        assert!(ok, "{text}");
        // The old name first (the folder and device.json follow it through the one
        // rename owner), then the user's name removed: there was none.
        assert_eq!(
            lock(&f.env).alias_calls,
            [(guid.clone(), old.clone()), (guid.clone(), String::new())]
        );
        assert_eq!(alias(), None);
        assert_eq!(f.row(&key).name, old);
        // The undo's own entry carries the name too.
        let undone = lock(&rec.0).last().cloned().unwrap();
        assert_eq!(undone["after"]["name"]["name"], json!(old));
        // Redo renames again.
        let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
        assert!(ok, "{text}");
        assert_eq!(alias().as_deref(), Some("Epsilon Stick"));
        assert_eq!(f.row(&key).name, "Epsilon Stick");
        // A refused folder rename puts nothing back, in the rename's own words.
        lock(&f.env).alias_refusal = "The folder X could not be renamed to Y.".into();
        let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
        assert_eq!(
            (ok, text.as_str()),
            (false, "The folder X could not be renamed to Y.")
        );
        assert_eq!(f.row(&key).name, "Epsilon Stick");
    }

    #[test]
    fn undo_of_a_rename_gives_back_the_users_old_name() {
        // Spec 10 S67a: a device that had a user's name gets it back.
        let f = fx();
        let rec = Arc::new(Entries::default());
        f.lib
            .fs
            .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
        f.write_list(GOLDEN_LIST);
        let key = f.first().key;
        let guid = f.first().guid;
        assert!(f.lib.rename(&key, "Big Stick").ok);
        assert!(f.lib.rename(&key, "Epsilon Stick").ok);
        let entry = lock(&rec.0).last().cloned().unwrap();
        let (ok, text) = f
            .lib
            .restore_history(&entry, "before", &KeptMap(HashMap::new()));
        assert!(ok, "{text}");
        let alias = lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
        assert_eq!(alias.as_deref(), Some("Big Stick"));
        assert_eq!(f.row(&key).name, "Big Stick");
    }

    #[test]
    fn reset_name_takes_the_users_name_off_a_plugged_in_device() {
        // Spec 10 S68 (D-NEW-RESET-NAME). Old code: no `reset_name`; the only way back
        // was typing the original name, which kept the user's name saved.
        let f = fx();
        f.plug("Ace Stick", GUID);
        let key = f.first().key;
        assert!(f.lib.rename(&key, "Big Stick").ok);
        assert_eq!(f.row(&key).name, "Big Stick");
        let out = f.lib.reset_name(&key);
        assert!(out.ok, "{}", out.error);
        // The user's name is gone, the device and its Library record read its own name,
        // and History gets a line in the rename's style.
        assert!(lock(&f.env).aliases.is_empty());
        assert_eq!(f.row(&key).name, "Ace Stick");
        let doc = f.lib.read();
        assert_eq!(st(&devices_of(&doc)[0], "name"), "Ace Stick");
        assert_eq!(
            out.titles,
            ["Reset the name of Big Stick to Ace Stick in the Device Library"]
        );
        // The same path as a rename: the empty name went through `set_alias`.
        assert_eq!(
            lock(&f.env).alias_calls.last().cloned(),
            Some((stored_guid_key(GUID), String::new()))
        );
    }

    #[test]
    fn reset_name_refused_by_the_folder_changes_nothing() {
        // Spec 10 S68 with S67 step 2 (03 S131). Old code: no `reset_name`.
        let f = fx();
        f.plug("Ace Stick", GUID);
        let key = f.first().key;
        assert!(f.lib.rename(&key, "Big Stick").ok);
        lock(&f.env).alias_refusal = "The folder X could not be renamed to Y.".into();
        let out = f.lib.reset_name(&key);
        assert_eq!(
            (out.ok, out.error.as_str()),
            (false, "The folder X could not be renamed to Y.")
        );
        assert_eq!(
            lock(&f.env).aliases.get(&stored_guid_key(GUID)).unwrap(),
            "Big Stick"
        );
        assert_eq!(f.row(&key).name, "Big Stick");
        assert!(f.row(&key).renamed);
    }

    #[test]
    fn reset_name_of_a_device_with_no_name_of_the_users_is_refused() {
        // Spec 10 S68: the menu shows it only for a renamed device; the owner agrees.
        let f = fx();
        f.plug("Ace Stick", GUID);
        let key = f.first().key;
        let out = f.lib.reset_name(&key);
        assert!(!out.ok);
        assert_eq!(f.row(&key).name, "Ace Stick");
    }

    #[test]
    fn reset_name_of_an_unplugged_device_takes_the_next_name_the_rule_finds() {
        // Spec 10 S68. The golden list's device is only in the Library: its own name
        // is the record's. Old code: no `reset_name`.
        let f = fx();
        f.write_list(GOLDEN_LIST);
        let key = f.first().key;
        let own = f.first().name;
        assert!(f.lib.rename(&key, "Big Stick").ok);
        assert_eq!(f.row(&key).name, "Big Stick");
        let out = f.lib.reset_name(&key);
        assert!(out.ok, "{}", out.error);
        assert!(lock(&f.env).aliases.is_empty());
        assert_eq!(f.row(&key).name, own);
        // Its folder has only the user's name left, so it takes its own name first.
        let calls: Vec<String> = lock(&f.env)
            .alias_calls
            .iter()
            .map(|(_, name)| name.clone())
            .collect();
        assert_eq!(calls, ["Big Stick", own.as_str(), ""]);
    }

    #[test]
    fn undo_of_a_reset_gives_the_users_name_back() {
        // Spec 10 S68 with S67a: Undo works as a rename's does. Old code: no entry.
        let f = fx();
        let rec = Arc::new(Entries::default());
        f.lib
            .fs
            .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
        f.write_list(GOLDEN_LIST);
        let key = f.first().key;
        let guid = f.first().guid;
        let own = f.first().name;
        assert!(f.lib.rename(&key, "Big Stick").ok);
        assert!(f.lib.reset_name(&key).ok);
        let entry = lock(&rec.0).last().cloned().unwrap();
        let alias = || lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
        assert_eq!(alias(), None);
        let kept = KeptMap(HashMap::new());
        let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
        assert!(ok, "{text}");
        assert_eq!(alias().as_deref(), Some("Big Stick"));
        assert_eq!(f.row(&key).name, "Big Stick");
        // Redo resets again.
        let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
        assert!(ok, "{text}");
        assert_eq!(alias(), None);
        assert_eq!(f.row(&key).name, own);
    }

    #[test]
    fn the_row_says_renamed_only_for_a_device_with_the_users_name() {
        // Spec 10 S68: the menu entry's flag comes from the one owner of aliases.
        // Old code: `DeviceRow` had no such flag.
        let f = fx();
        f.plug("Ace Stick", GUID);
        let key = f.first().key;
        assert!(!f.row(&key).renamed);
        assert_eq!(
            crate::library_json::device_json(&f.row(&key))["renamed"],
            json!(false)
        );
        assert!(f.lib.rename(&key, "Big Stick").ok);
        assert!(f.row(&key).renamed);
        assert_eq!(
            crate::library_json::device_json(&f.row(&key))["renamed"],
            json!(true)
        );
        assert!(f.lib.reset_name(&key).ok);
        assert!(!f.row(&key).renamed);
    }

    #[test]
    fn own_name_finds_the_module_files_name_by_id() {
        let f = fx();
        assert_eq!(f.lib.own_name("  Home   Name ", ""), "Home Name");
        assert_eq!(f.lib.own_name("Alias", GUID), "Alias");
        f.write_list(GOLDEN_LIST);
        let golden = "{6C3D1E20-1111-2222-3333-444455556666}";
        assert_eq!(f.lib.own_name("Alias", golden), "Stick Größe 日本");
        f.plug("Plugged Name", GUID);
        assert_eq!(f.lib.own_name("Alias", GUID), "Plugged Name");
        f.module("Module Name", GUID);
        assert_eq!(f.lib.own_name("Alias", GUID), "Module Name");
    }

    // ---- delete and remove (S15, S52) ----

    #[test]
    fn delete_keeps_a_set_up_device_and_removes_its_setups() {
        // test_delete_keeps_a_set_up_device_and_removes_its_setups
        let f = fx();
        f.module(NAME, GUID);
        save(&f, "One");
        let key = f.first().key;
        let out = f.lib.delete(&key);
        assert!(out.ok && !out.notes.is_empty(), "{}", out.error);
        assert!(f.lib.device(&key).is_some());
        assert!(f.row(&key).setups.is_empty());
        assert_eq!(f.gmaps(), 0);
        // Its folder, left empty, is dropped too.
        assert!(f.lib.fs.dirs().is_empty());
    }

    #[test]
    fn delete_removes_a_deleted_device_and_a_single_setup() {
        // test_delete_removes_a_deleted_device_and_a_single_setup
        let f = fx();
        f.module(NAME, GUID);
        let mk = |n: &str| {
            f.lib.keep_setups(
                NAME,
                GUID,
                &[draft(n, "autosave", false, "stick deleted")],
                true,
                "t",
            )
        };
        let one = mk("x");
        f.clock.step(Duration::from_secs(1));
        let two = mk("y");
        lock(&f.env).set_up.clear();
        let out = f.lib.delete(&one.keys[0]);
        assert!(out.ok);
        assert_eq!(out.titles, ["Deleted configuration x"]);
        let setups: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
        assert_eq!(setups, two.keys);
        // A deleted device goes with its record and its folder.
        let key = f.first().key;
        let out = f.lib.delete(&key);
        assert!(out.ok);
        assert!(out.titles[0].starts_with("Removed "), "{:?}", out.titles);
        assert!(f.lib.devices().iter().all(|r| r.built_in));
        assert!(f.lib.fs.dirs().is_empty());
    }

    #[test]
    fn a_connected_device_is_refused_and_delete_saved_setups_works_for_it() {
        let f = fx();
        f.module(NAME, GUID);
        f.plug(NAME, GUID);
        save(&f, "One");
        save(&f, "Two");
        let key = f.first().key;
        let refused = f.lib.delete(&key);
        assert!(!refused.ok && refused.error.contains("plugged in"));
        let out = f.lib.delete_saved_setups(&key);
        assert!(out.ok, "{}", out.error);
        assert_eq!(out.titles, ["Deleted the configurations of Stick A"]);
        assert!(f.row(&key).setups.is_empty());
        assert_eq!(f.row(&key).state, "connected");
        // Not plugged in and not set up: Remove from Library is the way.
        let f = fx();
        f.write_list(GOLDEN_LIST);
        let out = f.lib.delete_saved_setups(&f.first().key);
        assert!(
            !out.ok && out.error.contains("Remove from Library"),
            "{}",
            out.error
        );
    }

    #[test]
    fn remove_device_waits_for_delete_device_and_removes_the_folder() {
        // test_library_device_folders.py::test_remove_from_library_waits_for_delete_device
        let f = fx();
        f.module(NAME, GUID);
        save(&f, "One");
        let key = f.first().key;
        let out = f.lib.remove_device(&key);
        assert!(!out.ok && out.module_file);
        assert!(out.error.contains("Delete Device removes it first"));
        // The module file is gone (Delete Device ran); its folder can't be removed.
        lock(&f.env).set_up.clear();
        lock(&f.env).folder_refusal = "Stick A's folder could not be removed (in use).".into();
        let out = f.lib.remove_device(&key);
        assert!(
            !out.ok && out.error.contains("could not be removed"),
            "{}",
            out.error
        );
        assert_eq!(f.row(&key).setups.len(), 1);
        lock(&f.env).folder_refusal.clear();
        let out = f.lib.remove_device(&key);
        assert!(out.ok, "{}", out.error);
        assert_eq!(lock(&f.env).removed_folders, ["Stick A"]);
        assert!(f.lib.devices().iter().all(|r| r.built_in));
        assert_eq!(f.gmaps(), 0);
    }

    #[test]
    fn delete_many_takes_setups_first_and_names_the_refused() {
        let f = fx();
        f.module(NAME, GUID);
        f.plug(NAME, GUID);
        let a = save(&f, "A").keys[0].clone();
        f.add_records(vec![
            json!({"key": "dev-gone", "name": "Gone", "guid": "", "kind": "deleted", "setups": []}),
        ]);
        let device = f
            .lib
            .devices()
            .into_iter()
            .find(|r| r.state == "connected")
            .unwrap()
            .key;
        let out = f
            .lib
            .delete_many(&[device.clone(), "dev-gone".into(), a.clone(), a.clone()]);
        assert!(out.ok);
        assert_eq!(out.removed, [a, "dev-gone".to_owned()]);
        assert_eq!(out.refused.len(), 1);
        assert_eq!(out.refused[0].0, device);
        assert_eq!(out.warnings.len(), 1);
        let none = f.lib.delete_many(&[device]);
        assert!(!none.ok && none.error.contains("plugged in"));
        assert_eq!(f.lib.delete_many(&[]).error, "Nothing was chosen.");
    }

    // ---- search, tidy, size, settings, seen, last change ----

    #[test]
    fn search_matches_names_contents_profiles_modes_vjoy_and_reasons() {
        // test_device_library_LS_store.py::test_search_matches_names_contents_profiles_modes_vjoy_and_reasons
        let f = fx();
        f.module(NAME, GUID);
        let mut saved = draft("Flight", "user", true, "");
        saved.holds = vec!["setup".into(), "bindings".into(), "calibration".into()];
        saved.profiles =
            vec![json!({"name": "Default", "path": "p.xml", "modes": ["Combat"], "actions": 3})];
        saved.vjoys = serde_json::from_str(r#"{"2": 5}"#).unwrap();
        let saved = f.lib.keep_setups(NAME, GUID, &[saved], false, "Saved");
        f.clock.step(Duration::from_secs(1));
        let auto = f.lib.keep_setups(
            NAME,
            GUID,
            &[draft(
                "Autosave: before Swap with Bob",
                "autosave",
                false,
                "Autosave: before Swap with Bob",
            )],
            false,
            "t",
        );
        let device = f.first().key;
        let (s, a) = (saved.keys[0].clone(), auto.keys[0].clone());
        assert_eq!(f.lib.search("stick a"), std::slice::from_ref(&device));
        assert_eq!(f.lib.search("flight"), [device.clone(), s.clone()]);
        assert_eq!(f.lib.search("vjoy 2"), [device.clone(), s.clone()]);
        assert_eq!(f.lib.search("default"), [device.clone(), s.clone()]);
        assert_eq!(f.lib.search("combat"), [device.clone(), s.clone()]);
        // The autosave is newest, so it lists first.
        assert_eq!(
            f.lib.search("calibration"),
            [device.clone(), a.clone(), s.clone()]
        );
        assert_eq!(f.lib.search("swap with bob"), [device.clone(), a.clone()]);
        // Tags (01 S141): exactly what they say, all of them; the device may hold one and
        // its setup another.
        assert_eq!(f.lib.search("Combat\u{1}"), [device.clone(), s.clone()]);
        assert!(f.lib.search("Comba\u{1}").is_empty());
        assert_eq!(
            f.lib.search("Stick A\u{1}Combat\u{1}"),
            [device.clone(), s.clone()]
        );
        assert_eq!(f.lib.search("Stick A\u{1}swap"), [device, a]);
        assert!(f.lib.search("Combat\u{1}swap").is_empty());
        assert!(f.lib.search("nothing like it").is_empty());
        assert!(f.lib.search("   ").is_empty());
    }

    #[test]
    fn tidy_lists_old_autosaves_and_empty_deleted_devices() {
        // test_device_library_LS_store.py::test_tidy_lists_old_autosaves_and_empty_deleted_devices
        let f = fx();
        f.module(NAME, GUID);
        let old = autosave(&f, "before Copy");
        let own = save(&f, "Mine");
        // Six months later.
        f.clock.step(Duration::from_secs(183 * 86_400));
        let new = autosave(&f, "before Copy");
        let preview = f.lib.tidy_preview(3);
        assert_eq!(preview.len(), 1);
        assert_eq!(preview[0].0, old.keys[0]);
        assert_eq!(preview[0].1, "Stick A › before Copy (2026-12-11)");
        assert_eq!(preview[0].2, u64::try_from(GMAP.len()).unwrap());
        assert!(f.lib.tidy_preview(12).is_empty());
        // The user's own setup is never tidied.
        let out = f.lib.tidy(&[old.keys[0].clone(), own.keys[0].clone()]);
        assert!(!out.warnings.is_empty());
        let keys: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
        assert_eq!(keys, [new.keys[0].clone(), own.keys[0].clone()]);
        // A deleted device with no configurations is listed too.
        lock(&f.env).set_up.clear();
        f.lib.delete(&new.keys[0]);
        f.lib.delete(&own.keys[0]);
        let mut doc = f.lib.read();
        devices_mut(&mut doc)[0]["kind"] = json!("deleted");
        f.lib.save(&doc).ok().unwrap();
        let preview = f.lib.tidy_preview(3);
        assert_eq!(preview.len(), 1);
        assert_eq!(preview[0].0, f.first().key);
        let out = f.lib.tidy(&[preview[0].0.clone()]);
        assert_eq!(out.notes, ["1"]);
        assert!(f.lib.devices().iter().all(|r| r.built_in));
    }

    #[test]
    fn size_counts_only_the_librarys_own_files() {
        // test_size_counts_the_library_folder
        let f = fx();
        assert_eq!(f.lib.size_bytes(), 0);
        f.module(NAME, GUID);
        save(&f, "One");
        // Something else in the folder is not counted (Move… into Documents).
        f.lib
            .fs
            .write("Other things/notes.txt", b"hello hello")
            .unwrap();
        let own: u64 =
            f.lib.fs.size(LIST_NAME) + f.lib.fs.size("Stick A/One 2026-12-11 103000.gmap");
        assert!(own > u64::try_from(GMAP.len()).unwrap());
        assert_eq!(f.lib.size_bytes(), own);
    }

    #[test]
    fn settings_default_and_change() {
        // test_settings_default_and_change
        let f = fx();
        let s = f.lib.settings();
        assert_eq!(s.keep, 10);
        assert_eq!(
            s.default_parts,
            ["setup", "device_map", "appearance", "bindings"]
        );
        let parts = vec![
            "bindings".to_owned(),
            "calibration".to_owned(),
            "nonsense".to_owned(),
        ];
        assert!(f.lib.set_settings(Some(4), Some(&parts)).ok);
        let s = f.lib.settings();
        assert_eq!(s.keep, 4);
        assert_eq!(s.default_parts, ["calibration", "bindings"]);
        assert!(f.lib.set_settings(Some(0), None).ok);
        assert_eq!(f.lib.settings().keep, 1);
        // A stored text number or a bad value reads as Python's int() does.
        f.write_list(r#"{"settings": {"keep": "7"}, "devices": []}"#);
        assert_eq!(f.lib.settings().keep, 7);
        f.write_list(r#"{"settings": {"keep": "x", "default_parts": "no"}, "devices": []}"#);
        assert_eq!(f.lib.settings().keep, DEFAULT_KEEP);
        assert_eq!(f.lib.settings().default_parts.len(), 4);
    }

    #[test]
    fn last_change_survives_a_reload() {
        // test_last_change_survives_a_reload
        let f = fx();
        assert!(f.lib.last_change().is_none());
        let keys = vec!["set-1".to_owned(), "set-2".to_owned()];
        f.lib.set_last_change(
            "swap",
            &keys,
            "Swap Stick A and Stick B",
            Some(json!({"a": [1, 2]})),
            false,
        );
        let doc: Value =
            serde_json::from_slice(&f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap();
        assert_eq!(doc["lastChange"]["autosaves"], json!(["set-1", "set-2"]));
        let change = f.lib.last_change().unwrap();
        assert_eq!(change["op"], "swap");
        assert_eq!(change["label"], "Swap Stick A and Stick B");
        assert_eq!(change["at"], "2026-12-11T10:30:00");
        assert_eq!(change["undone"], false);
        assert_eq!(change["detail"], json!({"a": [1, 2]}));
    }

    #[test]
    fn profile_renames_keep_the_newest_fifty_and_can_be_read_from_a_time() {
        // 10 S41: Undo follows a profile saved under another path.
        let f = fx();
        f.lib.note_profile_renamed("a", "a", "");
        assert!(
            f.lib.profile_renames_since("").is_empty(),
            "same path: no record"
        );
        for n in 0..MAX_PROFILE_RENAMES + 5 {
            f.lib
                .note_profile_renamed(&format!("a{n}"), &format!("a{}", n + 1), "");
        }
        let all = f.lib.profile_renames_since("");
        assert_eq!(all.len(), MAX_PROFILE_RENAMES);
        assert_eq!(all[0].from, "a5", "the oldest were dropped");
        f.clock.step(Duration::from_secs(60));
        f.lib.note_profile_renamed("x", "y", "");
        assert_eq!(
            f.lib.profile_renames_since("2026-12-11T10:30:30"),
            vec![ProfileRename {
                from: "x".to_owned(),
                to: "y".to_owned(),
                model: String::new(),
            }]
        );
        let doc: Value =
            serde_json::from_slice(&f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap();
        assert_eq!(
            doc["profileRenames"].as_array().unwrap().len(),
            MAX_PROFILE_RENAMES
        );
        assert_eq!(
            doc["profileRenames"][MAX_PROFILE_RENAMES - 1]["at"],
            "2026-12-11T10:31:00"
        );
    }

    #[test]
    fn note_seen_keeps_when_without_adding_a_device() {
        let f = fx();
        f.lib.note_seen(&[
            "{aaaa-bbbb}".to_owned(),
            "AAAABBBB".to_owned(),
            String::new(),
        ]);
        let doc = f.lib.read();
        assert_eq!(doc["seen"], json!({"AAAABBBB": "2026-12-11T10:30:00"}));
        assert!(devices_of(&doc).is_empty());
        f.clock.step(Duration::from_secs(60));
        // A stick unplugged now: a record with that id shows when it was seen.
        f.add_records(vec![
            json!({"key": "dev-1", "name": "S", "guid": "{AAAABBBB}",
            "kind": "setup", "seen": "2020-01-01T00:00:00"}),
        ]);
        assert_eq!(f.row("dev-1").seen, "2026-12-11T10:30:00");
    }

    // ---- several configurations of one device (S72-S82) ----

    fn active(setup: &str, profile: &str, bindings: &str) -> Active {
        Active {
            setup: setup.to_owned(),
            profile: profile.to_owned(),
            module: "m1".to_owned(),
            bindings: bindings.to_owned(),
            model: String::new(),
        }
    }

    /// A device file of "Stick A" with a name, a note, Made by and the date it was saved.
    fn named_file(guid: &str) -> Vec<u8> {
        let mut pack = PackMembers::read(&device_file(guid)).unwrap();
        let mut head: Value = serde_json::from_slice(pack.get("gmap.json").unwrap()).unwrap();
        head["device"] = json!("Sam's stick");
        head["name"] = json!("  Combat   flight ");
        head["note"] = json!(" For the F-16.\n");
        head["madeBy"] = json!("Sam  W");
        head["savedAt"] = json!("2026-12-02T08:00:00");
        head["exportedAt"] = json!("2026-12-05T09:00:00");
        pack.members[0].1 = head.to_string().into_bytes();
        pack.write().unwrap()
    }

    /// S73. Old code refused "" and had no limit.
    #[test]
    fn a_configuration_can_go_without_a_name_and_a_long_one_is_cut() {
        let f = fx();
        f.module(NAME, GUID);
        let mut unnamed = draft("", "user", true, "");
        unnamed.description = " Two lines\nof text ".to_owned();
        unnamed.made_by = "Alex".to_owned();
        unnamed.made = "2026-12-05T08:00:00".to_owned();
        let out = f.lib.keep_setups(NAME, GUID, &[unnamed], false, "Saved");
        assert!(out.ok, "{}", out.error);
        assert!(out.paths[0].ends_with("Configuration 2026-12-11 103000.gmap"));
        let key = out.keys[0].clone();
        let row = f.first().setups[0].clone();
        assert_eq!((row.name.as_str(), row.made_by.as_str()), ("", "Alex"));
        assert_eq!(row.description, "Two lines\nof text");
        assert_eq!(row.created, "2026-12-11T10:30:00");
        assert_eq!(setup_title(&row), "2026-12-05");
        assert_eq!(f.lib.search("2026-12-05").last(), Some(&key));
        assert_eq!(f.lib.search("alex").last(), Some(&key));

        let out = f.lib.rename(&key, &"y".repeat(60));
        assert!(out.titles[0].starts_with("Renamed configuration 2026-12-05 to y"));
        assert_eq!(f.first().setups[0].name, "y".repeat(NAME_LIMIT));
        let out = f.lib.rename(&key, "  ");
        assert!(out.ok, "{}", out.error);
        assert!(out.titles[0].starts_with("Removed the name of configuration yyy"));
        assert_eq!(setup_title(&f.first().setups[0]), "2026-12-05");
        // A device always has a name.
        assert_eq!(f.lib.rename(&f.first().key, " ").error, "Type a name.");
    }

    /// S75. Old code took no name or description.
    #[test]
    fn an_autosaved_configuration_is_kept_under_the_name_and_description_typed() {
        let f = fx();
        f.module(NAME, GUID);
        let key = autosave(&f, "Autosave: before Swap").keys[0].clone();
        let out = f.lib.keep(&key, "Combat", "Works well");
        assert!(out.ok, "{}", out.error);
        let row = f.first().setups[0].clone();
        assert!(row.own);
        assert_eq!(row.name, "Combat");
        assert_eq!(row.description, "Works well");
        assert_eq!(st(row.history.last().unwrap(), "text"), "Kept as your own");
    }

    /// S81, S82. Old code had no active configuration: the limit, Tidy and Delete took it.
    #[test]
    fn the_active_configuration_is_marked_kept_by_the_limit_and_cleared_by_its_delete() {
        let f = fx();
        f.module(NAME, GUID);
        assert!(f.lib.set_settings(Some(1), None).ok);
        let first = autosave(&f, "one").keys[0].clone();
        let device = f.first().key;
        assert_eq!(f.first().active, None);
        let mark = active(&first, "C:/p/a.xml", "b1");
        assert!(f.lib.set_active(&device, Some(&mark)).ok);
        assert_eq!(f.first().active, Some(mark.clone()));
        // Nothing to change: nothing is written.
        f.fail_list.store(true, Ordering::SeqCst);
        assert!(f.lib.set_active(&device, Some(&mark)).ok);
        f.fail_list.store(false, Ordering::SeqCst);
        assert!(
            !f.lib
                .set_active(&device, Some(&active("set-nope", "", "")))
                .ok
        );
        assert!(f.lib.set_active("dev-nope", None).ok);

        f.clock.step(Duration::from_secs(183 * 86_400));
        autosave(&f, "two");
        f.clock.step(Duration::from_secs(1));
        let third = autosave(&f, "three").keys[0].clone();
        assert_eq!(setup_keys(&f), [third.clone(), first.clone()]);
        assert!(f.lib.tidy_preview(3).is_empty());
        assert!(!f.lib.tidy(std::slice::from_ref(&first)).warnings.is_empty());

        // Another one's delete leaves it; its own clears it; so does deleting them all.
        assert!(f.lib.delete(&third).ok);
        assert_eq!(f.first().active, Some(mark));
        assert!(f.lib.delete(&first).ok);
        assert!(!list_text(&f).contains("\"active\""));
        let again = save(&f, "Mine").keys[0].clone();
        assert!(f.lib.set_active(&device, Some(&active(&again, "", ""))).ok);
        assert!(f.lib.delete_saved_setups(&device).ok);
        assert!(!list_text(&f).contains("\"active\""));
    }

    /// S82. Old code left the stick's configuration active after its setup was deleted. The mark
    /// goes in the same action, so History brings it back.
    #[test]
    fn deleting_a_sticks_setup_clears_the_active_one_and_history_brings_it_back() {
        let f = fx();
        f.module(NAME, GUID);
        let key = save(&f, "Mine").keys[0].clone();
        let mark = active(&key, "C:/p/a.xml", "b1");
        assert!(f.lib.set_active(&f.first().key, Some(&mark)).ok);
        let before = list_text(&f);
        let gone = draft("Autosave: stick deleted", "autosave", false, "");
        assert!(f.lib.keep_setups(NAME, GUID, &[gone], true, "Deleted").ok);
        assert_eq!(f.first().active, None);
        let mut entry = Map::new();
        entry.insert("before".into(), json!({"text": before, "files": []}));
        entry.insert("after".into(), json!({"text": list_text(&f), "files": []}));
        let kept = KeptMap(HashMap::new());
        assert!(f.lib.restore_history(&entry, "before", &kept).0);
        assert_eq!(f.first().active, Some(mark));
    }

    /// S82. Old code kept no profile of an active configuration, so it was not followed.
    #[test]
    fn the_active_configurations_profile_follows_a_save_under_another_name() {
        let f = fx();
        f.module(NAME, GUID);
        let key = save(&f, "Mine").keys[0].clone();
        let device = f.first().key;
        let profile = |f: &Fx| f.first().active.unwrap().profile;
        // A first save: the profile was never saved.
        assert!(f.lib.set_active(&device, Some(&active(&key, ".", "b1"))).ok);
        assert!(
            f.lib
                .note_profile_renamed("C:/p/other.xml", "C:/p/no.xml", "")
                .ok
        );
        assert_eq!(profile(&f), ".");
        assert!(f.lib.note_profile_renamed("", "C:/p/One.xml", "").ok);
        assert_eq!(profile(&f), "C:/p/One.xml");
        assert!(
            f.lib
                .note_profile_renamed("c:/P/one.xml", "C:/p/Two.xml", "")
                .ok
        );
        assert_eq!(profile(&f), "C:/p/Two.xml");
        // No bindings: it has no profile.
        assert!(f.lib.set_active(&device, Some(&active(&key, "", ""))).ok);
        assert!(f.lib.note_profile_renamed("", "C:/p/Three.xml", "").ok);
        assert_eq!(profile(&f), "");
    }

    /// S82. Old code took any first save for the never-saved profile of the mark: after File >
    /// New, saving the new profile moved the active configuration's bindings onto it.
    #[test]
    fn only_the_never_saved_profile_the_mark_was_taken_in_follows_its_first_save() {
        let f = fx();
        f.module(NAME, GUID);
        let key = save(&f, "Mine").keys[0].clone();
        let device = f.first().key;
        let mark = Active {
            model: "run-1".to_owned(),
            ..active(&key, ".", "b1")
        };
        assert!(f.lib.set_active(&device, Some(&mark)).ok);
        assert_eq!(
            f.first().active.unwrap().model,
            "run-1",
            "kept in library.json"
        );
        assert!(f.lib.note_profile_renamed("", "C:/p/Other.xml", "run-2").ok);
        assert_eq!(f.first().active.unwrap().profile, ".");
        assert!(f.lib.note_profile_renamed("", "C:/p/Mine.xml", "run-1").ok);
        let now = f.first().active.unwrap();
        assert_eq!(
            (now.profile.as_str(), now.model.as_str()),
            ("C:/p/Mine.xml", "")
        );
    }

    /// S81. Old code had no way to change what a configuration holds.
    #[test]
    fn replacing_a_configuration_keeps_its_name_and_place_and_undo_brings_the_old_one_back() {
        let f = fx();
        f.module(NAME, GUID);
        let mut imported = draft("Combat", "pack", true, "");
        imported.description = "For the F-16".to_owned();
        imported.made_by = "Sam".to_owned();
        let key = f
            .lib
            .keep_setups(NAME, GUID, &[imported], false, "Saved")
            .keys[0]
            .clone();
        let before = f.first().setups[0].clone();
        let (text, rel) = (list_text(&f), rel_of(&f, &key));
        f.clock.step(Duration::from_secs(60));

        // A pack that can't be written leaves it as it was.
        let mut edits = draft("ignored", "user", true, "");
        edits.holds = vec!["setup".to_owned(), "bindings".to_owned()];
        edits.profiles = vec![json!({"name": "P", "path": "C:/p.xml", "modes": ["Default"]})];
        f.fail.store(true, Ordering::SeqCst);
        assert!(!f.lib.replace_setup(&key, &edits).ok);
        f.fail.store(false, Ordering::SeqCst);
        assert_eq!(list_text(&f), text);

        let out = f.lib.replace_setup(&key, &edits);
        assert!(out.ok, "{}", out.error);
        assert_eq!(
            out.titles,
            ["Replaced configuration Combat with your edits"]
        );
        let row_of = |key: &str| {
            let rows = f.first().setups;
            rows.into_iter().find(|s| s.key == key).unwrap()
        };
        let row = row_of(&key);
        assert_eq!(out.setups, std::slice::from_ref(&row));
        assert_eq!((&row.key, &row.name), (&before.key, &before.name));
        assert_eq!(row.description, before.description);
        assert_eq!(row.made_by, before.made_by);
        assert_eq!(row.created, before.created);
        assert_eq!(row.made, "2026-12-11T10:31:00");
        assert_eq!(row.holds, ["setup", "bindings"]);
        assert_eq!(row.profiles, edits.profiles);
        assert_eq!(row.origin, "user", "an export hides the user's paths again");
        assert_eq!(
            st(row.history.last().unwrap(), "text"),
            "Replaced with your edits"
        );
        // What it held is an autosaved configuration now, with the same file, and Undo puts
        // all of it back: no row and no file is left over.
        let held = row_of(&out.keys[1]);
        assert_eq!(
            held.name,
            "Autosave: before replacing \u{201c}Combat\u{201d}"
        );
        assert_eq!((&held.origin[..], held.own), ("autosave", false));
        assert!(held.from_file, "its programs still wait for a link");
        assert_eq!((&held.pack, &held.holds), (&before.pack, &before.holds));
        assert_eq!(f.gmaps(), 2);
        let back = f.lib.put_replaced_back(&key, &held.key);
        assert!(back.ok, "{}", back.error);
        let mut row = row_of(&key);
        assert_eq!(row.history.pop().unwrap()["text"], "Put back by Undo");
        row.history.pop();
        assert_eq!(row, before);
        assert_eq!((f.first().setups.len(), f.gmaps()), (1, 1));
        assert!(f.lib.fs.exists(&rel));
        // Once: there is nothing to put back any more.
        assert!(!f.lib.put_replaced_back(&key, &held.key).ok);

        // Tools > History takes a replace back too.
        assert!(f.lib.replace_setup(&key, &edits).ok);
        let mut entry = Map::new();
        entry.insert(
            "before".into(),
            json!({"text": text, "files": [{"file": rel, "exists": true, "keptFile": "k"}]}),
        );
        entry.insert("after".into(), json!({"text": list_text(&f), "files": []}));
        let kept = KeptMap(HashMap::from([("k".to_owned(), GMAP.to_vec())]));
        assert!(f.lib.restore_history(&entry, "before", &kept).0);
        assert_eq!(f.first().setups.len(), 1);
        assert_eq!(row_of(&key).holds, before.holds);
        assert!(f.lib.fs.exists(&rel));
        assert!(!f.lib.replace_setup("set-nope", &edits).ok);
    }

    /// S76. Old code named it by the file, took today as its date and chose the device alone.
    #[test]
    fn a_device_file_is_looked_at_and_imported_onto_the_stick_chosen() {
        let f = fx();
        f.module(NAME, GUID);
        let file = named_file(TWIN_1);
        let look = f.lib.look_at_pack("combat.gmap", "combat", &file).unwrap();
        assert_eq!(look.name, "Combat flight");
        assert_eq!(look.made_by, "Sam W");
        assert_eq!(look.description, "For the F-16.");
        assert_eq!(look.made, "2026-12-02T08:00:00");
        assert_eq!(look.device, "Sam's stick");
        assert_eq!(look.guid, stored_guid_key(TWIN_1));
        let own = f.first().key;
        assert_eq!(look.suggested, own, "the one stick of that model");
        assert!(
            f.lib.fs.read(LIST_NAME).unwrap().is_none(),
            "nothing is kept"
        );

        let mut texts = ImportTexts {
            name: "Mine now".to_owned(),
            made_by: " Alex  B ".to_owned(),
            description: "Edited\n".to_owned(),
            onto: Some((NAME.to_owned(), GUID.to_owned())),
        };
        let out = f.lib.import_pack("combat.gmap", "combat", &file, &texts);
        assert!(out.ok, "{}", out.error);
        assert_eq!(out.device, own);
        let row = &f.row(&own).setups[0];
        assert_eq!(row.name, "Mine now");
        assert_eq!(row.made_by, "Alex B");
        assert_eq!(row.description, "Edited");
        assert_eq!(row.made, "2026-12-02T08:00:00");
        assert_eq!(row.created, "2026-12-11T10:30:00");
        assert_eq!(f.row(&own).active, None);

        // A separate device, also when the file has no id and the user's stick that name; a
        // file of the user's own stick goes under it.
        texts.onto = None;
        for id in [TWIN_1, "name:stick_a"] {
            let out = f.lib.import_pack("x.gmap", "x", &named_file(id), &texts);
            assert_ne!(out.device, own, "{id}");
        }
        let out = f.lib.import_pack("x.gmap", "x", &named_file(GUID), &texts);
        assert_eq!(out.device, own);

        // Two sticks of the model: none is suggested, but for the one with the id.
        f.module(NAME, TWIN_2);
        let look = |id: &str| f.lib.look_at_pack("x.gmap", "x", &named_file(id)).unwrap();
        assert_eq!(look(TWIN_1).suggested, "");
        assert_eq!(look(GUID).suggested, own);
        // No name, no date of its own: the date it was exported, else none.
        let bare = f
            .lib
            .look_at_pack("x.gmap", "x", &device_file(TWIN_1))
            .unwrap();
        assert_eq!((bare.name.as_str(), bare.made.as_str()), ("", ""));
        let exported = json!({"exportedAt": "2026-12-05T09:00:00"});
        assert_eq!(LabelTexts::of(&exported).made, "2026-12-05T09:00:00");
        assert_eq!(LabelTexts::of(&json!({"savedAt": "soon"})).made, "");
    }

    /// The old code removed the folder first: a list that couldn't be saved kept the device,
    /// but its folder was gone.
    #[test]
    fn a_device_keeps_its_folder_when_the_list_cant_be_saved() {
        let f = fx();
        f.module(NAME, GUID);
        save(&f, "One");
        lock(&f.env).set_up.clear();
        f.fail_list.store(true, Ordering::SeqCst);
        let out = f.lib.remove_device(&f.first().key);
        assert!(!out.ok && out.error.contains("couldn't be saved"));
        assert!(lock(&f.env).removed_folders.is_empty());
        assert_eq!(f.gmaps(), 1);
    }

    // ---- restoring one change of the list (_merge) ----

    fn list_with(setups: &[&str]) -> String {
        let setups: Vec<Value> = setups
            .iter()
            .map(|k| json!({"key": k, "file": format!("D/{k}.gmap")}))
            .collect();
        let mut doc = empty_doc();
        doc.insert(
            "devices".into(),
            json!([{"key": "dev-1", "name": "D", "setups": setups}]),
        );
        LibraryFile { doc }.write()
    }

    fn keys_of(text: &str) -> Vec<String> {
        let doc: Value = serde_json::from_str(text).unwrap();
        doc["devices"][0]["setups"]
            .as_array()
            .map(|a| a.iter().map(key_of).collect())
            .unwrap_or_default()
    }

    #[test]
    fn restoring_an_older_delete_brings_back_only_that_setup() {
        // test_library_restore_one_change.py: test1 then test2 deleted;
        // restoring the first delete ("before" = to -> was reversed) brings
        // back test1 only.
        let both = list_with(&["test1", "test2"]);
        let only2 = list_with(&["test2"]);
        let none = list_with(&[]);
        let merged = merged_list(Some(&none), Some(&only2), Some(&both))
            .unwrap()
            .unwrap();
        assert_eq!(keys_of(&merged), ["test1"]);
    }

    #[test]
    fn a_later_save_stays_when_an_older_delete_is_restored() {
        let before = list_with(&["test1"]);
        let after = list_with(&[]);
        let now = list_with(&["test3"]);
        let merged = merged_list(Some(&now), Some(&after), Some(&before))
            .unwrap()
            .unwrap();
        assert_eq!(keys_of(&merged), ["test1", "test3"]);
    }

    #[test]
    fn reapply_deletes_only_that_setup_again() {
        let before = list_with(&["test1", "test2"]);
        let after = list_with(&["test2"]);
        let merged = merged_list(Some(&before), Some(&before), Some(&after))
            .unwrap()
            .unwrap();
        assert_eq!(keys_of(&merged), ["test2"]);
        // A test3 saved since stays.
        let now = list_with(&["test1", "test2", "test3"]);
        let merged = merged_list(Some(&now), Some(&before), Some(&after))
            .unwrap()
            .unwrap();
        assert_eq!(keys_of(&merged), ["test2", "test3"]);
    }

    #[test]
    fn a_removed_device_comes_back_with_only_the_restored_setup() {
        let was = list_with(&["test1", "test2"]);
        let to = list_with(&["test2"]);
        // Later the device went too.
        let mut gone = empty_doc();
        gone.insert("devices".into(), json!([]));
        let now = LibraryFile { doc: gone }.write();
        let merged = merged_list(Some(&now), Some(&to), Some(&was))
            .unwrap()
            .unwrap();
        assert_eq!(keys_of(&merged), ["test1"]);
    }

    #[test]
    fn a_list_the_entry_made_goes_when_nothing_changed_since() {
        let first = list_with(&["a"]);
        assert_eq!(merged_list(Some(&first), Some(&first), None).unwrap(), None);
        assert!(merged_list(Some("{ no"), Some(&first), Some(&first)).is_err());
        assert!(merged_list(Some(&first), Some("[1]"), Some(&first)).is_err());
    }

    // ---- Undo and Redo steps ----

    struct FakeHistory {
        entries: Mutex<Vec<HistoryRef>>,
        restored: Mutex<Vec<(String, String)>>,
        fail_on: Mutex<Option<String>>,
        groups: Mutex<Vec<String>>,
    }

    impl HistoryPort for FakeHistory {
        fn recorded_since(&self, since: f64) -> Vec<HistoryRef> {
            let mut v: Vec<HistoryRef> = lock(&self.entries)
                .iter()
                .filter(|e| e.at >= since)
                .cloned()
                .collect();
            v.reverse();
            v
        }
        fn restore(&self, id: &str, which: &str) -> Result<String, String> {
            if lock(&self.fail_on).as_deref() == Some(id) {
                return Err("It can't be put back.".to_owned());
            }
            lock(&self.restored).push((id.to_owned(), which.to_owned()));
            Ok(String::new())
        }
        fn begin_group(&self, title: &str, which: &str, ids: &[String]) -> String {
            lock(&self.groups).push(format!("begin {title} {which} {}", ids.join(",")));
            "t1".to_owned()
        }
        fn end_group(&self, token: &str) {
            lock(&self.groups).push(format!("end {token}"));
        }
    }

    fn history() -> Arc<FakeHistory> {
        Arc::new(FakeHistory {
            entries: Mutex::new(Vec::new()),
            restored: Mutex::new(Vec::new()),
            fail_on: Mutex::new(None),
            groups: Mutex::new(Vec::new()),
        })
    }

    fn record_entry(h: &FakeHistory, id: &str, kind: &str, title: &str, at: f64) {
        lock(&h.entries).push(HistoryRef {
            id: id.into(),
            kind: kind.into(),
            title: title.into(),
            at,
        });
    }

    #[test]
    fn steps_alone() {
        // test_steps_alone
        let steps = Steps::new(history());
        assert_eq!(steps.undo_text(), "");
        assert!(!steps.undo().ok);
        assert!(!steps.redo().ok);
        assert!(
            !steps.note(0.0, "", None, None),
            "nothing recorded: no step"
        );
    }

    #[test]
    fn several_steps_undo_redo_and_titles() {
        // test_library_undo_redo.py::test_several_steps_undo_redo_and_titles
        let h = history();
        let steps = Steps::new(h.clone());
        record_entry(
            &h,
            "e1",
            "library",
            "Saved Stick A to the Device Library",
            1.0,
        );
        assert!(steps.note(1.0, "", None, None));
        record_entry(&h, "e2", "library", "Deleted configuration X", 2.0);
        record_entry(&h, "e3", "files", "A file", 2.0);
        assert!(steps.note(2.0, "", None, None));
        assert_eq!(steps.undo_text(), "Undo Deleted configuration X");
        assert_eq!(steps.redo_text(), "");
        // Undo: History's Restore of "before", newest entry first.
        assert!(steps.undo().ok);
        assert_eq!(
            *lock(&h.restored),
            [
                ("e3".into(), "before".into()),
                ("e2".into(), "before".into())
            ]
        );
        assert_eq!(steps.redo_text(), "Redo Deleted configuration X");
        assert_eq!(
            steps.undo_text(),
            "Undo Saved Stick A to the Device Library"
        );
        // Redo: "after", oldest first.
        lock(&h.restored).clear();
        assert!(steps.redo().ok);
        assert_eq!(
            *lock(&h.restored),
            [("e2".into(), "after".into()), ("e3".into(), "after".into())]
        );
        assert_eq!(steps.redo_text(), "");
        // Walk back through both, then nothing.
        assert!(steps.undo().ok && steps.undo().ok);
        assert_eq!(steps.undo_text(), "");
        assert!(!steps.undo().ok);
        // A new action clears Redo.
        record_entry(&h, "e4", "library", "Saved again", 4.0);
        assert!(steps.note(4.0, "", None, None));
        assert_eq!(steps.redo_text(), "");
        steps.clear();
        assert_eq!(steps.undo_text(), "");
    }

    /// `library_undo.put_back`: several entries put back are one History entry (a group
    /// begun before the first and ended after the last, also when one fails); one entry
    /// alone is no group.
    #[test]
    fn several_entries_put_back_are_one_history_group() {
        let h = history();
        let steps = Steps::new(h.clone());
        record_entry(&h, "e1", "library", "Deleted A", 1.0);
        record_entry(&h, "e2", "files", "A file", 1.0);
        assert!(steps.note(1.0, "", None, None));
        assert!(steps.undo().ok);
        assert_eq!(*lock(&h.groups), ["begin Deleted A before e2,e1", "end t1"]);
        lock(&h.groups).clear();
        *lock(&h.fail_on) = Some("e1".into());
        assert!(!steps.redo().ok);
        assert_eq!(*lock(&h.groups), ["begin Deleted A after e2,e1", "end t1"]);
        // One entry: no group.
        let one = history();
        let steps = Steps::new(one.clone());
        record_entry(&one, "e9", "library", "Renamed", 2.0);
        assert!(steps.note(2.0, "", None, None));
        assert!(steps.undo().ok);
        assert_eq!(*lock(&one.groups), ["end "].map(str::to_owned));
    }

    #[test]
    fn a_step_with_its_own_undo_and_a_failed_restore_stays_put() {
        let h = history();
        let steps = Steps::new(h.clone());
        let ran = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let (u, r) = (Arc::clone(&ran), Arc::clone(&ran));
        assert!(steps.note(
            0.0,
            "Copy A to B",
            Some(Box::new(move || {
                lock(&u).push("undo");
                LibResult::good()
            })),
            Some(Box::new(move || {
                lock(&r).push("redo");
                LibResult::good()
            })),
        ));
        assert_eq!(steps.undo_text(), "Undo Copy A to B");
        assert!(steps.undo().ok && steps.redo().ok);
        assert_eq!(*lock(&ran), ["undo", "redo"]);
        assert!(lock(&h.restored).is_empty());
        // A restore that fails leaves the step where it was.
        record_entry(&h, "e1", "library", "Deleted", 5.0);
        steps.note(5.0, "", None, None);
        *lock(&h.fail_on) = Some("e1".into());
        let out = steps.undo();
        assert!(!out.ok);
        assert_eq!(out.error, "It can't be put back.");
        assert_eq!(steps.undo_text(), "Undo Deleted");
        // A step with an undo but no entries can't be redone.
        let empty = Steps::new(history());
        empty.note(0.0, "x", Some(Box::new(LibResult::good)), None);
        assert!(empty.undo().ok);
        assert_eq!(empty.redo_text(), "Redo x");
        assert_eq!(empty.redo().error, "That change can't be put back.");
    }

    // ---- restore_history (test_library_restore_one_change.py) ----

    struct KeptMap(HashMap<String, Vec<u8>>);

    impl KeptFiles for KeptMap {
        fn kept_file(&self, name: &str) -> Option<Vec<u8>> {
            self.0.get(name).cloned()
        }
    }

    fn list_text(f: &Fx) -> String {
        String::from_utf8(f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap()
    }

    fn setup_keys(f: &Fx) -> Vec<String> {
        f.first().setups.iter().map(|s| s.key.clone()).collect()
    }

    /// The History entry `_finish` makes for deleting setup `rel`.
    fn delete_entry(before: &str, after: &str, rel: &str, kept: &str) -> Map<String, Value> {
        let mut e = Map::new();
        e.insert(
            "before".into(),
            json!({"text": before, "files": [{"file": rel, "exists": true, "keptFile": kept}]}),
        );
        e.insert(
            "after".into(),
            json!({"text": after, "files": [{"file": rel, "exists": false, "keptFile": ""}]}),
        );
        e
    }

    /// The pack's file name in the list (`setups[].file`), as History notes it.
    fn rel_of(f: &Fx, key: &str) -> String {
        let doc: Value = serde_json::from_str(&list_text(f)).unwrap();
        doc["devices"][0]["setups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| key_of(s) == key)
            .map(|s| s["file"].as_str().unwrap().to_owned())
            .unwrap()
    }

    fn two_setups(f: &Fx) -> (String, String, String, String) {
        let one = save(f, "test1");
        let key1 = one.keys[0].clone();
        let two = save(f, "test2");
        let key2 = two.keys[0].clone();
        let rel1 = rel_of(f, &key1);
        let rel2 = rel_of(f, &key2);
        (key1, key2, rel1, rel2)
    }

    #[test]
    fn files_and_list_restoring_an_older_delete_brings_back_only_that_setup() {
        let f = fx();
        f.module(NAME, GUID);
        let (key1, key2, rel1, rel2) = two_setups(&f);
        let both = list_text(&f);
        assert!(f.lib.delete(&key1).ok);
        let after_first = list_text(&f);
        let entry = delete_entry(&both, &after_first, &rel1, "k1");
        assert!(f.lib.delete(&key2).ok);
        assert!(!f.lib.fs.exists(&rel1) && !f.lib.fs.exists(&rel2));
        let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
        let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
        assert!(ok, "{text}");
        assert_eq!(
            text,
            "Restored the Device Library change; later changes stay."
        );
        assert_eq!(
            setup_keys(&f),
            [key1],
            "test2 stays deleted (a later change)"
        );
        assert_eq!(f.lib.fs.read(&rel1).unwrap().unwrap(), GMAP);
        assert!(!f.lib.fs.exists(&rel2));
        // Done again: only that setup goes again.
        let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
        assert!(
            ok && text.starts_with("Reapplied the Device Library change"),
            "{text}"
        );
        assert!(setup_keys(&f).is_empty());
        assert!(!f.lib.fs.exists(&rel1));
    }

    #[test]
    fn files_and_list_a_later_save_stays_when_an_older_delete_is_restored() {
        let f = fx();
        f.module(NAME, GUID);
        let one = save(&f, "test1");
        let key1 = one.keys[0].clone();
        let rel1 = rel_of(&f, &key1);
        let before = list_text(&f);
        assert!(f.lib.delete(&key1).ok);
        let entry = delete_entry(&before, &list_text(&f), &rel1, "k1");
        let three = save(&f, "test3");
        let key3 = three.keys[0].clone();
        let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
        assert!(f.lib.restore_history(&entry, "before", &kept).0);
        let mut keys = setup_keys(&f);
        keys.sort();
        let mut want = vec![key1, key3];
        want.sort();
        assert_eq!(keys, want);
    }

    #[test]
    fn a_pack_with_no_kept_copy_is_named_and_the_rest_goes_on() {
        let f = fx();
        f.module(NAME, GUID);
        let one = save(&f, "test1");
        let key1 = one.keys[0].clone();
        let rel1 = rel_of(&f, &key1);
        let before = list_text(&f);
        assert!(f.lib.delete(&key1).ok);
        let entry = delete_entry(&before, &list_text(&f), &rel1, "gone");
        let (ok, text) = f
            .lib
            .restore_history(&entry, "before", &KeptMap(HashMap::new()));
        assert!(ok);
        assert_eq!(
            text,
            format!(
                "Restored the Device Library change, without these configurations (no copy was kept): {rel1}."
            )
        );
        // The list is back, the pack file is not.
        assert_eq!(setup_keys(&f), [key1]);
        assert!(!f.lib.fs.exists(&rel1));
    }

    #[test]
    fn nothing_to_put_back_and_paths_outside_the_library_are_left_alone() {
        let f = fx();
        let mut entry = Map::new();
        entry.insert("before".into(), json!({}));
        entry.insert(
            "after".into(),
            json!({"files": [
                {"file": "../escape.gmap", "exists": true, "keptFile": "k"},
                {"file": "library.json", "exists": true, "keptFile": "k"},
                {"file": "", "exists": true, "keptFile": "k"},
            ]}),
        );
        let kept = KeptMap(HashMap::from([("k".to_owned(), b"x".to_vec())]));
        assert_eq!(
            f.lib.restore_history(&entry, "before", &kept),
            (false, "There's nothing to put back.".to_owned())
        );
        let (ok, _) = f.lib.restore_history(&entry, "after", &kept);
        assert!(ok);
        assert!(!f.lib.fs.exists("../escape.gmap"));
        assert!(
            !f.lib.fs.exists(LIST_NAME),
            "library.json is only put back as the list"
        );
    }

    #[test]
    fn a_list_the_entry_made_goes_when_the_entry_is_restored_and_nothing_changed_since() {
        let f = fx();
        f.module(NAME, GUID);
        let one = save(&f, "test1");
        let _ = one;
        let made = list_text(&f);
        let mut entry = Map::new();
        entry.insert("before".into(), json!({"text": null, "files": []}));
        entry.insert("after".into(), json!({"text": made, "files": []}));
        let (ok, _) = f
            .lib
            .restore_history(&entry, "before", &KeptMap(HashMap::new()));
        assert!(ok);
        assert!(!f.lib.fs.exists(LIST_NAME));
    }

    // ---- OS error texts as Python's OSError gives them ----

    #[test]
    fn os_errors_read_as_python_words_them() {
        // str(OSError) from open() / os.unlink on Windows, run in Python (make_os_error_table.py).
        let path = r"C:\x\a.gmap";
        let err = |code| io::Error::from_raw_os_error(code);
        assert_eq!(
            os_error_text(&err(5), path, OsStyle::Errno),
            r"[Errno 13] Permission denied: 'C:\\x\\a.gmap'"
        );
        assert_eq!(
            os_error_text(&err(5), path, OsStyle::WinError),
            r"[WinError 5] Access is denied: 'C:\\x\\a.gmap'"
        );
        assert_eq!(
            os_strerror(&err(2), OsStyle::Errno),
            "No such file or directory"
        );
        assert_eq!(
            os_strerror(&err(2), OsStyle::WinError),
            "The system cannot find the file specified"
        );
        assert_eq!(
            os_strerror(&err(112), OsStyle::Errno),
            "No space left on device"
        );
        assert_eq!(
            os_strerror(&err(32), OsStyle::WinError),
            "The process cannot access the file because it is being used by another process"
        );
        assert_eq!(
            os_strerror(&err(206), OsStyle::Errno),
            "No such file or directory"
        );
        // The class Python's OSError takes for the code (by its errno).
        assert_eq!(os_error_class(&err(2)), "FileNotFoundError");
        assert_eq!(os_error_class(&err(5)), "PermissionError");
        assert_eq!(os_error_class(&err(183)), "FileExistsError");
        assert_eq!(os_error_class(&err(267)), "NotADirectoryError");
        assert_eq!(os_error_class(&err(112)), "OSError");
        // A code with no entry of its own: EINVAL for the errno, "Windows Error 0x..." as
        // Python words a code Windows has no text for (every code: `os_errors` tests).
        assert_eq!(
            os_error_text(&err(9999), path, OsStyle::Errno),
            r"[Errno 22] Invalid argument: 'C:\\x\\a.gmap'"
        );
        assert_eq!(
            os_error_text(&err(9999), path, OsStyle::WinError),
            r"[WinError 9999] Windows Error 0x270f: 'C:\\x\\a.gmap'"
        );
        // `repr` picks double quotes for a path with an apostrophe.
        assert_eq!(
            os_error_text(&err(5), r"C:\O'Brien", OsStyle::WinError),
            r#"[WinError 5] Access is denied: "C:\\O'Brien""#
        );
    }
}
