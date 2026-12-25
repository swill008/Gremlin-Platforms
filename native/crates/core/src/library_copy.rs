// SPDX-License-Identifier: GPL-3.0-only

//! Copy to Another Stick, Make Active, Change vJoy Output and Undo for the Device Library
//! (10 S22-S25, S30-S33, S41, S81, S82). No UI.
//!
//! The orchestration is here, line for line; what is not in Rust yet is behind small
//! traits the app implements (and tests fake):
//!
//! - [`ProfilePort`]: the open profile and saved profiles (`library_profiles.Batch`).
//!   [`DiskProfiles`] is the file-only version (saved profiles, no open one).
//! - [`PackPort`]: Device Pack import (the pack apply, the wires plan,
//!   `pack_item_ids`, the pack reader, the device limits), RUST-PACK-IMPORT.
//! - [`BuildPort`]: what builds a stick's `.gmap` (the autosave with the keep,
//!   the build, the part reader, the contents, the folder copy, `current_pack`).
//! - [`StickPort`]: the device class, the live device list and the module store.
//!
//! `library.module_bytes` / `folder_files` (Undo) are ported here. Change vJoy Output moves
//! what an action names through `pack_refs::rewrite` (10 S30).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Map, Value};

use crate::device_pack::{Facts, PackWorld, Selection};
use crate::device_zip::WIRES_ENTRY;
use crate::event::InputType;
use crate::fingerprint::stored_guid_key;
use crate::library::{
    built_in_refusal, setup_title, Active, DeviceRow, LibResult, Library, SetupDraft, SetupRow,
    NAME_LIMIT, PARTS, TRIGGERS,
};
use crate::library_made::{
    change_detail, ActiveMove, KeptEdits, Made, Replaced, TakenBack, WasActive,
};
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
/// Put back by Undo too (a Copy leaves them cleared, as the pack window does).
const MAP_SETTINGS: [&str; 2] = ["in.mapview", "in.print"];
const LOGICAL_ITEM: &str = "in.logical";
const OSC_ITEM: &str = "in.osc";
/// The device's own uploaded picture (03 S52).
const IMAGE_ITEM: &str = "in.image";
const MODULE_PARTS: [&str; 4] = ["setup", "device_map", "appearance", "calibration"];
/// A part LS marks as a damaged module file kept as is (S20a).
const DAMAGED_SUFFIX: &str = "_damaged";
/// An autosave's whole folder, exactly (the exact entry).
pub const EXACT_ENTRY: &str = "exact/";
const PICTURES: &str = "pictures";
/// Why nothing is changed while a Run is going (10 S71), in Import's words (08 S118).
pub const RUNNING: &str = crate::profile_model::refusal::PROFILE_RUNNING;
const VJOYS: std::ops::RangeInclusive<i64> = 1..=16;
const NOT_HERE: &str = "This configuration isn't in the Device Library.";
/// What Make Active does with edits that aren't saved (10 S81).
const EDITS: [&str; 3] = ["new", "replace", "drop"];
/// Ends the name of the configuration made from the user's edits.
const EDITED_NAME: &str = " (edited)";
/// The line in a configuration's own log.
const MADE_ACTIVE: &str = "Made active";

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

/// An output the bindings use (10 S69).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputUse {
    /// "vJoy 2", "Xbox 1".
    pub name: String,
    /// How many actions use it.
    pub actions: usize,
    /// This PC has it.
    pub here: bool,
    /// Where they go: what the user chose, else a free vJoy for one that isn't here.
    pub to: String,
    /// What "Send them to" offers: the vJoys of this PC, those the setup doesn't use first.
    pub choices: Vec<String>,
    /// How many other actions of the setup go to that output too: two may share a button.
    pub shared: usize,
    /// How many other actions of the profile, in any mode, already send to a vJoy button, axis
    /// or hat these actions send to (16 S195, contract D D-Q11 b). Only the plan for inserting
    /// a flow fills it; Copy and Restore leave it 0.
    pub in_use: usize,
}

