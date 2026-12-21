// SPDX-License-Identifier: GPL-3.0-only

//! Device folders on disk: reading, matching a connected device to its folder, known controls.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value};

use super::claims::{guid_key, stored_guid_key, Claim};
use super::device::DeviceContext;
use super::files::{folder_name_for, norm_id, numbered, same_name, Module};
use super::{ID_FILE, MODULE_FILE, RESERVED};
use crate::sync::lock;

// ---- Device lookup: the folders (`store.device_dir`) ----------------------------------------

/// One device folder: its id (`store.dir_id`) and the shown name its device.json holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    pub path: PathBuf,
    /// The folder's name.
    pub name: String,
    /// The id key it holds: device.json's "id", else module.json's boundGuidLocal; "".
    pub id: String,
    /// device.json's "name"; "".
    pub shown: String,
}

/// A JSON object file read quietly (`store._read_json`): `{}` when missing or damaged.
pub fn read_json_quiet(path: &Path) -> Map<String, Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| crate::pyjson::parse(&text).ok())
        .and_then(|doc| doc.as_object().cloned())
        .unwrap_or_default()
}

pub(super) fn text_of(doc: &Map<String, Value>, key: &str) -> String {
    doc.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// A folder entry read from disk.
pub(super) fn folder_entry(path: &Path) -> FolderEntry {
    let device = read_json_quiet(&path.join(ID_FILE));
    let mut id = text_of(&device, "id");
    if id.is_empty() {
        id = stored_guid_key(&text_of(
            &read_json_quiet(&path.join(MODULE_FILE)),
            "boundGuidLocal",
        ));
    }
    FolderEntry {
        path: path.to_path_buf(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        id,
        shown: device
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    }
}

/// Every device folder in `base`, reserved folders left out, by name
/// (`store._device_folders` with `dir_id`).
pub fn read_folders(base: &Path) -> Vec<FolderEntry> {
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !RESERVED.contains(&n.to_string_lossy().to_lowercase().as_str()))
        })
        .collect();
    dirs.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    dirs.iter().map(|p| folder_entry(p)).collect()
}

/// The folders of these module files (a folder without a module file is not seen).
pub(super) fn folders_of(modules: &[Module]) -> Vec<FolderEntry> {
    modules.iter().map(|m| folder_entry(&m.dir)).collect()
}

pub(super) static TOLD_DUPLICATE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `store._index`: normalized id key -> folder. Two folders with one id (copied by hand):
/// the one named after the device wins, else the first by name.
pub(super) fn folder_index(folders: &[FolderEntry]) -> HashMap<String, usize> {
    let mut index: HashMap<String, usize> = HashMap::new();
    for (n, folder) in folders.iter().enumerate() {
        let key = norm_id(&folder.id);
        if key.is_empty() {
            continue;
        }
        let Some(&held) = index.get(&key) else {
            index.insert(key, n);
            continue;
        };
        let held = &folders[held];
        let named_after =
            |f: &FolderEntry| !f.shown.is_empty() && f.name == folder_name_for(&f.shown);
        if named_after(folder) && held.name != folder.name && !named_after(held) {
            index.insert(key.clone(), n);
        }
        let mut told = lock(&TOLD_DUPLICATE);
        if !told.contains(&key) {
            told.push(key);
            log::warn!(
                target: "system",
                "Device folders {} and {} have the same id",
                held.name,
                folder.name
            );
        }
    }
    index
}

/// `store.device_dirs()`: `{normalized id key: device folder}` for every folder with an id,
/// in the order the keys first appear (Python's dict order).
pub fn device_dirs(folders: &[FolderEntry]) -> Vec<(String, PathBuf)> {
    let index = folder_index(folders);
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for folder in folders {
        let key = norm_id(&folder.id);
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        if let Some(&n) = index.get(&key) {
            out.push((key, folders[n].path.clone()));
        }
    }
    out
}

/// `store._may_use`: a folder of the device's name may be used: it has no id, the same
/// one, or one side is known by name only (a stick's folder saved before it was plugged in).
pub(super) fn may_use(folder: &FolderEntry, key: &str) -> bool {
    let held = norm_id(&folder.id);
    let want = norm_id(key);
    held.is_empty()
        || want.is_empty()
        || held == want
        || held.starts_with("name:") != want.starts_with("name:")
}

