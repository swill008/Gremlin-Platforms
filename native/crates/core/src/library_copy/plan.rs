// SPDX-License-Identifier: GPL-3.0-only

//! Copy to Another Stick: the plan, its checks and the copy itself (10 S22-S25).

use super::*;

/// The `origin` of a setup the program saved by itself (an autosave: before a Swap, a Copy, a
/// Make Active ...), as `support.rs` writes it.
pub(super) const AUTOSAVE: &str = "autosave";

// ---- Copy to Another Stick --------------------------------------------------------

/// What the bindings of a plan do, over every profile they go into.
#[derive(Default)]
pub(super) struct Gather {
    /// The packs counted so far: one setup into several profiles does one thing.
    pub(super) packs: Vec<String>,
    pub(super) left_out: Vec<String>,
    pub(super) counts: HashMap<String, i64>,
    pub(super) modes: Vec<String>,
    pub(super) items: Vec<String>,
    pub(super) source_modes: Vec<String>,
    pub(super) before: Before,
}

impl Gather {
    pub(super) fn take(&mut self, pack: &str, plan: &WirePlan, profile: &str) {
        for x in &plan.left_out {
            push_new(&mut self.left_out, x.clone());
        }
        for mode in &plan.modes {
            push_new(&mut self.modes, mode.clone());
            *self.counts.entry(mode.clone()).or_insert(0) +=
                plan.counts.get(mode).copied().unwrap_or(0);
        }
        if !plan.makes_modes.is_empty() {
            self.before
                .makes_modes
                .push((profile.to_owned(), plan.makes_modes.clone()));
        }
        if self.packs.iter().any(|p| p == pack) {
            return;
        }
        self.packs.push(pack.to_owned());
        let before = &mut self.before;
        for (kind, number, _) in &plan.missing_logical {
            push_new(
                &mut before.missing_logical,
                format!("{} {number}", capitalize(kind)),
            );
        }
        for (into, from) in [
            (&mut before.osc_inputs, &plan.osc_inputs),
            (&mut before.osc_targets, &plan.osc_targets),
            (&mut before.other_devices, &plan.other_devices),
            (&mut before.facts.does, &plan.facts.does),
        ] {
            for x in from {
                push_new(into, x.clone());
            }
        }
        for link in &plan.facts.links {
            let held = before.facts.links.iter_mut().find(|l| {
                l.kind == link.kind && l.path == link.path && l.arguments == link.arguments
            });
            match held {
                Some(held) => {
                    for x in &link.inputs {
                        push_new(&mut held.inputs, x.clone());
                    }
                }
                None => before.facts.links.push(link.clone()),
            }
        }
        for output in &plan.outputs {
            match before.outputs.iter_mut().find(|o| o.name == output.name) {
                Some(held) => held.actions += output.actions,
                None => before.outputs.push(output.clone()),
            }
        }
    }

    pub(super) fn mode_counts(&self) -> Vec<ModeCount> {
        self.modes
            .iter()
            .map(|m| ModeCount {
                name: m.clone(),
                count: self.counts.get(m).copied().unwrap_or(0),
            })
            .collect()
    }
}

/// Where Make Active puts the bindings (10 S81).
#[derive(Default)]
pub(super) struct GoesInto {
    /// The setup holds bindings.
    pub(super) bindings: bool,
    /// The open profile; on a Redo the profiles its Undo changed.
    pub(super) profiles: Vec<String>,
    pub(super) redo: bool,
}

impl GoesInto {
    /// Why the bindings stay behind (`verb`: "weren't", "won't be").
    pub(super) fn left_out(&self, verb: &str) -> Option<String> {
        if !self.bindings || !self.profiles.is_empty() {
            return None;
        }
        Some(if self.redo {
            format!("None of its profiles is here, so its bindings {verb} restored.")
        } else {
            format!("No profile is open, so its bindings {verb} restored.")
        })
    }