/// What a Copy or Make Active would do besides the stick's own settings: the window says it
/// before anything changes (10 S69).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Before {
    pub facts: Facts,
    pub outputs: Vec<OutputUse>,
    /// Logical Device inputs that are missing here ("Button 3").
    pub missing_logical: Vec<String>,
    /// Each profile's name and the modes it gets.
    pub makes_modes: Vec<(String, Vec<String>)>,
    pub osc_inputs: Vec<String>,
    pub osc_targets: Vec<String>,
    pub other_devices: Vec<String>,
    /// Why it can't be done now ("" when it can).
    pub refused: String,
}

impl Before {
    pub fn json(&self) -> Map<String, Value> {
        let outputs: Vec<Value> = self
            .outputs
            .iter()
            .map(|o| {
                json!({"name": o.name, "actions": o.actions, "here": o.here, "to": o.to,
                       "choices": o.choices, "shared": o.shared, "inUse": o.in_use})
            })
            .collect();
        let modes: Vec<Value> = self
            .makes_modes
            .iter()
            .map(|(profile, modes)| json!({"profile": profile, "modes": modes}))
            .collect();
        let mut map = Map::new();
        map.insert("facts".into(), self.facts.to_value());
        map.insert("outputs".into(), outputs.into());
        map.insert("missingLogical".into(), json!(self.missing_logical));
        map.insert("makesModes".into(), modes.into());
        map.insert(
            "addsOsc".into(),
            json!({"inputs": self.osc_inputs, "targets": self.osc_targets}),
        );
        map.insert("otherDevices".into(), json!(self.other_devices));
        map.insert("refused".into(), json!(self.refused));
        map
    }
}

/// What was changed on a stick since its active configuration was saved or made active (10 S82).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edited {
    /// The active configuration.
    pub setup: String,
    pub module: bool,
    pub bindings: bool,
}

impl Edited {
    pub fn any(&self) -> bool {
        self.module || self.bindings
    }
}