/// A folder of the device's name that another stick's id holds may still be taken by a stick
/// with a new id (03 S109), when its real numbers are known: [`fits_stick`] then decides, by
/// the folder's stick being unplugged and the numbers of buttons, axes and hats being the same.
/// Without numbers a folder of another id stays refused, as in Python. So does an imported
/// setup that waits for the user's answer (03 S153): no stick takes it by its name.
pub(super) fn may_take(folder: &FolderEntry, key: &str, ctx: &DeviceContext, guid: &str) -> bool {
    let held = norm_id(&folder.id);
    let want = norm_id(key);
    if held != want
        && !want.starts_with("name:")
        && crate::imported_setup::mark_of(&folder.path).is_some()
    {
        return false;
    }
    may_use(folder, key)
        || (!held.starts_with("name:")
            && !want.starts_with("name:")
            && ctx.counts.contains_key(&guid_key(guid)))
}

/// The real numbers of buttons, axes and hats of the stick a folder belongs to, as the
/// program stored them in the folder's `device.json` ("controls") when the stick was seen
/// with it or the folder was written (03 S109); none for a folder that never stored them.
pub fn stored_controls(folder: &Path) -> Option<(usize, usize, usize)> {
    let doc = read_json_quiet(&folder.join(ID_FILE));
    let controls = doc.get("controls")?.as_object()?;
    let count = |key: &str| controls.get(key)?.as_u64().map(|n| n as usize);
    Some((count("buttons")?, count("axes")?, count("hats")?))
}

/// How many axes a stick can have: ids 1 to 8 (X to Slider 2).
pub(super) const ALL_AXES: usize = 8;

/// The controls a device has, by id, as far as the program knows them (03 S151).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownControls {
    /// Axis ids, in the driver's order.
    pub axes: Vec<u32>,
    pub buttons: Vec<u32>,
    pub hats: Vec<u32>,
    /// The whole list: false when only the ticked and named controls, and the numbers that
    /// were stored, are known.
    pub complete: bool,
}

