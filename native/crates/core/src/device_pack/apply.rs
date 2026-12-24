// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport::apply_zip`: the whole import, step by step, and its output jobs.

use crate::osc_files::{action_ids, set_action_ids};
use crate::pack_refs::FileMoves;
use crate::profile_model::ProfileModel;
use serde_json::Value;
use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::*;

impl<'a> PackImport<'a> {
    /// `apply_zip(path, target_name, selection, profile, record_undo=False, fresh,
    /// target_guid)` over the pack file's bytes. Imports the selected pieces onto
    /// `target_name`; `profile` is the profile the wires go into (None: none is open).
    /// The caller records the undo from the answer's `files` and `wires`.
    pub fn apply_zip(
        &self,
        bytes: &[u8],
        target_name: &str,
        selection: &Selection,
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        target_guid: &str,
    ) -> ApplyOutcome {
        crate::trace_response::timed("pack.import", || {
            self.apply_zip_steps(bytes, target_name, selection, profile, fresh, target_guid)
        })
    }

    /// The device an import goes onto: its shown name, the id the caller gave (the
    /// selection's when not), and the id the store knows it by.
    pub(super) fn resolve_target(
        &self,
        target_name: &str,
        target_guid: &str,
        selection: &Selection,
    ) -> (String, String, String) {
        let mut target = collapse(target_name);
        let target_guid = {
            let given = target_guid.trim();
            if given.is_empty() {
                selection.target_guid.trim().to_owned()
            } else {
                given.to_owned()
            }
        };
        let mut found = self.store.match_known_device(&target, &target_guid);
        if !target_guid.is_empty() {
            if found.is_none() {
                found = Some(KnownDevice {
                    name: target.clone(),
                    guid: target_guid.clone(),
                    connected: false,
                });
            }
            if let Some(m) = &found {
                // "<name> (N)" of a stick just given that folder stays (02 S13): the device
                // list may still hold the plain name.
                let numbered = crate::modules::numbered_name_of_folder(&target, &m.name);
                if !m.name.is_empty() && numbered.is_none() {
                    target = m.name.clone();
                }
            }
        }
        let guid = found.map(|m| m.guid).unwrap_or_default();
        (target, target_guid, guid)
    }

    /// Why this import is refused before anything is written ("" when it can go ahead):
    /// the profile is running and the wires would change it, or two outputs of the file
    /// would be put on one vJoy. The window's backend asks this before the autosave, so a
    /// refused import leaves nothing behind (no autosave, no History entry). `bytes` is the
    /// file; a file that can't be read gives the reason `read_zip` gives (a file from a newer
    /// program is one, 08 S60).
    pub fn refusal(
        &self,
        bytes: &[u8],
        target_name: &str,
        target_guid: &str,
        selection: &Selection,
        profile: Option<&ProfileModel>,
    ) -> String {
        if collapse(target_name).is_empty() {
            return String::new();
        }
        let loaded = match read_zip(bytes) {
            Ok(loaded) => loaded,
            Err(why) => return why,
        };
        if let Err(why) = Self::early_refusal(&loaded, selection) {
            return why;
        }
        let chosen: HashSet<String> = selection.items.iter().cloned().collect();
        let (_, _, guid) = self.resolve_target(target_name, target_guid, selection);
        let limits = self.target_limits(&guid);
        let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
        self.refusal_of(&loaded, &plan, selection, profile)
    }

    /// The refusals every import makes before it writes anything and whatever device it goes
    /// onto: a file from a newer program, one with no device name, nothing chosen (08 S60). The
    /// one owner: `refusal` (asked before the autosave, so a refused import leaves no History
    /// line) and `apply_zip_steps` both ask it. Gives the file's device name.
    fn early_refusal(loaded: &Loaded, selection: &Selection) -> Result<String, String> {
        let doc = &loaded.doc;
        let newer = too_new(doc);
        if !newer.is_empty() {
            return Err(newer);
        }
        let label = pack_label(doc);
        let exported = first_text(&[label.get("exportedName"), doc.get("device")])
            .trim()
            .to_owned();
        if exported.is_empty() {
            return Err("This file has no device name, so it can't be imported.".into());
        }
        if selection.items.is_empty() {
            return Err("Select at least one piece to import.".into());
        }
        Ok(exported)
    }