/// What each operation answers (the result, plus the fields the plans add).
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
    /// A plan's: what the window says before a Copy or Make Active.
    pub before: Before,
    /// `plan_active`: the edits it has to ask about (None: there are none).
    pub edited: Option<Edited>,
    /// Make Active: the modes of the open profile whose bindings of this stick are replaced.
    pub replaced_modes: Vec<String>,
    /// What it made outside the stick, for its Undo.
    pub made: Made,
    /// The Logical Device got or lost inputs.
    pub logical_changed: bool,
    /// An Undo that asks first (S41, question 8 a): the question's title; `error` is its text
    /// and nothing changed.
    pub ask: String,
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

    pub(crate) fn with_autosaves(mut self, keys: &[String]) -> OpResult {
        self.autosaves = keys.to_vec();
        self
    }

    /// Another answer's notes, warnings and paths into this one.
    pub fn merge(&mut self, answer: &OpResult) {
        self.notes.extend(answer.notes.iter().cloned());
        self.warnings.extend(answer.warnings.iter().cloned());
        self.changed.extend(answer.changed.iter().cloned());
        self.failed.extend(answer.failed.iter().cloned());
        self.made.add(&answer.made);
        self.logical_changed |= answer.logical_changed;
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

impl BatchResult {
    /// A profile the change couldn't be made in: `why` names it.
    pub fn failed_in(&mut self, path: &str, why: String) {
        self.warnings.push(why);
        self.failed.push(path.to_owned());
    }

    /// Ends a batch: refused when nothing changed and something failed. The refusal is the
    /// only line the window shows, so it names each profile that failed and why (gripe 38).
    pub fn finish(&mut self, label: &str, problems: &[String]) {
        if self.failed.is_empty() || !self.changed.is_empty() {
            return;
        }
        let said: Vec<String> = problems
            .iter()
            .map(|why| {
                let why = why.trim_end();
                if why.ends_with(['.', '!', '?']) {
                    why.to_owned()
                } else {
                    format!("{why}.")
                }
            })
            .collect();
        self.ok = false;
        self.error = format!("{label}: no profile could be changed. {}", said.join(" "))
            .trim_end()
            .to_owned();
    }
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
    /// A profile a saved setup came from is still there (the open one, or
    /// a file).
    fn exists(&self, stored: &str) -> bool;
    /// `path` is the open profile (so "" is the open profile while it was never saved).
    /// A port with no open profile says yes: it never renames a path away.
    fn is_the_open_profile(&self, _path: &str) -> bool {
        true
    }
    /// The open profile's path, "" while it was never saved; None: no profile is open.
    fn open_path(&self) -> Option<String> {
        None
    }
    /// Which loaded profile is open, so that two never-saved ones are told apart; None: no
    /// profile is open, or the port can't tell.
    fn open_model(&self) -> Option<String> {
        None
    }
    /// A Run is going: profiles are not edited (04 S49).
    fn running(&self) -> bool {
        false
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

/// What the user chose before a Copy or Make Active (10 S69): the window's one JSON, {links,
/// outputs, createLogical}.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices {
    /// A program or profile of the setup (`file_refs::shown`) -> the file here.
    pub links: BTreeMap<String, String>,
    /// "vJoy 2" -> "vJoy 1".
    pub outputs: BTreeMap<String, String>,
    pub create_logical: bool,
    /// Redo of a Make Active: the profiles its Undo changed, under the names they have now.
    pub profiles: Option<Vec<String>>,
}

/// "vJoy 2" -> 2 for `word` "vJoy " (the one rule; the insert's copy uses it too).
pub(crate) fn output_number(name: &str, word: &str) -> Option<i64> {
    name.strip_prefix(word)?.trim().parse().ok()
}

impl Choices {
    pub fn of(value: Option<&Value>) -> Choices {
        let pairs = |key: &str| -> BTreeMap<String, String> {
            value
                .and_then(|v| v.get(key))
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .filter_map(|(from, to)| Some((from.clone(), to.as_str()?.to_owned())))
                .filter(|(_, to)| !to.trim().is_empty())
                .collect()
        };
        Choices {
            links: pairs("links"),
            outputs: pairs("outputs"),
            create_logical: value
                .and_then(|v| v.get("createLogical"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            profiles: value
                .and_then(|v| v.get("profiles"))
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|p| p.as_str().map(str::to_owned))
                        .collect()
                }),
        }
    }

    /// The device file `bytes` with its actions on the outputs chosen: every output at once, so
    /// also one the file has no output module for.
    pub fn on_outputs(&self, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
        let numbers = |word: &str| -> BTreeMap<i64, i64> {
            self.outputs
                .iter()
                .filter_map(|(from, to)| {
                    Some((output_number(from, word)?, output_number(to, word)?))
                })
                .filter(|(from, to)| from != to)
                .collect()
        };
        let moves = RefMoves {
            vjoys: numbers("vJoy "),
            xboxes: numbers("Xbox "),
            ..RefMoves::default()
        };
        if moves == RefMoves::default() {
            return Ok(bytes);
        }
        let mut pack = PackMembers::read(&bytes).map_err(|e| e.to_string())?;
        for (_, data) in pack.members.iter_mut().filter(|(n, _)| n == WIRES_ENTRY) {
            let mut wires: Value = serde_json::from_slice(data).map_err(|e| e.to_string())?;
            for block in wires
                .get_mut("actions")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if let Some(text) = block.as_str() {
                    *block = rewrite(text, &moves).into();
                }
            }
            *data = serde_json::to_vec(&wires).map_err(|e| e.to_string())?;
        }
        pack.write().map_err(|e| e.to_string())
    }
}

