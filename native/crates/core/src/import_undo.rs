// SPDX-License-Identifier: GPL-3.0-only

//! Undo the last import: the one owner of both Undo Imports (08 gap #22, user 2026-12-21,
//! question 33 e). Export / Import Device's Restore Import (08 S80-S84a) and Module Setup's
//! "Import from" Undo (03 S59, 08 S85) keep their records in one book, [`ImportUndo`], each
//! in its own slot: the window's one last import (`Pack`) and one per device and window for
//! Module Setup (user 2026-12-21, question 39 a). Both kinds put their files back by the same
//! rules (questions 35-38 a): every file the import wrote (module file, pictures, sounds) goes
//! back or goes, a folder the import made goes, a file saved again since the import is asked
//! about first (08 Q5), and a device folder renamed since is found again by its id.
//!
//! The Device Pack's own steps (wires, Logical Device and OSC inputs, sounds still played) are
//! in `device_pack/undo.rs` (`ImportUndo::undo_import`); Module Setup's are here
//! ([`ImportUndo::undo_module`]). The app keeps one book and gives it to both windows.
//!
//! The Device Library's Undo of a Copy or Make Active (10 S41) puts the files it wrote outside
//! what the autosave puts back by the same rules (user 2026-12-21, questions 6 a, 8 a-11 a):
//! its record stays in `library.json` and becomes a [`LastImport`] at Undo
//! (`library_made/files.rs`).

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::device_pack::{shown_path, PackStore, Written, WHO};
use crate::module_import::ImportEnv;
use crate::modules::{plain_slug, stored_guid_key, ID_FILE};

/// Who Module Setup's Undo names in History and the log.
const MODULE_WHO: &str = "Configure Module";

/// The writes an Undo makes, through the store that keeps History.
pub trait UndoFiles {
    /// Puts `data` in the file (also over a file damaged since).
    fn replace(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    /// Removes the file.
    fn delete(&self, path: &Path) -> io::Result<()>;
    /// The device folder with this id now (its `device.json`).
    fn dir_of_id(&self, key: &str) -> Option<PathBuf>;
    /// The device folders changed.
    fn dirs_changed(&self);
    /// The folder of the device with this id is gone.
    fn folder_gone(&self, key: &str);
}

/// Restore Import's writes, under the window's name.
pub struct PackFiles<'a>(pub &'a dyn PackStore);

impl UndoFiles for PackFiles<'_> {
    fn replace(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.0.replace(path, data, WHO, true)
    }
    fn delete(&self, path: &Path) -> io::Result<()> {
        self.0.delete_path(path)
    }
    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        self.0.dir_of_id(key)
    }
    fn dirs_changed(&self) {
        self.0.dirs_changed();
    }
    fn folder_gone(&self, key: &str) {
        self.0.folder_gone(key);
    }
}

/// Module Setup's writes, under "Configure Module".
pub struct ModuleFiles<'a>(pub &'a dyn ImportEnv);

impl UndoFiles for ModuleFiles<'_> {
    fn replace(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.0.replace(path, data, MODULE_WHO, true)
    }
    fn delete(&self, path: &Path) -> io::Result<()> {
        self.0.delete_path(path, MODULE_WHO)
    }
    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        self.0.dir_of_id(key)
    }
    fn dirs_changed(&self) {
        self.0.dirs_changed();
    }
    fn folder_gone(&self, key: &str) {
        self.0.folder_gone(key);
    }
}

/// One import's record: the files it replaced (with their previous bytes, None for a new
/// file), what it wrote in them (`written`: a file changed since is asked about, 08 Q5), the
/// wires (Device Pack only), and the folders it made.
#[derive(Debug, Clone, Default)]
pub struct LastImport {
    pub files: Vec<Written>,
    pub wires: Option<crate::device_pack::WiresUndo>,
    /// File path -> the mark of what the import left in it ([`mark_of`]; None: no file).
    pub written: BTreeMap<String, Option<String>>,
    /// Folders the import made, removed by Undo when nothing else is left in them.
    pub dirs: Vec<PathBuf>,
    /// Who the profile was (the caller's token); the wires go back only into the same one.
    pub profile_token: String,
    /// Each device folder the files are in with the device's id (its `device.json`): a folder
    /// renamed since the import is found again by that id, not by its old path.
    pub homes: Vec<(PathBuf, String)>,
}