    pub(super) fn refusal_of(
        &self,
        loaded: &Loaded,
        plan: &Plan,
        selection: &Selection,
        profile: Option<&ProfileModel>,
    ) -> String {
        // The profile is not edited while a Run is going (04 S49).
        if let Some(open) = profile {
            if !plan.modes.is_empty() && open.refuse_edit() {
                return crate::profile_model::refusal::PROFILE_RUNNING.into();
            }
        }
        output_clash(&loaded.outputs, selection, &|n| {
            self.store.folder_name_for(n)
        })
    }

    /// `store.ensure_device_dir`, noting the folder when this call made it.
    pub(super) fn ensure_dir_noting(
        &self,
        name: &str,
        guid: &str,
        made: &mut Vec<PathBuf>,
    ) -> io::Result<PathBuf> {
        let there = self
            .store
            .module_file(name, guid)
            .parent()
            .is_some_and(Path::is_dir);
        let dir = self.store.ensure_device_dir(name, guid)?;
        if !there && dir.is_dir() {
            made.push(dir.clone());
        }
        Ok(dir)
    }

    /// Puts back what a failed import wrote and removes the folders it made.
    pub(super) fn undo_writes(&self, files: &[Written], made: &[PathBuf]) {
        self.put_back(files);
        for dir in made.iter().rev() {
            undo::remove_made_dir(self.store, dir);
        }
    }

