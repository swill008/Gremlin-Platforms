// SPDX-License-Identifier: GPL-3.0-only

//! Undo Import (`gremlin/device_pack.py`: `_last_import`, `can_undo_import`,
//! `add_to_last_import`, `drop_import_undo`, `changed_since_import`, `undo_import`,
//! `_remove_made_dir`, `_logical_has_actions`, `_osc_has_actions`).
//!
//! Python keeps the last import in a module global; here [`ImportUndo`] holds it and the
//! app keeps one. The profile Python compares by identity (`profile is current_profile`)
//! is compared by a token the caller chooses when it records the import and passes again
//! when it undoes it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::event::UUID_LOGICAL_DEVICE;
use crate::file_refs::{kept, SOUNDS};

/// The last import: the files it replaced (with their previous bytes, None for a new
/// file), what it wrote in them (`written`: a file changed since is asked about, 08 Q5),
/// the wires, and the folders it made.
#[derive(Debug, Clone, Default)]
pub struct LastImport {
    pub files: Vec<Written>,
    pub wires: Option<WiresUndo>,
    /// File path -> what the import left in it (`_written`).
    pub written: BTreeMap<String, Option<Vec<u8>>>,
    /// Folders the import made, removed by Undo when nothing else is left in them.
    pub dirs: Vec<PathBuf>,
    /// Who the profile was (the caller's token); the wires go back only into the same one.
    pub profile_token: String,
    /// Each device folder the files are in with the device's id (its `device.json`): a folder
    /// renamed since the import is found again by that id, not by its old path.
    pub homes: Vec<(PathBuf, String)>,
}

impl LastImport {
    /// Where a recorded path is now. A device folder renamed since the import is found again
    /// by the device's id (its `device.json`), and the file by its name inside it. None: the
    /// device's folder is gone.
    fn resolve(&self, store: &dyn PackStore, path: &Path) -> Option<PathBuf> {
        let home = self
            .homes
            .iter()
            .filter(|(folder, _)| path.starts_with(folder))
            .max_by_key(|(folder, _)| folder.as_os_str().len());
        let Some((folder, key)) = home else {
            return Some(path.to_path_buf());
        };
        if folder.is_dir() {
            return Some(path.to_path_buf());
        }
        if key.is_empty() {
            return None;
        }
        let now = store.dir_of_id(key)?;
        let rel = path.strip_prefix(folder).ok()?;
        Some(now.join(rel))
    }

    /// Puts one file back as it was before the import (through the store: History shows a
    /// removal once it went through; the old bytes go back as they were, also over a file
    /// damaged since). What could not be put back goes to `failed` and is said in `notes`.
    fn put_file_back(
        &self,
        store: &dyn PackStore,
        (path, previous): &Written,
        notes: &mut Vec<String>,
        failed: &mut Vec<Written>,
    ) {
        let Some(now) = self.resolve(store, path) else {
            if previous.is_some() {
                notes.push(format!(
                    "{} couldn't be restored because the device's folder is gone.",
                    shown_path(path)
                ));
            }
            return;
        };
        let done = match previous {
            None => store.delete_path(&now),
            Some(bytes) => store.replace(&now, bytes, WHO, true),
        };
        if done.is_err() {
            notes.push(format!("{} couldn't be restored.", shown_path(&now)));
            failed.push((path.clone(), previous.clone()));
        }
        drop_empty_sounds(&now);
    }
}

/// Whether the file is in a device's `sounds` folder.
fn is_sound(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|folder| folder == SOUNDS)
}

/// Removes the `sounds` folder this file was in, when nothing is left in it.
pub(super) fn drop_empty_sounds(path: &Path) {
    if let Some(folder) = path.parent().filter(|_| is_sound(path)) {
        // Windows removes only an empty folder.
        let _ = std::fs::remove_dir(folder);
    }
}

