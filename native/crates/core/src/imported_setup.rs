// SPDX-License-Identifier: GPL-3.0-only

//! A setup imported as a new device waits for a stick of its kind (03 S153). The import marks
//! its folder (`device.json` "imported"); when a stick with no module of its own is plugged in,
//! [`waiting`] finds the setup to ask about, [`Adopter::apply`] moves everything of the old
//! device id to the stick's id, all or nothing, and [`leave`] is Not Now.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value as Json};

use crate::action_write::py_uuid;
use crate::config::{Config, Key, Value};
use crate::device_sounds::{free_sound_name, sound_at};
use crate::file_refs::{kept, Kept, SOUNDS};
use crate::library_copy::{profile_name, BatchAnswer, BuildPort, ProfilePort};
use crate::library_profiles::Profiles;
use crate::module_file_io::damage_reason;
use crate::modules::{
    dir_of_id, find_device_dir, fits_stick, norm_id, read_folders, read_json_quiet, same_name,
    strip_twin_number, ConnectedDevice, DeviceContext, DeviceDir, FolderEntry, ID_FILE,
    MODULE_FILE,
};
use crate::owners::ModuleStoreOwner;
use crate::pack_refs::{refs_of, rewrite, spelled_like, PackRef, RefMoves};
use crate::profile_model::ProfileModel;
use crate::store_host::StoreHost;

/// The mark's key in `device.json`.
pub const IMPORT_MARK: &str = "imported";
/// The key in the mark of the sticks (ids) that were answered Not Now.
const NOT_NOW: &str = "notNow";
/// Who the module file's History entry names, and the profiles' change.
const WHO: &str = "Apply the imported setup";
/// The twin names' setting: the device list is its owner and moves it itself.
const TWINS: (&str, &str, &str) = ("global", "internal", "twin-device-names");
const CALIBRATION: &str = "calibration";
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Where a waiting setup came from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mark {
    /// The file's Made by; "" when it says nobody.
    pub from: String,
    /// The file's name.
    pub file: String,
    /// The day of the import, year-month-day.
    pub at: String,
}

impl Mark {
    pub fn to_value(&self) -> Json {
        json!({"from": self.from, "file": self.file, "at": self.at})
    }
}

/// The `device.json` mark of a folder that holds a setup waiting for a stick; none without
/// the mark or without a module file (then there is no setup to take).
pub fn mark_of(folder: &Path) -> Option<Mark> {
    mark_doc(folder).map(|(mark, _)| mark)
}

/// [`mark_of`] and the sticks answered Not Now.
fn mark_doc(folder: &Path) -> Option<(Mark, Vec<String>)> {
    let device = read_json_quiet(&folder.join(ID_FILE));
    let doc = device.get(IMPORT_MARK)?.as_object()?;
    if !folder.join(MODULE_FILE).is_file() {
        return None;
    }
    let text = |key: &str| doc.get(key).and_then(Json::as_str).unwrap_or_default();
    let left = doc
        .get(NOT_NOW)
        .and_then(Json::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mark = Mark {
        from: text("from").trim().to_owned(),
        file: text("file").to_owned(),
        at: text("at").to_owned(),
    };
    Some((mark, left))
}

/// A setup to ask about, and the stick it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub folder: PathBuf,
    /// The id key the folder holds: the stick on the PC the file came from.
    pub old_id: String,
    pub stick: ConnectedDevice,
    pub mark: Mark,
}

impl Offer {
    /// The question under the title.
    pub fn question(&self) -> String {
        let from = if self.mark.from.is_empty() {
            String::new()
        } else {
            format!(" from {}", self.mark.from)
        };
        format!(
            "You have an imported setup{from} for this device, {}. Would you like to apply it?",
            self.stick.name
        )
    }

    /// The line that says which file it was.
    pub fn file_line(&self) -> String {
        format!("{}, imported {}", self.mark.file, long_date(&self.mark.at))
    }
}

/// "18 December 2026" of "2026-12-18"; any other text as it is.
fn long_date(iso: &str) -> String {
    let parts: Vec<usize> = iso.split('-').filter_map(|p| p.parse().ok()).collect();
    match parts[..] {
        [year, month @ 1..=12, day] => format!("{day} {} {year}", MONTHS[month - 1]),
        _ => iso.to_owned(),
    }
}