impl KnownControls {
    /// The list of a device that has `buttons` buttons, `hats` hats and these axes.
    pub fn full(axes: Vec<u32>, buttons: u32, hats: u32) -> Self {
        Self {
            axes,
            buttons: (1..=buttons).collect(),
            hats: (1..=hats).collect(),
            complete: true,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.axes.is_empty() && self.buttons.is_empty() && self.hats.is_empty()
    }
}

/// The controls of the device a folder belongs to, while it isn't plugged in (03 S151): the
/// stored numbers and axis ids (`device.json`), else what the module file ticks and names.
pub fn known_controls(folder: &Path) -> KnownControls {
    let (ticked_buttons, ticked_axes, ticked_hats) = named_ids(folder);
    let mut known = KnownControls::default();
    if let Some((buttons, axes, hats)) = stored_controls(folder) {
        let count = |n: usize| u32::try_from(n).unwrap_or(0);
        let ids = match stored_axis_ids(folder) {
            Some(ids) if ids.len() == axes => Some(ids),
            _ if axes == ALL_AXES => Some((1..=count(ALL_AXES)).collect()),
            _ if axes == ticked_axes.len() => Some(ticked_axes.iter().copied().collect()),
            _ => None,
        };
        let complete = ids.is_some();
        known = KnownControls::full(ids.unwrap_or_default(), count(buttons), count(hats));
        known.complete = complete;
    }
    // What is ticked or named is always listed, so a save can't drop it.
    for (list, ticked) in [
        (&mut known.axes, ticked_axes),
        (&mut known.buttons, ticked_buttons),
        (&mut known.hats, ticked_hats),
    ] {
        for id in ticked {
            if !list.contains(&id) {
                list.push(id);
            }
        }
    }
    known
}

/// The axis ids stored with the numbers of [`stored_controls`]; none when they never were.
pub fn stored_axis_ids(folder: &Path) -> Option<Vec<u32>> {
    read_json_quiet(&folder.join(ID_FILE))
        .get("controls")?
        .get("axisIds")?
        .as_array()?
        .iter()
        .map(|id| id.as_u64().and_then(|n| u32::try_from(n).ok()))
        .collect()
}

/// The button, axis and hat ids a folder's module file ticks or names.
pub(super) fn named_ids(folder: &Path) -> (BTreeSet<u32>, BTreeSet<u32>, BTreeSet<u32>) {
    let claim = Claim::read(&read_json_quiet(&folder.join(MODULE_FILE)));
    let (mut buttons, mut axes, mut hats) = (claim.buttons, claim.axes, claim.hats);
    for key in claim.friendly.keys() {
        let Some((kind, number)) = key.split_once(':') else {
            continue;
        };
        let Some(number) = number.parse::<u32>().ok().filter(|n| *n > 0) else {
            continue;
        };
        match kind {
            "button" => buttons.insert(number),
            "axis" => axes.insert(number),
            "hat" => hats.insert(number),
            _ => false,
        };
    }
    (buttons, axes, hats)
}

/// The highest button, axis and hat number a folder's module file claims or names (a claimed
/// id, or a friendly name "button:3"); 0 for none.
pub(super) fn named_controls(folder: &FolderEntry) -> (usize, usize, usize) {
    let (buttons, axes, hats) = named_ids(&folder.path);
    let top = |ids: &BTreeSet<u32>| ids.iter().next_back().copied().unwrap_or(0) as usize;
    (top(&buttons), top(&axes), top(&hats))
}

/// A folder of the device's name may be taken by a stick with a new id (03 S109): a folder
/// that belongs to a stick (it holds an id of its own) is taken only when that stick isn't
/// plugged in and the real numbers of buttons, axes and hats are the same as the stored ones
/// of the stick the folder belongs to. A folder that stored none is refused only when it
/// claims or names a control this stick doesn't have; a stick whose numbers aren't known
/// can't contradict.
pub(crate) fn fits_stick(folder: &FolderEntry, ctx: &DeviceContext, guid: &str) -> bool {
    let held = norm_id(&folder.id);
    if held.is_empty() || held.starts_with("name:") {
        return true;
    }
    let plugged = ctx
        .sticks
        .iter()
        .any(|stick| norm_id(&ctx.id_key(&stick.name, &stick.guid)) == held)
        || ctx
            .vjoys
            .iter()
            .any(|vjoy| norm_id(&stored_guid_key(&vjoy.guid)) == held);
    if plugged {
        return false;
    }
    let Some(&stick) = ctx.counts.get(&guid_key(guid)) else {
        return true;
    };
    match stored_controls(&folder.path) {
        Some(own) => stick == own,
        None => {
            let named = named_controls(folder);
            named.0 <= stick.0 && named.1 <= stick.1 && named.2 <= stick.2
        }
    }
}

/// `store.unique_name`: `base` when no other device's folder has it, else "base (2)", (3)
/// ...: the first free (03 S132). `keep`: a folder that may keep its name.
pub fn unique_name(folders: &[FolderEntry], base: &str, key: &str, keep: Option<&Path>) -> String {
    let named = |name: &str| {
        folders
            .iter()
            .find(|f| f.name.to_lowercase() == name.to_lowercase())
    };
    let mut number = 1;
    let mut name = base.to_owned();
    loop {
        match named(&name) {
            None => return name,
            Some(found) if keep.is_some_and(|k| k == found.path) => return name,
            Some(found) if !norm_id(key).is_empty() && norm_id(&found.id) == norm_id(key) => {
                return name
            }
            Some(_) => {}
        }
        number += 1;
        name = numbered(base, number);
    }
}

/// Where a device's folder is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceDir<'a> {
    Existing(&'a FolderEntry),
    /// The folder it would get, not made yet (`store.device_dir`'s last line).
    New(String),
}

/// `store.dir_of_id`: the folder of the device with this id (or `name:<slug>` key); none
/// when it has none. Never by name: twins share one (10 S41).
pub fn dir_of_id<'a>(folders: &'a [FolderEntry], guid_or_key: &str) -> Option<&'a FolderEntry> {
    let key = norm_id(guid_or_key);
    if key.is_empty() {
        return None;
    }
    folder_index(folders).get(&key).map(|&n| &folders[n])
}