impl LastImport {
    /// A record of these files and the folders the import made, as they are now.
    pub(crate) fn of(files: Vec<Written>, dirs: Vec<PathBuf>) -> LastImport {
        let written = written_of(&files);
        let mut homes = Vec::new();
        homes_of(files_paths(&files), &mut homes);
        homes_of(dirs.iter().cloned(), &mut homes);
        LastImport {
            files,
            written,
            dirs,
            homes,
            ..LastImport::default()
        }
    }

    /// Where a recorded path is now. A device folder renamed since the import is found again
    /// by the device's id (its `device.json`), and the file by its name inside it; a folder at
    /// the old path counts only while it holds the same id (another device may have taken the
    /// name since). None: the device's folder is gone.
    pub(crate) fn resolve(&self, files: &dyn UndoFiles, path: &Path) -> Option<PathBuf> {
        let home = self
            .homes
            .iter()
            .filter(|(folder, _)| path.starts_with(folder))
            .max_by_key(|(folder, _)| folder.as_os_str().len());
        let Some((folder, key)) = home else {
            return Some(path.to_path_buf());
        };
        if key.is_empty() {
            return folder.is_dir().then(|| path.to_path_buf());
        }
        let same = || crate::module_folders::dir_id(folder).eq_ignore_ascii_case(key.trim());
        if folder.is_dir() && same() {
            return Some(path.to_path_buf());
        }
        let now = files.dir_of_id(key)?;
        let rel = path.strip_prefix(folder).ok()?;
        Some(now.join(rel))
    }

    /// Puts one file back as it was before the import (through the store: History shows a
    /// removal once it went through; the old bytes go back as they were, also over a file
    /// damaged since). What could not be put back goes to `failed` and is said in `notes`.
    pub(crate) fn put_file_back(
        &self,
        files: &dyn UndoFiles,
        (path, previous): &Written,
        notes: &mut Vec<String>,
        failed: &mut Vec<Written>,
    ) {
        let Some(now) = self.resolve(files, path) else {
            if previous.is_some() {
                notes.push(folder_gone_note(&shown_path(path)));
            }
            return;
        };
        let done = match previous {
            None => files.delete(&now),
            Some(bytes) => files.replace(&now, bytes),
        };
        if done.is_err() {
            notes.push(format!("{} couldn't be restored.", shown_path(&now)));
            failed.push((path.clone(), previous.clone()));
        }
        drop_empty_sounds(&now);
    }

    /// Files of the import saved again since (the Device Mapping Editor, Module Setup);
    /// undoing it would lose those changes (08 Q5). Shown names, each once.
    pub(crate) fn changed_since(&self, files: &dyn UndoFiles) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (path, _) in &self.files {
            let key = path.to_string_lossy().into_owned();
            let Some(now) = self.resolve(files, path) else {
                continue;
            };
            if let Some(kept) = self.written.get(&key) {
                if mark_now(&now) != *kept {
                    let shown = shown_path(&now);
                    if !names.contains(&shown) {
                        names.push(shown);
                    }
                }
            }
        }
        names
    }

    /// Removes the folders the import made (where they are now), once nothing else is in them.
    pub(crate) fn remove_made_dirs(&self, files: &dyn UndoFiles) {
        for folder in &self.dirs {
            if let Some(now) = self
                .resolve(files, &folder.join("x"))
                .map(|p| p.parent().map(Path::to_path_buf).unwrap_or_default())
            {
                remove_made_dir(files, &now);
            }
        }
    }
}

/// The question asked before an Undo that would lose changes saved since the import (08 Q5).
/// `step`: the button's name ("Restore Import", "Undo").
pub(crate) fn changed_question(changed: &[String], step: &str) -> String {
    changed_after(changed, "the import", step)
}