/// The first plugged-in stick with no module of its own for which a marked setup waits: the
/// same device name and controls that fit (03 S109), and not answered Not Now for this stick.
pub fn waiting(modules: &Path, ctx: &DeviceContext) -> Option<Offer> {
    let folders = read_folders(modules);
    let marked: Vec<(&FolderEntry, Mark, Vec<String>)> = folders
        .iter()
        .filter_map(|folder| {
            let (mark, left) = mark_doc(&folder.path)?;
            Some((folder, mark, left))
        })
        .collect();
    if marked.is_empty() {
        return None;
    }
    let set_up = |stick: &ConnectedDevice| {
        matches!(
            find_device_dir(&folders, ctx, &stick.name, &stick.guid),
            DeviceDir::Existing(found) if found.path.join(MODULE_FILE).is_file()
        )
    };
    for stick in ctx.sticks.iter().filter(|&stick| !set_up(stick)) {
        let id = norm_id(&stick.guid);
        let found = marked.iter().find(|(folder, _, left)| {
            !left.iter().any(|done| norm_id(done) == id)
                && is_for(folder, &stick.name)
                && fits_stick(folder, ctx, &stick.guid)
        });
        if let Some((folder, mark, _)) = found {
            return Some(Offer {
                folder: folder.path.clone(),
                old_id: folder.id.clone(),
                stick: stick.clone(),
                mark: mark.clone(),
            });
        }
    }
    None
}

/// The folder's device has this name; a twin's number doesn't count.
fn is_for(folder: &FolderEntry, name: &str) -> bool {
    let module = read_json_quiet(&folder.path.join(MODULE_FILE));
    let plain = |text: &str| strip_twin_number(text.trim()).to_owned();
    let matches = ["device", "boundName"]
        .into_iter()
        .filter_map(|key| module.get(key).and_then(Json::as_str))
        .chain([folder.shown.as_str()])
        .filter(|own| !own.trim().is_empty())
        .any(|own| same_name(own, name) || same_name(&plain(own), &plain(name)));
    matches
}

/// Not Now: the stick gets a folder of its own, so it never takes the imported one by its
/// name (03 S109), and the setup's mark goes, unless another plugged-in stick is still to be
/// asked about it.
pub fn leave(
    store: &StoreHost,
    modules: &Path,
    ctx: &DeviceContext,
    offer: &Offer,
) -> Result<(), String> {
    store
        .ensure_device_dir(&offer.stick.name, &offer.stick.guid)
        .map_err(|e| e.to_string())?;
    let files = store.store();
    files
        .note_not_now(&offer.folder, NOT_NOW, &offer.stick.guid)
        .map_err(|e| e.text)?;
    if waiting(modules, ctx).is_some_and(|next| next.folder == offer.folder) {
        return Ok(());
    }
    files.clear_import_mark(&offer.folder).map_err(|e| e.text)
}

/// What [`Adopter::apply`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// Profiles that name the old device but can't be read: left as they were.
    pub left: Vec<String>,
    /// The open profile changed; it is not saved yet.
    pub open_changed: bool,
}

/// What goes back when a step fails, in the order it was changed.
#[derive(Default)]
struct Back {
    /// A file and what it held (None: it wasn't there).
    files: Vec<(PathBuf, Option<Vec<u8>>)>,
    settings: Vec<(Key, Value)>,
    profiles: Vec<(String, Vec<u8>)>,
}

impl Back {
    fn keep(&mut self, path: PathBuf) {
        let held = fs::read(&path).ok();
        self.files.push((path, held));
    }
}

/// The owners Apply moves a device id in.
pub struct Adopter<'a> {
    pub store: &'a StoreHost,
    /// The modules folder.
    pub modules: &'a Path,
    pub profiles: &'a Profiles,
    pub build: &'a dyn BuildPort,
    pub config: &'a Config,
}

