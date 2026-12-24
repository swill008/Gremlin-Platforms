// SPDX-License-Identifier: GPL-3.0-only

//! Restore Import's own steps: the wires, the Logical Device and OSC inputs
//! and OSC targets the import made, the sounds still played. The record and the file rules
//! are the one Undo Import owner's, [`crate::import_undo`] (08 gap #22, question 33 e).
//!
//! The open profile is compared by a
//! token the caller chooses when it records the import and passes again when it undoes it.

use std::path::Path;

use super::*;
use crate::event::UUID_LOGICAL_DEVICE;
use crate::file_refs::kept;
pub(super) use crate::import_undo::drop_empty_sounds;
use crate::import_undo::{
    changed_question, device_kept_note, is_sound, logical_kept_note, osc_kept_note,
    sounds_kept_note, written_of, PackFiles,
};

/// Removes, over the Device Pack's store, a device folder an undone (or failed)
/// import made goes when only its `device.json` and empty sub-folders are left.
pub fn remove_made_dir(store: &dyn PackStore, folder: &Path) {
    crate::import_undo::remove_made_dir(&PackFiles(store), folder);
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
    /// The Logical Device lost inputs (the app announces the change).
    pub logical_changed: bool,
    /// OSC lost rows (the app announces the change).
    pub osc_changed: bool,
    /// Part of it could not be put back; the record is kept so it can be tried again.
    pub incomplete: bool,
}

/// The profile's input (type, number) on a device has actions
/// (whether the Logical Device or OSC holds actions: Restore Import keeps it then, 08 Q21; also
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
    /// `undo_import(force)`: puts back what the last import replaced. A file changed
    /// since the import is asked about first (08 Q5, GL-031): `ask` and nothing changes;
    /// `force` puts it back anyway. `profile`: the open profile and its token.
    ///
    /// The signals (`logicalDeviceModified`, `configChanged`,
    /// `profileChanged`) are for the app to send, from the answer's flags; `delete_mode`
    /// is the profile model's (it does not close running modes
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
                error: changed_question(&changed, "Restore Import"),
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
        let files_out = PackFiles(store);
        let mut notes: Vec<String> = Vec::new();
        // What could not be put back stays in the record, so Restore Import can be tried again.
        let mut failed_files: Vec<Written> = Vec::new();
        // The sounds wait until the actions are back: one that is still played stays.
        let (sounds, files): (Vec<&Written>, Vec<&Written>) =
            record.files.iter().partition(|(path, _)| is_sound(path));
        for file in files.into_iter().rev() {
            record.put_file_back(&files_out, file, &mut notes, &mut failed_files);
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
                    // The boxes the import kept with nothing reaching them go too (rv4-S1).
                    profile.drop_kept_boxes(&wires.kept_boxes);
                    // The free control boxes as they were (16 S63, S97; D-16-FREE-CONTROL).
                    if let Some(free) = &wires.free {
                        profile.set_free_controls(free.clone());
                    }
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
                    // The device entry the import added goes when nothing uses it (W3f, 08 S80); with
                    // actions on the device now it stays, and is named.
                    if wires.remembered {
                        if let Some(note) = forget_added_device(profile, &wires.uid, &wires.restore)
                        {
                            notes.push(note);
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
                            remembered: false,
                            kept_boxes: Vec::new(),
                            free: None,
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
                        notes.push(osc_kept_note(&osc_kept));
                    }
                    if !kept.is_empty() {
                        notes.push(logical_kept_note(&kept));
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
            let now = record.resolve(&files_out, &file.0);
            if now.is_some_and(|now| is_played(store, played, &now)) {
                sounds_kept.push(file_name_of(&file.0));
                continue;
            }
            record.put_file_back(&files_out, file, &mut notes, &mut failed_files);
        }
        if !sounds_kept.is_empty() {
            sounds_kept.reverse();
            notes.push(sounds_kept_note(&sounds_kept));
        }
        // The folders the import made go once their files are back; with a file left they stay
        // until the next try.
        if failed_files.is_empty() {
            record.remove_made_dirs(&files_out);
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
    /// whether it can be undone.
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

/// Restore Import's way back for the profile device entry an import added (W3f, the lead:
/// "removes a profile device entry the import added, when nothing else uses it", 08 S80; with
/// the lead's a: the device list is exactly as before): the entry goes unless an input with a
/// binding that wasn't there before the import uses the device (`restored`, the inputs Restore
/// Import put back, were there before, with no entry). Else it stays, and the answer is the
/// sentence that names it with those controls, as the load names them, in the profile's order.
fn forget_added_device(
    profile: &mut ProfileModel,
    uid: &str,
    restored: &[InputBack],
) -> Option<String> {
    let device = crate::profile_model::normalize_uuid(uid);
    let before: HashSet<(InputType, i64)> = restored
        .iter()
        .filter(|back| crate::profile_model::normalize_uuid(&back.key.device_id) == device)
        .map(|back| (back.key.input_type, back.key.input_id))
        .collect();
    let using: Vec<String> = profile
        .inputs()
        .filter(|i| crate::profile_model::normalize_uuid(&i.device_id) == device)
        .filter(|i| !i.bindings.is_empty())
        .filter(|i| {
            let key = InputKey::of(i);
            !before.contains(&(key.input_type, key.input_id))
        })
        .map(|i| {
            let control = crate::references::control_word(&i.device_id, &i.input_type, &i.input_id);
            format!("{control} ({})", i.mode)
        })
        .collect();
    if using.is_empty() {
        profile.forget_device_name(uid);
        return None;
    }
    let name = profile
        .document()
        .devices
        .iter()
        .find(|d| d.device_id == device)
        .map(|d| d.device_name.clone())
        .unwrap_or_default();
    Some(device_kept_note(&name, &using))
}