/// The outputs these actions use, with what this PC has and where each goes.
pub fn output_uses(actions: &[String], choices: &Choices, world: &dyn PackWorld) -> Vec<OutputUse> {
    // (a pad, its number) -> how many actions.
    let mut counts: BTreeMap<(bool, i64), usize> = BTreeMap::new();
    for found in actions.iter().flat_map(|block| refs_of(block)) {
        match found {
            PackRef::Vjoy(n) => *counts.entry((false, n)).or_default() += 1,
            PackRef::Xbox(n) => *counts.entry((true, n)).or_default() += 1,
            _ => {}
        }
    }
    let vjoys: Vec<i64> = if counts.keys().any(|(pad, _)| !pad) {
        VJOYS.filter(|n| world.vjoy_exists(*n)).collect()
    } else {
        Vec::new()
    };
    // Every pad is there once its driver is.
    let pads = counts.keys().any(|(pad, _)| *pad) && world.xbox_driver_problem().0.is_empty();
    let (used, free): (Vec<i64>, Vec<i64>) = vjoys
        .iter()
        .partition(|n| counts.contains_key(&(false, **n)));
    let on_offer: Vec<String> = free
        .iter()
        .chain(&used)
        .map(|n| format!("vJoy {n}"))
        .collect();
    let of = |name: &str| {
        counts
            .get(&(false, crate::device_pack::vjoy_number(name)))
            .copied()
    };
    let mut given: Vec<String> = choices.outputs.values().cloned().collect();
    let mut uses = Vec::new();
    for ((pad, number), actions) in &counts {
        let (pad, number, actions) = (*pad, *number, *actions);
        let name = format!("{} {number}", if pad { "Xbox" } else { "vJoy" });
        let here = if pad { pads } else { vjoys.contains(&number) };
        let offered = if pad || here {
            Vec::new()
        } else {
            on_offer.clone()
        };
        let to = choices.outputs.get(&name).cloned().unwrap_or_else(|| {
            let next = offered.iter().find(|o| !given.contains(o));
            let next = next.or(offered.first()).cloned();
            next.unwrap_or_else(|| name.clone())
        });
        let shared = if to == name {
            0
        } else {
            of(&to).unwrap_or_default()
        };
        given.push(to.clone());
        uses.push(OutputUse {
            name,
            actions,
            here,
            to,
            choices: offered,
            shared,
            in_use: 0,
        });
    }
    uses
}

/// The stick a setup goes onto, and how.
#[derive(Debug, Clone, Copy)]
pub struct Onto<'a> {
    pub guid: &'a str,
    pub choices: &'a Choices,
    /// The user's own setup: its programs and profiles stay linked (08 S137).
    pub keep_links: bool,
    /// Make Active of an autosave: the bindings keep their places ([`Selection::keep_places`]).
    pub keep_places: bool,
}

impl Onto<'_> {
    /// What the import is asked for these pieces; the outputs are moved by
    /// [`Choices::on_outputs`].
    pub fn selection(&self, items: &[String]) -> Selection {
        Selection {
            items: items.to_vec(),
            create_logical: self.choices.create_logical,
            links: self.choices.links.clone(),
            keep_places: self.keep_places,
            keep_links: self.keep_links,
            ..Selection::default()
        }
    }
}

/// `device_pack._plan_wires`'s answer, and what the bindings do besides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WirePlan {
    pub left_out: Vec<String>,
    pub modes: Vec<String>,
    pub counts: HashMap<String, i64>,
    /// (kind, number, uid) of Logical Device inputs the bindings name that aren't here.
    pub missing_logical: Vec<MissingLogical>,
    pub facts: Facts,
    pub outputs: Vec<OutputUse>,
    /// The modes the profile gets.
    pub makes_modes: Vec<String>,
    pub osc_inputs: Vec<String>,
    pub osc_targets: Vec<String>,
    pub other_devices: Vec<String>,
}

/// `device_pack.apply_zip`'s answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplyAnswer {
    pub ok: bool,
    pub error: String,
    pub report: String,
    pub made: Made,
}