impl Adopter<'_> {
    /// Moves the setup to the stick: an autosave in the Device Library first, then the module
    /// folder, the settings, every saved profile that names the old id and, last, the open
    /// one. On a failure everything goes back; the answer says why, and what couldn't.
    /// The twin name is the device list's (it can't fail): the caller moves it after this.
    pub fn apply(&self, offer: &Offer) -> Result<Applied, String> {
        let mut back = Back::default();
        self.steps(offer, &mut back).map_err(|why| {
            let left = self.put_back(back);
            if left.is_empty() {
                format!("{why} Nothing was changed.")
            } else {
                format!("{why} These couldn't be put back: {}.", left.join(", "))
            }
        })
    }

    fn steps(&self, offer: &Offer, back: &mut Back) -> Result<Applied, String> {
        let (Some(old), Some(new)) = (py_uuid(&offer.old_id), py_uuid(offer.stick.guid.trim()))
        else {
            return Err("The device has no id.".to_owned());
        };
        if !damage_reason(&offer.folder.join(MODULE_FILE)).is_empty() {
            return Err("The imported setup's module file is damaged.".to_owned());
        }
        self.autosave(&old, &own_name(&offer.folder))?;
        // A stick with no module can still have bindings; those on the same inputs are replaced.
        if !self.profiles_with(&new).is_empty() {
            self.autosave(&new, &offer.stick.name)?;
        }
        let sounds = self.take_own_folder(offer, &new, back)?;
        self.move_folder(offer, back)?;
        self.move_settings(&old, &new, back)?;
        self.move_profiles(offer, &old, &new, &sounds, back)
    }

    /// The profiles with bindings for the device (those that can be read).
    fn profiles_with(&self, id: &str) -> Vec<String> {
        self.profiles
            .profiles_using(&[id.to_owned()], false)
            .into_iter()
            .filter(|row| row.problem.is_empty())
            .map(|row| row.path)
            .collect()
    }

    fn autosave(&self, id: &str, name: &str) -> Result<(), String> {
        let kept = self.build.autosave(
            name,
            &id.to_uppercase(),
            "pack",
            "Autosave: before applying an imported setup",
            &self.profiles_with(id),
        );
        if kept.ok {
            Ok(())
        } else {
            Err(sentence(&kept.error))
        }
    }

    /// The folder the stick has already (with no module file): its sounds go into the setup's
    /// folder, and it goes, so one folder holds the stick's id. Anything else in it stays there.
    /// Answers the sounds that got another name, as the actions name them.
    fn take_own_folder(
        &self,
        offer: &Offer,
        new: &str,
        back: &mut Back,
    ) -> Result<BTreeMap<String, String>, String> {
        let mut renamed = BTreeMap::new();
        let folders = read_folders(self.modules);
        let own = dir_of_id(&folders, &offer.stick.guid).filter(|f| f.path != offer.folder);
        let Some(own) = own else {
            return Ok(renamed);
        };
        let failed = |e: &io::Error| format!("The stick's own folder couldn't be moved ({e}).");
        let sounds = own.path.join(SOUNDS);
        for entry in fs::read_dir(&sounds).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let data = fs::read(&path).map_err(|e| failed(&e))?;
            let free = free_sound_name(&offer.folder, &name, &data);
            let dest = sound_at(&offer.folder, &free);
            if !dest.exists() {
                back.keep(dest.clone());
                self.write(&dest, &data).map_err(|e| failed(&e))?;
            }
            if free != name {
                let path_of = |file: String| Kept {
                    device: new.to_owned(),
                    file,
                };
                renamed.insert(path_of(name).path(), path_of(free).path());
            }
            back.files.push((path.clone(), Some(data)));
            fs::remove_file(&path).map_err(|e| failed(&e))?;
        }
        let id_file = own.path.join(ID_FILE);
        back.keep(id_file.clone());
        fs::remove_file(&id_file).map_err(|e| failed(&e))?;
        // Each goes only when it is empty.
        let _ = fs::remove_dir(&sounds);
        let _ = fs::remove_dir(&own.path);
        self.store.store().hooks().dirs_changed();
        Ok(renamed)
    }

    /// The module file is the stick's now; `device.json` follows it and loses the mark.
    fn move_folder(&self, offer: &Offer, back: &mut Back) -> Result<(), String> {
        let module = offer.folder.join(MODULE_FILE);
        back.keep(offer.folder.join(ID_FILE));
        back.keep(module.clone());
        let failed = |e: String| format!("The module file couldn't be written ({e}).");
        let wrote = self
            .store
            .update_path(
                &module,
                &mut |doc| {
                    doc.insert("boundName".into(), offer.stick.name.clone().into());
                    doc.insert("boundGuidLocal".into(), offer.stick.guid.clone().into());
                    true
                },
                WHO,
                false,
            )
            .map_err(|e| failed(e.to_string()))?;
        if !wrote {
            return Err("The imported setup's module file is damaged.".to_owned());
        }
        if norm_id(&crate::module_folders::dir_id(&offer.folder)) != norm_id(&offer.stick.guid) {
            return Err("The setup's device.json couldn't be written.".to_owned());
        }
        self.store
            .store()
            .clear_import_mark(&offer.folder)
            .map_err(|e| failed(e.text))
    }

    /// Every setting that names the old id (the device's name, its stored calibration, the
    /// editor's last device...), whichever setting it is: none is listed here.
    fn move_settings(&self, old: &str, new: &str, back: &mut Back) -> Result<(), String> {
        let failed =
            |e: crate::error::GremlinError| format!("A setting couldn't be written ({e}).");
        for (key, entry) in self.config.snapshot() {
            if (key.0.as_str(), key.1.as_str(), key.2.as_str()) == TWINS {
                continue;
            }
            if key.0 == CALIBRATION {
                let axis = key.2.parse::<u32>().ok();
                let Some(axis) = axis.filter(|_| py_uuid(&key.1).as_deref() == Some(old)) else {
                    continue;
                };
                let there = (key.0.clone(), new.to_uppercase(), key.2.clone());
                self.config
                    .init_calibration(&there.1, axis)
                    .map_err(failed)?;
                let empty = Value::Json(json!([-32768, 0, 0, 32767, true]));
                self.set(there, entry.value, back).map_err(failed)?;
                self.set(key, empty, back).map_err(failed)?;
                continue;
            }
            let moved = match &entry.value {
                Value::Json(held) => moved_value(held, old, new).map(Value::Json),
                Value::Text(held) => moved_text(held, old, new).map(Value::Text),
                _ => None,
            };
            if let Some(moved) = moved {
                self.set(key, moved, back).map_err(failed)?;
            }
        }
        Ok(())
    }

    fn set(&self, key: Key, value: Value, back: &mut Back) -> crate::error::Result<()> {
        let before = self.config.value(&key.0, &key.1, &key.2)?;
        self.config.set(&key.0, &key.1, &key.2, value)?;
        back.settings.push((key, before));
        Ok(())
    }

    /// The saved profiles that name the old id, then the open one, which puts itself back when
    /// it can't be changed. It stays unsaved, as after a Device Library Copy.
    fn move_profiles(
        &self,
        offer: &Offer,
        old: &str,
        new: &str,
        sounds: &BTreeMap<String, String>,
        back: &mut Back,
    ) -> Result<Applied, String> {
        let mut done = Applied::default();
        // A sound of the stick's own that got another name is in profiles that name the stick.
        let ids = if sounds.is_empty() {
            vec![old]
        } else {
            vec![old, new]
        };
        let mut saved: Vec<String> = Vec::new();
        for id in &ids {
            for path in self.profiles.saved_profiles_naming(id) {
                if saved.contains(&path) {
                    continue;
                }
                if self.profiles.read_profile(&path).is_err() {
                    let name = profile_name(&path);
                    if !done.left.contains(&name) {
                        done.left.push(name);
                    }
                    continue;
                }
                saved.push(path);
            }
        }
        let mut held = Vec::new();
        for path in &saved {
            let bytes = self.profiles.file_bytes(path).map_err(|e| {
                format!("The profile {} couldn't be read ({e}).", profile_name(path))
            })?;
            held.push((path.clone(), bytes));
        }
        let block = |text: &str| moved_block(text, old, new, sounds);
        let mut change = |profile: &mut ProfileModel, _open: bool| {
            if profile.refuse_edit() {
                return BatchAnswer::fail("the profile is running");
            }
            profile.move_device(old, new, &offer.stick.name, &block);
            BatchAnswer::default()
        };
        let result = self.profiles.batch(&saved, WHO, &mut change);
        held.retain(|(path, _)| result.changed.contains(path));
        back.profiles = held;
        if !result.failed.is_empty() {
            return Err(sentence(&result.warnings.join(" ")));
        }
        let open = ids
            .iter()
            .find_map(|id| self.profiles.open_profile_naming(id));
        if let Some(open) = open {
            let result = self.profiles.batch(&[open], WHO, &mut change);
            if !result.failed.is_empty() {
                return Err(sentence(&result.warnings.join(" ")));
            }
            done.open_changed = true;
        }
        Ok(done)
    }

    /// What couldn't be put back, by name.
    fn put_back(&self, back: Back) -> Vec<String> {
        let mut left = Vec::new();
        for (path, bytes) in back.profiles.iter().rev() {
            if self.profiles.put_back_file(path, bytes).is_err() {
                left.push(profile_name(path));
            }
        }
        for (key, value) in back.settings.into_iter().rev() {
            if self.config.set(&key.0, &key.1, &key.2, value).is_err() {
                left.push(format!("the setting {}", key.2));
            }
        }
        for (path, held) in back.files.iter().rev() {
            let done = match held {
                Some(bytes) => self.write(path, bytes).is_ok(),
                None => self.store.delete_path(path, WHO).is_ok(),
            };
            if !done {
                left.push(path.display().to_string());
            }
        }
        self.store.store().hooks().dirs_changed();
        left
    }

    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.store.write_file(path, data).map_err(|e| e.error)
    }
}

