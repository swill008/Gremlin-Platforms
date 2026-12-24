// SPDX-License-Identifier: GPL-3.0-only

//! Make Active and the edit tracking behind it (10 S81, S82).

use super::*;

impl Copier<'_> {
    /// The parts Make Active puts on the stick, or why it can't.
    #[allow(clippy::result_large_err)]
    fn active_parts(
        &self,
        dev: &DeviceRow,
        setup: &SetupRow,
        into: &GoesInto,
    ) -> Result<Vec<String>, OpResult> {
        if !self.sticks.copy_target_ok(&dev.guid) {
            let who = if dev.name.is_empty() {
                "Its stick"
            } else {
                &dev.name
            };
            return Err(OpResult::fail(format!(
                "{who} isn't set up on this PC. Plug it in once, and you can make this configuration active."
            )));
        }
        if damaged(setup) && !into.bindings {
            return Err(OpResult::fail(
                "This configuration's module file is damaged and it has no bindings, so it can't be made active.",
            ));
        }
        let parts: Vec<String> = PARTS
            .iter()
            .filter(|p| setup.holds.iter().any(|h| h == *p))
            .filter(|p| **p != "bindings" || !into.profiles.is_empty())
            .map(|p| (*p).to_owned())
            .collect();
        if parts.is_empty() {
            return Err(OpResult::fail(into.left_out("can't be").unwrap_or_else(
                || "This configuration is empty, so it can't be made active.".to_owned(),
            )));
        }
        Ok(parts)
    }

    /// The stick's digests now: its settings, and its bindings in `profile` ("" when there is
    /// none, or it can't be read).
    fn digests_of(&self, dev: &DeviceRow, profile: Option<&str>) -> (String, String) {
        let own = self.lib.own_name(&dev.name, &dev.guid);
        let mut found = None;
        if let Some(path) = profile {
            let read = self.profiles.read(path, &mut |p| {
                found = Some(self.build.digests(&own, &dev.guid, Some(p)));
            });
            if let Err(why) = read {
                log::debug!(target: "system", "Device Library: bindings not compared: {why}");
            }
        }
        found.unwrap_or_else(|| {
            let (module, _) = self.build.digests(&own, &dev.guid, None);
            (module, String::new())
        })
    }

    /// The mark of `setup_key` as the stick is now; `profile`: where its bindings are. With no
    /// profile open there are none to compare (`bindings` "").
    pub(super) fn mark(&self, dev: &DeviceRow, setup_key: &str, profile: Option<&str>) -> Active {
        let (module, bindings) = self.digests_of(dev, profile);
        let (profile, model) = match profile {
            Some(path) if !bindings.is_empty() => {
                if never_saved(path) {
                    (".", self.profiles.open_model().unwrap_or_default())
                } else {
                    (path, String::new())
                }
            }
            _ => ("", String::new()),
        };
        Active {
            setup: setup_key.to_owned(),
            profile: profile.to_owned(),
            module,
            bindings,
            model,
        }
    }

    /// The stick's settings and its bindings in `profile` as they are now (no setup named).
    pub fn now(&self, dev: &DeviceRow, profile: &str) -> Option<Active> {
        (!self.lib.own_name(&dev.name, &dev.guid).is_empty())
            .then(|| self.mark(dev, "", Some(profile)))
    }

    /// What was changed since the active configuration was saved or made active (S82). None:
    /// no configuration is active.
    pub fn edited(&self, dev: &DeviceRow) -> Option<Edited> {
        let mark = dev.active.as_ref()?;
        if !dev.setups.iter().any(|s| s.key == mark.setup) {
            return None;
        }
        // Bindings are compared only in the mark's own profile: another never-saved one opened
        // since, or a file that is gone, holds no edits of them.
        let home = bindings_home(self.profiles, mark);
        let own = home.path.as_deref().filter(|_| home.own);
        let (module, bindings) = self.digests_of(dev, own);
        Some(Edited {
            setup: mark.setup.clone(),
            module: module != mark.module,
            bindings: own.is_some() && !bindings.is_empty() && bindings != mark.bindings,
        })
    }

    /// The active configuration, for an Undo.
    pub(super) fn was_active(&self, dev: &DeviceRow) -> Option<WasActive> {
        let edited = self.edited(dev)?;
        let mark = dev.active.clone()?;
        Some(WasActive { mark, edited })
    }

    /// Makes a configuration the active one of its stick as the stick is now (S75, S82);
    /// `profile`: the open one, also when the configuration holds no bindings: those made since
    /// are edits.
    pub fn mark_active(&self, device_key: &str, setup_key: &str, profile: &str) -> LibResult {
        let found = self
            .find_setup(setup_key)
            .filter(|(dev, _)| dev.key == device_key);
        let Some((dev, _)) = found else {
            return LibResult {
                error: NOT_HERE.to_owned(),
                ..LibResult::default()
            };
        };
        self.lib
            .set_active(device_key, Some(&self.mark(&dev, setup_key, Some(profile))))
    }

    /// What Make Active would do (S69, S81): `notes` says where the bindings go, `edited` what
    /// it has to ask about.
    pub fn plan_active(&self, setup_key: &str, choices: &Choices) -> OpResult {
        let Some((dev, setup)) = self.find_setup(setup_key) else {
            return OpResult::fail(NOT_HERE);
        };
        let into = self.goes_into(&setup, choices);
        let built_in = self.sticks.is_built_in_guid(&dev.guid);
        let mut out = if built_in {
            self.plan_built_in(&dev, &setup, &into, choices)
        } else {
            match self.active_parts(&dev, &setup, &into) {
                Ok(parts) => self.plan_inner(
                    setup_key,
                    &dev.name,
                    &dev.guid,
                    &parts,
                    &into.profiles,
                    None,
                    choices,
                ),
                Err(e) => e,
            }
        };
        if !out.ok {
            return out;
        }
        let whose = if built_in { "this input" } else { "this stick" };
        if into.profiles.is_empty() {
            out.notes
                .push(format!("Its settings replace the ones of {whose}."));
        } else {
            out.replaced_modes = out.modes.iter().map(|m| m.name.clone()).collect();
            out.notes.push(into.said(&out.replaced_modes, whose));
        }
        out.notes.extend(into.left_out("won't be"));
        out.edited = self.edited(&dev).filter(Edited::any);
        out
    }

    /// Make Active (S81): the configuration on its own stick as Copy does, its bindings in the
    /// open profile. `edits`: what to do with the edits since the active one was saved ("new",
    /// "replace" or "drop"; "" when there are none). When it can't, nothing is changed, in the
    /// Library too.
    pub fn make_active(&self, setup_key: &str, choices: &Choices, edits: &str) -> OpResult {
        if self.profiles.running() {
            return OpResult::fail(RUNNING);
        }
        let Some((dev, _)) = self.find_setup(setup_key) else {
            return OpResult::fail(NOT_HERE);
        };
        // ONE-TIME (OT-8): old-layout branch, goes with the converter.
        // A configuration in the old layout is not made active (10 S85): refused before any
        // edit is kept or anything is asked.
        let pack = self.lib.pack_path(setup_key).unwrap_or_default();
        if let Err(why) = self.packs.readable(&pack) {
            if why.contains(crate::error::OLD_LAYOUT_SENTENCE) {
                return OpResult::fail(super::helpers::unread(&why));
            }
        }
        let from = self.was_active(&dev);
        if from.as_ref().is_some_and(|f| f.edited.any()) && !EDITS.contains(&edits) {
            return OpResult::fail("Choose what to do with your edits.");
        }
        let mut out = OpResult::default();
        self.lib.changing_together(|| {
            out = self.make_active_now(setup_key, &dev, choices, edits, from.clone());
            if out.ok {
                return String::new();
            }
            // Its Undo was recorded: the Library keeps the autosave it needs.
            let recorded = !out.autosaves.is_empty()
                && self
                    .lib
                    .last_change()
                    .is_some_and(|last| last.get("autosaves") == Some(&json!(out.autosaves)));
            if recorded {
                return String::new();
            }
            out.autosaves.clear();
            out.error.clone()
        });
        out
    }

    fn make_active_now(
        &self,
        setup_key: &str,
        dev: &DeviceRow,
        choices: &Choices,
        edits: &str,
        from: Option<WasActive>,
    ) -> OpResult {
        let mut moved = ActiveMove {
            device: dev.key.clone(),
            from,
            edits: edits.to_owned(),
            kept: None,
            replaced: None,
        };
        // The autosaves on the way take neither this one nor the one its Undo goes back to.
        let was = moved.from.as_ref().map(|w| w.mark.setup.clone());
        let _needed = self
            .lib
            .holding(was.into_iter().chain([setup_key.to_owned()]));
        let said = match self.keep_edits(dev, &mut moved) {
            Ok(said) => said,
            Err(why) => return OpResult::fail(why),
        };
        // As it is now: its own edits may just have gone into it.
        let Some((_, setup)) = self.find_setup(setup_key) else {
            return OpResult::fail(NOT_HERE);
        };
        let mut out = self.put_active(dev, &setup, choices, &moved);
        if out.ok {
            out.warnings.extend(said);
        }
        out
    }

    /// The profile with the stick's bindings since `mark`: its own, else (gone, or none was open
    /// then) the open one. With it what to say when the mark's own is gone.
    fn edits_profile(&self, mark: &Active) -> (BindingsHome, Option<String>) {
        let home = bindings_home(self.profiles, mark);
        if home.own || mark.bindings.is_empty() {
            return (home, None);
        }
        let was = profile_name(&mark.profile);
        let why = if !never_saved(&mark.profile) && self.profiles.exists(&mark.profile) {
            "can't be read"
        } else {
            "isn't here any more"
        };
        let kept = match &home.path {
            Some(path) => format!(
                "with the bindings of the open profile, {}",
                profile_name(path)
            ),
            None => "without bindings, because no profile is open".to_owned(),
        };
        let said = format!("{was} {why}, so your edits were saved {kept}.");
        (home, Some(said))
    }

    /// The edits since `moved.from` was saved, kept as `moved.edits` says; `moved` gets what
    /// that made, for its Undo. Answers what there is to say about it.
    pub(super) fn keep_edits(
        &self,
        dev: &DeviceRow,
        moved: &mut ActiveMove,
    ) -> Result<Option<String>, String> {
        let Some(was) = moved.from.as_ref().filter(|f| f.edited.any()) else {
            return Ok(None);
        };
        let Some(setup) = dev.setups.iter().find(|s| s.key == was.mark.setup) else {
            return Err(NOT_HERE.to_owned());
        };
        let own = self.lib.own_name(&dev.name, &dev.guid);
        let (home, said) = self.edits_profile(&was.mark);
        let profile = home.path.as_deref();
        match moved.edits.as_str() {
            "new" => {
                let title = edited_name(&setup.name);
                let done = self.build.save_configuration(
                    &own,
                    &dev.guid,
                    profile,
                    &title,
                    &setup.description,
                );
                if !done.ok {
                    return Err(format!(
                        "Your edits couldn't be saved ({}), so nothing was changed.",
                        done.error
                    ));
                }
                moved.kept = done.setups.into_iter().next().map(|s| KeptEdits {
                    key: s.key,
                    name: s.name,
                    description: s.description,
                    made: s.made,
                });
            }
            "replace" => {
                let title = setup_title(setup);
                let failed = |why: String| {
                    format!("\u{201c}{title}\u{201d} couldn't be replaced ({why}), so nothing was changed.")
                };
                let draft = self
                    .build
                    .draft(&own, &dev.guid, profile, &setup.name, &setup.description)
                    .map_err(&failed)?;
                let binds = |holds: &[String]| is_setup_part(holds, "bindings");
                if !home.own && binds(&setup.holds) && !binds(&draft.holds) {
                    // The stick's bindings aren't in a profile here, so none of them was edited.
                    return Err(format!(
                        "\u{201c}{title}\u{201d} would lose its bindings, because the open profile has none for it. Save your edits as a new configuration instead."
                    ));
                }
                let mark = self.mark(dev, &setup.key, profile);
                let done = self.lib.replace_setup(&setup.key, &draft);
                if !done.ok {
                    return Err(failed(done.error));
                }
                let held = done.keys.into_iter().nth(1);
                moved.replaced = held.map(|held| Replaced { held, mark });
            }
            _ => return Ok(None),
        }
        Ok(said)
    }

    /// The configuration onto its stick, and the mark of the stick as it is then.
    fn put_active(
        &self,
        dev: &DeviceRow,
        setup: &SetupRow,
        choices: &Choices,
        moved: &ActiveMove,
    ) -> OpResult {
        let into = self.goes_into(setup, choices);
        let mut out = if self.sticks.is_built_in_guid(&dev.guid) {
            self.put_on_built_in(dev, setup, &into, choices, moved)
        } else {
            let parts = match self.active_parts(dev, setup, &into) {
                Ok(p) => p,
                Err(e) => return e,
            };
            self.copy_inner(
                &setup.key,
                &dev.name,
                &dev.guid,
                &parts,
                &into.profiles,
                None,
                choices,
                Some(moved),
            )
        };
        if !out.ok {
            return out;
        }
        out.warnings.extend(into.left_out("weren't"));
        let open = self.profiles.open_path();
        // After a Save Profile As a Redo has the old file too: the open one counts.
        let home = into
            .profiles
            .iter()
            .find(|p| open.as_ref() == Some(*p))
            .or_else(|| into.profiles.last());
        if let Some(path) = home {
            let pack = self.lib.pack_path(&setup.key).unwrap_or_default();
            out.replaced_modes = self
                .packs
                .item_ids(&pack)
                .map(|ids| ids.modes)
                .unwrap_or_default();
            if open.as_ref() == Some(path) && out.changed.contains(path) {
                out.notes.push(format!(
                    "Its bindings are in the open profile, {}.",
                    profile_name(path)
                ));
            }
        }
        let mark = self.mark(dev, &setup.key, home.or(open.as_ref()).map(String::as_str));
        let marked = self.lib.set_active(&dev.key, Some(&mark));
        if !marked.ok {
            out.warnings.push(not_recorded(&marked.error));
        }
        out
    }

    /// Undo and Redo of a Make Active (S82): the one that was active is it again (none when it
    /// was deleted since). When the stick has its edits again (`whole`), the configuration made
    /// from them goes, and the one they replaced holds what it did; else they stay there, the
    /// only place they are. Answers the move back, for the next Undo or Redo; `again` is what a
    /// Redo kept of the edits.
    pub(super) fn put_active_back(
        &self,
        moved: &ActiveMove,
        again: ActiveMove,
        whole: bool,
        last: &Map<String, Value>,
        out: &mut OpResult,
    ) -> ActiveMove {
        let mut from = moved.from.clone();
        let mut stays = String::new();
        if let (Some(was), Some(replaced)) = (from.as_mut(), &moved.replaced) {
            let key = was.mark.setup.clone();
            let done = whole.then(|| self.lib.put_replaced_back(&key, &replaced.held));
            if !done.as_ref().is_some_and(|d| d.ok) {
                out.warnings.extend(done.map(|d| d.error));
                // It still holds the edits, so the stick is compared with them.
                was.mark = replaced.mark.clone();
                was.edited.module = true;
                was.edited.bindings = true;
                stays = self
                    .find_setup(&key)
                    .map_or(stays, |(_, s)| setup_title(&s));
            }
        }
        if let Some(dev) = self.lib.device(&moved.device) {
            let here = |key: &str| dev.setups.iter().find(|s| s.key == key);
            let mark = from
                .as_ref()
                .filter(|was| here(&was.mark.setup).is_some())
                .map(|was| self.mark_again(&dev, was, whole, last));
            let mut done = vec![self.lib.set_active(&dev.key, mark.as_ref())];
            if let Some((kept, now)) = moved.kept.as_ref().and_then(|k| Some((k, here(&k.key)?))) {
                let active = again
                    .from
                    .as_ref()
                    .is_some_and(|s| s.mark.setup == kept.key);
                let as_made = (&now.name, &now.description, &now.made)
                    == (&kept.name, &kept.description, &kept.made);
                if !whole {
                    stays = setup_title(now);
                } else if as_made && !active {
                    done.push(self.lib.delete(&kept.key));
                }
            }
            if !whole && !stays.is_empty() {
                out.warnings.push(format!(
                    "Your edits couldn't all be put back on the stick, so they stay in \u{201c}{stays}\u{201d}."
                ));
            }
            for failed in done.into_iter().filter(|r| !r.ok) {
                out.warnings.push(not_recorded(&failed.error));
            }
        }
        again
    }

    /// The mark an Undo puts back: what wasn't edited then isn't edited now (when the stick is
    /// `whole`, as it was), what was still is. Its profile is followed to the name it was saved
    /// under since.
    fn mark_again(
        &self,
        dev: &DeviceRow,
        was: &WasActive,
        whole: bool,
        last: &Map<String, Value>,
    ) -> Active {
        let mut mark = was.mark.clone();
        let tracked = !mark.bindings.is_empty();
        if tracked {
            let since = last.get("at").and_then(Value::as_str).unwrap_or_default();
            for rename in self.lib.profile_renames_since(since) {
                // A first save is the mark's only when it was the same loaded profile.
                let blank = never_saved(&rename.from)
                    && never_saved(&mark.profile)
                    && rename.model == mark.model;
                if blank || same_file(&rename.from, &mark.profile) {
                    mark.profile = rename.to;
                    mark.model.clear();
                }
            }
        }
        if !whole {
            return mark;
        }
        let (module, bindings) = self.digests_of(dev, tracked.then_some(mark.profile.as_str()));
        if !was.edited.module {
            mark.module = module;
        }
        if !was.edited.bindings && !bindings.is_empty() {
            mark.bindings = bindings;
        }
        mark
    }

    /// [`plan_active`](Self::plan_active) of a built-in input: no stick to check.
    fn plan_built_in(
        &self,
        dev: &DeviceRow,
        setup: &SetupRow,
        into: &GoesInto,
        choices: &Choices,
    ) -> OpResult {
        let unread = |e: String| OpResult::fail(super::helpers::unread(&e));
        let mut scratch = match Scratch::new() {
            Ok(s) => s,
            Err(e) => return unread(e.to_string()),
        };
        let pack = self.lib.pack_path(&setup.key).unwrap_or_default();
        let ids = match self.packs.item_ids(&pack) {
            Ok(i) => i,
            Err(e) => return unread(e),
        };
        let checked = Checked {
            source: dev.clone(),
            setup: setup.clone(),
            target: dev.name.clone(),
            own: dev.name.clone(),
            pack,
            ids,
            parts: if into.profiles.is_empty() {
                Vec::new()
            } else {
                vec!["bindings".to_owned()]
            },
            current: false,
        };
        let onto = Onto {
            guid: &dev.guid,
            choices,
            keep_links: keeps_links(setup),
            // A plan (Make Active's preview): no place is written.
            keep_places: false,
        };
        let got = match self.gather(
            &setup.key,
            &checked,
            &into.profiles,
            None,
            &onto,
            None,
            &mut scratch,
            &mut Vec::new(),
        ) {
            Ok(g) => g,
            Err(e) => return e,
        };
        OpResult {
            ok: true,
            target: dev.name.clone(),
            source: dev.name.clone(),
            modes: got.mode_counts(),
            profiles: into.profiles.clone(),
            before: got.before,
            ..OpResult::default()
        }
    }

    /// Make Active of a built-in input (10 S6, S6a): always there, so no plugged-in check and no
    /// Copy; put back as the Library's own put-back does, after an autosave.
    fn put_on_built_in(
        &self,
        dev: &DeviceRow,
        setup: &SetupRow,
        into: &GoesInto,
        choices: &Choices,
        moved: &ActiveMove,
    ) -> OpResult {
        let title = setup_title(setup);
        let keys = match self.autosave(
            &self.lib.own_name(&dev.name, &dev.guid),
            &dev.guid,
            "copy",
            &active_reason(&title),
            &into.profiles,
        ) {
            Ok(k) => k,
            Err(e) => return e,
        };
        let mut narrowed = setup.clone();
        narrowed.profiles = into.profiles.iter().map(|p| json!({"path": p})).collect();
        let how = PutBack {
            choices: choices.clone(),
            keep_links: keeps_links(setup),
            others_stay: true,
            // Its own profiles, as the setup holds them (`narrowed` holds where they go).
            keep_places: super::plan::backup_places(setup),
            ..PutBack::default()
        };
        let mut out = self.restore_one(dev, &narrowed, &how);
        out.autosaves = keys.clone();
        if !out.ok {
            let made = std::mem::take(&mut out.made);
            self.take_back(&made, &[], &mut out);
            return out;
        }
        let label = active_label(&title);
        if out.changed.is_empty() && !out.failed.is_empty() {
            let why = "Its bindings couldn't be put into the open profile.";
            return self.stopped(&label, &keys, out, Some(moved), why);
        }
        out.logical_changed |= !out.made.logical.is_empty();
        let detail = change_detail(&out.made, Some(moved));
        for r in [
            self.lib.add_history(&setup.key, MADE_ACTIVE),
            self.record_change("copy", &keys, &label, detail, false),
        ] {
            if !r.ok {
                out.warnings.push(not_recorded(&r.error));
            }
        }
        out
    }

    /// A change that stopped part-way, after its autosave: the stick's settings go back as the
    /// autosave has them, so nothing is changed. When they can't, the change is recorded, so its
    /// Undo puts them back.
    pub(super) fn stopped(
        &self,
        label: &str,
        keys: &[String],
        mut out: OpResult,
        moved: Option<&ActiveMove>,
        why: &str,
    ) -> OpResult {
        let made = std::mem::take(&mut out.made);
        self.take_back(&made, &[], &mut out);
        let back = keys
            .first()
            .and_then(|key| self.find_setup(key))
            .map(|(dev, setup)| {
                let how = PutBack {
                    bindings: false,
                    ..PutBack::default()
                };
                self.restore_one(&dev, &setup, &how)
            });
        let mut error = why.to_owned();
        if !back.is_some_and(|b| b.ok && b.warnings.is_empty()) {
            error.push_str(" Some of the stick's settings were changed. Undo puts them back.");
            let detail = change_detail(&Made::default(), moved);
            let kept = self.record_change("copy", keys, label, detail, false);
            if !kept.ok {
                out.warnings.push(not_recorded(&kept.error));
            }
        }
        OpResult {
            ok: false,
            error,
            notes: Vec::new(),
            autosaves: keys.to_vec(),
            ..out
        }
    }
}