    pub(super) fn apply_zip_steps(
        &self,
        bytes: &[u8],
        target_name: &str,
        selection: &Selection,
        mut profile: Option<&mut ProfileModel>,
        fresh: bool,
        target_guid: &str,
    ) -> ApplyOutcome {
        if collapse(target_name).is_empty() {
            return ApplyOutcome::fail("Choose the device this file is for.");
        }
        let loaded = match read_zip(bytes) {
            Ok(l) => l,
            Err(e) => return ApplyOutcome::fail(e),
        };
        let doc = &loaded.doc;
        let exported = match Self::early_refusal(&loaded, selection) {
            Ok(name) => name,
            Err(why) => return ApplyOutcome::fail(why),
        };
        let (target, target_guid, guid) = self.resolve_target(target_name, target_guid, selection);
        let doc_dir = doc_direction(doc, &exported);
        if doc_dir != self.direction_of(&target, &target_guid) {
            return ApplyOutcome::fail(if doc_dir == "dest" {
                "This file is for a vJoy, so it can't be imported onto a stick."
            } else {
                "This file is for a stick, so it can't be imported onto a vJoy."
            });
        }
        let chosen: HashSet<String> = selection.items.iter().cloned().collect();
        let folder_name = |n: &str| self.store.folder_name_for(n);
        let mut moves = output_moves(&loaded.outputs, &selection.outputs, &folder_name);
        let limits = self.target_limits(&guid);
        let tree = tree_of(&loaded.wires);
        let arg_guid = if target_guid.is_empty() {
            ""
        } else {
            guid.as_str()
        };
        let sounds = {
            let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
            let why = self.refusal_of(&loaded, &plan, selection, profile.as_deref());
            if !why.is_empty() {
                return ApplyOutcome::fail(why);
            }
            // Only actions that go in bring their sounds.
            let sounds = if profile.is_some() && parse_guid(&guid).is_some() {
                let module = self
                    .store
                    .module_file(&target, &self.guid_by_name(&target, arg_guid));
                let dir = module.parent().unwrap_or_else(|| Path::new(""));
                self.plan_sounds(&loaded, &plan, dir, &target, &guid)
            } else {
                SoundPlan::default()
            };
            // A program or a profile waits until the user links it, also when the same path is
            // here (08 S137).
            moves.files = FileMoves {
                sounds: sounds.paths.clone(),
                hide: None,
                unlink: !selection.keep_links,
                linked: selection.links.clone(),
            };
            sounds
        };
        let mut notes: Vec<String> = Vec::new();
        let mut files: Vec<Written> = Vec::new();
        let mut made_dirs: Vec<PathBuf> = Vec::new();
        let touches_input = INPUT_KEYS.iter().any(|k| chosen.contains(*k))
            || chosen
                .iter()
                .any(|i| i.starts_with("pic:") && picture_is_input(i, doc));
        // Everything is merged first: a merge that fails stops the import before a file is
        // written. The device's own module file is written last, once the wires have their ids:
        // its Feedback rows follow a box the import gave a new id (09 S158).
        let mut main_merge: Option<(Doc, Vec<String>)> = None;
        let mut main_existing: Option<Doc> = None;
        if touches_input {
            let dest = self
                .store
                .module_file(&target, &self.guid_by_name(&target, arg_guid));
            if !self.store.damage_of(&dest).is_empty() {
                return ApplyOutcome::fail(damaged_text(&dest));
            }
            main_existing = if fresh { None } else { self.read_doc(&dest) };
            match self.merge_module(
                main_existing.as_ref(),
                doc,
                &chosen,
                "in.",
                &target,
                &guid,
                limits.as_ref(),
            ) {
                Ok(done) => main_merge = Some(done),
                Err(e) => return ApplyOutcome::fail(e),
            }
        }
        let mut jobs: Vec<OutputJob> = Vec::new();
        for output in &loaded.outputs {
            let out_label = dict_of(output.get("pack"));
            let slug = self.output_slug(output);
            let prefix = format!("out:{slug}.");
            if !chosen.iter().any(|i| {
                i.starts_with(&prefix) || (i.starts_with("pic:") && picture_is_input(i, output))
            }) {
                continue;
            }
            let wanted_name = selection
                .outputs
                .get(&slug)
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    first_text(&[out_label.get("exportedName"), output.get("device")])
                });
            let out_name = collapse(&wanted_name);
            let number = vjoy_number(&out_name);
            if out_name.is_empty() {
                jobs.push(OutputJob::Skipped {
                    note: "An output module in the file has no name, so it was skipped.".into(),
                    name: out_name,
                    number,
                });
                continue;
            }
            if doc_direction(output, &out_name) != self.direction_for(&out_name) {
                jobs.push(OutputJob::Skipped {
                    note: format!(
                        "{out_name} was skipped because a stick and a vJoy can't share a file."
                    ),
                    name: out_name,
                    number,
                });
                continue;
            }
            let out_guid = self
                .store
                .match_known_device(&out_name, "")
                .map(|m| m.guid)
                .unwrap_or_default();
            let dest = self
                .store
                .module_file(&out_name, &self.guid_by_name(&out_name, ""));
            if !self.store.damage_of(&dest).is_empty() {
                jobs.push(OutputJob::Skipped {
                    note: format!(
                        "{out_name} was skipped because its module file {} is damaged. Choose \
                         Start Fresh… on its card first.",
                        shown_path(&dest)
                    ),
                    name: out_name,
                    number,
                });
                continue;
            }
            let existing = self.read_doc(&dest);
            let out_limits = self.vjoy_limits(number);
            let (merged, merged_notes) = match self.merge_module(
                existing.as_ref(),
                output,
                &chosen,
                &prefix,
                &out_name,
                &out_guid,
                out_limits.as_ref(),
            ) {
                Ok(done) => done,
                Err(e) => return ApplyOutcome::fail(e),
            };
            jobs.push(OutputJob::Write {
                name: out_name,
                guid: out_guid,
                number,
                prefix,
                merged,
                notes: merged_notes,
            });
        }
        if !sounds.new.is_empty() {
            let wrote = self
                .ensure_dir_noting(
                    &target,
                    &self.guid_by_name(&target, arg_guid),
                    &mut made_dirs,
                )
                .and_then(|base| self.write_sounds(&base, &loaded, &sounds, &mut files));
            if wrote.is_err() {
                self.undo_writes(&files, &made_dirs);
                return ApplyOutcome::fail(
                    "The sounds couldn't be written, so nothing was replaced. Check that no other \
                     program has them open, then try again.",
                );
            }
        }
        let sound_files = files.len();
        // Outputs that were not written keep the wires off them.
        let mut unwritten: Vec<(String, i64)> = Vec::new();
        for job in jobs {
            match job {
                OutputJob::Skipped { note, name, number } => {
                    notes.push(note);
                    unwritten.push((name, number));
                }
                OutputJob::Write {
                    name,
                    guid: out_guid,
                    number,
                    prefix,
                    mut merged,
                    notes: merged_notes,
                } => {
                    let start = files.len();
                    let dirs_start = made_dirs.len();
                    let wrote = (|| -> io::Result<PathBuf> {
                        let out_base = self.ensure_dir_noting(
                            &name,
                            &self.guid_by_name(&name, &out_guid),
                            &mut made_dirs,
                        )?;
                        let dest = out_base.join(crate::modules::MODULE_FILE);
                        self.write_pictures(
                            &out_base,
                            &loaded.files,
                            &chosen,
                            &mut merged,
                            &mut files,
                            chosen.contains(&format!("{prefix}image")),
                        )?;
                        self.write_module(&dest, &merged, &mut files)?;
                        Ok(dest)
                    })();
                    match wrote {
                        Ok(dest) => {
                            notes.push(format!("Saved {} for {name}.", shown_path(&dest)));
                            notes.extend(merged_notes);
                        }
                        Err(_) => {
                            // Its pictures written so far go back, and a folder it made.
                            self.put_back(&files[start..]);
                            files.truncate(start);
                            for dir in made_dirs.drain(dirs_start..).rev() {
                                undo::remove_made_dir(self.store, &dir);
                            }
                            notes.push(format!(
                                "The file or images for {name} couldn't be written, so {name} \
                                 wasn't changed."
                            ));
                            unwritten.push((name, number));
                        }
                    }
                }
            }
        }
        let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
        for (name, number) in &unwritten {
            if *number != 0 && moves.vjoys.values().any(|new| new == number) {
                moves.vjoys.retain(|_, new| *new != *number);
                notes.push(format!(
                    "{name} wasn't written, so its actions stay on their own vJoy."
                ));
            }
        }
        let wires = self.apply_wires(
            &plan,
            &tree,
            &guid,
            &target,
            &moves,
            (selection.create_logical, selection.keep_places),
            profile.as_deref_mut(),
        );
        let (mut wire_notes, wires_undo) = (wires.notes, wires.undo);
        // C4 (Q3c): a Logical Device input named by a type that isn't one is said, never dropped.
        let unknown = self.unknown_logical(&plan.actions);
        if wires_undo.is_some() && !unknown.is_empty() {
            wire_notes.push(format!(
                "These actions use Logical Device inputs of a type the Logical Device doesn't \
                 have, so they do nothing until you choose another input: {}.",
                unknown.join(", ")
            ));
        }
        // rv4-N6: one with no type at all has its own line.
        let untyped = self.untyped_logical(&plan.actions);
        if wires_undo.is_some() && !untyped.is_empty() {
            wire_notes.push(format!(
                "These actions use Logical Device inputs with no type, so they do nothing until \
                 you choose another input: {}.",
                untyped.join(", ")
            ));
        }
        if let Some((merged, merged_notes)) = main_merge {
            // Merged again when the wires moved ids: the same merge with the rows following them.
            let main = if wires.moved.is_empty() {
                Ok((merged, merged_notes))
            } else {
                self.merge_module(
                    main_existing.as_ref(),
                    &feedback_moved(doc, &wires.moved),
                    &chosen,
                    "in.",
                    &target,
                    &guid,
                    limits.as_ref(),
                )
            };
            let wrote = main.map_err(|_| ()).and_then(|(mut merged, merged_notes)| {
                let base = self
                    .ensure_dir_noting(
                        &target,
                        &self.guid_by_name(&target, arg_guid),
                        &mut made_dirs,
                    )
                    .map_err(|_| ())?;
                let dest = base.join(crate::modules::MODULE_FILE);
                self.write_pictures(
                    &base,
                    &loaded.files,
                    &chosen,
                    &mut merged,
                    &mut files,
                    chosen.contains("in.image"),
                )
                .map_err(|_| ())?;
                let backup = self
                    .write_module(&dest, &merged, &mut files)
                    .map_err(|_| ())?;
                Ok((dest, backup, merged_notes))
            });
            let Ok((dest, backup_name, merged_notes)) = wrote else {
                // Everything written for the import goes back: the wires, the outputs, the
                // sounds and the pictures written for it.
                if let (Some(profile), Some(undo)) = (profile, &wires_undo) {
                    self.take_wires_back(profile, undo);
                }
                self.undo_writes(&files, &made_dirs);
                return ApplyOutcome::fail(
                    "The module file or its images couldn't be written, so nothing was \
                     replaced. Check that no other program has them open, then try again.",
                );
            };
            let folder_name = dest
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut main_notes = vec![
                format!("Saved {} for {target}.", shown_path(&dest)),
                if backup_name.is_empty() {
                    "A new file was created.".to_owned()
                } else {
                    format!("The previous file was kept as {folder_name}\\imported\\{backup_name}.")
                },
            ];
            main_notes.extend(merged_notes);
            // Said first, as the device's own file.
            notes.splice(0..0, main_notes);
        }
        if wires_undo.is_none() {
            // The actions didn't go in, so nothing plays their sounds.
            self.put_back(&files[..sound_files]);
            files.drain(..sound_files);
            made_dirs.retain(|dir| {
                undo::remove_made_dir(self.store, dir);
                dir.is_dir()
            });
        } else if !sounds.new.is_empty() {
            wire_notes.push(format!("Added to {target}'s sounds: {}.", sounds.added()));
        }
        let join = |parts: &[String]| parts.join("\n");
        let report = [join(&notes), join(&wire_notes)]
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        notes.extend(wire_notes);
        if notes.is_empty() {
            return ApplyOutcome::fail("Nothing in the file matches the pieces you selected. Select other pieces, then try again.");
        }
        if files.is_empty() && wires_undo.is_none() {
            // Nothing was written (an output that couldn't be, wires that weren't).
            self.undo_writes(&files, &made_dirs);
            return ApplyOutcome::fail(report);
        }
        // Files were written and the wires were not: the answer says so.
        let partial = !plan.modes.is_empty() && wires_undo.is_none();
        ApplyOutcome {
            ok: true,
            error: String::new(),
            device: target,
            report,
            files,
            wires: wires_undo,
            partial,
            made_dirs,
        }
    }
}