/// `store.device_dir` (03 S1, S4, S130): the folder holding the device's id (its own, even
/// when the id looks stale: an unplugged twin must find its own folder, 10 S41), else the
/// folder of the id after the stale-id filter, else a folder named after it (its shown name
/// or its name) whose id is empty or its own, else the folder it would get.
pub fn find_device_dir<'a>(
    folders: &'a [FolderEntry],
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> DeviceDir<'a> {
    let index = folder_index(folders);
    // _own_dir: this id and this device's name.
    if !stored_guid_key(guid).is_empty() {
        if let Some(&n) = index.get(&norm_id(&ctx.id_key(name, guid))) {
            let found = &folders[n];
            let shown = ctx.shown_name_of(name, guid);
            if same_name(&found.shown, name) || same_name(&found.shown, &shown) {
                return DeviceDir::Existing(found);
            }
        }
    }
    let filtered = ctx.lookup_guid(name, guid);
    let key = ctx.id_key(name, &filtered);
    if let Some(&n) = index.get(&norm_id(&key)) {
        return DeviceDir::Existing(&folders[n]);
    }
    let shown = folder_name_for(&ctx.shown_name_of(name, &filtered));
    let mut tried: Vec<String> = Vec::new();
    for candidate in [shown.clone(), folder_name_for(name)] {
        if tried.contains(&candidate) {
            continue;
        }
        if let Some(found) = folders
            .iter()
            .find(|f| f.name.to_lowercase() == candidate.to_lowercase())
        {
            // A device known by its name only (no usable id) has no stick to compare: the
            // folder of that name is its own, as before the numbers were compared (03 S109).
            if may_take(found, &key, ctx, guid)
                && (norm_id(&key).starts_with("name:") || fits_stick(found, ctx, guid))
            {
                return DeviceDir::Existing(found);
            }
        }
        tried.push(candidate);
    }
    DeviceDir::New(unique_name(folders, &shown, &key, None))
}

/// For a stick that gets a new folder: the name of a folder it is named after, which it
/// could not take, and why (the folder's stick is plugged in, or the numbers of buttons, axes
/// and hats differ). None when no folder of its name exists, or it could be used.
pub fn why_name_not_used(
    folders: &[FolderEntry],
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> Option<(String, &'static str)> {
    let filtered = ctx.lookup_guid(name, guid);
    let key = ctx.id_key(name, &filtered);
    let shown = folder_name_for(&ctx.shown_name_of(name, &filtered));
    for candidate in [shown, folder_name_for(name)] {
        let Some(found) = folders
            .iter()
            .find(|f| f.name.to_lowercase() == candidate.to_lowercase())
        else {
            continue;
        };
        if !may_take(found, &key, ctx, guid) {
            return Some((found.name.clone(), "the folder belongs to another stick"));
        }
        if !norm_id(&key).starts_with("name:") && !fits_stick(found, ctx, guid) {
            let held = norm_id(&found.id);
            let plugged = ctx
                .sticks
                .iter()
                .any(|stick| norm_id(&ctx.id_key(&stick.name, &stick.guid)) == held);
            return Some((
                found.name.clone(),
                if plugged {
                    "the stick of that folder is plugged in"
                } else {
                    "its numbers of buttons, axes and hats differ"
                },
            ));
        }
    }
    None
}

/// The module a connected device uses (`registry.for_device`): the module file in the
/// folder [`find_device_dir`] finds; none when the folder is new or has no module file.
pub fn for_device_in<'a>(
    modules: &'a [Module],
    folders: &[FolderEntry],
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> Option<&'a Module> {
    match find_device_dir(folders, ctx, name, guid) {
        DeviceDir::Existing(folder) => modules.iter().find(|m| m.dir == folder.path),
        DeviceDir::New(_) => None,
    }
}

/// [`for_device_in`] with no connected devices known and the folders of `modules` only.
pub fn for_device<'a>(modules: &'a [Module], name: &str, guid: &str) -> Option<&'a Module> {
    for_device_in(
        modules,
        &folders_of(modules),
        &DeviceContext::default(),
        name,
        guid,
    )
}
