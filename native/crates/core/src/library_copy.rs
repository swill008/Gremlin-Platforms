// SPDX-License-Identifier: GPL-3.0-only

//! Copy to Another Stick, Restore to This Stick, Change vJoy Output and Undo for the
//! Device Library (10 S22-S25, S30-S33, S41, S48; `gremlin/library_copy.py`). No UI.
//!
//! The orchestration is here, line for line; what is not in Rust yet is behind small
//! traits the app implements (and tests fake):
//!
//! - [`ProfilePort`]: the open profile and saved profiles (`library_profiles.Batch`).
//!   [`DiskProfiles`] is the file-only version (saved profiles, no open one).
//! - [`PackPort`]: Device Pack import (`device_pack.apply_zip`, `_plan_wires`,
//!   `pack_item_ids`, `_read_zip`, `_device_limits`), RUST-PACK-IMPORT.
//! - [`BuildPort`]: what builds a stick's `.gmap` (`library.autosave` with `_keep`,
//!   `_build`, `_gmap_parts`, `_contents`, `_with_folder`, `current_pack`).
//! - [`StickPort`]: the device class, the live device list and the module store.
//!
//! `library.module_bytes` / `folder_files` (Undo) are ported here. Change vJoy Output moves
//! what an action names through `pack_refs::rewrite` (10 S30).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value};

use crate::event::InputType;
use crate::fingerprint::stored_guid_key;
use crate::library::{built_in_refusal, DeviceRow, LibResult, Library, SetupRow, PARTS, TRIGGERS};
use crate::pack_refs::{refs_of, rewrite, PackRef, RefMoves};
use crate::profile_model::{
    actions, normalize_uuid, Controls, InputKey, LoadContext, ProfileModel,
};
use crate::profile_xml::{parse_element, Element, Input};
use crate::pyfloat::python_int;
use crate::stores::PackMembers;

/// The pack pieces each part of a saved setup is (10 S11).
fn part_items(part: &str) -> &'static [&'static str] {
    match part {
        "setup" => &["in.checks", "in.names", "in.groups"],
        "device_map" => &["in.layout"],
        "appearance" => &["in.view"],
        "calibration" => &["in.calibration"],
        _ => &[],
    }
}
/// Put back by Undo too (a Copy leaves them unticked, as the pack window does).
const MAP_SETTINGS: [&str; 2] = ["in.mapview", "in.print"];
const LOGICAL_ITEM: &str = "in.logical";
const OSC_ITEM: &str = "in.osc";
/// The device's own uploaded picture (03 S52).
const IMAGE_ITEM: &str = "in.image";
const MODULE_PARTS: [&str; 4] = ["setup", "device_map", "appearance", "calibration"];
/// A part LS marks as a damaged module file kept as is (S20a).
const DAMAGED_SUFFIX: &str = "_damaged";
/// An autosave's whole folder, exactly (`device_library.EXACT_ENTRY`).
pub const EXACT_ENTRY: &str = "exact/";
const PICTURES: &str = "pictures";

// ---- results ---------------------------------------------------------------------

/// How many bindings a mode gets (`plan_copy`'s "modes").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeCount {
    pub name: String,
    pub count: i64,
}

/// A vJoy a stick sends to (`plan_output`'s "rows").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputRow {
    pub vjoy: i64,
    pub inputs: usize,
    pub to: i64,
    pub changes: bool,
    /// "changes" or "stays".
    pub text: String,
}

/// Another stick on a target vJoy (`plan_output`'s "others").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherRow {
    pub guid: String,
    pub name: String,
    pub vjoy: i64,
    pub to: i64,
    pub inputs: usize,
}

/// What each operation answers (Python `_result`, plus the fields the plans add).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpResult {
    pub ok: bool,
    pub error: String,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    pub autosaves: Vec<String>,
    pub changed: Vec<String>,
    pub failed: Vec<String>,
    pub target: String,
    pub source: String,
    pub items: Vec<String>,
    pub modes: Vec<ModeCount>,
    pub profiles: Vec<String>,
    /// A plan from a device's current settings: what it holds.
    pub holds: Option<Vec<String>>,
    pub source_modes: Option<Vec<String>>,
    pub rows: Vec<OutputRow>,
    pub others: Vec<OtherRow>,
    pub moves: BTreeMap<i64, i64>,
    /// A swap's label (library_swap).
    pub label: String,
}

impl OpResult {
    pub fn good() -> OpResult {
        OpResult {
            ok: true,
            ..OpResult::default()
        }
    }

    pub fn fail(error: impl Into<String>) -> OpResult {
        OpResult {
            ok: false,
            error: error.into(),
            ..OpResult::default()
        }
    }

    fn with_autosaves(mut self, keys: &[String]) -> OpResult {
        self.autosaves = keys.to_vec();
        self
    }

    /// `_merge`: another answer's notes, warnings and paths into this one.
    pub fn merge(&mut self, answer: &OpResult) {
        self.notes.extend(answer.notes.iter().cloned());
        self.warnings.extend(answer.warnings.iter().cloned());
        self.changed.extend(answer.changed.iter().cloned());
        self.failed.extend(answer.failed.iter().cloned());
        if !answer.ok {
            self.warnings.push(answer.error.clone());
        }
    }
}

// ---- the ports -------------------------------------------------------------------

/// What one profile's change answers (`library_profiles.Batch`'s change return).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchAnswer {
    /// False: it didn't change (`error` says why).
    pub failed: bool,
    pub error: String,
    pub notes: Vec<String>,
    pub warnings: Vec<String>,
}

impl BatchAnswer {
    pub fn done() -> BatchAnswer {
        BatchAnswer::default()
    }

    pub fn notes(notes: Vec<String>) -> BatchAnswer {
        BatchAnswer {
            notes,
            ..BatchAnswer::default()
        }
    }

    pub fn fail(error: impl Into<String>) -> BatchAnswer {
        BatchAnswer {
            failed: true,
            error: error.into(),
            ..BatchAnswer::default()
        }
    }
}

/// What a Batch answers (`Batch.apply`'s result).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchResult {
    pub ok: bool,
    pub error: String,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    /// Paths that changed.
    pub changed: Vec<String>,
    /// Paths that couldn't change.
    pub failed: Vec<String>,
}

/// The change one Batch applies to each profile: `(profile, is_open)`.
pub type ChangeFn<'a> = dyn FnMut(&mut ProfileModel, bool) -> BatchAnswer + 'a;

/// The open profile and saved profiles (`library_profiles.read_profile`, `Batch`).
pub trait ProfilePort {
    /// Reads a profile (the open one when `path` is it) and gives it to `f`;
    /// `Err` says why it can't be read.
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String>;
    /// `Batch(paths, label).apply(change)`: one Copy, Swap or Change vJoy Output
    /// across profiles (10 S33-S34). A saved profile the change left as it was is in
    /// neither `changed` nor `failed`; `ok` is false only when nothing changed and
    /// something failed.
    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult;
    /// `_exists`: a profile a saved setup came from is still there (the open one, or
    /// a file).
    fn exists(&self, stored: &str) -> bool;
    /// `path` is the open profile (so "" is the open profile while it was never saved).
    /// A port with no open profile says yes: it never renames a path away.
    fn is_the_open_profile(&self, _path: &str) -> bool {
        true
    }
    /// The open profile as a change just left it (10 S41): its path, what its file holds
    /// (the change is only in memory until it is saved) and which loaded profile it is.
    fn open_mark(&self) -> Option<Value> {
        None
    }
    /// The profile `path` got the change made when `mark` was taken: a profile that wasn't
    /// open got it on disk; the open one while it stays open, or once it was saved.
    fn got_change(&self, _path: &str, _mark: &Value) -> bool {
        true
    }
}

/// What a pack holds (`device_pack.pack_item_ids`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackIds {
    pub input: Vec<String>,
    pub modes: Vec<String>,
}

/// A Logical Device input the bindings send to that the profile lacks: (kind, number, uid).
pub type MissingLogical = (String, i64, String);

/// `device_pack._plan_wires`'s answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WirePlan {
    pub left_out: Vec<String>,
    pub modes: Vec<String>,
    pub counts: HashMap<String, i64>,
    /// (kind, number, uid) of Logical Device inputs the bindings send to that the
    /// profile lacks.
    pub missing_logical: Vec<MissingLogical>,
}

/// `device_pack.apply_zip`'s answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplyAnswer {
    pub ok: bool,
    pub error: String,
    pub report: String,
}

/// Device Pack import (RUST-PACK-IMPORT).
pub trait PackPort {
    /// `pack_item_ids`: the item ids and modes of a pack file, or why it can't be read.
    fn item_ids(&self, pack: &str) -> Result<PackIds, String>;
    /// `_read_zip` alone: `Err` is the reason the pack can't be read.
    fn readable(&self, pack: &str) -> Result<(), String>;
    /// `_checked_ids(_read_zip(pack)["doc"])`: the checked buttons, axes and hats.
    fn checked_ids(&self, pack: &str) -> Result<Controls, String>;
    /// An axis as the pack's module file names it (the user's own name first).
    fn axis_name(&self, _pack: &str, number: i64) -> String {
        crate::references::axis_name_in(&Map::new(), number)
    }
    /// `_plan_wires(_read_zip(pack)["wires"], wires, limits)`.
    fn plan_wires(
        &self,
        pack: &str,
        wires: &[String],
        limits: Option<&Controls>,
    ) -> Result<WirePlan, String>;
    /// `_device_limits(guid)`: what the connected stick has (None: not known).
    fn device_limits(&self, guid: &str) -> Option<Controls>;
    /// `apply_zip(pack, own, {"items": items}, profile, record_undo=False, fresh,
    /// target_guid)`.
    fn apply(
        &self,
        pack: &str,
        own: &str,
        items: &[String],
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        target_guid: &str,
    ) -> ApplyAnswer;
}

/// A stick's current settings as a pack in memory (`library.current_pack`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentPack {
    pub data: Vec<u8>,
    pub holds: Vec<String>,
    pub modes: Vec<String>,
}

/// What builds a stick's `.gmap` (`_build`, `_keep`; not in Rust yet, see page 14).
pub trait BuildPort {
    /// `library.autosave(name, guid, trigger, reason, profiles)`.
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> LibResult;
    /// `library.current_pack(key, profile)`; `Err` is the answer's error.
    fn current_pack(
        &self,
        key: &str,
        profile: Option<&ProfileModel>,
    ) -> Result<CurrentPack, String>;
}

/// The device class, the live device list and the module store.
pub trait StickPort {
    /// `_connected`: a stick Copy can go to, plugged in now (03 S90a, S90b).
    fn copy_target_ok(&self, guid: &str) -> bool;
    /// `_copyable`: Copy and Change vJoy Output are for external devices (03 S90b); a
    /// device with no id is left to the "no device id" refusal.
    fn copyable(&self, guid: &str) -> bool;
    /// `library.is_built_in_guid`.
    fn is_built_in_guid(&self, guid: &str) -> bool;
    /// A device's shown name by the one naming rule (02 S151); `held` is the name the profile
    /// holding the binding stored for it ("" when none).
    fn device_name(&self, guid: &str, held: &str) -> String;
    /// `store.match_known_device(name, guid)`: the known device's name (None: none).
    fn match_known_device(&self, name: &str, guid: &str) -> Option<String>;
    /// `_special`: an internal input or a placeholder id (a device id, normalised).
    fn is_special(&self, uid: &str) -> bool;
    /// `output.vjoy_allows`.
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool;
    /// A user script's text (None when it can't be read).
    fn script_text(&self, path: &str) -> Option<String>;
    /// `store.module_file(own, guid).is_file()`.
    fn module_file_exists(&self, own: &str, guid: &str) -> bool;
    /// `store.delete_path` of the module file.
    fn delete_module_file(&self, own: &str, guid: &str) -> io::Result<()>;
    /// `store.replace(module_file_in(ensure_device_dir(own, guid)), bytes, force)`.
    fn write_module_file(&self, own: &str, guid: &str, bytes: &[u8]) -> io::Result<()>;
    /// A picture in the device's folder (`rel` like `pictures/a.png`).
    fn picture_bytes(&self, own: &str, guid: &str, rel: &str) -> Option<Vec<u8>>;
    /// `store.put_picture_at`.
    fn put_picture(&self, own: &str, guid: &str, rel: &str, data: &[u8]) -> io::Result<()>;
}

/// Everything the operations use.
pub struct Copier<'a> {
    pub lib: &'a Library,
    pub profiles: &'a dyn ProfilePort,
    pub packs: &'a dyn PackPort,
    pub build: &'a dyn BuildPort,
    pub sticks: &'a dyn StickPort,
}

// ---- small helpers ---------------------------------------------------------------

/// A folder for the packs of a device's current settings (S22): removed on drop.
pub struct Scratch {
    dir: PathBuf,
    count: usize,
}

impl Scratch {
    pub fn new() -> io::Result<Scratch> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gremlin-library-copy-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir)?;
        Ok(Scratch { dir, count: 0 })
    }

    fn write_current(&mut self, data: &[u8]) -> io::Result<String> {
        self.count += 1;
        let path = self.dir.join(format!("current-{}.gmap", self.count));
        fs::write(&path, data)?;
        Ok(path.to_string_lossy().into_owned())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn damaged(setup: &SetupRow) -> bool {
    setup.holds.iter().any(|p| p.ends_with(DAMAGED_SUFFIX))
}

/// `_uid`: a device id as a normalised UUID (None: not one).
pub fn uid(guid: &str) -> Option<String> {
    let n = normalize_uuid(guid);
    let b = n.as_bytes();
    let ok = b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    ok.then_some(n)
}

/// `_profile_name`: the file's stem, "Untitled" for none.
pub fn profile_name(path: &str) -> String {
    if path.is_empty() || path == "." {
        return "Untitled".to_owned();
    }
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_owned(),
        _ => name.to_owned(),
    }
}

fn same_stick(a: &str, b: &str) -> bool {
    let key = stored_guid_key(a);
    !key.is_empty() && key == stored_guid_key(b)
}

fn push_new(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn dedupe(list: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        push_new(&mut out, item);
    }
    out
}

/// `_module_items`: the pack items for parts. `everything`: the Library's own
/// put-back (Undo); `image`: the device image too (Restore to This Stick); Copy to
/// Another Stick never takes it (10 S62).
pub fn module_items(
    ids: &[String],
    parts: &[String],
    everything: bool,
    image: bool,
) -> Vec<String> {
    let mut wanted: Vec<String> = Vec::new();
    if image || everything {
        wanted.push(IMAGE_ITEM.to_owned());
    }
    for part in parts {
        wanted.extend(part_items(part).iter().map(|s| (*s).to_owned()));
    }
    if parts.iter().any(|p| p == "device_map") {
        wanted.extend(ids.iter().filter(|i| i.starts_with("pic:")).cloned());
        if everything {
            wanted.extend(MAP_SETTINGS.iter().map(|s| (*s).to_owned()));
        }
    }
    if everything {
        wanted.push(LOGICAL_ITEM.to_owned());
        wanted.push(OSC_ITEM.to_owned());
    }
    ids.iter().filter(|i| wanted.contains(i)).cloned().collect()
}

/// `_wire_items`.
pub fn wire_items(
    pack_modes: &[String],
    parts: &[String],
    modes: Option<&[String]>,
) -> Vec<String> {
    if !parts.iter().any(|p| p == "bindings") {
        return Vec::new();
    }
    pack_modes
        .iter()
        .filter(|m| modes.is_none_or(|ms| ms.contains(m)))
        .map(|m| format!("wire:{m}"))
        .collect()
}

fn autosave_keys(answer: &LibResult) -> Vec<String> {
    let mut keys: Vec<String> = answer.setups.iter().map(|s| s.key.clone()).collect();
    if keys.is_empty() {
        keys = answer.keys.clone();
    }
    dedupe(keys)
}

fn is_setup_part(parts: &[String], want: &str) -> bool {
    parts.iter().any(|p| p == want)
}

fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn row_path(row: &Value) -> Option<String> {
    row.as_object().map(|_| text_of(row, "path"))
}

fn blank_setup(key: &str, name: &str, holds: Vec<String>) -> SetupRow {
    SetupRow {
        key: key.to_owned(),
        device: String::new(),
        name: name.to_owned(),
        description: String::new(),
        created: String::new(),
        origin: String::new(),
        own: false,
        reason: String::new(),
        holds,
        profiles: Vec::new(),
        vjoys: Map::new(),
        pack: String::new(),
        history: Vec::new(),
        covers: None,
        module_file: String::new(),
    }
}

fn key_of(input: &Input) -> InputKey {
    InputKey::new(
        &input.device_id,
        InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid),
        input.input_id.trim().parse().unwrap_or(0),
        &input.mode,
    )
}

fn mode_of(input: &Input) -> String {
    if input.mode.is_empty() {
        "Default".to_owned()
    } else {
        input.mode.clone()
    }
}

fn inputs_of(profile: &ProfileModel, uid: &str) -> Vec<Input> {
    profile
        .inputs()
        .filter(|i| i.device_id == uid)
        .cloned()
        .collect()
}

/// `reachable(Profile.roots_of([item]))` as library elements.
fn tree_of<'a>(profile: &'a ProfileModel, item: &Input) -> Vec<&'a Element> {
    let roots: Vec<String> = item
        .bindings
        .iter()
        .map(|b| b.root_action.clone())
        .collect();
    actions::reachable(&profile.document().library, &roots)
        .into_iter()
        .filter_map(|id| profile.action(id))
        .collect()
}