/// One output module of the file, merged and waiting to be written.
pub(super) enum OutputJob {
    /// Not written, and why.
    Skipped {
        note: String,
        name: String,
        number: i64,
    },
    Write {
        name: String,
        guid: String,
        number: i64,
        prefix: String,
        merged: Doc,
        notes: Vec<String>,
    },
}

/// The pack's module file with its action_state feedback rows naming the moved ids (09 S158): a
/// row that names one box (`action`) and a row that names the copies of a split box (`actions`,
/// 16 S311) both follow every box that got a new id, and keep their form. `moves` are
/// [`ProfileModel::add_inputs`]' (the id as written, made canonical); a row's id matches one
/// made canonical, without case (RF-5).
pub(super) fn feedback_moved(doc: &Doc, moves: &[(String, String)]) -> Doc {
    if moves.is_empty() || !doc.get("feedback").is_some_and(Value::is_array) {
        return doc.clone();
    }
    let mut out = doc.clone();
    if let Some(rows) = out.get_mut("feedback").and_then(Value::as_array_mut) {
        for row in rows {
            let Some(source) = row.get_mut("source").and_then(Value::as_object_mut) else {
                continue;
            };
            if source.get("kind").and_then(Value::as_str) != Some("action_state") {
                continue;
            }
            let ids = action_ids(source);
            let moved: Vec<String> = ids
                .iter()
                .map(|id| {
                    let key = id_key(id);
                    moves
                        .iter()
                        .find(|(old, _)| id_key(old) == key)
                        .map_or_else(|| id.clone(), |(_, new)| new.clone())
                })
                .collect();
            if moved != ids {
                set_action_ids(source, &moved);
            }
        }
    }
    out
}
