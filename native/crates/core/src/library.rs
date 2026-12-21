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
mod tests;