/// Whether one of these actions (their `refs_of`) plays the kept sound at `file`.
fn is_played(store: &dyn PackStore, played: &[String], file: &Path) -> bool {
    let name = file_name_of(file).to_lowercase();
    let home = file.parent().and_then(Path::parent);
    played.iter().filter_map(|path| kept(path)).any(|sound| {
        sound.file.to_lowercase() == name
            && store
                .dir_of_id(&sound.device)
                .is_none_or(|dir| Some(dir.as_path()) == home)
    })
}

/// `undo_import`'s answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoOutcome {
    pub ok: bool,
    /// `{"ask": True, ...}`: files changed since the import; nothing changed.
    pub ask: bool,
    pub changed: Vec<String>,
    pub error: String,
    pub report: String,
    /// The Logical Device lost inputs (Python emits `logicalDeviceModified`).
    pub logical_changed: bool,
    /// OSC lost rows (Python emits `oscDeviceModified`).
    pub osc_changed: bool,
    /// Part of it could not be put back; the record is kept so it can be tried again.
    pub incomplete: bool,
}

/// `_last_import` and the functions around it.
#[derive(Debug, Clone, Default)]
pub struct ImportUndo {
    last: Option<LastImport>,
}

fn bytes_now(path: &Path) -> Option<Vec<u8>> {
    if path.is_file() {
        std::fs::read(path).ok()
    } else {
        None
    }
}

/// `_written`: what the import left in each file it wrote, to see later edits.
fn written_of(files: &[Written]) -> BTreeMap<String, Option<Vec<u8>>> {
    files
        .iter()
        .map(|(path, _)| (path.to_string_lossy().into_owned(), bytes_now(path)))
        .collect()
}