/// The same question after another change (`what`: "the copy", 10 S41, question 8 a).
pub(crate) fn changed_after(changed: &[String], what: &str, step: &str) -> String {
    format!(
        "These files changed after {what}: {}. {step} discards those changes.",
        changed.join(", ")
    )
}

/// A file that can't go back because its device's folder is gone.
pub(crate) fn folder_gone_note(shown: &str) -> String {
    format!("{shown} couldn't be restored because the device's folder is gone.")
}

/// Logical Device inputs the import made that stay: actions use them now (08 Q21).
pub(crate) fn logical_kept_note(names: &[String]) -> String {
    format!(
        "These stay on the Logical Device because they have actions now: {}.",
        names.join(", ")
    )
}

/// A profile device entry the import added that stays: the device has actions in the profile now
/// (W3f; the lead's draft words, for the user's approval). `controls` as the load names them
/// ("Button 3 (Default)"), all of them, joined as the Logical Device's sentence joins its list.
pub(crate) fn device_kept_note(device: &str, controls: &[String]) -> String {
    format!(
        "{device} stays in the profile because it has actions now: {}.",
        controls.join(", ")
    )
}

/// OSC inputs the import made that stay: actions use them now.
pub(crate) fn osc_kept_note(names: &[String]) -> String {
    format!(
        "These stay on OSC because they have actions now: {}.",
        names.join(", ")
    )
}

/// Sounds the import brought that stay: actions play them now.
pub(crate) fn sounds_kept_note(names: &[String]) -> String {
    format!(
        "These sounds stay because actions play them now: {}.",
        names.join(", ")
    )
}

/// Whether the file is in a device's `sounds` folder.
pub(crate) fn is_sound(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|folder| folder == crate::file_refs::SOUNDS)
}

/// Removes the `sounds` folder this file was in, when nothing is left in it.
pub(crate) fn drop_empty_sounds(path: &Path) {
    if let Some(folder) = path.parent().filter(|_| is_sound(path)) {
        // Windows removes only an empty folder.
        let _ = std::fs::remove_dir(folder);
    }
}

/// The mark of a file's bytes: a later edit changes it.
pub(crate) fn mark_of(bytes: &[u8]) -> String {
    crate::fingerprint::sha1_hex(bytes, 40)
}

/// The mark of what the file holds now (None: no file).
fn mark_now(path: &Path) -> Option<String> {
    if path.is_file() {
        std::fs::read(path).ok().map(|b| mark_of(&b))
    } else {
        None
    }
}

/// The mark of what the import left in each file it wrote, to see later edits.
pub(crate) fn written_of(files: &[Written]) -> BTreeMap<String, Option<String>> {
    files
        .iter()
        .map(|(path, _)| (path.to_string_lossy().into_owned(), mark_now(path)))
        .collect()
}

/// The device folder a file is in (the nearest folder above it with a `device.json`) and the
/// id that file holds.
fn home_of(path: &Path) -> Option<(PathBuf, String)> {
    let mut at = path.parent();
    while let Some(folder) = at {
        let id_file = folder.join(ID_FILE);
        if id_file.is_file() {
            let key = std::fs::read(&id_file)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| v.get("id").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            return Some((folder.to_path_buf(), key));
        }
        at = folder.parent();
    }
    None
}

/// The homes of these files and folders, each folder once.
pub(crate) fn homes_of(
    paths: impl IntoIterator<Item = PathBuf>,
    into: &mut Vec<(PathBuf, String)>,
) {
    for path in paths {
        let found = if path.join(ID_FILE).is_file() {
            home_of(&path.join("x"))
        } else {
            home_of(&path)
        };
        if let Some(home) = found {
            if !into.iter().any(|(f, _)| *f == home.0) {
                into.push(home);
            }
        }
    }
}

pub(crate) fn files_paths(files: &[Written]) -> Vec<PathBuf> {
    files.iter().map(|(p, _)| p.clone()).collect()
}