/// Device Pack import (RUST-PACK-IMPORT).
pub trait PackPort {
    /// `pack_item_ids`: the item ids and modes of a pack file, or why it can't be read.
    fn item_ids(&self, pack: &str) -> Result<PackIds, String>;
    /// The pack reader alone: `Err` is the reason the pack can't be read.
    fn readable(&self, pack: &str) -> Result<(), String>;
    /// `_checked_ids(_read_zip(pack)["doc"])`: the checked buttons, axes and hats.
    fn checked_ids(&self, pack: &str) -> Result<Controls, String>;
    /// An axis as the pack's module file names it (the user's own name first).
    fn axis_name(&self, _pack: &str, number: i64) -> String {
        crate::references::axis_name_in(&Map::new(), number)
    }
    /// What importing these wires would do, from the importer's own plan. `profile`: the one
    /// they would go into (None: not asked for a profile).
    fn plan_wires(
        &self,
        pack: &str,
        wires: &[String],
        limits: Option<&Controls>,
        onto: &Onto<'_>,
        profile: Option<&ProfileModel>,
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
        onto: &Onto<'_>,
    ) -> ApplyAnswer;
    /// What of `made` the profile uses now.
    fn used_by(&self, made: &Made, profile: &ProfileModel) -> BTreeSet<String>;
    /// The files of `made` saved again since the change, but for what is `used`: Undo asks
    /// first (S41, question 8 a).
    fn changed_since(&self, made: &Made, used: &BTreeSet<String>) -> Vec<String>;
    /// Takes back what a change made (its modes go with the bindings), but for what is `used`.
    fn take_back(&self, made: &Made, used: &BTreeSet<String>) -> TakenBack;
}

/// A stick's current settings as a pack in memory (`library.current_pack`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentPack {
    pub data: Vec<u8>,
    pub holds: Vec<String>,
    pub modes: Vec<String>,
}

/// What builds a stick's `.gmap` (the build and keep; not in Rust yet, see page 14).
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
    /// The stick as it is now, for [`Library::replace_setup`] (`profile` None: no bindings).
    fn draft(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> Result<SetupDraft, String>;
    /// The stick as it is now, as a configuration of the user's own (10 S75).
    fn save_configuration(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> LibResult;
    /// `library_contents::stick_digests`: (the module file, the bindings in `profile`).
    fn digests(&self, name: &str, guid: &str, profile: Option<&ProfileModel>) -> (String, String);
}

/// The device class, the live device list and the module store.
pub trait StickPort {
    /// A stick Copy and Make Active can put a setup on: plugged in now, or a copyable
    /// stick that has a module here (03 S90a, S90b, S150; 10 S22). A stick with no module here
    /// (only seen in a pack) is refused.
    fn copy_target_ok(&self, guid: &str) -> bool;
    /// Copy and Change vJoy Output are for external devices (03 S90b); a
    /// device with no id is left to the "no device id" refusal.
    fn copyable(&self, guid: &str) -> bool;
    /// `library.is_built_in_guid`.
    fn is_built_in_guid(&self, guid: &str) -> bool;
    /// A device's shown name by the one naming rule (02 S151); `held` is the name the profile
    /// holding the binding stored for it ("" when none).
    fn device_name(&self, guid: &str, held: &str) -> String;
    /// `store.match_known_device(name, guid)`: the known device's name (None: none).
    fn match_known_device(&self, name: &str, guid: &str) -> Option<String>;
    /// An internal input or a placeholder id (a device id, normalised).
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

mod active;
mod disk;
mod helpers;
mod outputs;
mod plan;
mod undo;

pub use disk::DiskProfiles;
pub(crate) use helpers::vjoy_sends;
use helpers::{
    active_label, active_reason, autosave_keys, blank_setup, capitalize, clean_moves, controls_of,
    damaged, dedupe, edited_name, exact_folder_files, exact_module_bytes, input_key, input_label,
    inputs_of, is_setup_part, key_of, kind_word, listed, mode_of, module_items, moves_text,
    never_saved, not_recorded, nothing_put_back, path_of, push_new, row_path, same_file,
    same_stick, script_vjoy_numbers, stored_name, uid_of, vjoy_actions, vjoy_number_ids,
    wire_items, BindingsHome, InputId, Scratch,
};
pub use helpers::{bindings_home, profile_name, uid, with_folder};
use plan::*;

/// Fakes shared by this module's tests and `library_swap`'s.
#[cfg(test)]
pub(crate) mod support;

#[cfg(test)]
mod tests;
