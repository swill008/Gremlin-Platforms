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

use crate::json_value::truthy_opt as truthy;

mod access;
mod deleting;
mod disk;
mod doc;
mod history_search;
mod importing;
mod keeping;
mod limits;
mod merging;
mod move_error;
mod move_to;
mod naming;
mod prefs;
mod record;
mod setups;
mod steps;
mod view;

pub use disk::{DiskFs, LibraryFs, LibraryRoot};
pub(crate) use doc::active_json;
pub use doc::setup_title;
pub use move_error::MoveError;
pub use record::{HistoryRecorder, LibraryRecorder};
pub use steps::{HistoryPort, HistoryRef, Steps};

use doc::{
    active_of, copy_fields, devices_mut, devices_of, drop_active, empty_doc, fail_text,
    find_record, find_setup, inside, limited_name, match_record, newest_first, not_saved, own_dirs,
    parse_iso, put_contents, readable_record, readable_setup, setup_out, setups_mut, setups_of,
    title_of, write_and_read_back, CONTENTS, WHOSE,
};

use merging::*;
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
    /// (`device_class::INTERNAL_INPUTS`, `Can::LibraryBuiltin`).
    fn internal_inputs(&self) -> Vec<InternalInput>;
    /// The kind of a device (`device_class::device_kind`).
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

#[cfg(test)]
mod tests;