/// Removes a device folder an undone import made, when only its
/// `device.json` and empty sub-folders are left.
pub fn remove_made_dir(files: &dyn UndoFiles, folder: &Path) {
    if !folder.is_dir() {
        return;
    }
    if has_other_file(folder, &folder.join(ID_FILE)) {
        return;
    }
    let key = crate::module_folders::dir_id(folder);
    let _ = std::fs::remove_dir_all(folder);
    files.dirs_changed();
    if !key.is_empty() && !folder.is_dir() {
        files.folder_gone(&key);
    }
}

fn has_other_file(folder: &Path, keep: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if has_other_file(&path, keep) {
                return true;
            }
        } else if path != keep {
            return true;
        }
    }
    false
}

/// Module Setup's record of one device in one window, with its place in time (the latest
/// answers when no device is named).
#[derive(Debug, Clone)]
struct ModuleSlot {
    at: u64,
    last: LastImport,
}

/// The key of Module Setup's record: the device (its stored id, else its name) and the window.
fn module_key(device_name: &str, guid: &str, window: &str) -> (String, String) {
    let stored = stored_guid_key(guid);
    let device = if stored.is_empty() {
        format!("name:{}", plain_slug(device_name))
    } else {
        stored
    };
    (device, window.to_owned())
}

/// What Module Setup's Undo did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleUndone {
    /// No record.
    Nothing,
    /// Files changed since the import: the question; nothing changed.
    Ask(String),
    /// The module file couldn't be put back; the record stays.
    Failed,
    /// Done: the record goes. The module file was new (removed) or put back; notes name
    /// what else couldn't be.
    Done { was_new: bool, notes: Vec<String> },
}

/// Undo the last import: the one book of both kinds (see the module doc).
#[derive(Debug, Clone, Default)]
pub struct ImportUndo {
    /// Export / Import Device's last import.
    pub(crate) last: Option<LastImport>,
    /// Module Setup's, one per device and window.
    modules: BTreeMap<(String, String), ModuleSlot>,
    serial: u64,
}

impl ImportUndo {
    pub fn new() -> ImportUndo {
        ImportUndo::default()
    }

    // ---- Export / Import Device's slot ---------------------------------------------------

    /// `can_undo_import`.
    pub fn can_undo(&self) -> bool {
        self.last.is_some()
    }

    /// The record, for tests and the app's own checks.
    pub fn last(&self) -> Option<&LastImport> {
        self.last.as_ref()
    }

    /// `drop_import_undo`: keeps the last import; Restore Import is no longer offered.
    pub fn drop_import_undo(&mut self) {
        self.last = None;
    }

    /// Export / Import Device's slot alone, for the length of one import or Restore Import
    /// (the book is not held while the open profile is: Module Setup records meanwhile).
    pub fn take_pack(&mut self) -> ImportUndo {
        ImportUndo {
            last: self.last.take(),
            ..ImportUndo::default()
        }
    }

    /// Puts back the slot [`take_pack`](Self::take_pack) took, as the import left it.
    pub fn put_pack(&mut self, pack: ImportUndo) {
        self.last = pack.last;
    }

    /// `apply_zip`'s `record_undo=True` tail: a new import keeps the one before it for
    /// good (only an import that changed something is recorded: the caller does not call
    /// this for a failed one, which leaves the last one undoable).
    pub fn record(
        &mut self,
        files: Vec<Written>,
        wires: Option<crate::device_pack::WiresUndo>,
        profile_token: &str,
    ) {
        self.drop_import_undo();
        self.last = Some(LastImport {
            wires,
            profile_token: profile_token.to_owned(),
            ..LastImport::of(files, Vec::new())
        });
    }

    /// `add_to_last_import`: makes files written before the last import part of its Undo
    /// Import step; `made_dir`: the folder that import made.
    pub fn add_to_last_import(&mut self, files: &[Written], made_dir: Option<&Path>) {
        let last = self.last.get_or_insert_with(LastImport::default);
        let mut all: Vec<Written> = files.to_vec();
        all.extend(std::mem::take(&mut last.files));
        last.written = written_of(&all);
        homes_of(files_paths(&all), &mut last.homes);
        last.files = all;
        if let Some(dir) = made_dir {
            last.dirs.push(dir.to_path_buf());
            homes_of([dir.to_path_buf()], &mut last.homes);
        }
    }