/// The name in the folder's own files: its module file's, else `device.json`'s.
fn own_name(folder: &Path) -> String {
    let text = |doc: Map<String, Json>, key: &str| {
        doc.get(key)
            .and_then(Json::as_str)
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
    };
    text(read_json_quiet(&folder.join(MODULE_FILE)), "device")
        .or_else(|| text(read_json_quiet(&folder.join(ID_FILE)), "name"))
        .unwrap_or_default()
}

/// The text with one full stop at its end.
fn sentence(text: &str) -> String {
    format!("{}.", text.trim().trim_end_matches('.'))
}

/// An action's text with everything it names of the old device moved, its kept sounds too.
fn moved_block(block: &str, old: &str, new: &str, sounds: &BTreeMap<String, String>) -> String {
    let mut moves = RefMoves::default();
    moves.sticks.insert(old.to_owned(), new.to_owned());
    moves.files.sounds.clone_from(sounds);
    for found in refs_of(block) {
        let PackRef::Sound(path) = found else {
            continue;
        };
        let sound = kept(&path).filter(|s| py_uuid(&s.device).as_deref() == Some(old));
        if let Some(sound) = sound {
            let moved = Kept {
                device: new.to_owned(),
                file: sound.file,
            };
            moves.files.sounds.insert(path, moved.path());
        }
    }
    rewrite(block, &moves)
}