    /// Where they go; `whose` bindings they replace.
    pub(super) fn said(&self, modes: &[String], whose: &str) -> String {
        let names: Vec<String> = self.profiles.iter().map(|p| profile_name(p)).collect();
        let into = format!("Its bindings go into the open profile, {}", listed(&names));
        if modes.is_empty() {
            return format!("{into}.");
        }
        format!(
            "{into}, and replace {whose}'s bindings in {} {}: {}.",
            modes.len(),
            if modes.len() == 1 { "mode" } else { "modes" },
            modes.join(", ")
        )
    }
}

/// How a saved setup is put back on its own stick.
pub(super) struct PutBack<'a> {
    pub(super) module: bool,
    pub(super) bindings: bool,
    pub(super) last: Option<&'a Map<String, Value>>,
    pub(super) choices: Choices,
    pub(super) keep_links: bool,
    /// The modes the change made, per profile: they go once nothing is bound in them.
    pub(super) modes: Vec<(String, Vec<String>)>,
    /// The device's bindings in modes the setup doesn't have stay (Make Active).
    pub(super) others_stay: bool,
    /// Where the bindings keep the places they were saved at (16 S97, question 36 a); else they
    /// land as one block below everything.
    pub(super) keep_places: KeepPlaces,
}

/// Where a put-back's bindings keep their saved places.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum KeepPlaces {
    /// Nowhere: they land as one block below everything (a configuration from another profile).
    #[default]
    Nowhere,
    /// In every profile they go into (an Undo or Redo: it restores).
    Everywhere,
    /// In these profiles only (Make Active of the program's own backup: the profiles it was
    /// saved from).
    In(Vec<String>),
}

impl KeepPlaces {
    /// True when the bindings put into `profile` keep their places.
    pub(super) fn in_profile(&self, profile: &ProfileModel) -> bool {
        match self {
            KeepPlaces::Nowhere => false,
            KeepPlaces::Everywhere => true,
            KeepPlaces::In(paths) => {
                let at = path_of(profile);
                paths.iter().any(|saved| same_file(saved, &at))
            }
        }
    }
}

/// The profiles a setup's bindings keep their places in when it is made active: for the
/// program's own backup (an autosave the user didn't keep as their own, `origin` "autosave" and
/// not `own`, the Library's own test) the profiles it was saved from; for any other setup none
/// (16 S97, 10 S87; the user, question 36 a).
pub(super) fn backup_places(setup: &SetupRow) -> KeepPlaces {
    if setup.origin == AUTOSAVE && !setup.own {
        KeepPlaces::In(setup.profiles.iter().filter_map(row_path).collect())
    } else {
        KeepPlaces::Nowhere
    }
}

impl Default for PutBack<'_> {
    fn default() -> Self {
        PutBack {
            module: true,
            bindings: true,
            last: None,
            choices: Choices::default(),
            keep_links: true,
            modes: Vec::new(),
            others_stay: false,
            keep_places: KeepPlaces::Nowhere,
        }
    }
}

impl PutBack<'_> {
    pub(super) fn onto<'b>(&'b self, guid: &'b str) -> Onto<'b> {
        Onto {
            guid,
            choices: &self.choices,
            keep_links: self.keep_links,
            keep_places: false,
        }
    }
}

/// The modes a change made go again, each once nothing is bound in it (08 S79).
pub(super) fn drop_empty_modes(profile: &mut ProfileModel, modes: &[String]) {
    for mode in modes.iter().rev() {
        if profile.mode_exists(mode)
            && profile.bindings_in_mode(mode) == 0
            && profile.mode_names().len() > 1
        {
            let _ = profile.delete_mode(mode);
        }
    }
}

/// The user's own setup: one that didn't come as a device file (08 S137).
pub(super) fn keeps_links(setup: &SetupRow) -> bool {
    !setup.from_file
}

pub(super) struct Checked {
    pub(super) source: DeviceRow,
    pub(super) setup: SetupRow,
    pub(super) target: String,
    pub(super) own: String,
    pub(super) pack: String,
    pub(super) ids: PackIds,
    pub(super) parts: Vec<String>,
    pub(super) current: bool,
}