    /// `changed_since_import`: files of the last import saved again since (the Device
    /// Mapping Editor, Module Setup); Restore Import would lose those changes (08 Q5).
    pub fn changed_since_import(&self, store: &dyn PackStore) -> Vec<String> {
        self.last
            .as_ref()
            .map(|last| last.changed_since(&PackFiles(store)))
            .unwrap_or_default()
    }

    // ---- Module Setup's slots ------------------------------------------------------------

    /// Records Module Setup's import onto this device in this window: `files` (the module
    /// file first, then the pictures it copied in), `made_dir` (the device folder it made).
    pub fn record_module(
        &mut self,
        device_name: &str,
        guid: &str,
        window: &str,
        files: Vec<Written>,
        made_dir: Option<PathBuf>,
    ) {
        self.serial += 1;
        let at = self.serial;
        self.modules.insert(
            module_key(device_name, guid, window),
            ModuleSlot {
                at,
                last: LastImport::of(files, made_dir.into_iter().collect()),
            },
        );
    }

    /// The key of the record asked for: this device's in this window, or,
    /// with no device named, the latest one.
    fn module_slot_key(
        &self,
        device_name: &str,
        guid: &str,
        window: &str,
    ) -> Option<(String, String)> {
        if !device_name.is_empty() || !guid.is_empty() {
            let key = module_key(device_name, guid, window);
            return self.modules.contains_key(&key).then_some(key);
        }
        self.modules
            .iter()
            .max_by_key(|(_, slot)| slot.at)
            .map(|(k, _)| k.clone())
    }

    /// `can_undo_file_import`: this device's last "Import from" in this window can be undone
    /// (with no device named: any).
    pub fn can_undo_module(&self, device_name: &str, guid: &str, window: &str) -> bool {
        self.module_slot_key(device_name, guid, window).is_some()
    }

    /// `drop_file_import_undo`: the import stays: its Undo is dropped. With no device named,
    /// every one is.
    pub fn drop_module_undo(&mut self, device_name: &str, guid: &str, window: &str) {
        if device_name.is_empty() && guid.is_empty() {
            self.modules.clear();
            return;
        }
        self.modules.remove(&module_key(device_name, guid, window));
    }

    /// The record asked for, a copy: the files are put back without the book held.
    pub fn module_record(
        &self,
        device_name: &str,
        guid: &str,
        window: &str,
    ) -> Option<((String, String), LastImport)> {
        let key = self.module_slot_key(device_name, guid, window)?;
        let last = self.modules.get(&key)?.last.clone();
        Some((key, last))
    }

    /// The record is done with (put back): it goes.
    pub fn forget_module(&mut self, key: &(String, String)) {
        self.modules.remove(key);
    }

    /// Module Setup's Undo of one record (03 S59, 08 S85, by Restore Import's file rules,
    /// questions 35-38 a): a file saved again since is asked about first unless `force`; the
    /// module file goes back first (a failure leaves everything as it was), then the
    /// pictures the import copied in go, then the folder it made.
    pub fn undo_module(record: &LastImport, files: &dyn UndoFiles, force: bool) -> ModuleUndone {
        let changed = record.changed_since(files);
        if !changed.is_empty() && !force {
            return ModuleUndone::Ask(changed_question(&changed, "Undo"));
        }
        let Some((module_file, rest)) = record.files.split_first() else {
            return ModuleUndone::Nothing;
        };
        let mut notes: Vec<String> = Vec::new();
        let mut failed: Vec<Written> = Vec::new();
        record.put_file_back(files, module_file, &mut notes, &mut failed);
        let gone = record.resolve(files, &module_file.0).is_none() && module_file.1.is_some();
        if !failed.is_empty() || gone {
            return ModuleUndone::Failed;
        }
        for picture in rest.iter().rev() {
            record.put_file_back(files, picture, &mut notes, &mut failed);
        }
        if failed.is_empty() {
            record.remove_made_dirs(files);
        }
        ModuleUndone::Done {
            was_new: module_file.1.is_none(),
            notes,
        }
    }
}

#[cfg(test)]
mod tests;