/// An action's property value (`<property><name>..</name><value>..</value>`).
fn prop_text(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|p| p.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

/// `_vjoy_number_ids`: the `vjoy-id` properties anywhere inside an element.
fn vjoy_number_ids(node: &Element, found: &mut Vec<i64>) {
    for child in node.elements() {
        if child.tag == "property"
            && child.child("name").and_then(Element::text).as_deref() == Some("vjoy-id")
        {
            if let Some(n) = child
                .child("value")
                .and_then(Element::text)
                .and_then(|t| t.trim().parse().ok())
            {
                found.push(n);
            }
        }
        vjoy_number_ids(child, found);
    }
}

/// One use of a vJoy by an action on an input (`_vjoy_actions`, widened by 10 S30): a Map to
/// vJoy action, a Macro vJoy step or a vJoy Condition, at any depth.
struct VjoyUse {
    item: Input,
    vjoy: i64,
    kind: String,
    number: i64,
    /// Map to vJoy and Macro steps send to the control; a Condition only reads it, so it needs
    /// no claim.
    sends: bool,
}

fn prop_vjoy(element: &Element, name: &str) -> i64 {
    prop_text(element, name)
        .and_then(|t| python_int(&t))
        .unwrap_or(0)
}

/// What an action sends to a vJoy: (vjoy, kind word, control number) of a Map to vJoy action
/// and of each Macro vJoy step.
fn vjoy_sends(action: &Element) -> Vec<(i64, String, i64)> {
    let mut sends = Vec::new();
    match action.attribute("type") {
        Some("map-to-vjoy") => sends.push((
            prop_vjoy(action, "vjoy-device-id"),
            prop_text(action, "vjoy-input-type").unwrap_or_default(),
            prop_vjoy(action, "vjoy-input-id"),
        )),
        Some("macro") => macro_vjoy_steps(action, &mut sends),
        _ => {}
    }
    sends
}

fn macro_vjoy_steps(node: &Element, sends: &mut Vec<(i64, String, i64)>) {
    for child in node.elements() {
        if child.tag == "macro-action" && child.attribute("type") == Some("vjoy") {
            sends.push((
                prop_vjoy(child, "vjoy-id"),
                prop_text(child, "input-type").unwrap_or_default(),
                prop_vjoy(child, "input-id"),
            ));
        }
        macro_vjoy_steps(child, sends);
    }
}

/// Every use of a vJoy by the device's inputs. What an action names comes from
/// `pack_refs::refs_of`, the list Import moves by, so what is counted is what is moved.
fn vjoy_actions(profile: &ProfileModel, uid: &str) -> Vec<VjoyUse> {
    let mut found = Vec::new();
    for item in inputs_of(profile, uid) {
        for action in tree_of(profile, &item) {
            let sends = vjoy_sends(action);
            let mut named = Vec::new();
            for r in refs_of(&actions::et_tostring(action)) {
                if let PackRef::Vjoy(n) = r {
                    named.push(n);
                }
            }
            for (vjoy, kind, number) in &sends {
                if *vjoy > 0 {
                    found.push(VjoyUse {
                        item: item.clone(),
                        vjoy: *vjoy,
                        kind: kind.trim().to_owned(),
                        number: *number,
                        sends: true,
                    });
                }
            }
            for n in named {
                if !sends.iter().any(|(v, _, _)| *v == n) {
                    found.push(VjoyUse {
                        item: item.clone(),
                        vjoy: n,
                        kind: String::new(),
                        number: 0,
                        sends: false,
                    });
                }
            }
        }
    }
    found
}

/// An input in a profile file: (path, mode, type, number).
type InputId = (String, String, String, String);

fn input_key(item: &Input, path: &str) -> InputId {
    (
        path.to_owned(),
        mode_of(item),
        item.input_type.clone(),
        item.input_id.clone(),
    )
}

/// `device_pack._input_word`.
pub fn input_word(item: &Input) -> String {
    match InputType::from_name(&item.input_type) {
        Ok(InputType::JoystickAxis) => {
            crate::references::control_word(&item.device_id, "axis", &item.input_id)
        }
        Ok(InputType::JoystickHat) => format!("Hat {}", item.input_id),
        Ok(InputType::JoystickButton) => format!("Button {}", item.input_id),
        _ => format!("Control {}", item.input_id),
    }
}

/// 10 S17: why the autosave before a Restore was kept. An autosave's own name already says
/// "Autosave:", so it is quoted without that word.
fn restore_reason(setup: &str) -> String {
    match setup.strip_prefix("Autosave:") {
        Some(why) => format!("Autosave: before Restore of \"{}\"", why.trim()),
        None => format!("Autosave: before Restore of {setup}"),
    }
}

fn input_label(item: &Input) -> String {
    format!("{} ({})", input_word(item), mode_of(item))
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// The name `profile` stored for device `uid` ("" when none).
fn stored_name(profile: &ProfileModel, uid: &str) -> String {
    profile
        .document()
        .devices
        .iter()
        .find(|d| d.device_id == uid)
        .map(|d| d.device_name.clone())
        .unwrap_or_default()
}

/// `vjoy\s*\[\s*(\d+)\s*\]`, ignoring case, in a script's code.
fn script_vjoy_numbers(code: &str) -> Vec<i64> {
    let chars: Vec<char> = code.chars().collect();
    let lower: Vec<char> = code.to_lowercase().chars().collect();
    let skip_space = |mut i: usize| {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        i
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i + 4 <= chars.len() && lower.len() == chars.len() {
        if lower[i..i + 4] == ['v', 'j', 'o', 'y'] {
            let j = skip_space(i + 4);
            if j < chars.len() && chars[j] == '[' {
                let k = skip_space(j + 1);
                let mut d = k;
                while d < chars.len() && chars[d].is_ascii_digit() {
                    d += 1;
                }
                if d > k {
                    let e = skip_space(d);
                    if e < chars.len() && chars[e] == ']' {
                        if let Ok(n) = chars[k..d].iter().collect::<String>().parse() {
                            found.push(n);
                        }
                        i = e + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    found
}

fn clean_moves(moves: &BTreeMap<i64, i64>) -> BTreeMap<i64, i64> {
    moves
        .iter()
        .filter(|(a, b)| **a > 0 && **b > 0 && a != b)
        .map(|(a, b)| (*a, *b))
        .collect()
}

fn moves_text(moves: &BTreeMap<i64, i64>) -> String {
    moves
        .iter()
        .map(|(a, b)| format!("vJoy {a} \u{2192} {b}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn kind_word(kind: &str) -> &'static str {
    match kind {
        "axis" => "axis",
        "button" => "button",
        "hat" => "hat",
        _ => "",
    }
}

/// The module file as an autosave kept it (`exact/` + its name), read from the pack.
pub fn exact_module_bytes(pack: &[u8], entry: &str) -> Option<Vec<u8>> {
    let members = PackMembers::read(pack).ok()?;
    members
        .get(&format!("{EXACT_ENTRY}{entry}"))
        .map(<[u8]>::to_vec)
}

/// `device_library._with_folder`: a `.gmap` with every file of the device folder added
/// exactly under `exact/` + its path in the folder (S18). `files` are the folder's files
/// (path in the folder with `/`, bytes) in the order to add them (Python sorts the paths).
/// The second answer is the module file's `(entry, bytes)` for the read-back.
#[allow(clippy::type_complexity)]
pub fn with_folder(
    pack: &[u8],
    files: &[(String, Vec<u8>)],
) -> Result<(Vec<u8>, Option<(String, Vec<u8>)>), String> {
    let mut members = PackMembers::read(pack).map_err(|e| e.to_string())?;
    let mut exact = None;
    for (rel, data) in files {
        let entry = format!("{EXACT_ENTRY}{rel}");
        if entry == format!("{EXACT_ENTRY}module.json") {
            exact = Some((entry.clone(), data.clone()));
        }
        members.members.push((entry, data.clone()));
    }
    let bytes = members.write().map_err(|e| e.to_string())?;
    Ok((bytes, exact))
}

/// `library.folder_files`: the folder an autosave kept exactly, `{path: bytes}`.
pub fn exact_folder_files(pack: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let Ok(members) = PackMembers::read(pack) else {
        return BTreeMap::new();
    };
    if !members.names().contains(&"gmap.json") {
        return BTreeMap::new();
    }
    members
        .names()
        .into_iter()
        .filter(|n| n.starts_with(EXACT_ENTRY) && !n.ends_with('/'))
        .filter_map(|n| {
            members
                .get(n)
                .map(|d| (n[EXACT_ENTRY.len()..].to_owned(), d.to_vec()))
        })
        .collect()
}

// ---- Copy to Another Stick --------------------------------------------------------

struct Checked {
    source: DeviceRow,
    setup: SetupRow,
    target: String,
    own: String,
    pack: String,
    ids: PackIds,
    parts: Vec<String>,
    current: bool,
}

impl Copier<'_> {
    fn find_setup(&self, key: &str) -> Option<(DeviceRow, SetupRow)> {
        for dev in self.lib.devices() {
            if let Some(setup) = dev.setups.iter().find(|s| s.key == key) {
                let setup = setup.clone();
                return Some((dev, setup));
            }
        }
        None
    }

    #[allow(clippy::result_large_err)]
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> Result<Vec<String>, OpResult> {
        let answer = self.build.autosave(name, guid, trigger, reason, profiles);
        if !answer.ok {
            let why = if answer.error.is_empty() {
                "it couldn't be written"
            } else {
                &answer.error
            };
            return Err(OpResult::fail(format!(
                "The autosave of {name} couldn't be kept ({why}), so nothing was changed."
            )));
        }
        Ok(autosave_keys(&answer))
    }

    /// `_current_wires`: the source device's bindings in a profile as a pack: its path
    /// and the modes it has bindings in.
    fn current_wires(
        &self,
        source_key: &str,
        profile: Option<&ProfileModel>,
        scratch: &mut Scratch,
    ) -> Result<(String, Vec<String>), String> {
        let built = self.build.current_pack(source_key, profile).map_err(|e| {
            if e.is_empty() {
                "its bindings couldn't be read".to_owned()
            } else {
                e
            }
        })?;
        let path = scratch
            .write_current(&built.data)
            .map_err(|e| e.to_string())?;
        Ok((path, built.modes))
    }

    /// `_copy_checks`: what Copy needs, or why it can't run (S22). `source_key` is a
    /// saved setup, or a device: its current settings.
    #[allow(clippy::result_large_err)]
    fn copy_checks(
        &self,
        source_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        scratch: &mut Scratch,
    ) -> Result<Checked, OpResult> {
        // A saved setup, else a device: its current settings.
        let (source, saved) = match self.find_setup(source_key) {
            Some((dev, setup)) => (dev, Some(setup)),
            None => match self.lib.device(source_key) {
                Some(dev) => (dev, None),
                None => {
                    return Err(OpResult::fail(
                        "This saved setup isn't in the Device Library.",
                    ))
                }
            },
        };
        if source.built_in {
            return Err(OpResult::fail(built_in_refusal(&source.name, "Copy")));
        }
        let mut target = target_name.split_whitespace().collect::<Vec<_>>().join(" ");
        if target.is_empty() {
            return Err(OpResult::fail("Choose the stick to copy to."));
        }
        if self.sticks.is_built_in_guid(target_guid) {
            return Err(OpResult::fail(built_in_refusal(&target, "Copy")));
        }
        let not_plugged = |t: &str| {
            OpResult::fail(format!(
                "{t} isn't plugged in. You can only copy a setup to a stick that's plugged in right now."
            ))
        };
        if !self.sticks.copy_target_ok(target_guid) {
            return Err(not_plugged(&target));
        }
        // The guid decides which stick (S7, S22).
        let Some(match_name) = self.sticks.match_known_device(&target, target_guid) else {
            return Err(not_plugged(&target));
        };
        let own = if match_name.is_empty() {
            self.lib.own_name(&target, target_guid)
        } else {
            match_name
        };
        let shown = self.lib.shown(&target, target_guid);
        if !shown.is_empty() {
            target = shown;
        }
        if !parts.iter().any(|p| PARTS.contains(&p.as_str())) {
            return Err(OpResult::fail("Tick at least one part to copy."));
        }
        let (setup, pack, is_current) = if let Some(setup) = saved {
            let pack = self.lib.pack_path(source_key).unwrap_or_default();
            (setup, pack, false)
        } else {
            if same_stick(&source.guid, target_guid) {
                return Err(OpResult::fail(format!(
                    "{target} is the stick it would copy from: choose another stick."
                )));
            }
            let built = self.build.current_pack(source_key, None).map_err(|e| {
                OpResult::fail(if e.is_empty() {
                    "Its settings couldn't be read.".to_owned()
                } else {
                    e
                })
            })?;
            let setup = blank_setup(source_key, "current settings", built.holds.clone());
            let pack = scratch
                .write_current(&built.data)
                .map_err(|e| OpResult::fail(format!("The saved setup couldn't be read: {e}")))?;
            (setup, pack, true)
        };
        let mut parts = parts.to_vec();
        if damaged(&setup) {
            // S20a: never a damaged file on another stick; only the bindings.
            parts.retain(|p| p == "bindings");
            if parts.is_empty() {
                return Err(OpResult::fail(
                    "This saved setup's module file is damaged, so only its bindings can be copied.",
                ));
            }
        }
        let ids = self
            .packs
            .item_ids(&pack)
            .map_err(|e| OpResult::fail(format!("The saved setup couldn't be read: {e}")))?;
        Ok(Checked {
            source,
            setup,
            target,
            own,
            pack,
            ids,
            parts,
            current: is_current,
        })
    }

    /// `plan_copy`: what Copy would do (S23).
    pub fn plan_copy(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: &[String],
    ) -> OpResult {
        let mut scratch = match Scratch::new() {
            Ok(s) => s,
            Err(e) => return OpResult::fail(format!("The saved setup couldn't be read: {e}")),
        };
        let checked =
            match self.copy_checks(setup_key, target_name, target_guid, parts, &mut scratch) {
                Ok(c) => c,
                Err(e) => return e,
            };
        let target = checked.target.clone();
        let parts = checked.parts.clone();
        if let Err(e) = self.packs.readable(&checked.pack) {
            return OpResult::fail(format!("The saved setup couldn't be read: {e}"));
        }
        let limits = self.packs.device_limits(target_guid);
        let mut warnings: Vec<String> = Vec::new();
        if let (Some(limits), true) = (&limits, is_setup_part(&parts, "setup")) {
            if let Ok(checked_ids) = self.packs.checked_ids(&checked.pack) {
                let lacking = |kind: &str| -> Vec<i64> {
                    let have = limits.get(kind);
                    let mut v: Vec<i64> = checked_ids
                        .get(kind)
                        .map(|s| s.iter().copied().collect())
                        .unwrap_or_default();
                    v.retain(|n| !have.is_some_and(|h| h.contains(n)));
                    v.sort_unstable();
                    v
                };
                let mut missing: Vec<String> = Vec::new();
                missing.extend(lacking("button").iter().map(|n| format!("Button {n}")));
                missing.extend(
                    lacking("axis")
                        .iter()
                        .map(|n| self.packs.axis_name(&checked.pack, *n)),
                );
                missing.extend(lacking("hat").iter().map(|n| format!("Hat {n}")));
                if !missing.is_empty() {
                    warnings.push(format!(
                        "{target} doesn't have these controls, so they won't copy: {}.",
                        missing.join(", ")
                    ));
                }
            }
        }
        // Each source: (pack, its modes, the profile's name it goes into).
        let mut sources: Vec<(String, Vec<String>, Option<String>)> = Vec::new();
        let mut source_modes: Vec<String> = Vec::new();
        if checked.current {
            for path in profiles {
                let mut got: Option<Result<(String, Vec<String>), String>> = None;
                let mut where_name = String::new();
                let read = self.profiles.read(path, &mut |p| {
                    where_name = p
                        .fpath()
                        .map(|f| profile_name(&f.to_string_lossy()))
                        .unwrap_or_default();
                    got = Some(self.current_wires(setup_key, Some(p), &mut scratch));
                });
                if let Err(why) = read {
                    warnings.push(why);
                    continue;
                }
                match got {
                    Some(Ok((pack, pack_modes))) => {
                        if self.packs.readable(&pack).is_err() {
                            continue;
                        }
                        for m in &pack_modes {
                            push_new(&mut source_modes, m.clone());
                        }
                        sources.push((pack, pack_modes, Some(where_name)));
                    }
                    Some(Err(why)) => warnings.push(format!("{}: {why}", profile_name(path))),
                    None => {}
                }
            }
        } else {
            if is_setup_part(&parts, "bindings") {
                for path in profiles {
                    let mut name = String::new();
                    if self
                        .profiles
                        .read(path, &mut |p| {
                            name = p
                                .fpath()
                                .map(|f| profile_name(&f.to_string_lossy()))
                                .unwrap_or_default();
                        })
                        .is_ok()
                    {
                        sources.push((checked.pack.clone(), checked.ids.modes.clone(), Some(name)));
                    }
                }
            }
            if sources.is_empty() {
                sources.push((checked.pack.clone(), checked.ids.modes.clone(), None));
            }
        }
        let mut left_out: Vec<String> = Vec::new();
        let mut counts: HashMap<String, i64> = HashMap::new();
        let mut plan_modes: Vec<String> = Vec::new();
        let mut logical: Vec<(String, Vec<MissingLogical>)> = Vec::new();
        let mut items: Vec<String> = Vec::new();
        for (pack, pack_modes, into) in &sources {
            let wires = wire_items(pack_modes, &parts, Some(modes));
            for w in &wires {
                push_new(&mut items, w.clone());
            }
            let plan = match self.packs.plan_wires(pack, &wires, limits.as_ref()) {
                Ok(p) => p,
                Err(e) => return OpResult::fail(format!("The saved setup couldn't be read: {e}")),
            };
            for x in &plan.left_out {
                push_new(&mut left_out, x.clone());
            }
            for mode in &plan.modes {
                push_new(&mut plan_modes, mode.clone());
                *counts.entry(mode.clone()).or_insert(0) +=
                    plan.counts.get(mode).copied().unwrap_or(0);
            }
            let where_name = into.clone().unwrap_or_default();
            let at = match logical.iter().position(|(w, _)| *w == where_name) {
                Some(i) => i,
                None => {
                    logical.push((where_name.clone(), Vec::new()));
                    logical.len() - 1
                }
            };
            for x in &plan.missing_logical {
                if !logical[at].1.contains(x) {
                    logical[at].1.push(x.clone());
                }
            }
        }
        if !left_out.is_empty() {
            warnings.push(format!(
                "Bindings for controls that {target} doesn't have won't be copied: {}.",
                left_out.join(", ")
            ));
        }
        if limits.is_none() {
            warnings.push(format!(
                "The program can't tell which controls {target} has, so it couldn't check the bindings."
            ));
        }
        if damaged(&checked.setup) {
            warnings.push(
                "This saved setup's module file is damaged, so only its bindings will copy."
                    .to_owned(),
            );
        }
        let mut all_items = module_items(&checked.ids.input, &parts, false, false);
        all_items.extend(items);
        let mut out = OpResult {
            ok: true,
            target: target.clone(),
            source: checked.source.name.clone(),
            items: all_items,
            modes: plan_modes
                .iter()
                .map(|m| ModeCount {
                    name: m.clone(),
                    count: counts.get(m).copied().unwrap_or(0),
                })
                .collect(),
            profiles: profiles.to_vec(),
            ..OpResult::default()
        };
        if checked.current {
            let mut holds: Vec<String> = checked
                .setup
                .holds
                .iter()
                .filter(|h| *h != "bindings")
                .cloned()
                .collect();
            if !source_modes.is_empty() {
                holds.push("bindings".to_owned());
            }
            out.holds = Some(holds);
            out.source_modes = Some(source_modes);
        }
        out.warnings = warnings;
        for (where_name, lacking) in &logical {
            if !lacking.is_empty() {
                out.notes.push(format!(
                    "These bindings send to Logical Device inputs that aren't {}: {}.",
                    if where_name.is_empty() {
                        "here".to_owned()
                    } else {
                        format!("in {where_name}")
                    },
                    lacking
                        .iter()
                        .map(|(k, n, _)| format!("{} {n}", capitalize(k)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        out
    }

    /// `copy`: puts a saved setup, or a device's current settings (`setup_key` a device
    /// key), on a stick plugged in now (S22-S25): the target's autosave first, then the
    /// import. The source never changes.
    pub fn copy(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: &[String],
    ) -> OpResult {
        self.copy_inner(
            setup_key,
            target_name,
            target_guid,
            parts,
            profiles,
            Some(modes),
            false,
        )
    }

    /// `restore_to_stick` (S48): the saved setup back on its own stick as Copy does.
    pub fn restore_to_stick(&self, setup_key: &str) -> OpResult {
        let Some((dev, setup)) = self.find_setup(setup_key) else {
            return OpResult::fail("This saved setup isn't in the Device Library.");
        };
        let (guid, name) = (dev.guid.clone(), dev.name.clone());
        if self.sticks.is_built_in_guid(&guid) {
            return self.restore_built_in(setup_key, &dev, &setup);
        }
        if !self.sticks.copy_target_ok(&guid) {
            let who = if name.is_empty() { "Its stick" } else { &name };
            return OpResult::fail(format!(
                "{who} isn't plugged in. You can only restore a saved setup to its stick while that stick is plugged in."
            ));
        }
        let parts: Vec<String> = PARTS
            .iter()
            .filter(|p| setup.holds.iter().any(|h| h == *p))
            .map(|p| (*p).to_owned())
            .collect();
        if damaged(&setup) && !is_setup_part(&parts, "bindings") {
            return OpResult::fail(
                "This saved setup's module file is damaged and it has no bindings, so there's nothing to restore.",
            );
        }
        let mut profiles: Vec<String> = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        for row in &setup.profiles {
            let Some(stored) = row_path(row) else {
                continue;
            };
            if self.profiles.exists(&stored) {
                push_new(&mut profiles, stored);
            } else if !stored.trim().is_empty() {
                let n = text_of(row, "name");
                gone.push(if n.is_empty() {
                    profile_name(&stored)
                } else {
                    n
                });
            }
        }
        let mut out = self.copy_inner(setup_key, &name, &guid, &parts, &profiles, None, true);
        if !gone.is_empty() && is_setup_part(&parts, "bindings") {
            out.warnings.push(format!(
                "The profiles this setup came from are no longer there, so their bindings weren't restored: {}.",
                gone.join(", ")
            ));
        }
        out
    }

    /// `_restore_built_in` (10 S6, S6a): always there, so no plugged-in check and no
    /// Copy; put back as the Library's own put-back does, after an autosave.
    fn restore_built_in(&self, setup_key: &str, dev: &DeviceRow, setup: &SetupRow) -> OpResult {
        let (guid, name) = (dev.guid.clone(), dev.name.clone());
        let shown = {
            let s = self.lib.shown(&name, &guid);
            if s.is_empty() {
                name.clone()
            } else {
                s
            }
        };
        let rows: Vec<&Value> = setup.profiles.iter().filter(|r| r.is_object()).collect();
        let here: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|r| self.profiles.exists(&text_of(r, "path")))
            .collect();
        let gone: Vec<String> = rows
            .iter()
            .filter(|r| !here.contains(r) && !text_of(r, "path").trim().is_empty())
            .map(|r| {
                let n = text_of(r, "name");
                if n.is_empty() {
                    profile_name(&text_of(r, "path"))
                } else {
                    n
                }
            })
            .collect();
        let profiles = dedupe(here.iter().map(|r| text_of(r, "path")).collect());
        let keys = match self.autosave(
            &self.lib.own_name(&name, &guid),
            &guid,
            "copy",
            &restore_reason(&setup.name),
            &profiles,
        ) {
            Ok(k) => k,
            Err(e) => return e,
        };
        let mut narrowed = setup.clone();
        narrowed.profiles = here.iter().map(|r| (*r).clone()).collect();
        let mut out = self.restore_one(dev, &narrowed, true, true, None);
        out.autosaves = keys.clone();
        if !out.ok {
            return out;
        }
        if !gone.is_empty() && is_setup_part(&setup.holds, "bindings") {
            out.warnings.push(format!(
                "The profiles this setup came from are no longer there, so their bindings weren't restored: {}.",
                gone.join(", ")
            ));
        }
        let label = format!("Restore {} to {shown}", setup.name);
        let history = self
            .lib
            .add_history(setup_key, &format!("Restored to {shown}"));
        let last = self.record_change("copy", &keys, &label, None, false);
        for r in [history, last] {
            if !r.ok {
                out.warnings.push(format!(
                    "The Device Library couldn't record the restore ({}).",
                    r.error
                ));
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn copy_inner(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: Option<&[String]>,
        restore: bool,
    ) -> OpResult {
        let mut scratch = match Scratch::new() {
            Ok(s) => s,
            Err(e) => {
                return OpResult::fail(format!("The saved setup couldn't be restored ({e})."))
            }
        };
        let checked =
            match self.copy_checks(setup_key, target_name, target_guid, parts, &mut scratch) {
                Ok(c) => c,
                Err(e) => return e,
            };
        let target = checked.target.clone();
        let own = checked.own.clone();
        let current = checked.current;
        let source_name = self.lib.shown(&checked.source.name, &checked.source.guid);
        let parts = checked.parts.clone();
        let pack = checked.pack.clone();
        // A restore brings the stick's own device image back (10 S62).
        let module = module_items(&checked.ids.input, &parts, false, restore);
        let wires = wire_items(&checked.ids.modes, &parts, modes);
        let bind = if current {
            is_setup_part(&parts, "bindings")
        } else {
            !wires.is_empty()
        };
        if module.is_empty() && !(bind && !profiles.is_empty()) {
            return OpResult::fail("The saved setup has none of the parts you ticked.");
        }
        let reason = if restore {
            restore_reason(&checked.setup.name)
        } else {
            format!("Autosave: before Copy from {source_name}")
        };
        let keys = match self.autosave(&own, target_guid, "copy", &reason, profiles) {
            Ok(k) => k,
            Err(e) => return e,
        };
        let mut out = OpResult::good().with_autosaves(&keys);
        if !module.is_empty() {
            let answer = self
                .packs
                .apply(&pack, &own, &module, None, false, target_guid);
            if !answer.ok {
                let why = if answer.error.is_empty() {
                    "The module file couldn't be written.".to_owned()
                } else {
                    answer.error
                };
                return OpResult::fail(why).with_autosaves(&keys);
            }
            out.notes.extend(answer.report.lines().map(str::to_owned));
        }
        if bind && !profiles.is_empty() {
            let label = format!("Copy to {target}");
            let done = self
                .profiles
                .batch(profiles, &label, &mut |profile, _open| {
                    let (source, these) = if current {
                        match self.current_wires(setup_key, Some(profile), &mut scratch) {
                            Ok((path, pack_modes)) => {
                                let these = wire_items(&pack_modes, &parts, modes);
                                if these.is_empty() {
                                    return BatchAnswer::done();
                                }
                                (path, these)
                            }
                            Err(why) => return BatchAnswer::fail(why),
                        }
                    } else {
                        (pack.clone(), wires.clone())
                    };
                    let done =
                        self.packs
                            .apply(&source, &own, &these, Some(profile), false, target_guid);
                    if !done.ok {
                        return BatchAnswer::fail(if done.error.is_empty() {
                            "the bindings couldn't be written".to_owned()
                        } else {
                            done.error
                        });
                    }
                    BatchAnswer::done()
                });
            out.warnings.extend(done.warnings.iter().cloned());
            out.changed = done.changed.clone();
            out.failed = done.failed.clone();
            if module.is_empty() && !done.ok {
                out.ok = false;
                out.error = if done.error.is_empty() {
                    "None of the ticked profiles could be changed.".to_owned()
                } else {
                    done.error.clone()
                };
                return out;
            }
            if !out.changed.is_empty() {
                out.notes.push(format!(
                    "Bindings copied into {} {}",
                    out.changed.len(),
                    if out.changed.len() == 1 {
                        "profile."
                    } else {
                        "profiles."
                    }
                ));
            }
        }
        // "Copy DCS F-16 to Right stick", or the device whose current settings copied.
        let what = if current || checked.setup.name.is_empty() {
            source_name.clone()
        } else {
            checked.setup.name.clone()
        };
        let label = format!(
            "{} {what} to {target}",
            if restore { "Restore" } else { "Copy" }
        );
        let mut recorded = Vec::new();
        if !current {
            recorded.push(self.lib.add_history(
                setup_key,
                &format!(
                    "{} to {target}",
                    if restore { "Restored" } else { "Copied" }
                ),
            ));
        }
        recorded.push(self.record_change("copy", &keys, &label, None, false));
        for r in recorded {
            if !r.ok {
                out.warnings.push(format!(
                    "The Device Library couldn't record the copy ({}).",
                    r.error
                ));
                break;
            }
        }
        out
    }

    // ---- Change vJoy Output ------------------------------------------------------

    /// `_unclaimed`: bindings that would send to an output the target vJoy's output
    /// module doesn't claim (S31).
    fn unclaimed(
        &self,
        profile: &ProfileModel,
        uid: &str,
        moves: &BTreeMap<i64, i64>,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        for u in vjoy_actions(profile, uid) {
            let Some(&new) = moves.get(&u.vjoy) else {
                continue;
            };
            if !u.sends {
                continue;
            }
            let kind = kind_word(&u.kind);
            if kind.is_empty() || self.sticks.vjoy_allows(new, kind, u.number) {
                continue;
            }
            lines.push(format!(
                "{} would send to vJoy {new} {}, which vJoy {new}'s output module doesn't claim, so it would send nothing.",
                input_label(&u.item),
                crate::references::control_word("", kind, &u.number.to_string())
            ));
        }
        lines
    }

    /// `_scripts`: user scripts whose variables or code name one of these vJoys.
    fn scripts(&self, profile: &ProfileModel, numbers: &[i64]) -> Vec<String> {
        let mut lines = Vec::new();
        for node in profile
            .document()
            .scripts
            .elements()
            .filter(|e| e.tag == "script")
        {
            let mut name = String::new();
            let mut path_text = String::new();
            for prop in node.elements().filter(|e| e.tag == "property") {
                let which = prop
                    .child("name")
                    .and_then(Element::text)
                    .unwrap_or_default();
                let value = prop
                    .child("value")
                    .and_then(Element::text)
                    .unwrap_or_default();
                if which == "name" {
                    name = value;
                } else if which == "path" {
                    path_text = value;
                }
            }
            let mut ids = Vec::new();
            vjoy_number_ids(node, &mut ids);
            let mut hit: Vec<i64> = ids.into_iter().filter(|n| numbers.contains(n)).collect();
            let code = if path_text.is_empty() {
                String::new()
            } else {
                self.sticks.script_text(&path_text).unwrap_or_default()
            };
            for n in script_vjoy_numbers(&code) {
                if numbers.contains(&n) {
                    hit.push(n);
                }
            }
            hit.sort_unstable();
            hit.dedup();
            if !hit.is_empty() {
                let file_name = path_text
                    .rsplit(['/', '\\'])
                    .next()
                    .filter(|_| !path_text.is_empty())
                    .unwrap_or("")
                    .to_owned();
                let label = if !file_name.is_empty() && !name.is_empty() {
                    format!("{file_name} ({name})")
                } else if !file_name.is_empty() {
                    file_name
                } else {
                    name
                };
                lines.push(format!(
                    "The user script {label} names {}, and the program doesn't change scripts. Check it yourself.",
                    hit.iter()
                        .map(|n| format!("vJoy {n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        lines
    }

    /// `plan_output` (S30-S31): a row per vJoy the stick sends to, the other sticks on
    /// the target vJoys, and warnings.
    pub fn plan_output(
        &self,
        device_name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        swap_other: bool,
        profiles: &[String],
    ) -> OpResult {
        if !self.sticks.copyable(guid) {
            return OpResult::fail(built_in_refusal(device_name, "Change vJoy Output"));
        }
        let Some(uid) = uid(guid) else {
            return OpResult::fail(format!("{device_name} has no device id."));
        };
        let clean = clean_moves(moves);
        let back: BTreeMap<i64, i64> = clean.iter().map(|(o, n)| (*n, *o)).collect();
        let mut used: BTreeMap<i64, Vec<InputId>> = BTreeMap::new();
        let mut others: Vec<(String, OtherRow, Vec<InputId>)> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        for path in profiles {
            let read = self.profiles.read(path, &mut |profile| {
                for u in vjoy_actions(profile, &uid) {
                    let set = used.entry(u.vjoy).or_default();
                    let k = input_key(&u.item, path);
                    if !set.contains(&k) {
                        set.push(k);
                    }
                }
                for other in profile.device_order() {
                    if other == uid || self.sticks.is_special(other) {
                        continue;
                    }
                    for u in vjoy_actions(profile, other) {
                        let Some(&to) = back.get(&u.vjoy) else {
                            continue;
                        };
                        let at = match others
                            .iter()
                            .position(|(g, r, _)| g == other && r.vjoy == u.vjoy)
                        {
                            Some(i) => i,
                            None => {
                                others.push((
                                    other.to_owned(),
                                    OtherRow {
                                        guid: other.to_owned(),
                                        name: self
                                            .sticks
                                            .device_name(other, &stored_name(profile, other)),
                                        vjoy: u.vjoy,
                                        to,
                                        inputs: 0,
                                    },
                                    Vec::new(),
                                ));
                                others.len() - 1
                            }
                        };
                        let k = input_key(&u.item, path);
                        if !others[at].2.contains(&k) {
                            others[at].2.push(k);
                        }
                    }
                }
                warnings.extend(self.unclaimed(profile, &uid, &clean));
                let mut numbers: Vec<i64> = clean.keys().copied().collect();
                if swap_other {
                    numbers.extend(back.keys().copied());
                    for other in profile.device_order() {
                        if other != uid && !self.sticks.is_special(other) {
                            warnings.extend(self.unclaimed(profile, other, &back));
                        }
                    }
                }
                warnings.extend(self.scripts(profile, &numbers));
            });
            if let Err(why) = read {
                warnings.push(format!("{why} It will be left as it is."));
            }
        }
        let rows = used
            .iter()
            .map(|(&number, set)| {
                let to = clean.get(&number).copied().unwrap_or(number);
                OutputRow {
                    vjoy: number,
                    inputs: set.len(),
                    to,
                    changes: to != number,
                    text: if to != number { "changes" } else { "stays" }.to_owned(),
                }
            })
            .collect();
        let mut other_rows: Vec<OtherRow> = others
            .into_iter()
            .map(|(_, mut row, set)| {
                row.inputs = set.len();
                row
            })
            .collect();
        other_rows.sort_by(|a, b| (a.vjoy, &a.name).cmp(&(b.vjoy, &b.name)));
        let mut out = OpResult {
            ok: true,
            rows,
            others: other_rows,
            moves: clean.clone(),
            warnings: dedupe(warnings),
            ..OpResult::default()
        };
        if clean.is_empty() {
            out.notes
                .push("Nothing changes, because every vJoy stays where it is.".to_owned());
        }
        out
    }

    /// `_retarget_inputs`: the device's inputs that send to a moved vJoy are put back
    /// with every action that names a moved vJoy renumbered (Map to vJoy, Macro steps, vJoy
    /// Conditions, nested ones too). Returns how many.
    fn retarget_inputs(
        &self,
        profile: &mut ProfileModel,
        uid: &str,
        moves: &BTreeMap<i64, i64>,
    ) -> Result<usize, String> {
        let mut items: Vec<Input> = Vec::new();
        for u in vjoy_actions(profile, uid) {
            if moves.contains_key(&u.vjoy) && !items.iter().any(|i| key_of(i) == key_of(&u.item)) {
                items.push(u.item);
            }
        }
        if items.is_empty() {
            return Ok(0);
        }
        let mut input_xml: Vec<String> = Vec::new();
        let mut action_map: Vec<(String, String)> = Vec::new();
        let mut snaps = Vec::new();
        for item in &items {
            let key = key_of(item);
            let Some(snap) = profile.input_snapshot(&key) else {
                continue;
            };
            input_xml.push(snap.input.clone());
            for block in &snap.actions {
                let id = parse_element(block)
                    .ok()
                    .and_then(|e| {
                        e.attribute("id")
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| action_map.len().to_string());
                if !action_map.iter().any(|(k, _)| *k == id) {
                    action_map.push((id, block.clone()));
                }
            }
            snaps.push((key, snap));
        }
        let by = RefMoves {
            vjoys: moves.clone(),
            ..RefMoves::default()
        };
        let blocks: Vec<String> = action_map.iter().map(|(_, b)| rewrite(b, &by)).collect();
        let keys: Vec<InputKey> = items.iter().map(key_of).collect();
        profile.drop_inputs(uid, &keys);
        if let Err(e) = profile.add_inputs(uid, &input_xml, &blocks, true) {
            // `library.change()` puts the profile back.
            for (key, snap) in &snaps {
                let _ = profile.put_input(key, Some(snap), false);
            }
            return Err(e.to_string());
        }
        Ok(items.len())
    }

    /// `change_output` (S30-S32): which vJoy the stick's Map to vJoy actions send to,
    /// and with `swap_other` the other sticks on the target vJoys the other way. Each
    /// stick that changes is autosaved first.
    pub fn change_output(
        &self,
        device_name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        swap_other: bool,
        profiles: &[String],
    ) -> OpResult {
        if !self.sticks.copyable(guid) {
            return OpResult::fail(built_in_refusal(device_name, "Change vJoy Output"));
        }
        let Some(uid) = uid(guid) else {
            return OpResult::fail(format!("{device_name} has no device id."));
        };
        let clean = clean_moves(moves);
        if clean.is_empty() {
            return OpResult::fail("Choose a vJoy to change to.");
        }
        if profiles.is_empty() {
            return OpResult::fail("Tick at least one profile.");
        }
        let shown = {
            let s = self.lib.shown(device_name, guid);
            if s.is_empty() {
                device_name.to_owned()
            } else {
                s
            }
        };
        let back: BTreeMap<i64, i64> = clean.iter().map(|(o, n)| (*n, *o)).collect();
        let plan = self.plan_output(device_name, guid, &clean, swap_other, profiles);
        if !plan.ok {
            return plan;
        }
        let others: Vec<OtherRow> = if swap_other {
            plan.others.clone()
        } else {
            Vec::new()
        };
        let reason = format!(
            "Autosave: before Change vJoy Output ({})",
            moves_text(&clean)
        );
        let mut keys: Vec<String> = Vec::new();
        let mut sticks: Vec<(String, String)> = vec![(device_name.to_owned(), guid.to_owned())];
        for r in &others {
            let pair = (r.name.clone(), r.guid.clone());
            if !sticks.contains(&pair) {
                sticks.push(pair);
            }
        }
        for (name, stick_guid) in &sticks {
            match self.autosave(name, stick_guid, "output", &reason, profiles) {
                Ok(k) => keys.extend(k),
                Err(e) => return e,
            }
        }
        let other_ids: Vec<String> = sticks[1..].iter().filter_map(|(_, g)| uid_of(g)).collect();
        let label = format!("Change vJoy Output of {shown}");
        let done = self
            .profiles
            .batch(profiles, &label, &mut |profile, _open| {
                let count = match self.retarget_inputs(profile, &uid, &clean) {
                    Ok(c) => c,
                    Err(e) => return BatchAnswer::fail(e),
                };
                for other in &other_ids {
                    if let Err(e) = self.retarget_inputs(profile, other, &back) {
                        return BatchAnswer::fail(e);
                    }
                }
                let name = profile_name(
                    &profile
                        .fpath()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
                BatchAnswer::notes(vec![format!("{name}: {count} inputs of {shown} changed.")])
            });
        let mut out = OpResult::good();
        out.autosaves = keys.clone();
        out.changed = done.changed.clone();
        out.failed = done.failed.clone();
        out.notes.extend(done.notes.iter().cloned());
        out.warnings.extend(done.warnings.iter().cloned());
        for w in &plan.warnings {
            if !out.warnings.contains(w) {
                out.warnings.push(w.clone());
            }
        }
        if !done.ok {
            out.ok = false;
            out.error = if done.error.is_empty() {
                "None of the ticked profiles could be changed.".to_owned()
            } else {
                done.error
            };
            return out;
        }
        let rec = self.record_change(
            "output",
            &keys,
            &format!("Change vJoy Output of {shown} ({})", moves_text(&clean)),
            None,
            false,
        );
        if !rec.ok {
            out.warnings.push(format!(
                "The Device Library couldn't record the change ({}).",
                rec.error
            ));
        }
        out
    }

    // ---- Undo ---------------------------------------------------------------------

    /// `_put_module_back`: the stick's module file as the autosave kept it (S25, S41).
    /// "" when done, else why not.
    fn put_module_back(
        &self,
        setup: &SetupRow,
        own: &str,
        guid: &str,
        pack: &str,
        items: &[String],
        out: &mut OpResult,
    ) -> String {
        let kept = setup.module_file.clone();
        if kept.is_empty() {
            if self.sticks.module_file_exists(own, guid) {
                if let Err(e) = self.sticks.delete_module_file(own, guid) {
                    return format!("{own}'s module file couldn't be removed ({e}).");
                }
                out.notes.push(format!(
                    "Removed {own}'s module file, because it had none before."
                ));
            }
            return String::new();
        }
        let exact = self
            .lib
            .pack_bytes(&setup.key)
            .and_then(|b| exact_module_bytes(&b, &kept))
            .filter(|_| kept != "damaged");
        if !items.is_empty() {
            let answer = self.packs.apply(pack, own, items, None, true, guid);
            if !answer.ok {
                return if answer.error.is_empty() {
                    format!("{own}'s module file couldn't be put back.")
                } else {
                    answer.error
                };
            }
        }
        if let Some(bytes) = exact {
            if let Err(e) = self.sticks.write_module_file(own, guid, &bytes) {
                return format!("{own}'s module file couldn't be put back ({e}).");
            }
            let failed = self.put_pictures_back(setup, own, guid);
            if !failed.is_empty() {
                out.warnings.push(format!("{own}'s images: {failed}"));
            }
        }
        out.notes.push(format!("Restored {own}'s module file."));
        String::new()
    }

    /// `_put_pictures_back`: the pictures an autosave kept with the whole folder (S18),
    /// each back in the device's own folder as it was.
    fn put_pictures_back(&self, setup: &SetupRow, own: &str, guid: &str) -> String {
        let Some(bytes) = self.lib.pack_bytes(&setup.key) else {
            return String::new();
        };
        let prefix = format!("{PICTURES}/");
        for (rel, data) in exact_folder_files(&bytes) {
            if !rel.starts_with(&prefix) {
                continue;
            }
            if self.sticks.picture_bytes(own, guid, &rel).as_deref() == Some(data.as_slice()) {
                continue;
            }
            if let Err(e) = self.sticks.put_picture(own, guid, &rel, &data) {
                let name = rel.rsplit('/').next().unwrap_or(&rel);
                return format!("{name} couldn't be put back ({e}).");
            }
        }
        String::new()
    }

    /// `_restore`: a saved setup back onto its own stick: every part it holds, into the
    /// profiles it came from. Its modes replace the stick's; modes it has no bindings in
    /// are emptied. An autosave also knows what the stick didn't have ("covers").
    fn restore_one(
        &self,
        dev: &DeviceRow,
        setup: &SetupRow,
        module: bool,
        bindings: bool,
        last: Option<&Map<String, Value>>,
    ) -> OpResult {
        let guid = dev.guid.clone();
        let own = self.lib.own_name(&dev.name, &guid);
        let name = self.lib.shown(&dev.name, &guid);
        let holds = setup.holds.clone();
        let covers = setup.covers.clone().unwrap_or_default();
        let Some(pack) = self.lib.pack_path(&setup.key) else {
            let who = if setup.name.is_empty() {
                "The autosave"
            } else {
                &setup.name
            };
            return OpResult::fail(format!(
                "{who} is no longer in the Device Library, so nothing was put back."
            ));
        };
        let ids = match self.packs.item_ids(&pack) {
            Ok(i) => i,
            Err(e) => {
                let who = if setup.name.is_empty() {
                    "The autosave"
                } else {
                    &setup.name
                };
                return OpResult::fail(format!("{who} couldn't be read: {e}"));
            }
        };
        let mut out = OpResult::good();
        let mut items = if module {
            module_items(&ids.input, &holds, true, false)
        } else {
            Vec::new()
        };
        let mut exact =
            !covers.is_empty() && MODULE_PARTS.iter().any(|p| covers.iter().any(|c| c == p));
        if module && damaged(setup) {
            // S20a: the damaged file is put back on its own stick only as it was.
            items.clear();
            exact = false;
            out.warnings.push(format!(
                "{name}'s module file was damaged when it was kept, so it wasn't put back."
            ));
        }
        if module && exact {
            let failed = self.put_module_back(setup, &own, &guid, &pack, &items, &mut out);
            if !failed.is_empty() {
                return OpResult::fail(failed);
            }
            if items.is_empty() {
                items = vec!["exact".to_owned()];
            }
        } else if !items.is_empty() {
            let fresh = MODULE_PARTS.iter().all(|p| holds.iter().any(|h| h == p));
            let answer = self.packs.apply(&pack, &own, &items, None, fresh, &guid);
            if !answer.ok {
                return OpResult::fail(if answer.error.is_empty() {
                    format!("{name}'s module file couldn't be put back.")
                } else {
                    answer.error
                });
            }
            out.notes.push(format!("Restored {name}'s module file."));
        }
        let paths = self.follow(setup.profiles.iter().filter_map(row_path).collect(), last);
        let uid = uid(&guid);
        let wanted = is_setup_part(&holds, "bindings") || is_setup_part(&covers, "bindings");
        if let (true, true, false, Some(uid)) = (bindings, wanted, paths.is_empty(), uid) {
            let pack_modes: Vec<String> = if is_setup_part(&holds, "bindings") {
                ids.modes.clone()
            } else {
                Vec::new()
            };
            let wires: Vec<String> = pack_modes.iter().map(|m| format!("wire:{m}")).collect();
            let done = self.profiles.batch(
                &paths,
                &format!("Undo for {name}"),
                &mut |profile, _open| {
                    let doomed: Vec<InputKey> = inputs_of(profile, &uid)
                        .iter()
                        .filter(|i| !pack_modes.contains(&mode_of(i)))
                        .map(key_of)
                        .collect();
                    if !doomed.is_empty() {
                        profile.drop_inputs(&uid, &doomed);
                    }
                    if !wires.is_empty() {
                        let got =
                            self.packs
                                .apply(&pack, &own, &wires, Some(profile), false, &guid);
                        if !got.ok {
                            return BatchAnswer::fail(if got.error.is_empty() {
                                "the bindings couldn't be put back".to_owned()
                            } else {
                                got.error
                            });
                        }
                    }
                    BatchAnswer::done()
                },
            );
            out.warnings.extend(done.warnings.iter().cloned());
            out.changed = done.changed.clone();
            out.failed = done.failed.clone();
            if !done.ok && items.is_empty() {
                out.ok = false;
                out.error = if done.error.is_empty() {
                    "None of the ticked profiles could be changed.".to_owned()
                } else {
                    done.error
                };
            }
        }
        out
    }

    /// `restore`: an autosave back onto its own stick (S41). Never raises.
    pub fn restore(&self, setup_key: &str) -> OpResult {
        match self.find_setup(setup_key) {
            None => OpResult::fail("This saved setup isn't in the Device Library."),
            Some((dev, setup)) => self.restore_one(&dev, &setup, true, true, None),
        }
    }

    /// [`follow`](Self::follow) for a Redo, which runs the change again: the profiles it was
    /// made in, under the names they have now.
    pub fn follow_profiles(&self, paths: &[String], last: &Map<String, Value>) -> Vec<String> {
        self.follow(paths.to_vec(), Some(last))
    }

    /// Undo and Redo go where the profiles went (10 S41): a profile saved under another
    /// name since the change (Save Profile As, also a first save from "") is changed under
    /// the new name too, through every rename that followed. A name that isn't the open
    /// profile any more ("" after its first save) is left out; a file that is no longer there
    /// is skipped, not a failure. A profile the change was made
    /// in but never saved in, and that is no longer open with it, is left alone: it never got
    /// the change. `last` None follows nothing (a Restore by hand).
    fn follow(&self, paths: Vec<String>, last: Option<&Map<String, Value>>) -> Vec<String> {
        let Some(last) = last else {
            return paths;
        };
        let since = last.get("at").and_then(Value::as_str).unwrap_or_default();
        let renames = if since.is_empty() {
            Vec::new()
        } else {
            self.lib.profile_renames_since(since)
        };
        let key = |p: &str| p.to_lowercase();
        let mut all = paths;
        let mut added: Vec<String> = Vec::new();
        let mut left_blank = false;
        for (from, to) in &renames {
            if !all.iter().any(|p| key(p) == key(from)) {
                continue;
            }
            left_blank |= from.is_empty();
            if !all.iter().any(|p| key(p) == key(to)) {
                all.push(to.clone());
                added.push(to.clone());
            }
        }
        all.into_iter()
            .filter(|p| {
                if p.is_empty() && left_blank && !self.profiles.is_the_open_profile("") {
                    return false;
                }
                if added.contains(p) {
                    return self.profiles.exists(p);
                }
                last.get("open")
                    .is_none_or(|mark| self.profiles.got_change(p, mark))
            })
            .collect()
    }

    /// Nothing was put back because the change was never saved in the profiles it was made
    /// in, and they aren't open any more: says so, by name.
    fn say_never_saved(&self, out: &mut OpResult, asked: &[String], last: &Map<String, Value>) {
        if !out.changed.is_empty() || !out.failed.is_empty() {
            return;
        }
        let Some(mark) = last.get("open") else { return };
        let mut names: Vec<String> = Vec::new();
        for path in asked {
            if !self.profiles.got_change(path, mark) {
                push_new(&mut names, profile_name(path));
            }
        }
        if !names.is_empty() {
            out.notes.push(format!(
                "No bindings needed putting back, because the change was never saved in {}.",
                names.join(", ")
            ));
        }
    }

    /// `set_last_change` with the open profile as this change left it, for its Undo.
    fn record_change(
        &self,
        op: &str,
        keys: &[String],
        label: &str,
        detail: Option<Value>,
        undone: bool,
    ) -> LibResult {
        let open = self.profiles.open_mark();
        self.lib
            .set_last_change_open(op, keys, label, detail, undone, open)
    }

    /// The words about the bindings after an Undo: the profiles they were put back in, or,
    /// when profiles had to be changed and none could be, that. One builder for every Undo
    /// (a Copy, a Swap, Change vJoy Output, a Restore).
    fn say_bindings(out: &mut OpResult) {
        let mut names: Vec<String> = Vec::new();
        for path in &out.changed {
            push_new(&mut names, profile_name(path));
        }
        if let Some((last, first)) = names.split_last() {
            let list = if first.is_empty() {
                last.clone()
            } else {
                format!("{} and {last}", first.join(", "))
            };
            out.notes.push(format!("Bindings put back in {list}."));
        } else if !out.failed.is_empty() {
            out.warnings
                .push("No profile's bindings could be put back.".to_owned());
        }
    }

    fn gone(&self, keys: &[String]) -> bool {
        keys.iter().any(|k| {
            self.lib
                .pack_path(k)
                .is_none_or(|p| !std::path::Path::new(&p).is_file())
        })
    }

    /// `undo_last`: puts the last Copy, Swap or Change vJoy Output back from the
    /// autosaves it kept (S41).
    pub fn undo_last(&self) -> OpResult {
        self.undo_change(None)
    }

    /// `undo_change`: puts one Copy, Swap, Change vJoy Output or Restore back from the
    /// autosaves it kept; `last` is the change as `last_change` gave it, None the last.
    pub fn undo_change(&self, last: Option<&Map<String, Value>>) -> OpResult {
        let last = match last {
            Some(l) => Some(l.clone()),
            None => self.lib.last_change(),
        };
        self.undo_inner(last)
    }

    fn undo_inner(&self, last: Option<Map<String, Value>>) -> OpResult {
        let Some(last) = last else {
            return OpResult::fail("There's nothing to undo.");
        };
        let autosaves: Vec<String> = last
            .get("autosaves")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|v| {
                        v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default();
        if autosaves.is_empty() {
            return OpResult::fail("There's nothing to undo.");
        }
        let mut found = Vec::new();
        for key in &autosaves {
            match self.find_setup(key) {
                Some(hit) => found.push(hit),
                None => {
                    return OpResult::fail(
                        "An autosave this needs is no longer in the Device Library, so nothing was put back.",
                    )
                }
            }
        }
        if self.gone(&autosaves) {
            return OpResult::fail(
                "An autosave this needs can't be found in the Device Library folder, so nothing was put back.",
            );
        }
        let op = last
            .get("op")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("copy")
            .to_owned();
        let label = last
            .get("label")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&op)
            .to_owned();
        let undone = last
            .get("undone")
            .is_some_and(|v| v.as_bool().unwrap_or(false));
        if op == "swap" {
            if let Some(detail) = last.get("detail").and_then(Value::as_object) {
                if !detail.is_empty() {
                    return self.undo_swap(detail, &found, &label, undone, Some(&last));
                }
            }
        }
        let trigger = if TRIGGERS.contains(&op.as_str()) {
            op.as_str()
        } else {
            "copy"
        };
        let mut by_device: Vec<(String, Vec<(DeviceRow, SetupRow)>)> = Vec::new();
        for (dev, setup) in found {
            match by_device.iter_mut().find(|(k, _)| *k == dev.key) {
                Some((_, pairs)) => pairs.push((dev, setup)),
                None => by_device.push((dev.key.clone(), vec![(dev, setup)])),
            }
        }
        let mut keys: Vec<String> = Vec::new();
        let mut asked: Vec<String> = Vec::new();
        for (_, pairs) in &by_device {
            let dev = &pairs[0].0;
            let mut paths: Vec<String> = Vec::new();
            for (_, setup) in pairs {
                for row in &setup.profiles {
                    if let Some(p) = row_path(row) {
                        push_new(&mut paths, p);
                    }
                }
            }
            for path in &paths {
                push_new(&mut asked, path.clone());
            }
            // Undo's own autosave covers the followed profiles too, so Redo reaches them.
            let paths = self.follow(paths, Some(&last));
            match self.autosave(
                &dev.name,
                &dev.guid,
                trigger,
                "Autosave: before Undo",
                &paths,
            ) {
                Ok(k) => keys.extend(k),
                Err(e) => return e,
            }
        }
        let mut out = OpResult::good().with_autosaves(&keys);
        for (_, pairs) in &by_device {
            for (index, (dev, setup)) in pairs.iter().enumerate() {
                // The module file once per stick; the bindings per autosave.
                let answer = self.restore_one(dev, setup, index == 0, true, Some(&last));
                out.merge(&answer);
            }
        }
        self.say_never_saved(&mut out, &asked, &last);
        if out.notes.is_empty() && out.changed.is_empty() {
            return nothing_put_back(out);
        }
        Self::say_bindings(&mut out);
        let rec = self.record_change(&op, &keys, &label, None, !undone);
        if !rec.ok {
            out.warnings.push(format!(
                "The Device Library couldn't record the undo ({}).",
                rec.error
            ));
        }
        out
    }

    /// `_undo_swap` (S28, S41): each stick's module file back exactly from its autosave,
    /// then the bindings swapped back with the same profiles and controls.
    fn undo_swap(
        &self,
        detail: &Map<String, Value>,
        found: &[(DeviceRow, SetupRow)],
        label: &str,
        undone: bool,
        last: Option<&Map<String, Value>>,
    ) -> OpResult {
        let broken = || {
            OpResult::fail("The swap wasn't recorded completely, so it can't be undone and nothing was put back.")
        };
        let pair_of = |key: &str| -> Option<(String, String)> {
            let a = detail.get(key)?.as_array()?;
            Some((
                a.first()?.as_str()?.to_owned(),
                a.get(1)?.as_str()?.to_owned(),
            ))
        };
        let (Some(first), Some(second)) = (pair_of("first"), pair_of("second")) else {
            return broken();
        };
        let parts: Vec<String> = detail
            .get("parts")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let asked: Vec<String> = detail
            .get("profiles")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let paths = self.follow(asked.clone(), last);
        let Some(has) = detail.get("has").and_then(Value::as_array) else {
            return broken();
        };
        if has.len() < 2 {
            return broken();
        }
        let (Some(limit_a), Some(limit_b)) = (controls_of(&has[0]), controls_of(&has[1])) else {
            return broken();
        };
        let (Some(ident_a), Some(ident_b)) = (uid(&first.1), uid(&second.1)) else {
            return broken();
        };
        let mut keys: Vec<String> = Vec::new();
        for here in [&first, &second] {
            match self.autosave(&here.0, &here.1, "swap", "Autosave: before Undo", &paths) {
                Ok(k) => keys.extend(k),
                Err(e) => return e,
            }
        }
        let mut out = OpResult::good().with_autosaves(&keys);
        if parts.iter().any(|p| MODULE_PARTS.contains(&p.as_str())) {
            for here in [&first, &second] {
                let want = stored_guid_key(&here.1);
                let pair = found
                    .iter()
                    .find(|(dev, _)| stored_guid_key(&dev.guid) == want);
                match pair {
                    None => out.warnings.push(format!(
                        "{}'s module file has no autosave.",
                        self.lib.shown(&here.0, &here.1)
                    )),
                    Some((dev, setup)) => {
                        let answer = self.restore_one(dev, setup, true, false, last);
                        out.merge(&answer);
                    }
                }
            }
        }
        let mut detail_out = detail.clone();
        if is_setup_part(&parts, "bindings") && !paths.is_empty() {
            let done =
                self.profiles
                    .batch(
                        &paths,
                        &format!("Undo {label}"),
                        &mut |profile, _open| match profile.swap_devices(
                            &ident_a,
                            &ident_b,
                            Some((&limit_a, &limit_b)),
                        ) {
                            Ok(r) => BatchAnswer::notes(vec![format!(
                                "{}",
                                crate::library_swap::swapped_text(
                                    r.input_swaps,
                                    r.action_swaps,
                                    r.user_script_swaps
                                )
                            )]),
                            Err(e) => BatchAnswer::fail(e.to_string()),
                        },
                    );
            out.warnings.extend(done.warnings.iter().cloned());
            out.changed.extend(done.changed.iter().cloned());
            out.failed.extend(done.failed.iter().cloned());
            if !done.ok && !done.error.is_empty() {
                out.warnings.push(done.error.clone());
            }
            // Redo swaps again only the profiles this put back (S41).
            detail_out.insert("profiles".into(), Value::from(done.changed.clone()));
        }
        if let Some(last) = last {
            self.say_never_saved(&mut out, &asked, last);
        }
        if out.notes.is_empty() && out.changed.is_empty() {
            return nothing_put_back(out);
        }
        Self::say_bindings(&mut out);
        let rec = self.record_change(
            "swap",
            &keys,
            label,
            Some(Value::Object(detail_out)),
            !undone,
        );
        if !rec.ok {
            out.warnings.push(format!(
                "The Device Library couldn't record the undo ({}).",
                rec.error
            ));
        }
        out
    }
}

fn uid_of(guid: &str) -> Option<String> {
    uid(guid)
}

fn nothing_put_back(mut out: OpResult) -> OpResult {
    out.ok = false;
    out.error = format!(
        "Nothing could be put back.{}",
        if out.warnings.is_empty() {
            String::new()
        } else {
            format!(" {}", out.warnings.join(" "))
        }
    );
    out
}

/// `_controls`: `{kind: [numbers]}` as a [`Controls`].
fn controls_of(raw: &Value) -> Option<Controls> {
    let mut found = Controls::new();
    if let Some(map) = raw.as_object() {
        for (kind, numbers) in map {
            let mut set = std::collections::HashSet::new();
            for n in numbers.as_array().into_iter().flatten() {
                set.insert(
                    n.as_i64()
                        .or_else(|| n.as_str().and_then(|s| s.trim().parse().ok()))?,
                );
            }
            found.insert(kind.clone(), set);
        }
    }
    Some(found)
}

// ---- profiles on disk ----------------------------------------------------------------

/// A [`ProfilePort`] over saved files only (no open profile): what a headless run or a
/// test uses. `Batch._apply_saved`: read, change, and save only when the text changed.
#[derive(Default)]
pub struct DiskProfiles {
    pub ctx: LoadContext,
}

fn file_name_of(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

impl DiskProfiles {
    fn load(&self, path: &str) -> Result<ProfileModel, String> {
        let name = file_name_of(path);
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(_) => return Err(format!("{name}: the file isn't there.")),
        };
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        ProfileModel::load(text, Some(PathBuf::from(path)), &self.ctx)
            .map_err(|e| format!("{name} couldn't be read: {e}"))
    }
}

impl ProfilePort for DiskProfiles {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        let model = self.load(path)?;
        f(&model);
        Ok(())
    }

    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        let mut result = BatchResult {
            ok: true,
            ..BatchResult::default()
        };
        let mut seen: Vec<String> = Vec::new();
        for path in paths {
            let key = path.to_lowercase();
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let name = file_name_of(path);
            let problem = (|| -> Result<(), String> {
                let mut model = self
                    .load(path)
                    .map_err(|e| format!("{e} It was left as it was."))?;
                let answer = change(&mut model, false);
                if answer.failed {
                    let why = if answer.error.is_empty() {
                        "it couldn't be changed".to_owned()
                    } else {
                        answer.error
                    };
                    return Err(format!("{name} wasn't changed: {why}"));
                }
                if Some(model.xml_text().as_str()) == model.saved_snapshot() {
                    result.notes.extend(answer.notes);
                    result.warnings.extend(answer.warnings);
                    return Ok(());
                }
                model
                    .save(
                        std::path::Path::new(path),
                        |_| None,
                        |p, bytes| {
                            fs::write(p, bytes).map_err(|source| crate::GremlinError::Io {
                                context: p.display().to_string(),
                                source,
                            })
                        },
                    )
                    .map_err(|e| {
                        format!("{name} couldn't be saved ({e}); it was left as it was.")
                    })?;
                result.notes.extend(answer.notes);
                result.warnings.extend(answer.warnings);
                result.changed.push(path.clone());
                Ok(())
            })();
            if let Err(problem) = problem {
                result.warnings.push(problem);
                result.failed.push(path.clone());
            }
        }
        if !result.failed.is_empty() && result.changed.is_empty() {
            result.ok = false;
            result.error = format!("{label}: no profile could be changed.");
        }
        result
    }

    fn exists(&self, stored: &str) -> bool {
        !stored.trim().is_empty() && stored != "." && std::path::Path::new(stored).is_file()
    }
}

/// Fakes shared by this module's tests and `library_swap`'s.
#[cfg(test)]
pub(crate) mod support {
    use super::*;
    use crate::clock::VirtualClock;
    use crate::library::{DiskFs, InternalInput, LibraryEnv, SetUp, SetupDraft};
    use crate::sync::lock;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, UNIX_EPOCH};

    pub const GMAP: &[u8] =
        include_bytes!("../../../../test/golden_files/stores/samples/library/setup1.gmap");
    pub const XML: &str = include_str!("../../../../test/unit/xml/profile_auto_mapping_tool.xml");
    pub const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
    pub const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
    pub const OTHER_ID: &str = "11111111-2222-3333-4444-555555555555";

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A fresh temporary folder, removed at the end of the test.
    pub struct Dir(pub PathBuf);

    impl Dir {
        pub fn new() -> Dir {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir()
                .join(format!("gremlin-libcopy-test-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Dir(p)
        }

        pub fn path(&self, name: &str) -> String {
            self.0.join(name).to_string_lossy().into_owned()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub struct FakeEnv {
        pub built_in: Vec<String>,
    }

    impl LibraryEnv for FakeEnv {
        fn connected(&self) -> Vec<(String, String)> {
            Vec::new()
        }
        fn set_up(&self) -> Vec<SetUp> {
            Vec::new()
        }
        fn is_built_in_guid(&self, guid: &str) -> bool {
            self.built_in
                .iter()
                .any(|g| stored_guid_key(g) == stored_guid_key(guid))
        }
        fn internal_inputs(&self) -> Vec<InternalInput> {
            Vec::new()
        }
        fn device_kind(&self, _guid: &str, _own_name: &str) -> String {
            String::new()
        }
        fn alias(&self, _guid: &str, default: &str) -> String {
            default.to_owned()
        }
        fn set_alias(&self, _guid: &str, _name: &str) -> String {
            String::new()
        }
        fn remove_device_folder(&self, _name: &str, _guid: &str) -> String {
            String::new()
        }
    }

    pub fn library(dir: &Dir, built_in: &[&str]) -> Library {
        library_clocked(dir, built_in).0
    }

    /// The same, with the clock it runs on (a test steps it to order its records).
    pub fn library_clocked(dir: &Dir, built_in: &[&str]) -> (Library, VirtualClock) {
        let clock = VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(1_796_985_000),
            Duration::ZERO,
        );
        let counter = Arc::new(AtomicU32::new(1));
        let lib = Library::new(
            Box::new(DiskFs::new(dir.0.join("library"))),
            Box::new(FakeEnv {
                built_in: built_in.iter().map(|s| (*s).to_owned()).collect(),
            }),
            Arc::new(clock.clone()),
        )
        .with_offset(time::UtcOffset::UTC)
        .with_keys(move |prefix| {
            format!("{prefix}-{:08x}", counter.fetch_add(1, Ordering::SeqCst))
        });
        (lib, clock)
    }

    /// Keeps a saved setup of a stick (the golden pack), as the user's or an autosave.
    #[allow(clippy::too_many_arguments)]
    pub fn keep(
        lib: &Library,
        name: &str,
        guid: &str,
        setup_name: &str,
        autosave: bool,
        holds: &[&str],
        covers: Option<&[&str]>,
        module_file: &str,
        profiles: &[String],
    ) -> String {
        let draft = SetupDraft {
            name: setup_name.to_owned(),
            origin: if autosave { "autosave" } else { "user" }.to_owned(),
            own: !autosave,
            reason: if autosave {
                setup_name.to_owned()
            } else {
                String::new()
            },
            holds: holds.iter().map(|s| (*s).to_owned()).collect(),
            profiles: profiles
                .iter()
                .map(|p| serde_json::json!({"path": p, "name": profile_name(p)}))
                .collect(),
            vjoys: Map::new(),
            covers: covers.map(|c| c.iter().map(|s| (*s).to_owned()).collect()),
            module_file: module_file.to_owned(),
            pack: GMAP.to_vec(),
            entry: None,
        };
        let answer = lib.keep_setups(name, guid, &[draft], false, "kept");
        assert!(answer.ok, "{}", answer.error);
        answer.setups[0].key.clone()
    }

    /// What the fake autosave was asked.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AutosaveCall {
        pub name: String,
        pub guid: String,
        pub trigger: String,
        pub reason: String,
        pub profiles: Vec<String>,
    }

    /// An autosave that keeps a real saved setup of the golden pack in the Library.
    pub struct FakeBuild<'a> {
        pub lib: &'a Library,
        pub calls: Mutex<Vec<AutosaveCall>>,
        pub fail: Mutex<Vec<String>>,
        pub current: Mutex<Option<CurrentPack>>,
    }

    impl<'a> FakeBuild<'a> {
        pub fn new(lib: &'a Library) -> FakeBuild<'a> {
            FakeBuild {
                lib,
                calls: Mutex::new(Vec::new()),
                fail: Mutex::new(Vec::new()),
                current: Mutex::new(None),
            }
        }
        pub fn calls(&self) -> Vec<AutosaveCall> {
            lock(&self.calls).clone()
        }
    }

    impl BuildPort for FakeBuild<'_> {
        fn autosave(
            &self,
            name: &str,
            guid: &str,
            trigger: &str,
            reason: &str,
            profiles: &[String],
        ) -> LibResult {
            lock(&self.calls).push(AutosaveCall {
                name: name.to_owned(),
                guid: guid.to_owned(),
                trigger: trigger.to_owned(),
                reason: reason.to_owned(),
                profiles: profiles.to_vec(),
            });
            if lock(&self.fail).iter().any(|n| n == name) {
                return LibResult {
                    ok: false,
                    error: "disk full".to_owned(),
                    ..LibResult::default()
                };
            }
            let key = keep(
                self.lib,
                name,
                guid,
                reason,
                true,
                &["setup", "bindings"],
                Some(&["setup", "bindings"]),
                "module.json",
                profiles,
            );
            let row = self
                .lib
                .devices()
                .into_iter()
                .flat_map(|d| d.setups)
                .find(|s| s.key == key);
            LibResult {
                ok: true,
                setups: row.into_iter().collect(),
                ..LibResult::default()
            }
        }

        fn current_pack(
            &self,
            _key: &str,
            _profile: Option<&ProfileModel>,
        ) -> Result<CurrentPack, String> {
            lock(&self.current)
                .clone()
                .ok_or_else(|| "That device is no longer in the Device Library.".to_owned())
        }
    }

    /// One recorded `apply`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ApplyCall {
        pub own: String,
        pub items: Vec<String>,
        pub profile: bool,
        pub fresh: bool,
        pub target_guid: String,
    }

    pub struct FakePacks {
        pub ids: PackIds,
        pub plan: WirePlan,
        pub limits: Option<Controls>,
        pub checked: Controls,
        pub applied: Mutex<Vec<ApplyCall>>,
        pub fail_apply: Mutex<bool>,
    }

    impl FakePacks {
        pub fn new() -> FakePacks {
            FakePacks {
                ids: PackIds {
                    input: [
                        "in.checks",
                        "in.names",
                        "in.groups",
                        "in.layout",
                        "in.view",
                        "in.image",
                        "in.calibration",
                        "pic:photo.png",
                    ]
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
                    modes: vec!["Default".to_owned(), "Landing".to_owned()],
                },
                plan: WirePlan::default(),
                limits: None,
                checked: Controls::new(),
                applied: Mutex::new(Vec::new()),
                fail_apply: Mutex::new(false),
            }
        }
        pub fn applied(&self) -> Vec<ApplyCall> {
            lock(&self.applied).clone()
        }
    }

    impl PackPort for FakePacks {
        fn item_ids(&self, _pack: &str) -> Result<PackIds, String> {
            Ok(self.ids.clone())
        }
        fn readable(&self, _pack: &str) -> Result<(), String> {
            Ok(())
        }
        fn checked_ids(&self, _pack: &str) -> Result<Controls, String> {
            Ok(self.checked.clone())
        }
        fn plan_wires(
            &self,
            _pack: &str,
            _wires: &[String],
            _limits: Option<&Controls>,
        ) -> Result<WirePlan, String> {
            Ok(self.plan.clone())
        }
        fn device_limits(&self, _guid: &str) -> Option<Controls> {
            self.limits.clone()
        }
        fn apply(
            &self,
            _pack: &str,
            own: &str,
            items: &[String],
            profile: Option<&mut ProfileModel>,
            fresh: bool,
            target_guid: &str,
        ) -> ApplyAnswer {
            lock(&self.applied).push(ApplyCall {
                own: own.to_owned(),
                items: items.to_vec(),
                profile: profile.is_some(),
                fresh,
                target_guid: target_guid.to_owned(),
            });
            if *lock(&self.fail_apply) {
                return ApplyAnswer {
                    ok: false,
                    error: "the pack broke".to_owned(),
                    report: String::new(),
                };
            }
            if let Some(p) = profile {
                // Something the profile's text shows, so a batch saves it.
                p.remember_device(target_guid, own);
            }
            ApplyAnswer {
                ok: true,
                error: String::new(),
                report: "Imported.\nTwo lines.".to_owned(),
            }
        }
    }

    pub struct FakeSticks {
        pub plugged: Vec<String>,
        pub known: Vec<(String, String)>,
        pub unclaimed: Option<(i64, i64)>,
        pub specials: Vec<String>,
        pub copyable_no: Vec<String>,
        /// The program's names for devices (the user's, the connected ones'), by id.
        pub names: Vec<(String, String)>,
        pub scripts: Mutex<BTreeMap<String, String>>,
        pub modules: Mutex<BTreeMap<String, Vec<u8>>>,
        pub pictures: Mutex<BTreeMap<String, Vec<u8>>>,
    }

    impl FakeSticks {
        pub fn new() -> FakeSticks {
            FakeSticks {
                plugged: Vec::new(),
                known: Vec::new(),
                unclaimed: None,
                specials: Vec::new(),
                copyable_no: Vec::new(),
                names: Vec::new(),
                scripts: Mutex::new(BTreeMap::new()),
                modules: Mutex::new(BTreeMap::new()),
                pictures: Mutex::new(BTreeMap::new()),
            }
        }
    }

    impl StickPort for FakeSticks {
        fn copy_target_ok(&self, guid: &str) -> bool {
            self.plugged
                .iter()
                .any(|g| stored_guid_key(g) == stored_guid_key(guid))
        }
        fn copyable(&self, guid: &str) -> bool {
            !self
                .copyable_no
                .iter()
                .any(|g| stored_guid_key(g) == stored_guid_key(guid))
        }
        fn is_built_in_guid(&self, guid: &str) -> bool {
            stored_guid_key(guid) == stored_guid_key("{BUILT-IN}")
        }
        /// The one rule over this fake program: its own name for the device, else the name
        /// the profile stored, else the id.
        fn device_name(&self, guid: &str, held: &str) -> String {
            self.names
                .iter()
                .find(|(g, _)| stored_guid_key(g) == stored_guid_key(guid))
                .map(|(_, name)| name.clone())
                .or_else(|| (!held.trim().is_empty()).then(|| held.trim().to_owned()))
                .unwrap_or_else(|| guid.to_owned())
        }
        fn match_known_device(&self, name: &str, guid: &str) -> Option<String> {
            self.known
                .iter()
                .find(|(n, g)| n == name && stored_guid_key(g) == stored_guid_key(guid))
                .map(|(n, _)| n.clone())
        }
        fn is_special(&self, uid: &str) -> bool {
            self.specials.iter().any(|s| s == uid)
        }
        fn vjoy_allows(&self, vjoy: i64, _kind: &str, number: i64) -> bool {
            self.unclaimed != Some((vjoy, number))
        }
        fn script_text(&self, path: &str) -> Option<String> {
            lock(&self.scripts).get(path).cloned()
        }
        fn module_file_exists(&self, own: &str, _guid: &str) -> bool {
            lock(&self.modules).contains_key(own)
        }
        fn delete_module_file(&self, own: &str, _guid: &str) -> io::Result<()> {
            lock(&self.modules).remove(own);
            Ok(())
        }
        fn write_module_file(&self, own: &str, _guid: &str, bytes: &[u8]) -> io::Result<()> {
            lock(&self.modules).insert(own.to_owned(), bytes.to_vec());
            Ok(())
        }
        fn picture_bytes(&self, own: &str, _guid: &str, rel: &str) -> Option<Vec<u8>> {
            lock(&self.pictures).get(&format!("{own}/{rel}")).cloned()
        }
        fn put_picture(&self, own: &str, _guid: &str, rel: &str, data: &[u8]) -> io::Result<()> {
            lock(&self.pictures).insert(format!("{own}/{rel}"), data.to_vec());
            Ok(())
        }
    }
}

/// Mirrors `test_device_library_LC_copy.py` (copy, undo, change_output),
/// `test_device_library_CL_restore.py` and `test_library_copy_targets.py`. The profile
/// texts under `library_copy/testdata/` are what Python's `change_output` wrote for the same
/// profile (`tools`-free: made by running the Python code with a temporary profile folder).
#[cfg(test)]
mod tests {
    use super::support::*;
    use super::*;
    use crate::sync::lock;

    const CO1_JSON: &str = include_str!("library_copy/testdata/co1.json");
    const CO1_IN: &[u8] = include_bytes!("library_copy/testdata/co1_in.xml");
    const CO1_PROFILE: &[u8] = include_bytes!("library_copy/testdata/co1_profile.xml");
    const CO2_JSON: &str = include_str!("library_copy/testdata/co2.json");
    const CO2_IN: &[u8] = include_bytes!("library_copy/testdata/co2_in.xml");
    const CO2_PROFILE: &[u8] = include_bytes!("library_copy/testdata/co2_profile.xml");

    const A: &str = "{AAAAAAAA-1111-2222-3333-444455556666}";
    const B: &str = "{BBBBBBBB-1111-2222-3333-444455556666}";

    fn strings(v: &Value) -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect()
    }

    fn write(dir: &Dir, name: &str, bytes: &[u8]) -> String {
        let p = dir.path(name);
        fs::write(&p, bytes).unwrap();
        p
    }

    struct Rig<'a> {
        lib: &'a Library,
        profiles: DiskProfiles,
        packs: FakePacks,
        build: FakeBuild<'a>,
        sticks: FakeSticks,
    }

    impl<'a> Rig<'a> {
        fn new(lib: &'a Library) -> Rig<'a> {
            Rig {
                lib,
                profiles: DiskProfiles::default(),
                packs: FakePacks::new(),
                build: FakeBuild::new(lib),
                sticks: FakeSticks::new(),
            }
        }
        /// A Copier over other profiles than the files (a port that records its batches).
        fn copier_over<'b>(&'b self, profiles: &'b dyn ProfilePort) -> Copier<'b> {
            Copier {
                lib: self.lib,
                profiles,
                packs: &self.packs,
                build: &self.build,
                sticks: &self.sticks,
            }
        }
        fn copier(&self) -> Copier<'_> {
            Copier {
                lib: self.lib,
                profiles: &self.profiles,
                packs: &self.packs,
                build: &self.build,
                sticks: &self.sticks,
            }
        }
    }

    /// First differing line, for a readable failure.
    fn same_text(name: &str, got: &[u8], want: &[u8]) {
        if got == want {
            return;
        }
        let (got, want) = (String::from_utf8_lossy(got), String::from_utf8_lossy(want));
        let at = got
            .lines()
            .zip(want.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| got.lines().count().min(want.lines().count()));
        panic!(
            "{name}: line {} differs\n got: {:?}\nwant: {:?}",
            at + 1,
            got.lines().nth(at),
            want.lines().nth(at)
        );
    }

    fn moves(pairs: &[(i64, i64)]) -> BTreeMap<i64, i64> {
        pairs.iter().copied().collect()
    }

    fn parts(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    fn setup_of(lib: &Library, key: &str) -> SetupRow {
        lib.devices()
            .into_iter()
            .flat_map(|d| d.setups)
            .find(|s| s.key == key)
            .unwrap()
    }

    // ---- Change vJoy Output: the profile bytes are Python's ----

    #[test]
    fn change_output_writes_the_same_profile_as_python() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib);
        rig.sticks.unclaimed = Some((2, 4));
        let path = write(&dir, "co1.xml", CO1_IN);
        let want: Value = serde_json::from_str(CO1_JSON).unwrap();
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert!(plan.ok);
        assert_eq!(plan.warnings, strings(&want["plan"]["warnings"]));
        let rows: Vec<(i64, usize, i64, bool, String)> = plan
            .rows
            .iter()
            .map(|r| (r.vjoy, r.inputs, r.to, r.changes, r.text.clone()))
            .collect();
        let want_rows: Vec<(i64, usize, i64, bool, String)> = want["plan"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["vjoy"].as_i64().unwrap(),
                    r["inputs"].as_u64().unwrap() as usize,
                    r["to"].as_i64().unwrap(),
                    r["changes"].as_bool().unwrap(),
                    r["text"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(rows, want_rows);
        assert!(plan.others.is_empty());
        let result = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert!(result.ok, "{}", result.error);
        same_text("co1", &fs::read(&path).unwrap(), CO1_PROFILE);
        assert_eq!(result.notes, strings(&want["result"]["notes"]));
        assert_eq!(result.warnings, strings(&want["result"]["warnings"]));
        assert_eq!(result.changed, vec![path.clone()]);
        let calls = rig.build.calls();
        assert_eq!(calls.len(), 1);
        let want_call = want["calls"][0].as_array().unwrap();
        assert_eq!(calls[0].name, want_call[0].as_str().unwrap());
        assert_eq!(calls[0].guid, want_call[1].as_str().unwrap());
        assert_eq!(calls[0].trigger, want_call[2].as_str().unwrap());
        assert_eq!(calls[0].reason, want_call[3].as_str().unwrap());
        assert_eq!(calls[0].profiles, vec![path]);
        let last = lib.last_change().unwrap();
        assert_eq!(last["op"], "output");
        assert_eq!(last["label"], want["last"][0][2]);
        assert_eq!(last["autosaves"].as_array().unwrap().len(), 1);
    }

    /// 02 S151: the other stick on the target vJoy is named by the one rule (the program's
    /// name for it before the name the profile stored), not by the profile's text alone.
    #[test]
    fn change_output_names_the_other_stick_by_the_one_rule() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib);
        rig.sticks
            .names
            .push((OTHER_ID.to_owned(), "My Other".to_owned()));
        let path = write(&dir, "co2.xml", CO2_IN);
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            true,
            std::slice::from_ref(&path),
        );
        assert_eq!(plan.others.len(), 1);
        assert_eq!(plan.others[0].name, "My Other");
    }

    #[test]
    fn change_output_with_the_swap_moves_the_other_stick_back() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let path = write(&dir, "co2.xml", CO2_IN);
        let want: Value = serde_json::from_str(CO2_JSON).unwrap();
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            true,
            std::slice::from_ref(&path),
        );
        assert_eq!(plan.others.len(), 1);
        let other = &plan.others[0];
        assert_eq!(
            (
                other.guid.as_str(),
                other.name.as_str(),
                other.vjoy,
                other.to,
                other.inputs
            ),
            (OTHER_ID, "Other Stick", 2, 1, 3)
        );
        assert_eq!(plan.rows[0].inputs, 6);
        assert_eq!(plan.warnings, strings(&want["plan"]["warnings"]));
        let result = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            true,
            std::slice::from_ref(&path),
        );
        assert!(result.ok, "{}", result.error);
        same_text("co2", &fs::read(&path).unwrap(), CO2_PROFILE);
        assert_eq!(result.notes, strings(&want["result"]["notes"]));
        let calls = rig.build.calls();
        assert_eq!(
            calls
                .iter()
                .map(|c| (c.name.as_str(), c.guid.as_str(), c.trigger.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("Left stick", LEFT_ID, "output"),
                ("Other Stick", OTHER_ID, "output")
            ]
        );
        assert_eq!(calls[1].reason, want["calls"][1][3].as_str().unwrap());
        assert_eq!(result.autosaves.len(), 2);
    }

    #[test]
    fn change_output_without_the_swap_leaves_the_other_stick() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let path = write(&dir, "co2.xml", CO2_IN);
        let result = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert!(result.ok);
        assert_eq!(rig.build.calls().len(), 1);
        let sends = |bytes: &[u8]| -> Vec<i64> {
            let text = String::from_utf8_lossy(bytes);
            let model = ProfileModel::load(
                text.trim_start_matches('\u{feff}'),
                None,
                &LoadContext::default(),
            )
            .unwrap();
            vjoy_actions(&model, OTHER_ID)
                .iter()
                .map(|u| u.vjoy)
                .collect()
        };
        // The other stick's actions send where they did.
        assert_eq!(sends(&fs::read(&path).unwrap()), sends(CO2_IN));
    }

    #[test]
    fn change_output_refusals() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib);
        let path = write(&dir, "co1.xml", XML.as_bytes());
        let c = rig.copier();
        let r = c.change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[]),
            false,
            std::slice::from_ref(&path),
        );
        assert_eq!(
            (r.ok, r.error.as_str()),
            (false, "Choose a vJoy to change to.")
        );
        let r = c.change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 1), (0, 2), (3, -1)]),
            false,
            std::slice::from_ref(&path),
        );
        assert_eq!(r.error, "Choose a vJoy to change to.");
        let r = c.change_output("Left stick", LEFT_ID, &moves(&[(1, 2)]), false, &[]);
        assert_eq!(r.error, "Tick at least one profile.");
        let r = c.change_output(
            "Left stick",
            "not an id",
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert_eq!(r.error, "Left stick has no device id.");
        let before = fs::read(&path).unwrap();
        // An autosave that fails refuses; the profile is as it was.
        lock(&rig.build.fail).push("Left stick".to_owned());
        let r = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert!(!r.ok);
        assert_eq!(
            r.error,
            "The autosave of Left stick couldn't be kept (disk full), so nothing was changed."
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(lib.last_change().is_none());
        // A device that isn't a stick.
        rig.sticks.copyable_no.push(LEFT_ID.to_owned());
        let r = rig
            .copier()
            .change_output("Keyboard", LEFT_ID, &moves(&[(1, 2)]), false, &[path]);
        assert_eq!(
            r.error,
            "Keyboard is an internal input, so Change vJoy Output isn't available for it."
        );
    }

    #[test]
    fn plan_output_names_a_profile_it_cant_read_and_a_user_script() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let script = dir.path("mine.py");
        lock(&rig.sticks.scripts).insert(script.clone(), "x = VJoy [ 1 ].button(2)\n".to_owned());
        let scripts = format!(
            "<scripts><script><property type=\"path\"><name>path</name><value>{script}</value></property><property type=\"string\"><name>name</name><value>Instance 1</value></property></script></scripts>"
        );
        assert!(XML.contains("<scripts/>"));
        let text = XML.replace("<scripts/>", &scripts);
        let path = write(&dir, "s.xml", text.as_bytes());
        let missing = dir.path("missing.xml");
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            &[path, missing],
        );
        assert!(plan.ok);
        assert!(
            plan.warnings
                .iter()
                .any(|w| *w == "missing.xml: the file isn't there. It will be left as it is."),
            "{:?}",
            plan.warnings
        );
        assert!(
            plan.warnings.iter().any(|w| w
                == "The user script mine.py (Instance 1) names vJoy 1, and the program doesn't change scripts. Check it yourself."),
            "{:?}",
            plan.warnings
        );
    }

    #[test]
    fn script_vjoy_numbers_match_the_python_pattern() {
        assert_eq!(
            script_vjoy_numbers("a = vjoy[1]; b = VJoy [ 12 ] . x; c = vjoy[x]"),
            vec![1, 12]
        );
        assert!(script_vjoy_numbers("vjoy[").is_empty());
    }

    // ---- Copy and Restore ----

    fn copy_rig(lib: &Library) -> (Rig<'_>, String) {
        let mut rig = Rig::new(lib);
        rig.sticks.plugged.push(B.to_owned());
        rig.sticks.known.push(("Stick B".to_owned(), B.to_owned()));
        let key = keep(
            lib,
            "Stick A",
            A,
            "DCS F-16",
            false,
            &["setup", "bindings"],
            None,
            "",
            &[],
        );
        (rig, key)
    }

    #[test]
    fn copy_puts_the_setup_on_the_stick_and_records_it() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let (rig, key) = copy_rig(&lib);
        let profile = write(&dir, "p.xml", XML.as_bytes());
        let r = rig.copier().copy(
            &key,
            "Stick B",
            B,
            &parts(&["setup", "bindings"]),
            std::slice::from_ref(&profile),
            &parts(&["Default"]),
        );
        assert!(r.ok, "{}", r.error);
        let calls = rig.build.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(
            (
                calls[0].name.as_str(),
                calls[0].trigger.as_str(),
                calls[0].reason.as_str()
            ),
            ("Stick B", "copy", "Autosave: before Copy from Stick A")
        );
        assert_eq!(calls[0].profiles, vec![profile.clone()]);
        // The module file once (no profile), then the wires into the profile.
        let applied = rig.packs.applied();
        assert_eq!(applied.len(), 2);
        assert_eq!(applied[0].items, vec!["in.checks", "in.names", "in.groups"]);
        assert!(!applied[0].profile);
        assert_eq!(applied[1].items, vec!["wire:Default"]);
        assert!(applied[1].profile);
        assert_eq!(applied[1].target_guid, B);
        assert_eq!(
            r.notes,
            vec!["Imported.", "Two lines.", "Bindings copied into 1 profile."]
        );
        assert_eq!(r.changed, vec![profile]);
        let setup = setup_of(&lib, &key);
        assert_eq!(setup.history.last().unwrap()["text"], "Copied to Stick B");
        let last = lib.last_change().unwrap();
        assert_eq!(last["op"], "copy");
        assert_eq!(last["label"], "Copy DCS F-16 to Stick B");
    }

    #[test]
    fn copy_refusals() {
        let dir = Dir::new();
        let lib = library(&dir, &["{BUILT-IN}"]);
        let (mut rig, key) = copy_rig(&lib);
        let p = parts(&["setup"]);
        let r = rig.copier().copy("nope", "Stick B", B, &p, &[], &[]);
        assert_eq!(r.error, "This saved setup isn't in the Device Library.");
        let r = rig.copier().copy(&key, "  ", B, &p, &[], &[]);
        assert_eq!(r.error, "Choose the stick to copy to.");
        let r = rig
            .copier()
            .copy(&key, "Stick B", "{BUILT-IN}", &p, &[], &[]);
        assert_eq!(
            r.error,
            "Stick B is an internal input, so Copy isn't available for it."
        );
        let r = rig.copier().copy(
            &key,
            "Stick C",
            "{CCCCCCCC-1111-2222-3333-444455556666}",
            &p,
            &[],
            &[],
        );
        assert_eq!(
            r.error,
            "Stick C isn't plugged in. You can only copy a setup to a stick that's plugged in right now."
        );
        let r = rig
            .copier()
            .copy(&key, "Stick B", B, &parts(&["nonsense"]), &[], &[]);
        assert_eq!(r.error, "Tick at least one part to copy.");
        // Only bindings and no profile: nothing of what was ticked.
        let r = rig.copier().copy(
            &key,
            "Stick B",
            B,
            &parts(&["bindings"]),
            &[],
            &parts(&["Default"]),
        );
        assert_eq!(r.error, "The saved setup has none of the parts you ticked.");
        // The autosave fails: nothing is changed.
        lock(&rig.build.fail).push("Stick B".to_owned());
        let r = rig.copier().copy(&key, "Stick B", B, &p, &[], &[]);
        assert_eq!(
            r.error,
            "The autosave of Stick B couldn't be kept (disk full), so nothing was changed."
        );
        assert!(rig.packs.applied().is_empty());
        assert!(lib.last_change().is_none());
        // The pack breaks: its error comes back with the autosave kept.
        lock(&rig.build.fail).clear();
        *lock(&rig.packs.fail_apply) = true;
        let r = rig.copier().copy(&key, "Stick B", B, &p, &[], &[]);
        assert!(!r.ok);
        assert_eq!((r.error.as_str(), r.autosaves.len()), ("the pack broke", 1));
        rig.sticks.plugged.clear();
        let r = rig.copier().copy(&key, "Stick B", B, &p, &[], &[]);
        assert_eq!(
            r.error,
            "Stick B isn't plugged in. You can only copy a setup to a stick that's plugged in right now."
        );
    }

    #[test]
    fn a_damaged_module_file_is_never_copied_to_another_stick() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let (rig, _) = copy_rig(&lib);
        let key = keep(
            &lib,
            "Stick A",
            A,
            "Broken",
            false,
            &["setup_damaged", "bindings"],
            None,
            "",
            &[],
        );
        let profile = write(&dir, "p.xml", XML.as_bytes());
        let r = rig.copier().copy(
            &key,
            "Stick B",
            B,
            &parts(&["setup", "device_map"]),
            &[],
            &[],
        );
        assert_eq!(
            r.error,
            "This saved setup's module file is damaged, so only its bindings can be copied."
        );
        let all = parts(&PARTS);
        let plan = rig.copier().plan_copy(
            &key,
            "Stick B",
            B,
            &all,
            std::slice::from_ref(&profile),
            &parts(&["Default"]),
        );
        assert!(plan.ok);
        assert!(plan.warnings.contains(
            &"This saved setup's module file is damaged, so only its bindings will copy."
                .to_owned()
        ));
        assert_eq!(plan.items, vec!["wire:Default"]);
        let r = rig
            .copier()
            .copy(&key, "Stick B", B, &all, &[profile], &parts(&["Default"]));
        assert!(r.ok, "{}", r.error);
        assert!(rig
            .packs
            .applied()
            .iter()
            .all(|a| a.items.iter().all(|i| i.starts_with("wire:"))));
    }

    #[test]
    fn the_autosave_before_a_restore_quotes_an_autosave_once() {
        assert_eq!(
            restore_reason("Evening"),
            "Autosave: before Restore of Evening"
        );
        assert_eq!(
            restore_reason("Autosave: before Import pack"),
            "Autosave: before Restore of \"before Import pack\""
        );
    }

    #[test]
    fn plan_copy_lists_what_the_target_lacks() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let (mut rig, key) = copy_rig(&lib);
        rig.packs.limits = Some(Controls::from([
            ("button".to_owned(), [1, 2].into()),
            ("axis".to_owned(), [1].into()),
            ("hat".to_owned(), [].into()),
        ]));
        rig.packs.checked = Controls::from([
            ("button".to_owned(), [1, 2, 3].into()),
            ("axis".to_owned(), [1, 2].into()),
            ("hat".to_owned(), [1].into()),
        ]);
        rig.packs.plan = WirePlan {
            left_out: vec!["Button 9".into()],
            modes: vec!["Default".into()],
            counts: HashMap::from([("Default".to_owned(), 4)]),
            missing_logical: vec![("button".into(), 3, "u".into())],
        };
        let profile = write(&dir, "pp.xml", XML.as_bytes());
        let plan = rig.copier().plan_copy(
            &key,
            "Stick B",
            B,
            &parts(&["setup", "bindings"]),
            &[profile],
            &parts(&["Default"]),
        );
        assert!(plan.ok);
        assert_eq!(
            plan.warnings,
            vec![
                "Stick B doesn't have these controls, so they won't copy: Button 3, Y Axis, Hat 1.",
                "Bindings for controls that Stick B doesn't have won't be copied: Button 9.",
            ]
        );
        assert_eq!(
            plan.notes,
            vec!["These bindings send to Logical Device inputs that aren't in pp: Button 3."]
        );
        assert_eq!(
            plan.modes,
            vec![ModeCount {
                name: "Default".into(),
                count: 4
            }]
        );
        assert_eq!(
            (plan.target.as_str(), plan.source.as_str()),
            ("Stick B", "Stick A")
        );
        assert_eq!(
            plan.items,
            vec!["in.checks", "in.names", "in.groups", "wire:Default"]
        );
        // Limits not known: said.
        rig.packs.limits = None;
        rig.packs.plan = WirePlan::default();
        let plan = rig
            .copier()
            .plan_copy(&key, "Stick B", B, &parts(&["setup"]), &[], &[]);
        assert_eq!(
            plan.warnings,
            vec!["The program can't tell which controls Stick B has, so it couldn't check the bindings."]
        );
    }

    #[test]
    fn copying_a_devices_current_settings_builds_a_pack_per_profile() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let (rig, _) = copy_rig(&lib);
        let dev_key = lib
            .devices()
            .into_iter()
            .find(|d| d.name == "Stick A")
            .unwrap()
            .key;
        *lock(&rig.build.current) = Some(CurrentPack {
            data: GMAP.to_vec(),
            holds: parts(&["setup", "bindings"]),
            modes: parts(&["Default"]),
        });
        let profile = write(&dir, "p.xml", XML.as_bytes());
        let both = parts(&["setup", "bindings"]);
        let plan = rig.copier().plan_copy(
            &dev_key,
            "Stick B",
            B,
            &both,
            std::slice::from_ref(&profile),
            &parts(&["Default"]),
        );
        assert!(plan.ok, "{}", plan.error);
        assert_eq!(plan.holds, Some(both.clone()));
        assert_eq!(plan.source_modes, Some(parts(&["Default"])));
        let r = rig.copier().copy(
            &dev_key,
            "Stick B",
            B,
            &both,
            &[profile],
            &parts(&["Default"]),
        );
        assert!(r.ok, "{}", r.error);
        let applied = rig.packs.applied();
        assert_eq!(applied.len(), 2);
        assert_eq!(applied[1].items, vec!["wire:Default"]);
        // No line in a saved setup's log for current settings; the label names the device.
        assert_eq!(
            lib.last_change().unwrap()["label"],
            "Copy Stick A to Stick B"
        );
        // The stick can't be copied onto itself.
        let r = rig
            .copier()
            .copy(&dev_key, "Stick A", A, &parts(&["setup"]), &[], &[]);
        assert!(!r.ok);
    }

    #[test]
    fn restore_to_this_stick_takes_every_held_part_and_names_missing_profiles() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib);
        rig.sticks.plugged.push(A.to_owned());
        rig.sticks.known.push(("Stick A".to_owned(), A.to_owned()));
        let there = write(&dir, "there.xml", XML.as_bytes());
        let gone = dir.path("gone.xml");
        let key = keep(
            &lib,
            "Stick A",
            A,
            "Evening",
            false,
            &["setup", "calibration", "bindings"],
            None,
            "",
            &[there, gone],
        );
        let r = rig.copier().restore_to_stick(&key);
        assert!(r.ok, "{}", r.error);
        assert_eq!(
            rig.build.calls()[0].reason,
            "Autosave: before Restore of Evening"
        );
        // The image comes back with a restore (10 S62), calibration too.
        let applied = rig.packs.applied();
        assert_eq!(
            applied[0].items,
            vec![
                "in.checks",
                "in.names",
                "in.groups",
                "in.image",
                "in.calibration"
            ]
        );
        assert_eq!(applied[1].items, vec!["wire:Default", "wire:Landing"]);
        assert_eq!(
            r.warnings,
            vec!["The profiles this setup came from are no longer there, so their bindings weren't restored: gone."]
        );
        assert_eq!(
            setup_of(&lib, &key).history.last().unwrap()["text"],
            "Restored to Stick A"
        );
        assert_eq!(
            lib.last_change().unwrap()["label"],
            "Restore Evening to Stick A"
        );
        // Not plugged in.
        rig.sticks.plugged.clear();
        let r = rig.copier().restore_to_stick(&key);
        assert_eq!(
            r.error,
            "Stick A isn't plugged in. You can only restore a saved setup to its stick while that stick is plugged in."
        );
        // A damaged module file and no bindings.
        let bad = keep(
            &lib,
            "Stick A",
            A,
            "Bad",
            false,
            &["setup_damaged"],
            None,
            "",
            &[],
        );
        rig.sticks.plugged.push(A.to_owned());
        assert_eq!(
            rig.copier().restore_to_stick(&bad).error,
            "This saved setup's module file is damaged and it has no bindings, so there's nothing to restore."
        );
        assert_eq!(
            rig.copier().restore_to_stick("nope").error,
            "This saved setup isn't in the Device Library."
        );
    }

    #[test]
    fn restore_of_a_built_in_input_needs_no_plugged_in_stick() {
        let dir = Dir::new();
        let lib = library(&dir, &["{BUILT-IN}"]);
        let rig = Rig::new(&lib);
        let there = write(&dir, "there.xml", XML.as_bytes());
        let key = keep(
            &lib,
            "Logical Device",
            "{BUILT-IN}",
            "Kept",
            false,
            &["setup", "bindings"],
            None,
            "",
            &[there],
        );
        let r = rig.copier().restore_to_stick(&key);
        assert!(r.ok, "{}", r.error);
        let calls = rig.build.calls();
        assert_eq!(calls[0].reason, "Autosave: before Restore of Kept");
        assert_eq!(calls[0].trigger, "copy");
        assert_eq!(
            lib.last_change().unwrap()["label"],
            "Restore Kept to Logical Device"
        );
        assert_eq!(r.autosaves.len(), 1);
    }

    // ---- Undo ----

    #[test]
    fn undo_with_nothing_to_undo_and_with_a_gone_autosave() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        assert_eq!(rig.copier().undo_last().error, "There's nothing to undo.");
        lib.set_last_change("copy", &["set-nope".to_owned()], "x", None, false);
        assert_eq!(
            rig.copier().undo_last().error,
            "An autosave this needs is no longer in the Device Library, so nothing was put back."
        );
    }

    #[test]
    fn undo_puts_the_module_file_back_exactly_and_flips_the_redo_flag() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let there = write(&dir, "there.xml", XML.as_bytes());
        let key = keep(
            &lib,
            "Stick A",
            A,
            "Autosave: before Copy from X",
            true,
            &["setup", "bindings"],
            Some(&["setup", "bindings"]),
            "module.json",
            &[there],
        );
        lib.set_last_change(
            "copy",
            std::slice::from_ref(&key),
            "Copy X to Stick A",
            None,
            false,
        );
        let r = rig.copier().undo_last();
        assert!(r.ok, "{}", r.error);
        // Its own autosave first.
        assert_eq!(rig.build.calls()[0].reason, "Autosave: before Undo");
        assert_eq!(rig.build.calls()[0].trigger, "copy");
        // The module file exactly as the pack kept it, and the picture beside it.
        let module = lock(&rig.sticks.modules).get("Stick A").cloned().unwrap();
        assert_eq!(module, exact_module_bytes(GMAP, "module.json").unwrap());
        assert_eq!(
            lock(&rig.sticks.pictures)
                .get("Stick A/pictures/photo.png")
                .cloned()
                .unwrap(),
            exact_folder_files(GMAP)["pictures/photo.png"]
        );
        assert!(r
            .notes
            .contains(&"Restored Stick A's module file.".to_owned()));
        // The bindings: every pack mode into the profile it came from.
        assert!(rig
            .packs
            .applied()
            .iter()
            .any(|a| a.items == vec!["wire:Default", "wire:Landing"] && a.profile));
        // Undo is a change too: the Edit item reads Redo.
        let last = lib.last_change().unwrap();
        assert_eq!(last["label"], "Copy X to Stick A");
        assert_eq!(last["undone"], true);
        assert_ne!(last["autosaves"], serde_json::json!([key]));
    }

    #[test]
    fn undo_removes_a_module_file_the_stick_did_not_have() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        lock(&rig.sticks.modules).insert("Stick A".to_owned(), b"{}".to_vec());
        let key = keep(
            &lib,
            "Stick A",
            A,
            "Autosave: before X",
            true,
            &["bindings"],
            Some(&["setup"]),
            "",
            &[],
        );
        lib.set_last_change("copy", &[key], "X", None, false);
        let r = rig.copier().undo_last();
        assert!(r.ok, "{}", r.error);
        assert!(!lock(&rig.sticks.modules).contains_key("Stick A"));
        assert!(r
            .notes
            .contains(&"Removed Stick A's module file, because it had none before.".to_owned()));
    }

    /// The (type, id) of each of a device's inputs in a saved profile.
    fn where_of(bytes: &[u8], device: &str) -> Vec<(String, String)> {
        let text = String::from_utf8_lossy(bytes);
        let model = ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap();
        let mut v: Vec<(String, String)> = model
            .inputs()
            .filter(|i| i.device_id == device)
            .map(|i| (i.input_type.clone(), i.input_id.clone()))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn undo_of_a_swap_swaps_the_bindings_back_with_the_recorded_controls() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let has_a: Controls = Controls::from([
            ("button".to_owned(), [1, 2, 3, 4, 5].into()),
            ("axis".to_owned(), [1, 2, 3].into()),
            ("hat".to_owned(), [1].into()),
        ]);
        let has_b: Controls = Controls::from([
            ("button".to_owned(), [1, 2, 3, 4, 5, 6].into()),
            ("axis".to_owned(), [1, 2].into()),
            ("hat".to_owned(), [1].into()),
        ]);
        // The profile as the swap left it: swapped here the way the Swap code does.
        let path = write(&dir, "sw.xml", XML.as_bytes());
        let swapped = rig
            .profiles
            .batch(std::slice::from_ref(&path), "swap", &mut |p, _| {
                p.swap_devices(LEFT_ID, RIGHT_ID, Some((&has_a, &has_b)))
                    .unwrap();
                BatchAnswer::done()
            });
        assert_eq!(swapped.changed.len(), 1);
        let before = where_of(XML.as_bytes(), LEFT_ID);
        assert_ne!(where_of(&fs::read(&path).unwrap(), LEFT_ID), before);
        let k1 = keep(
            &lib,
            "Left stick",
            LEFT_ID,
            "Autosave: before Swap with Right stick",
            true,
            &["setup"],
            Some(&["setup"]),
            "",
            &[],
        );
        let k2 = keep(
            &lib,
            "Right stick",
            RIGHT_ID,
            "Autosave: before Swap with Left stick",
            true,
            &["setup"],
            Some(&["setup"]),
            "",
            &[],
        );
        let detail = serde_json::json!({
            "first": ["Left stick", LEFT_ID], "second": ["Right stick", RIGHT_ID],
            "parts": ["bindings"], "profiles": [path],
            "has": [{"button": [1,2,3,4,5], "axis": [1,2,3], "hat": [1]},
                    {"button": [1,2,3,4,5,6], "axis": [1,2], "hat": [1]}],
        });
        lib.set_last_change(
            "swap",
            &[k1, k2],
            "Swap Left stick with Right stick",
            Some(detail),
            false,
        );
        let r = rig.copier().undo_last();
        assert!(r.ok, "{}", r.error);
        // As Python: the batch's notes aren't part of the answer, the changed profile is.
        assert_eq!(r.changed, vec![path.clone()]);
        assert_eq!(where_of(&fs::read(&path).unwrap(), LEFT_ID), before);
        // Both sticks autosaved first, and the redo detail names only the profile put back.
        let calls = rig.build.calls();
        assert_eq!(
            calls.iter().map(|c| c.reason.as_str()).collect::<Vec<_>>(),
            vec!["Autosave: before Undo"; 2]
        );
        let last = lib.last_change().unwrap();
        assert_eq!(last["op"], "swap");
        assert_eq!(last["undone"], true);
        assert_eq!(last["detail"]["profiles"], serde_json::json!([path]));
    }

    // ---- Undo and Redo after Save Profile As (10 S41, LIB-UNDO-SAVE-AS) ----

    /// Files as `DiskProfiles` has them, with the batches asked of it written down; "" is the
    /// open, never-saved profile only when `blank_is_open` (it was saved since when not).
    struct Spy {
        inner: DiskProfiles,
        batches: std::sync::Mutex<Vec<Vec<String>>>,
        blank_is_open: bool,
    }

    impl Spy {
        fn new(blank_is_open: bool) -> Spy {
            Spy {
                inner: DiskProfiles::default(),
                batches: std::sync::Mutex::new(Vec::new()),
                blank_is_open,
            }
        }
        fn batches(&self) -> Vec<Vec<String>> {
            lock(&self.batches).clone()
        }
    }

    impl ProfilePort for Spy {
        fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
            self.inner.read(path, f)
        }
        fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
            lock(&self.batches).push(paths.to_vec());
            self.inner.batch(paths, label, change)
        }
        fn exists(&self, stored: &str) -> bool {
            self.inner.exists(stored)
        }
        fn is_the_open_profile(&self, path: &str) -> bool {
            !path.is_empty() || self.blank_is_open
        }
    }

    /// A Copy or Change vJoy Output (`op`) of Stick A over `profiles`, as the last change.
    fn kept_change(lib: &Library, op: &str, profiles: &[String]) -> String {
        let key = keep(
            lib,
            "Stick A",
            A,
            "Autosave: before X",
            true,
            &["setup", "bindings"],
            Some(&["setup", "bindings"]),
            "module.json",
            profiles,
        );
        lib.set_last_change(op, std::slice::from_ref(&key), "X to Stick A", None, false);
        key
    }

    /// A Swap of Left and Right as it stands after it ran over `files` (swapped here the
    /// way the Swap code does); the change records only the first file, as the profile that
    /// was open. Returns the bindings before the swap.
    fn swapped_change(lib: &Library, rig: &Rig, files: &[String]) -> Vec<(String, String)> {
        let has_a: Controls = Controls::from([
            ("button".to_owned(), [1, 2, 3, 4, 5].into()),
            ("axis".to_owned(), [1, 2, 3].into()),
            ("hat".to_owned(), [1].into()),
        ]);
        let has_b: Controls = Controls::from([
            ("button".to_owned(), [1, 2, 3, 4, 5, 6].into()),
            ("axis".to_owned(), [1, 2].into()),
            ("hat".to_owned(), [1].into()),
        ]);
        let swapped = rig.profiles.batch(files, "swap", &mut |p, _| {
            p.swap_devices(LEFT_ID, RIGHT_ID, Some((&has_a, &has_b)))
                .unwrap();
            BatchAnswer::done()
        });
        assert_eq!(swapped.changed.len(), files.len());
        let mut keys = Vec::new();
        for (name, guid, other) in [
            ("Left stick", LEFT_ID, "Right stick"),
            ("Right stick", RIGHT_ID, "Left stick"),
        ] {
            keys.push(keep(
                lib,
                name,
                guid,
                &format!("Autosave: before Swap with {other}"),
                true,
                &["setup"],
                Some(&["setup"]),
                "",
                &[],
            ));
        }
        let detail = serde_json::json!({
            "first": ["Left stick", LEFT_ID], "second": ["Right stick", RIGHT_ID],
            "parts": ["bindings"], "profiles": [files[0]],
            "has": [{"button": [1,2,3,4,5], "axis": [1,2,3], "hat": [1]},
                    {"button": [1,2,3,4,5,6], "axis": [1,2], "hat": [1]}],
        });
        lib.set_last_change(
            "swap",
            &keys,
            "Swap Left stick with Right stick",
            Some(detail),
            false,
        );
        where_of(XML.as_bytes(), LEFT_ID)
    }

    fn left_of(path: &str) -> Vec<(String, String)> {
        where_of(&fs::read(path).unwrap(), LEFT_ID)
    }

    #[test]
    fn undo_of_a_swap_follows_the_profile_saved_under_another_name() {
        // Old code: Undo changed only the file the swap recorded; the open profile (saved
        // as another file since) kept the swap while the window said it was undone.
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, pb) = (
            write(&dir, "sw.xml", XML.as_bytes()),
            write(&dir, "sw-after.xml", XML.as_bytes()),
        );
        let before = swapped_change(&lib, &rig, &[pa.clone(), pb.clone()]);
        let swapped = left_of(&pb);
        assert_ne!(swapped, before);
        // Save Profile As: the open profile is sw-after.xml now.
        assert!(lib.note_profile_renamed(&pa, &pb).ok);
        let r = rig.copier().undo_last();
        assert!(r.ok, "{}", r.error);
        assert_eq!(left_of(&pa), before);
        assert_eq!(left_of(&pb), before, "the renamed profile is put back too");
        assert_eq!(r.changed, vec![pa.clone(), pb.clone()]);
        assert!(r.failed.is_empty() && r.warnings.is_empty(), "{r:?}");
        // The message names the profiles, as one builder says it.
        assert!(
            r.notes
                .contains(&"Bindings put back in sw and sw-after.".to_owned()),
            "{:?}",
            r.notes
        );
        // Undo's own autosave covers both, so Redo reaches both.
        for call in rig.build.calls() {
            assert_eq!(call.profiles, vec![pa.clone(), pb.clone()]);
        }
        // Redo (Undo of the Undo) swaps both again, each once.
        let again = rig.copier().undo_last();
        assert!(again.ok, "{}", again.error);
        assert_eq!(left_of(&pa), swapped);
        assert_eq!(left_of(&pb), swapped);
    }

    #[test]
    fn undo_follows_a_chain_of_renames_and_skips_a_file_that_is_gone() {
        // Old code: only the first name was put back. b was never kept as a file.
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, pb, pc) = (
            dir.path("sw.xml"),
            dir.path("sw-b.xml"),
            write(&dir, "sw-c.xml", XML.as_bytes()),
        );
        write(&dir, "sw.xml", XML.as_bytes());
        let before = swapped_change(&lib, &rig, &[pa.clone(), pc.clone()]);
        lib.note_profile_renamed(&pa, &pb);
        lib.note_profile_renamed(&pb, &pc);
        let r = rig.copier().undo_last();
        assert!(r.ok, "{}", r.error);
        assert_eq!(left_of(&pa), before);
        assert_eq!(left_of(&pc), before);
        assert!(r.failed.is_empty() && r.warnings.is_empty(), "{r:?}");
        assert_eq!(r.changed, vec![pa, pc]);
        assert!(r
            .notes
            .contains(&"Bindings put back in sw and sw-c.".to_owned()));
    }

    #[test]
    fn undo_follows_three_names_in_words_and_never_lists_a_name_twice() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let files: Vec<String> = ["sw.xml", "sw-b.xml", "sw-c.xml"]
            .iter()
            .map(|n| write(&dir, n, XML.as_bytes()))
            .collect();
        let before = swapped_change(&lib, &rig, &files);
        lib.note_profile_renamed(&files[0], &files[1]);
        lib.note_profile_renamed(&files[1], &files[2]);
        // A second record of the same rename adds nothing.
        lib.note_profile_renamed(&files[0], &files[1]);
        let r = rig.copier().undo_last();
        assert!(r.ok, "{}", r.error);
        for f in &files {
            assert_eq!(left_of(f), before);
        }
        assert_eq!(r.changed, files);
        assert!(r
            .notes
            .contains(&"Bindings put back in sw, sw-b and sw-c.".to_owned()));
    }

    #[test]
    fn undo_of_a_copy_and_of_change_output_follows_a_save_as() {
        // Old code: the batch and Undo's autosave listed only the path the autosave kept.
        for op in ["copy", "output"] {
            let dir = Dir::new();
            let lib = library(&dir, &[]);
            let rig = Rig::new(&lib);
            let (pa, pb) = (
                write(&dir, "a.xml", XML.as_bytes()),
                write(&dir, "b.xml", XML.as_bytes()),
            );
            kept_change(&lib, op, std::slice::from_ref(&pa));
            lib.note_profile_renamed(&pa, &pb);
            let spy = Spy::new(true);
            let r = rig.copier_over(&spy).undo_last();
            assert!(r.ok, "{op}: {}", r.error);
            assert_eq!(spy.batches(), vec![vec![pa.clone(), pb.clone()]], "{op}");
            assert_eq!(rig.build.calls()[0].profiles, vec![pa, pb], "{op}");
        }
    }

    #[test]
    fn undo_after_a_first_save_goes_to_the_new_file_and_leaves_the_blank_name() {
        // Old code: "" was asked for, a file that never existed: a failure, the profile unchanged.
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let pb = write(&dir, "first.xml", XML.as_bytes());
        kept_change(&lib, "copy", &[String::new()]);
        lib.note_profile_renamed("", &pb);
        let spy = Spy::new(false);
        let r = rig.copier_over(&spy).undo_last();
        assert!(r.ok, "{}", r.error);
        assert_eq!(spy.batches(), vec![vec![pb.clone()]]);
        assert_eq!(rig.build.calls()[0].profiles, vec![pb]);
        // While "" is still the open, never-saved profile, it stays.
        let dir2 = Dir::new();
        let lib2 = library(&dir2, &[]);
        let rig2 = Rig::new(&lib2);
        let pb2 = write(&dir2, "first.xml", XML.as_bytes());
        kept_change(&lib2, "copy", &[String::new()]);
        lib2.note_profile_renamed("", &pb2);
        let spy2 = Spy::new(true);
        rig2.copier_over(&spy2).undo_last();
        assert_eq!(spy2.batches(), vec![vec![String::new(), pb2]]);
    }

    #[test]
    fn only_renames_made_after_the_change_are_followed() {
        // Old code: none were. A rename before the change is another profile's history.
        let dir = Dir::new();
        let (lib, clock) = library_clocked(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, py, pz) = (
            write(&dir, "a.xml", XML.as_bytes()),
            write(&dir, "y.xml", XML.as_bytes()),
            write(&dir, "z.xml", XML.as_bytes()),
        );
        lib.note_profile_renamed(&pa, &py);
        clock.step(std::time::Duration::from_secs(10));
        kept_change(&lib, "copy", std::slice::from_ref(&pa));
        clock.step(std::time::Duration::from_secs(10));
        lib.note_profile_renamed(&pa, &pz);
        let spy = Spy::new(true);
        let r = rig.copier_over(&spy).undo_last();
        assert!(r.ok, "{}", r.error);
        assert_eq!(spy.batches(), vec![vec![pa, pz]]);
    }

    #[test]
    fn the_history_windows_copy_of_a_change_follows_the_records_too() {
        // The History window hands undo_change the change it kept; its "at" decides.
        let dir = Dir::new();
        let (lib, clock) = library_clocked(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, pb) = (
            write(&dir, "a.xml", XML.as_bytes()),
            write(&dir, "b.xml", XML.as_bytes()),
        );
        kept_change(&lib, "copy", std::slice::from_ref(&pa));
        let kept = lib.last_change().unwrap();
        clock.step(std::time::Duration::from_secs(5));
        lib.note_profile_renamed(&pa, &pb);
        lib.set_last_change("copy", &["set-other".to_owned()], "newer", None, false);
        let spy = Spy::new(true);
        let r = rig.copier_over(&spy).undo_change(Some(&kept));
        assert!(r.ok, "{}", r.error);
        assert_eq!(spy.batches(), vec![vec![pa, pb]]);
    }

    #[test]
    fn restore_by_hand_does_not_follow_a_rename() {
        // Not a change to undo: the autosave goes back onto the profiles it names.
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, pb) = (
            write(&dir, "a.xml", XML.as_bytes()),
            write(&dir, "b.xml", XML.as_bytes()),
        );
        let key = kept_change(&lib, "copy", std::slice::from_ref(&pa));
        lib.note_profile_renamed(&pa, &pb);
        let spy = Spy::new(true);
        let r = rig.copier_over(&spy).restore(&key);
        assert!(r.ok, "{}", r.error);
        assert_eq!(spy.batches(), vec![vec![pa]]);
    }

    #[test]
    fn the_words_after_an_undo_name_the_profiles_or_say_none_could_be_changed() {
        let mut out = OpResult::good();
        out.changed = vec![
            String::new(),
            "C:\\p\\v2.xml".to_owned(),
            "C:\\q\\v2-after.xml".to_owned(),
        ];
        Copier::say_bindings(&mut out);
        assert_eq!(
            out.notes,
            vec!["Bindings put back in Untitled, v2 and v2-after."]
        );
        let mut one = OpResult::good();
        one.changed = vec!["C:\\p\\v2.xml".to_owned()];
        Copier::say_bindings(&mut one);
        assert_eq!(one.notes, vec!["Bindings put back in v2."]);
        let mut none = OpResult::good();
        none.failed = vec!["C:\\p\\v2.xml".to_owned()];
        Copier::say_bindings(&mut none);
        assert!(none.notes.is_empty());
        assert_eq!(
            none.warnings,
            vec!["No profile's bindings could be put back."]
        );
    }

    #[test]
    fn a_rename_survives_a_restart_and_the_same_path_leaves_no_record() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        assert!(lib.note_profile_renamed("C:\\p\\a.xml", "C:\\p\\a.xml").ok);
        assert!(lib.profile_renames_since("").is_empty());
        assert!(lib.note_profile_renamed("", "C:\\p\\a.xml").ok);
        let again = library(&dir, &[]);
        assert_eq!(
            again.profile_renames_since(""),
            vec![(String::new(), "C:\\p\\a.xml".to_owned())]
        );
    }

    #[test]
    fn undo_of_a_swap_that_isnt_recorded_fully_is_refused() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let k1 = keep(
            &lib,
            "Left stick",
            LEFT_ID,
            "Autosave: x",
            true,
            &["setup"],
            Some(&["setup"]),
            "",
            &[],
        );
        lib.set_last_change(
            "swap",
            &[k1],
            "Swap",
            Some(serde_json::json!({"first": ["a"]})),
            false,
        );
        assert_eq!(
            rig.copier().undo_last().error,
            "The swap wasn't recorded completely, so it can't be undone and nothing was put back."
        );
    }

    #[test]
    fn with_folder_adds_the_folder_exactly_and_names_the_module_file() {
        let head = PackMembers {
            members: vec![("gmap.json".to_owned(), b"{}".to_vec())],
        }
        .write()
        .unwrap();
        let files = vec![
            ("device.json".to_owned(), b"id".to_vec()),
            ("module.json".to_owned(), b"mod".to_vec()),
            ("pictures/a.png".to_owned(), b"png".to_vec()),
        ];
        let (bytes, exact) = with_folder(&head, &files).unwrap();
        assert_eq!(
            exact,
            Some(("exact/module.json".to_owned(), b"mod".to_vec()))
        );
        assert_eq!(exact_module_bytes(&bytes, "module.json").unwrap(), b"mod");
        let kept = exact_folder_files(&bytes);
        assert_eq!(
            kept.keys().map(String::as_str).collect::<Vec<_>>(),
            vec!["device.json", "module.json", "pictures/a.png"]
        );
        // A folder with no module file gives none.
        assert_eq!(with_folder(&head, &files[..1]).unwrap().1, None);
        // The golden pack's own folder reads back the same way.
        assert_eq!(exact_folder_files(GMAP).len(), 3);
        assert!(with_folder(b"not a zip", &files).is_err());
    }

    #[test]
    fn module_items_and_wire_items_follow_the_parts() {
        let ids: Vec<String> = parts(&[
            "in.checks",
            "in.layout",
            "pic:a.png",
            "in.logical",
            "in.mapview",
            "in.image",
        ]);
        assert_eq!(
            module_items(&ids, &parts(&["setup"]), false, false),
            vec!["in.checks"]
        );
        assert_eq!(
            module_items(&ids, &parts(&["device_map"]), false, false),
            vec!["in.layout", "pic:a.png"]
        );
        assert_eq!(
            module_items(&ids, &parts(&["device_map"]), true, false),
            vec![
                "in.layout",
                "pic:a.png",
                "in.logical",
                "in.mapview",
                "in.image"
            ]
        );
        assert_eq!(
            wire_items(&parts(&["A", "B"]), &parts(&["setup"]), None),
            Vec::<String>::new()
        );
        assert_eq!(
            wire_items(
                &parts(&["A", "B"]),
                &parts(&["bindings"]),
                Some(&parts(&["B"]))
            ),
            vec!["wire:B"]
        );
        assert_eq!(profile_name("C:\\x\\My profile.xml"), "My profile");
        assert_eq!(profile_name(""), "Untitled");
        assert!(uid("{97B77B40-07D8-11F0-8028-444553540000}").is_some());
        assert!(uid("nope").is_none());
    }

    // ---- Change vJoy Output moves every action that names the vJoy (10 S30, decision 18) ----

    fn model_of(path: &str) -> ProfileModel {
        let bytes = fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap()
    }

    /// The macro action of Button 4 in the test profiles, as text.
    fn macro_block(text: &str) -> (usize, usize) {
        let start = text
            .find("<action id=\"461a20a6-dcbb-4edd-aeb5-928c308e525f\" type=\"macro\">")
            .unwrap();
        let end = start + text[start..].find("</action>").unwrap() + "</action>".len();
        (start, end)
    }

    /// CO1_IN where Button 4's only use of vJoy 1 is a vJoy Condition (button 3).
    fn condition_only_profile() -> String {
        let text = String::from_utf8(CO1_IN.to_vec()).unwrap();
        let (start, end) = macro_block(&text);
        let condition = concat!(
            "<action id=\"461a20a6-dcbb-4edd-aeb5-928c308e525f\" type=\"condition\">",
            "<property type=\"string\"><name>logical-operator</name><value>all</value></property>",
            "<condition>",
            "<property type=\"string\"><name>condition-type</name><value>vjoy</value></property>",
            "<comparator>",
            "<property type=\"string\"><name>comparator-type</name><value>pressed</value></property>",
            "<property type=\"bool\"><name>is-pressed</name><value>True</value></property>",
            "<property type=\"string\"><name>test</name><value>pressed</value></property>",
            "</comparator>",
            "<property type=\"int\"><name>vjoy-id</name><value>1</value></property>",
            "<property type=\"input_type\"><name>input-type</name><value>button</value></property>",
            "<property type=\"int\"><name>input-id</name><value>3</value></property>",
            "</condition>",
            "<property type=\"string\"><name>action-label</name><value>Condition</value></property>",
            "<property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>",
            "</action>"
        );
        format!("{}{condition}{}", &text[..start], &text[end..])
    }

    /// What the stick's inputs use of each vJoy: (vjoy, sends).
    fn vjoy_uses(model: &ProfileModel, uid: &str) -> Vec<(i64, bool)> {
        let mut uses: Vec<(i64, bool)> = vjoy_actions(model, uid)
            .iter()
            .map(|u| (u.vjoy, u.sends))
            .collect();
        uses.sort_unstable();
        uses.dedup();
        uses
    }

    /// Old code: Button 4's macro stayed on vJoy 1, was not counted ("8 inputs") and was only
    /// warned about. Now its steps move and it is counted.
    #[test]
    fn change_output_moves_the_macro_steps_and_counts_the_input() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let path = write(&dir, "m1.xml", CO1_IN);
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert_eq!(plan.rows[0].inputs, 9);
        assert!(
            !plan.warnings.iter().any(|w| w.starts_with("The macro on")),
            "{:?}",
            plan.warnings
        );
        let result = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert!(result.ok, "{}", result.error);
        assert_eq!(result.notes, vec!["m1: 9 inputs of Left stick changed."]);
        let after = vjoy_uses(&model_of(&path), LEFT_ID);
        assert!(after.iter().all(|(v, _)| *v == 2), "{after:?}");
    }

    /// Old code: an input whose only use of the vJoy was a Condition was never found.
    #[test]
    fn change_output_moves_a_vjoy_condition_and_counts_its_input() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib);
        // A Condition reads the control, so it needs no claim.
        rig.sticks.unclaimed = Some((2, 3));
        let path = write(&dir, "c1.xml", condition_only_profile().as_bytes());
        assert!(vjoy_uses(&model_of(&path), LEFT_ID).contains(&(1, false)));
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert_eq!(plan.rows[0].inputs, 9);
        assert!(
            !plan.warnings.iter().any(|w| w.contains("Button 3")),
            "{:?}",
            plan.warnings
        );
        let result = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        assert!(result.ok, "{}", result.error);
        assert_eq!(result.notes, vec!["c1: 9 inputs of Left stick changed."]);
        let after = vjoy_uses(&model_of(&path), LEFT_ID);
        assert!(after.contains(&(2, false)), "{after:?}");
        assert!(after.iter().all(|(v, _)| *v == 2), "{after:?}");
    }

    /// Old code: what a Macro step sends was never checked against the output module's claim.
    #[test]
    fn plan_output_warns_when_a_macro_step_sends_to_an_unclaimed_control() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib);
        rig.sticks.unclaimed = Some((2, 16));
        let path = write(&dir, "m2.xml", CO1_IN);
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            false,
            std::slice::from_ref(&path),
        );
        let want = "Button 4 (Default) would send to vJoy 2 Button 16, which vJoy 2's output module doesn't claim, so it would send nothing.";
        assert!(
            plan.warnings.iter().any(|w| w == want),
            "{:?}",
            plan.warnings
        );
    }

    /// Old code: with the swap, the other stick's macro was only warned about and not counted
    /// ("3 inputs"); now it is counted and moved back.
    #[test]
    fn change_output_swap_moves_the_other_sticks_macro_back() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let text = String::from_utf8(CO2_IN.to_vec()).unwrap();
        let (start, end) = macro_block(&text);
        let to_two = replace_after(
            &text[start..end],
            "<name>vjoy-id</name>",
            "<value>1</value>",
            "<value>2</value>",
        );
        // Button 4 of the left stick becomes a macro-only input of the other stick on vJoy 2.
        let text = format!("{}{to_two}{}", &text[..start], &text[end..]);
        let at = text.find("<input-id>4</input-id>").unwrap();
        let from = text[..at].rfind(LEFT_ID).unwrap();
        let text = format!(
            "{}{OTHER_ID}{}",
            &text[..from],
            &text[from + LEFT_ID.len()..]
        );
        let path = write(&dir, "m3.xml", text.as_bytes());
        let plan = rig.copier().plan_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            true,
            std::slice::from_ref(&path),
        );
        assert_eq!(plan.others.len(), 1);
        assert_eq!(plan.others[0].inputs, 4);
        assert!(
            !plan.warnings.iter().any(|w| w.starts_with("The macro on")),
            "{:?}",
            plan.warnings
        );
        let result = rig.copier().change_output(
            "Left stick",
            LEFT_ID,
            &moves(&[(1, 2)]),
            true,
            std::slice::from_ref(&path),
        );
        assert!(result.ok, "{}", result.error);
        let other = vjoy_uses(&model_of(&path), OTHER_ID);
        assert!(other.iter().all(|(v, _)| *v == 1), "{other:?}");
    }

    /// In every `<name>{name}</name>` property of the block, `from` becomes `to`.
    fn replace_after(block: &str, name: &str, from: &str, to: &str) -> String {
        let mut out = String::new();
        let mut rest = block;
        while let Some(at) = rest.find(name) {
            let after = at + name.len();
            let Some(v) = rest[after..].find(from) else {
                break;
            };
            out.push_str(&rest[..after + v]);
            out.push_str(to);
            rest = &rest[after + v + from.len()..];
        }
        out.push_str(rest);
        out
    }
}