impl Copier<'_> {
    pub(super) fn find_setup(&self, key: &str) -> Option<(DeviceRow, SetupRow)> {
        for dev in self.lib.devices() {
            if let Some(setup) = dev.setups.iter().find(|s| s.key == key) {
                let setup = setup.clone();
                return Some((dev, setup));
            }
        }
        None
    }

    #[allow(clippy::result_large_err)]
    pub(super) fn autosave(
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

    /// The source device's bindings in a profile as a pack: its path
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

    /// What Copy needs, or why it can't run (S22). `source_key` is a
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
                None => return Err(OpResult::fail(NOT_HERE)),
            },
        };
        if source.built_in {
            return Err(OpResult::fail(built_in_refusal(&source.name, "Copy")));
        }
        let mut target = crate::naming::clean(target_name);
        if target.is_empty() {
            return Err(OpResult::fail("Choose the stick to copy to."));
        }
        if self.sticks.is_built_in_guid(target_guid) {
            return Err(OpResult::fail(built_in_refusal(&target, "Copy")));
        }
        let not_set_up = |t: &str| {
            OpResult::fail(format!(
                "{t} isn't set up on this PC. Plug it in once, and you can copy a configuration to it."
            ))
        };
        if !self.sticks.copy_target_ok(target_guid) {
            return Err(not_set_up(&target));
        }
        // The guid decides which stick (S7, S22).
        let Some(match_name) = self.sticks.match_known_device(&target, target_guid) else {
            return Err(not_set_up(&target));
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
            return Err(OpResult::fail("Select at least one part to copy."));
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
                .map_err(|e| OpResult::fail(format!("The configuration couldn't be read: {e}")))?;
            (setup, pack, true)
        };
        let mut parts = parts.to_vec();
        if damaged(&setup) {
            // S20a: never a damaged file on another stick; only the bindings.
            parts.retain(|p| p == "bindings");
            if parts.is_empty() {
                return Err(OpResult::fail(
                    "This configuration's module file is damaged, so only its bindings can be copied.",
                ));
            }
        }
        let ids = self
            .packs
            .item_ids(&pack)
            .map_err(|e| OpResult::fail(super::helpers::unread(&e)))?;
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

    /// `plan_copy`: what Copy would do (S23, S69).
    #[allow(clippy::too_many_arguments)]
    pub fn plan_copy(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult {
        self.plan_inner(
            setup_key,
            target_name,
            target_guid,
            parts,
            profiles,
            Some(modes),
            choices,
        )
    }

    /// What the bindings would do in each profile they go into.
    #[allow(clippy::too_many_arguments, clippy::result_large_err)]
    pub(super) fn gather(
        &self,
        setup_key: &str,
        checked: &Checked,
        profiles: &[String],
        modes: Option<&[String]>,
        onto: &Onto<'_>,
        limits: Option<&Controls>,
        scratch: &mut Scratch,
        warnings: &mut Vec<String>,
    ) -> Result<Gather, OpResult> {
        let mut got = Gather::default();
        let mut plan = |pack: &str, pack_modes: &[String], into: Option<&ProfileModel>| {
            let wires = wire_items(pack_modes, &checked.parts, modes);
            for w in &wires {
                push_new(&mut got.items, w.clone());
            }
            let plan = self.packs.plan_wires(pack, &wires, limits, onto, into)?;
            let name = into.map(|p| profile_name(&path_of(p))).unwrap_or_default();
            got.take(pack, &plan, &name);
            Ok::<(), String>(())
        };
        let mut source_modes: Vec<String> = Vec::new();
        let mut asked = false;
        let mut failed = String::new();
        let bindings = checked.current || is_setup_part(&checked.parts, "bindings");
        for path in profiles.iter().filter(|_| bindings) {
            let read = self.profiles.read(path, &mut |p| {
                asked = true;
                let done = if checked.current {
                    match self.current_wires(setup_key, Some(p), scratch) {
                        Ok((pack, _)) if self.packs.readable(&pack).is_err() => Ok(()),
                        Ok((pack, pack_modes)) => {
                            for m in &pack_modes {
                                push_new(&mut source_modes, m.clone());
                            }
                            plan(&pack, &pack_modes, Some(p))
                        }
                        Err(why) => {
                            warnings.push(format!("{}: {why}", profile_name(path)));
                            Ok(())
                        }
                    }
                } else {
                    plan(&checked.pack, &checked.ids.modes, Some(p))
                };
                if let Err(why) = done {
                    failed = why;
                }
            });
            if let (Err(why), true) = (read, checked.current) {
                warnings.push(why);
            }
        }
        if !asked && !checked.current {
            if let Err(why) = plan(&checked.pack, &checked.ids.modes, None) {
                failed = why;
            }
        }
        if !failed.is_empty() {
            return Err(OpResult::fail(super::helpers::unread(&failed)));
        }
        got.source_modes = source_modes;
        if self.profiles.running() {
            RUNNING.clone_into(&mut got.before.refused);
        }
        Ok(got)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_inner(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: Option<&[String]>,
        choices: &Choices,
    ) -> OpResult {
        let mut scratch = match Scratch::new() {
            Ok(s) => s,
            Err(e) => return OpResult::fail(format!("The configuration couldn't be read: {e}")),
        };
        let checked =
            match self.copy_checks(setup_key, target_name, target_guid, parts, &mut scratch) {
                Ok(c) => c,
                Err(e) => return e,
            };
        let target = checked.target.clone();
        let parts = checked.parts.clone();
        if let Err(e) = self.packs.readable(&checked.pack) {
            return OpResult::fail(super::helpers::unread(&e));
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
        let onto = Onto {
            guid: target_guid,
            choices,
            keep_links: keeps_links(&checked.setup),
            keep_places: false,
        };
        let got = match self.gather(
            setup_key,
            &checked,
            profiles,
            modes,
            &onto,
            limits.as_ref(),
            &mut scratch,
            &mut warnings,
        ) {
            Ok(g) => g,
            Err(e) => return e,
        };
        let left_out = &got.left_out;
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
                "This configuration's module file is damaged, so only its bindings will copy."
                    .to_owned(),
            );
        }
        let mut all_items = module_items(&checked.ids.input, &parts, false, false);
        all_items.extend(got.items.iter().cloned());
        let mut out = OpResult {
            ok: true,
            target: target.clone(),
            source: checked.source.name.clone(),
            items: all_items,
            modes: got.mode_counts(),
            profiles: profiles.to_vec(),
            before: got.before,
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
            if !got.source_modes.is_empty() {
                holds.push("bindings".to_owned());
            }
            out.holds = Some(holds);
            out.source_modes = Some(got.source_modes);
        }
        out.warnings = warnings;
        out
    }

    /// `copy`: puts a saved setup, or a device's current settings (`setup_key` a device
    /// key), on a stick plugged in now (S22-S25): the target's autosave first, then the
    /// import. The source never changes.
    #[allow(clippy::too_many_arguments)]
    pub fn copy(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult {
        if self.profiles.running() {
            return OpResult::fail(RUNNING);
        }
        self.copy_inner(
            setup_key,
            target_name,
            target_guid,
            parts,
            profiles,
            Some(modes),
            choices,
            None,
        )
    }

    /// Where Make Active puts this setup's bindings (S81): always into the open profile.
    pub(super) fn goes_into(&self, setup: &SetupRow, choices: &Choices) -> GoesInto {
        let mut into = GoesInto {
            bindings: is_setup_part(&setup.holds, "bindings"),
            redo: choices.profiles.is_some(),
            ..GoesInto::default()
        };
        if !into.bindings {
            return into;
        }
        let open = self.profiles.open_path();
        into.profiles = match &choices.profiles {
            Some(asked) => asked
                .iter()
                .filter(|p| open.as_ref() == Some(*p) || self.profiles.exists(p))
                .cloned()
                .collect(),
            None => open.into_iter().collect(),
        };
        into
    }

    /// Copy, and Make Active (`active`) onto the setup's own stick.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn copy_inner(
        &self,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: Option<&[String]>,
        choices: &Choices,
        active: Option<&ActiveMove>,
    ) -> OpResult {
        let mut scratch = match Scratch::new() {
            Ok(s) => s,
            Err(e) => return OpResult::fail(format!("The configuration couldn't be read: {e}")),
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
        // Make Active brings the stick's own device image back (10 S62).
        let module = module_items(&checked.ids.input, &parts, false, active.is_some());
        let wires = wire_items(&checked.ids.modes, &parts, modes);
        let bind = if current {
            is_setup_part(&parts, "bindings")
        } else {
            !wires.is_empty()
        };
        if module.is_empty() && !(bind && !profiles.is_empty()) {
            return OpResult::fail("The configuration has none of the parts you selected.");
        }
        let onto = Onto {
            guid: target_guid,
            choices,
            keep_links: keeps_links(&checked.setup),
            // Each target profile decides for itself (`keeps_places` below).
            keep_places: false,
        };
        let (reason, label) = if active.is_some() {
            let title = setup_title(&checked.setup);
            (active_reason(&title), active_label(&title))
        } else {
            // "Copy DCS F-16 to Right stick", or the device whose current settings copied.
            let what = if current || checked.setup.name.is_empty() {
                &source_name
            } else {
                &checked.setup.name
            };
            (
                format!("Autosave: before Copy from {source_name}"),
                format!("Copy {what} to {target}"),
            )
        };
        let keys = match self.autosave(&own, target_guid, "copy", &reason, profiles) {
            Ok(k) => k,
            Err(e) => return e,
        };
        let mut out = OpResult::good().with_autosaves(&keys);
        if !module.is_empty() {
            let was = self.build.digests(&own, target_guid, None).0;
            let answer = self.packs.apply(&pack, &own, &module, None, false, &onto);
            out.made.add(&answer.made);
            if !answer.ok {
                let why = if answer.error.is_empty() {
                    "The module file couldn't be written.".to_owned()
                } else {
                    answer.error
                };
                if self.build.digests(&own, target_guid, None).0 == was {
                    return OpResult::fail(why).with_autosaves(&keys);
                }
                return self.stopped(&label, &keys, out, active, &why);
            }
            out.notes.extend(answer.report.lines().map(str::to_owned));
        }
        if bind && !profiles.is_empty() {
            let batch = if active.is_some() {
                label.clone()
            } else {
                format!("Copy to {target}")
            };
            let mut made = Made::default();
            // Make Active of the program's own backup puts its places back, like a restore, in
            // the profiles it was saved from only; into any other profile it lands as one block
            // below everything (question 36 a: "Configurations from another profile still land
            // as one block").
            let keep = if active.is_some() {
                backup_places(&checked.setup)
            } else {
                KeepPlaces::Nowhere
            };
            let done = self
                .profiles
                .batch(profiles, &batch, &mut |profile, _open| {
                    let onto = Onto {
                        keep_places: keep.in_profile(profile),
                        ..onto
                    };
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
                    let done = self
                        .packs
                        .apply(&source, &own, &these, Some(profile), false, &onto);
                    made.add(&done.made);
                    if !done.ok {
                        return BatchAnswer::fail(if done.error.is_empty() {
                            "the bindings couldn't be written".to_owned()
                        } else {
                            done.error
                        });
                    }
                    BatchAnswer::done()
                });
            out.made.add(&made);
            out.warnings.extend(done.warnings.iter().cloned());
            out.changed = done.changed.clone();
            out.failed = done.failed.clone();
            if module.is_empty() && !done.ok {
                // No Undo is kept for this, so what it made goes at once.
                let made = std::mem::take(&mut out.made);
                self.take_back(&made, &[], &mut out);
                out.ok = false;
                out.error = if done.error.is_empty() {
                    "None of the selected profiles could be changed.".to_owned()
                } else {
                    done.error.clone()
                };
                return out;
            }
            if active.is_some() && !done.ok {
                // Never half a configuration: without its bindings the settings go back too.
                return self.stopped(&label, &keys, out, active, &done.error);
            }
            if active.is_none() && !out.changed.is_empty() {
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
        let mut recorded = Vec::new();
        if !current {
            let line = if active.is_some() {
                MADE_ACTIVE.to_owned()
            } else {
                format!("Copied to {target}")
            };
            recorded.push(self.lib.add_history(setup_key, &line));
        }
        out.logical_changed |= !out.made.logical.is_empty();
        let detail = change_detail(&out.made, active);
        recorded.push(self.record_change("copy", &keys, &label, detail, false));
        for r in recorded {
            if !r.ok {
                out.warnings.push(not_recorded(&r.error));
                break;
            }
        }
        out
    }
}