/// The device folder a file is in (the nearest folder above it with a `device.json`) and the
/// id that file holds.
fn home_of(path: &Path) -> Option<(PathBuf, String)> {
    let mut at = path.parent();
    while let Some(folder) = at {
        let id_file = folder.join(crate::modules::ID_FILE);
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
fn homes_of(paths: impl IntoIterator<Item = PathBuf>, into: &mut Vec<(PathBuf, String)>) {
    for path in paths {
        let found = if path.join(crate::modules::ID_FILE).is_file() {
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

fn files_paths(files: &[Written]) -> Vec<PathBuf> {
    files.iter().map(|(p, _)| p.clone()).collect()
}

/// `_remove_made_dir`: removes a device folder an undone import made, when only its
/// `device.json` and empty sub-folders are left.
pub fn remove_made_dir(store: &dyn PackStore, folder: &Path) {
    if !folder.is_dir() {
        return;
    }
    if has_other_file(folder, &folder.join("device.json")) {
        return;
    }
    let key = crate::module_folders::dir_id(folder);
    let _ = std::fs::remove_dir_all(folder);
    store.dirs_changed();
    if !key.is_empty() && !folder.is_dir() {
        store.folder_gone(&key);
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

/// The profile's input (type, number) on a device has actions
/// (`_logical_has_actions`, `_osc_has_actions`: Restore Import keeps it then, 08 Q21; also
/// `ui.osc_device_model.has_actions`, which an OSC input's type change asks).
pub fn has_actions(profile: &ProfileModel, device: &str, kind: InputType, number: i64) -> bool {
    let device = normalize_uuid(device);
    profile.inputs().any(|item| {
        item.device_id == device
            && InputType::from_name(&item.input_type).ok() == Some(kind)
            && crate::pyfloat::python_int(&item.input_id) == Some(number)
            && !item.bindings.is_empty()
    })
}

impl ImportUndo {
    pub fn new() -> ImportUndo {
        ImportUndo::default()
    }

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

    /// `apply_zip`'s `record_undo=True` tail: a new import keeps the one before it for
    /// good (only an import that changed something is recorded: the caller does not call
    /// this for a failed one, which leaves the last one undoable).
    pub fn record(&mut self, files: Vec<Written>, wires: Option<WiresUndo>, profile_token: &str) {
        self.drop_import_undo();
        let written = written_of(&files);
        let mut homes = Vec::new();
        homes_of(files_paths(&files), &mut homes);
        self.last = Some(LastImport {
            files,
            wires,
            written,
            dirs: Vec::new(),
            profile_token: profile_token.to_owned(),
            homes,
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
        let Some(last) = &self.last else {
            return Vec::new();
        };
        let mut names: Vec<String> = Vec::new();
        for (path, _) in &last.files {
            let key = path.to_string_lossy().into_owned();
            let Some(now) = last.resolve(store, path) else {
                continue;
            };
            if let Some(kept) = last.written.get(&key) {
                if bytes_now(&now) != *kept {
                    let shown = shown_path(&now);
                    if !names.contains(&shown) {
                        names.push(shown);
                    }
                }
            }
        }
        names
    }

    /// `undo_import(force)`: puts back what the last import replaced. A file changed
    /// since the import is asked about first (08 Q5, GL-031): `ask` and nothing changes;
    /// `force` puts it back anyway. `profile`: the open profile and its token.
    ///
    /// Differences from Python: the signals (`logicalDeviceModified`, `configChanged`,
    /// `profileChanged`) are for the app to send, from the answer's flags; `delete_mode`
    /// is the profile model's (Python's `mode_delete.delete_mode` also closes running modes
    /// and pages, which the app does).
    pub fn undo_import(
        &mut self,
        force: bool,
        store: &dyn PackStore,
        world: &dyn PackWorld,
        profile: Option<(&str, &mut ProfileModel)>,
    ) -> UndoOutcome {
        // The profile is not edited while a Run is going (04 S49): a Restore Import that
        // would put the wires back does nothing, not even the files, and says nothing (the
        // program's existing log line only).
        if let (Some(last), Some((token, open))) = (&self.last, &profile) {
            if last.wires.is_some() && last.profile_token == *token && open.refuse_edit() {
                return UndoOutcome::default();
            }
        }
        let changed = self.changed_since_import(store);
        if !changed.is_empty() && !force {
            return UndoOutcome {
                ok: false,
                ask: true,
                error: format!(
                    "These files changed after the import: {}. Restore Import discards those \
                     changes.",
                    changed.join(", ")
                ),
                changed,
                ..UndoOutcome::default()
            };
        }
        let Some(record) = self.last.take() else {
            return UndoOutcome {
                error: "There's no import to restore.".into(),
                ..UndoOutcome::default()
            };
        };
        let mut notes: Vec<String> = Vec::new();
        // What could not be put back stays in the record, so Restore Import can be tried again.
        let mut failed_files: Vec<Written> = Vec::new();
        // The sounds wait until the actions are back: one that is still played stays.
        let (sounds, files): (Vec<&Written>, Vec<&Written>) =
            record.files.iter().partition(|(path, _)| is_sound(path));
        for file in files.into_iter().rev() {
            record.put_file_back(store, file, &mut notes, &mut failed_files);
        }
        // The sounds the open profile plays (None: the import's profile isn't open).
        let mut played: Option<Vec<String>> = Some(Vec::new());
        let mut failed_wires: Option<WiresUndo> = None;
        let mut logical_changed = false;
        let mut osc_changed = false;
        if let Some(wires) = &record.wires {
            match profile {
                Some((token, profile)) if token == record.profile_token => {
                    let (left_out, failed_inputs) =
                        restore_inputs(profile, &wires.uid, &wires.restore, &wires.added);
                    if !left_out.is_empty() {
                        notes.push(format!(
                            "These were left out because their mode isn't in the profile: {}.",
                            left_out.join(", ")
                        ));
                    }
                    // The full delete (running modes, main window, pages) is the app's;
                    // the profile alone is done here.
                    let mut failed_modes: Vec<String> = Vec::new();
                    for mode in wires.modes.iter().rev() {
                        if profile.mode_exists(mode)
                            && profile.bindings_in_mode(mode) == 0
                            && profile.mode_names().len() > 1
                            && profile.delete_mode(mode).is_err()
                        {
                            failed_modes.push(mode.clone());
                        }
                    }
                    if !failed_inputs.is_empty() || !failed_modes.is_empty() {
                        let mut named: Vec<String> = failed_inputs
                            .iter()
                            .map(|b| {
                                format!(
                                    "{} {} in {}",
                                    capitalize(b.key.input_type.name()),
                                    b.key.input_id,
                                    b.key.mode
                                )
                            })
                            .collect();
                        named.extend(failed_modes.iter().map(|m| format!("mode {m}")));
                        notes.push(format!(
                            "These couldn't be put back in the profile: {}.",
                            named.join(", ")
                        ));
                        failed_wires = Some(WiresUndo {
                            uid: wires.uid.clone(),
                            restore: failed_inputs,
                            added: Vec::new(),
                            modes: failed_modes,
                            logical: Vec::new(),
                            osc: Vec::new(),
                            osc_targets: Vec::new(),
                        });
                    }
                    let mut kept: Vec<String> = Vec::new();
                    for made in &wires.logical {
                        // By its permanent id: the number may have changed since.
                        let Some((kind, number)) = world.logical_ident_of_uid(made) else {
                            continue;
                        };
                        if has_actions(profile, UUID_LOGICAL_DEVICE, kind, number) {
                            // Actions added since the import stay with it (08 Q21).
                            kept.push(format!("{} {number}", capitalize(kind.name())));
                            continue;
                        }
                        world.logical_delete(kind, number);
                        logical_changed = true;
                    }
                    let mut osc_kept: Vec<String> = Vec::new();
                    for made in &wires.osc {
                        let Some(((kind, number), label)) = world.osc_row_of_uid(made) else {
                            continue;
                        };
                        let osc_kind = InputType::from_name(&kind).ok();
                        if osc_kind.is_some_and(|k| has_actions(profile, UUID_OSC, k, number)) {
                            osc_kept.push(label);
                            continue;
                        }
                        world.osc_delete(made);
                        osc_changed = true;
                    }
                    // A target the import added goes too, unless an action sends to it.
                    for id in &wires.osc_targets {
                        let used = profile.library().iter().any(|action| {
                            refs_of(&et_tostring(action))
                                .iter()
                                .any(|r| matches!(r, PackRef::OscTarget { id: to, .. } if to == id))
                        });
                        if !used {
                            world.osc_target_remove(id);
                        }
                    }
                    let plays = |action: &Element| {
                        refs_of(&et_tostring(action))
                            .into_iter()
                            .filter_map(|named| match named {
                                PackRef::Sound(path) => Some(path),
                                _ => None,
                            })
                    };
                    played = Some(profile.library().iter().flat_map(plays).collect());
                    if !osc_kept.is_empty() {
                        notes.push(format!(
                            "These stay on OSC because they have actions now: {}.",
                            osc_kept.join(", ")
                        ));
                    }
                    if !kept.is_empty() {
                        notes.push(format!(
                            "These stay on the Logical Device because they have actions now: {}.",
                            kept.join(", ")
                        ));
                    }
                }
                _ => {
                    // Its imported actions still play the sounds.
                    played = None;
                    notes.push(
                        "A different profile is open now, so the actions weren't restored.".into(),
                    );
                }
            }
        }
        let mut sounds_kept: Vec<String> = Vec::new();
        for file in sounds.into_iter().rev() {
            let Some(played) = &played else {
                continue;
            };
            let now = record.resolve(store, &file.0);
            if now.is_some_and(|now| is_played(store, played, &now)) {
                sounds_kept.push(file_name_of(&file.0));
                continue;
            }
            record.put_file_back(store, file, &mut notes, &mut failed_files);
        }
        if !sounds_kept.is_empty() {
            sounds_kept.reverse();
            notes.push(format!(
                "These sounds stay because actions play them now: {}.",
                sounds_kept.join(", ")
            ));
        }
        // The folders the import made go once their files are back; with a file left they stay
        // until the next try.
        if failed_files.is_empty() {
            for folder in &record.dirs {
                if let Some(now) = record
                    .resolve(store, &folder.join("x"))
                    .map(|p| p.parent().map(Path::to_path_buf).unwrap_or_default())
                {
                    remove_made_dir(store, &now);
                }
            }
        }
        if osc_changed {
            // OSC's file after the Device Pack changed its rows.
            if let Err(e) = world.osc_save() {
                notes.push(e);
            }
        }
        if logical_changed {
            // Out of the module file too (08 S80).
            if let Err(e) = world.logical_save() {
                notes.push(e);
            }
        }
        let failed_files_kept = !failed_files.is_empty();
        let incomplete = failed_files_kept || failed_wires.is_some();
        let mut lines = vec![if incomplete {
            "Not everything could be put back. You can choose Restore Import again.".to_owned()
        } else {
            "Restored the device as it was before the import.".to_owned()
        }];
        lines.extend(notes);
        if incomplete {
            // Back in the order the import wrote them.
            failed_files.reverse();
            let written = written_of(&failed_files);
            self.last = Some(LastImport {
                files: failed_files,
                wires: failed_wires,
                written,
                dirs: if failed_files_kept {
                    record.dirs.clone()
                } else {
                    Vec::new()
                },
                profile_token: record.profile_token.clone(),
                homes: record.homes.clone(),
            });
        }
        UndoOutcome {
            ok: true,
            report: lines.join("\n"),
            logical_changed,
            osc_changed,
            incomplete,
            ..UndoOutcome::default()
        }
    }
}

impl<'a> PackImport<'a> {
    /// `apply_zip` with `record_undo=True`: a new import keeps the one before it for good,
    /// and only an import that changed something is recorded. Returns the outcome and
    /// whether it can be undone (Python's `canUndo`).
    #[allow(clippy::too_many_arguments)]
    pub fn apply_recorded(
        &self,
        undo: &mut ImportUndo,
        profile_token: &str,
        bytes: &[u8],
        target_name: &str,
        selection: &Selection,
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        target_guid: &str,
    ) -> (ApplyOutcome, bool) {
        let mut out = self.apply_zip(bytes, target_name, selection, profile, fresh, target_guid);
        if out.ok {
            undo.record(
                std::mem::take(&mut out.files),
                out.wires.take(),
                profile_token,
            );
            // The folders it made leave with it.
            for dir in &out.made_dirs {
                undo.add_to_last_import(&[], Some(dir));
            }
            // The record owns them now; the answer keeps copies for the caller's report.
            if let Some(last) = undo.last() {
                out.files = last.files.clone();
                out.wires = last.wires.clone();
            }
        }
        let can = out.ok;
        (out, can)
    }
}

/// `put_inputs_back` for Restore Import, which says what it could not put back: the modes
/// that are gone (named once each) and the inputs the profile refused (kept for another try).
fn restore_inputs(
    profile: &mut ProfileModel,
    uid: &str,
    restore: &[InputBack],
    added: &[InputKey],
) -> (Vec<String>, Vec<InputBack>) {
    if !added.is_empty() {
        profile.drop_inputs(uid, added);
    }
    let mut left_out: Vec<String> = Vec::new();
    let mut failed: Vec<InputBack> = Vec::new();
    for back in restore {
        let mode = profile.mode_now_called(&back.key.mode);
        if !profile.mode_exists(&mode) {
            if !left_out.contains(&mode) {
                left_out.push(mode);
            }
            continue;
        }
        let key = InputKey {
            mode,
            ..back.key.clone()
        };
        if profile
            .put_input(&key, Some(&back.snapshot), false)
            .is_err()
        {
            failed.push(back.clone());
        }
    }
    (left_out, failed)
}
