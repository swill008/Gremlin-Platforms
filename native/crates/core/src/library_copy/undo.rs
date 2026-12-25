// SPDX-License-Identifier: GPL-3.0-only

//! Undo, and putting a stick back (10 S41).

use super::*;
use crate::import_undo::changed_after;

/// The question before an Undo that would discard files saved again since the change (S41,
/// user 2026-12-21, question 8 a); nothing changed yet. The window asks it with `ask` as its
/// title and Undo as its button, then undoes anyway on a yes.
fn ask_first(changed: &[String], make_active: bool) -> OpResult {
    let (title, what) = if make_active {
        ("Undo Make Active?", "Make Active")
    } else {
        ("Undo the Copy?", "the copy")
    };
    OpResult {
        ok: false,
        ask: title.to_owned(),
        error: changed_after(changed, what, "Undo"),
        ..OpResult::default()
    }
}

impl Copier<'_> {
    /// The stick's module file as the autosave kept it (S25, S41).
    /// "" when done, else why not.
    fn put_module_back(
        &self,
        setup: &SetupRow,
        own: &str,
        pack: &str,
        items: &[String],
        onto: &Onto<'_>,
        out: &mut OpResult,
    ) -> String {
        let guid = onto.guid;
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
            let answer = self.packs.apply(pack, own, items, None, true, onto);
            out.made.add(&answer.made);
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

    /// The pictures an autosave kept with the whole folder (S18),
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

    /// A saved setup back onto its own stick: every part it holds, into the
    /// profiles its rows name. Its modes replace the stick's; modes it has no bindings in
    /// are emptied. An autosave also knows what the stick didn't have ("covers").
    pub(super) fn restore_one(
        &self,
        dev: &DeviceRow,
        setup: &SetupRow,
        how: &PutBack<'_>,
    ) -> OpResult {
        let (module, bindings) = (how.module, how.bindings);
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
            let onto = how.onto(&guid);
            let failed = self.put_module_back(setup, &own, &pack, &items, &onto, &mut out);
            if !failed.is_empty() {
                return OpResult::fail(failed);
            }
            if items.is_empty() {
                items = vec!["exact".to_owned()];
            }
        } else if !items.is_empty() {
            let fresh = MODULE_PARTS.iter().all(|p| holds.iter().any(|h| h == p));
            let answer = self
                .packs
                .apply(&pack, &own, &items, None, fresh, &how.onto(&guid));
            out.made.add(&answer.made);
            if !answer.ok {
                return OpResult::fail(if answer.error.is_empty() {
                    format!("{name}'s module file couldn't be put back.")
                } else {
                    answer.error
                });
            }
            out.notes.push(format!("Restored {name}'s module file."));
        }
        let paths = self.follow(
            setup.profiles.iter().filter_map(row_path).collect(),
            how.last,
        );
        let uid = uid(&guid);
        let wanted = is_setup_part(&holds, "bindings") || is_setup_part(&covers, "bindings");
        if let (true, true, false, Some(uid)) = (bindings, wanted, paths.is_empty(), uid) {
            let pack_modes: Vec<String> = if is_setup_part(&holds, "bindings") {
                ids.modes.clone()
            } else {
                Vec::new()
            };
            let wires: Vec<String> = pack_modes.iter().map(|m| format!("wire:{m}")).collect();
            let mut made = Made::default();
            let done = self.profiles.batch(
                &paths,
                &format!("Undo for {name}"),
                &mut |profile, _open| {
                    let doomed: Vec<InputKey> = inputs_of(profile, &uid)
                        .iter()
                        .filter(|i| !how.others_stay && !pack_modes.contains(&mode_of(i)))
                        .map(key_of)
                        .collect();
                    if !doomed.is_empty() {
                        profile.drop_inputs(&uid, &doomed);
                    }
                    if !wires.is_empty() {
                        let onto = Onto {
                            keep_places: how.keep_places.in_profile(profile),
                            ..how.onto(&guid)
                        };
                        let got = self.packs.apply(
                            &pack,
                            &own,
                            &wires,
                            Some(&mut *profile),
                            false,
                            &onto,
                        );
                        made.add(&got.made);
                        if !got.ok {
                            return BatchAnswer::fail(if got.error.is_empty() {
                                "the bindings couldn't be put back".to_owned()
                            } else {
                                got.error
                            });
                        }
                    }
                    let at = path_of(profile);
                    for (_, modes) in how.modes.iter().filter(|(p, _)| same_file(p, &at)) {
                        drop_empty_modes(profile, modes);
                    }
                    BatchAnswer::done()
                },
            );
            out.made.add(&made);
            out.warnings.extend(done.warnings.iter().cloned());
            out.changed = done.changed.clone();
            out.failed = done.failed.clone();
            if !done.ok && items.is_empty() {
                out.ok = false;
                out.error = if done.error.is_empty() {
                    "None of the selected profiles could be changed.".to_owned()
                } else {
                    done.error
                };
            }
        }
        out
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
    /// the change. `last` None follows nothing (Make Active).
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
        for crate::library::ProfileRename { from, to, .. } in &renames {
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
    pub(super) fn record_change(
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
    /// (a Copy, a Swap, Change vJoy Output, Make Active).
    pub(super) fn say_bindings(out: &mut OpResult) {
        let mut names: Vec<String> = Vec::new();
        for path in &out.changed {
            push_new(&mut names, profile_name(path));
        }
        if !names.is_empty() {
            out.notes
                .push(format!("Bindings put back in {}.", listed(&names)));
        } else if !out.failed.is_empty() {
            out.warnings
                .push("No profile's bindings could be put back.".to_owned());
        }
    }

    pub(super) fn gone(&self, keys: &[String]) -> bool {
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

    /// `undo_change`: puts one Copy, Swap, Change vJoy Output or Make Active back from the
    /// autosaves it kept; `last` is the change as `last_change` gave it, None the last. A file
    /// the change wrote outside the stick that was saved again since is asked about first
    /// (`ask`, question 8 a): nothing changes.
    pub fn undo_change(&self, last: Option<&Map<String, Value>>) -> OpResult {
        self.undo_inner(self.change_or_last(last), false)
    }

    /// [`undo_change`](Self::undo_change) after the user said yes to its question: the files
    /// saved again since go back too.
    pub fn undo_change_anyway(&self, last: Option<&Map<String, Value>>) -> OpResult {
        self.undo_inner(self.change_or_last(last), true)
    }

    fn change_or_last(&self, last: Option<&Map<String, Value>>) -> Option<Map<String, Value>> {
        match last {
            Some(l) => Some(l.clone()),
            None => self.lib.last_change(),
        }
    }

    /// Takes back what a change made outside the stick (S41). What one of the change's profiles
    /// or the open one uses now stays.
    pub(super) fn take_back(&self, made: &Made, profiles: &[String], out: &mut OpResult) {
        if made.is_empty() {
            return;
        }
        let mut look = profiles.to_vec();
        if let Some(open) = self.profiles.open_path() {
            push_new(&mut look, open);
        }
        let used = self.used_in(made, &look, &mut out.warnings);
        let back = self.packs.take_back(made, &used);
        out.notes.extend(back.notes);
        out.logical_changed |= back.logical;
    }

    /// What of `made` these profiles use now; a profile that can't be read is a warning.
    fn used_in(
        &self,
        made: &Made,
        look: &[String],
        warnings: &mut Vec<String>,
    ) -> BTreeSet<String> {
        let mut used: BTreeSet<String> = BTreeSet::new();
        for path in look {
            let read = self.profiles.read(path, &mut |p| {
                used.extend(self.packs.used_by(made, p));
            });
            if let Err(why) = read {
                push_new(warnings, why);
            }
        }
        used
    }

    /// What of `made` stays used for certain after this Undo: what the open profile uses when
    /// the Undo doesn't put bindings back into it (the change's own profiles get their
    /// bindings back first, so what they use is known only then).
    fn used_for_certain(
        &self,
        made: &Made,
        by_device: &[(String, Vec<(DeviceRow, SetupRow)>)],
        last: &Map<String, Value>,
    ) -> BTreeSet<String> {
        if made.files.is_empty() {
            return BTreeSet::new();
        }
        let Some(open) = self.profiles.open_path() else {
            return BTreeSet::new();
        };
        let mut restored: Vec<String> = Vec::new();
        for (_, pairs) in by_device {
            let paths: Vec<String> = pairs
                .iter()
                .flat_map(|(_, setup)| setup.profiles.iter().filter_map(row_path))
                .collect();
            for path in self.follow(paths, Some(last)) {
                push_new(&mut restored, path);
            }
        }
        if restored.iter().any(|p| p.eq_ignore_ascii_case(&open)) {
            return BTreeSet::new();
        }
        self.used_in(made, &[open], &mut Vec::new())
    }

    fn undo_inner(&self, last: Option<Map<String, Value>>, anyway: bool) -> OpResult {
        if self.profiles.running() {
            return OpResult::fail(RUNNING);
        }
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
        let made = Made::of_change(&last);
        let moved = ActiveMove::of_change(&last);
        if !anyway {
            let used = self.used_for_certain(&made, &by_device, &last);
            let changed = self.packs.changed_since(&made, &used);
            if !changed.is_empty() {
                return ask_first(&changed, moved.is_some());
            }
        }
        // What is active before this, for the Undo of this.
        let place = moved.as_ref().and_then(|m| self.lib.device(&m.device));
        let mut again = moved.as_ref().map(|m| ActiveMove {
            device: m.device.clone(),
            from: place.as_ref().and_then(|dev| self.was_active(dev)),
            edits: m.edits.clone(),
            kept: None,
            replaced: None,
        });
        // Undo's own autosave takes nothing this needs.
        let needed = moved.as_ref().map(|m| {
            let was = m.from.as_ref().map(|w| w.mark.setup.clone());
            was.into_iter()
                .chain(m.replaced.as_ref().map(|r| r.held.clone()))
        });
        let _needed = self.lib.holding(
            autosaves
                .iter()
                .cloned()
                .chain(needed.into_iter().flatten()),
        );
        let made_modes: Vec<(String, Vec<String>)> = made
            .modes
            .iter()
            .flat_map(|(path, modes)| {
                self.follow(vec![path.clone()], Some(&last))
                    .into_iter()
                    .map(move |p| (p, modes.clone()))
            })
            .collect();
        let mut keys: Vec<String> = Vec::new();
        let mut asked: Vec<String> = Vec::new();
        let mut followed: Vec<String> = Vec::new();
        // The stick gets all of it back: the change is in every profile it was made in, or in
        // the one that was saved as since; and so is the one the edits were in, changed or not.
        let edited_in = moved
            .as_ref()
            .and_then(|m| m.from.as_ref())
            .filter(|was| !was.mark.bindings.is_empty())
            .map(|was| was.mark.profile.clone())
            .map(|p| if never_saved(&p) { String::new() } else { p });
        let mut whole =
            edited_in.is_none_or(|path| !self.follow(vec![path], Some(&last)).is_empty());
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
            let before = paths.clone();
            let paths = self.follow(paths, Some(&last));
            whole &= before.iter().all(|p| paths.contains(p))
                || paths.iter().any(|p| !before.contains(p));
            for path in &paths {
                push_new(&mut followed, path.clone());
            }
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
        // A Redo keeps the edits once more, as the Make Active did.
        let mut said = None;
        if let (true, Some(dev), Some(again)) = (undone, &place, again.as_mut()) {
            said = match self.keep_edits(dev, again) {
                Ok(said) => said,
                Err(why) => return OpResult::fail(why),
            };
        }
        let mut out = OpResult::good().with_autosaves(&keys);
        out.warnings.extend(said);
        for (_, pairs) in &by_device {
            for (index, (dev, setup)) in pairs.iter().enumerate() {
                // The module file once per stick; the bindings per autosave.
                let how = PutBack {
                    module: index == 0,
                    last: Some(&last),
                    // Redo from the autosaves makes the Logical Device inputs again.
                    choices: Choices {
                        create_logical: undone,
                        ..Choices::default()
                    },
                    modes: made_modes.clone(),
                    // An Undo (or its Redo) restores: the bindings keep their places (16 S97).
                    keep_places: KeepPlaces::Everywhere,
                    ..PutBack::default()
                };
                let answer = self.restore_one(dev, setup, &how);
                whole &= answer.ok && answer.failed.is_empty() && answer.warnings.is_empty();
                out.merge(&answer);
            }
        }
        self.take_back(&made, &followed, &mut out);
        self.say_never_saved(&mut out, &asked, &last);
        if out.notes.is_empty() && out.changed.is_empty() {
            return nothing_put_back(out);
        }
        Self::say_bindings(&mut out);
        out.logical_changed |= !out.made.logical.is_empty();
        let moved = moved
            .zip(again)
            .map(|(moved, again)| self.put_active_back(&moved, again, whole, &last, &mut out));
        let detail = change_detail(&out.made, moved.as_ref());
        let rec = self.record_change(&op, &keys, &label, detail, !undone);
        if !rec.ok {
            out.warnings.push(format!(
                "The Device Library couldn't record the undo ({}).",
                rec.error
            ));
        }
        out
    }

    /// Undo of a swap (S28, S41): each stick's module file back exactly from its autosave,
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
                        let how = PutBack {
                            bindings: false,
                            last,
                            ..PutBack::default()
                        };
                        let answer = self.restore_one(dev, setup, &how);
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
                            Ok(r) => BatchAnswer::notes(vec![crate::library_swap::swapped_text(
                                r.input_swaps,
                                r.action_swaps,
                                r.user_script_swaps,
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