/// The new id in the old one's spelling, when the text is the old id.
fn moved_text(text: &str, old: &str, new: &str) -> Option<String> {
    (py_uuid(text.trim()).as_deref() == Some(old)).then(|| spelled_like(text, new))
}

/// A setting's value with the old id moved; none when it isn't in it. What the new id had in
/// the same list or table goes: the setup brings its own.
fn moved_value(value: &Json, old: &str, new: &str) -> Option<Json> {
    // The id a list's entry is about: the entry itself, or the first of a pair.
    fn id_of(entry: &Json) -> Option<String> {
        let text = entry.as_str().or_else(|| entry.get(0)?.as_str())?;
        py_uuid(text.trim())
    }
    match value {
        Json::String(text) => moved_text(text, old, new).map(Json::String),
        Json::Array(entries) => {
            let moved: Vec<Option<Json>> =
                entries.iter().map(|e| moved_value(e, old, new)).collect();
            if moved.iter().all(Option::is_none) {
                return None;
            }
            let taken = entries.iter().any(|e| id_of(e).as_deref() == Some(old));
            Some(
                entries
                    .iter()
                    .zip(moved)
                    .filter(|(e, _)| !taken || id_of(e).as_deref() != Some(new))
                    .map(|(e, moved)| moved.unwrap_or_else(|| e.clone()))
                    .collect(),
            )
        }
        Json::Object(table) => {
            let taken = table.keys().any(|k| moved_text(k, old, new).is_some());
            let mut changed = false;
            let mut out = Map::new();
            for (key, held) in table {
                if taken && py_uuid(key.trim()).as_deref() == Some(new) {
                    continue;
                }
                let name = moved_text(key, old, new);
                let inner = moved_value(held, old, new);
                changed |= name.is_some() || inner.is_some();
                out.insert(
                    name.unwrap_or_else(|| key.clone()),
                    inner.unwrap_or_else(|| held.clone()),
                );
            }
            changed.then_some(Json::Object(out))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
