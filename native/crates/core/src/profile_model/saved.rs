// SPDX-License-Identifier: GPL-3.0-only

//! The saved state: the XML text, the saved snapshot, unsaved-change checks, `save`, and the
//! profile settings.

use super::*;

impl ProfileModel {
    // ---- saved state -------------------------------------------------------------

    /// The profile as it is saved: only the actions inputs use.
    pub fn xml_text(&self) -> String {
        // `write_filtered` leaves out the actions no input uses (doc.inputs is kept in
        // step) and the ones that are not valid (`Library.to_xml`).
        let invalid = |a: &Element| self.rules.as_ref().is_some_and(|r| !r.is_valid(a));
        profile_xml::write_filtered(&self.writable(), &|a| !invalid(a))
    }

    /// With the unfinished actions inputs use,
    /// so the text reads back whole (a recovery copy, the Run's copy;
    /// J1D2-RECOVERY-UNFINISHED).
    pub fn xml_text_keeping_unfinished(&self) -> String {
        profile_xml::write_filtered(&self.writable(), &|_| true)
    }

    /// The document as it is saved: an OSC input's uid worked out from
    /// its type and number (`InputItem.to_xml`) is applied on a copy.
    pub(super) fn writable(&self) -> Cow<'_, Profile> {
        let osc_fill = self.osc.is_some()
            && self.doc.inputs.iter().any(|i| {
                i.osc_uid.is_none() && is_osc_device(&i.device_id) && !i.bindings.is_empty()
            });
        if !osc_fill {
            return Cow::Borrowed(&self.doc);
        }
        let mut doc = self.doc.clone();
        if let Some(osc) = &self.osc {
            for input in &mut doc.inputs {
                if input.osc_uid.is_none() && is_osc_device(&input.device_id) {
                    let key = InputKey::of(input);
                    input.osc_uid = osc
                        .resolve(None, Some(key.input_type), Some(key.input_id))
                        .1
                        .filter(|u| !u.is_empty());
                }
            }
        }
        Cow::Owned(doc)
    }

    /// The text as saved or opened (None: never saved, a new profile).
    pub fn saved_snapshot(&self) -> Option<&str> {
        self.saved_snapshot.as_deref()
    }

    pub(super) fn set_saved(&mut self, text: String) {
        self.saved_snapshot = Some(text);
        self.unsaved_seen = Some((self.edit_count(), false));
    }

    /// A new, untouched profile has nothing to lose: only later edits count.
    pub fn mark_clean(&mut self) {
        let text = self.xml_text();
        self.set_saved(text);
    }

    /// A profile restored from a recovery copy: unsaved against `base`, the
    /// open profile's saved text when it is the same profile, else against nothing.
    pub fn set_saved_base(&mut self, base: Option<String>) {
        self.unsaved_seen = Some((self.edit_count(), false));
        self.saved_snapshot = base;
    }

    pub(super) fn other_files_unsaved(&self) -> bool {
        self.other_unsaved.as_ref().is_some_and(|check| check())
    }

    /// Compares the profile with its saved snapshot (always; the Save, Discard and quit
    /// questions use this).
    pub fn has_unsaved_changes(&mut self) -> bool {
        let result = match &self.saved_snapshot {
            None => true,
            Some(_) if self.other_files_unsaved() => true,
            Some(saved) => self.xml_text() != *saved,
        };
        self.unsaved_seen = Some((self.edit_count(), result));
        result
    }

    /// The title's "*": the last answer again while no edit was noted since (04 Q19).
    pub fn looks_unsaved(&mut self) -> bool {
        if self.other_files_unsaved() {
            return true;
        }
        match self.unsaved_seen {
            Some((count, answer)) if count == self.edit_count() => answer,
            _ => self.has_unsaved_changes(),
        }
    }

    /// Writes the profile: device names of the profile's inputs
    /// are filled in first (`name_of` gives a connected device's name), then `write` gets
    /// the file's bytes (UTF-8 with a byte order mark), then the profile counts as saved.
    pub fn save(
        &mut self,
        path: &Path,
        name_of: impl Fn(&str) -> Option<String>,
        write: impl FnOnce(&Path, &[u8]) -> Result<()>,
    ) -> Result<Saved> {
        self.save_with(path, true, name_of, write)
    }

    /// [`save`](Self::save) with `prune`: `prune` takes the unfinished
    /// actions out of the open profile first ([`prune_for_save`](Self::prune_for_save)).
    pub fn save_with(
        &mut self,
        path: &Path,
        prune: bool,
        name_of: impl Fn(&str) -> Option<String>,
        write: impl FnOnce(&Path, &[u8]) -> Result<()>,
    ) -> Result<Saved> {
        if prune {
            self.prune_for_save();
        }
        self.update_device_names(name_of);
        let text = self.xml_text();
        let mut bytes = "\u{feff}".as_bytes().to_vec();
        bytes.extend_from_slice(text.as_bytes());
        write(path, &bytes)?;
        // The file now holds the placeholders: the question was answered once (04 S110).
        self.characters_replaced = false;
        let before = self.saved_snapshot.clone();
        self.fpath = Some(path.to_path_buf());
        self.set_saved(text.clone());
        let by_api = std::mem::take(&mut self.api_changed);
        Ok(Saved {
            before,
            text,
            by_api,
        })
    }

    /// The control API changed these inputs: their History entries at the next save are
    /// marked "(by API)", whoever saves (13 S7). An Undo through the API leaves them marked.
    pub fn mark_api_changed(&mut self, keys: &[InputKey]) {
        for key in keys {
            if !self.api_changed.contains(key) {
                self.api_changed.push(key.clone());
            }
        }
    }

    // ---- settings ----------------------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes the settings; counted as an edit. Does nothing while a Run goes: the Startup
    /// Mode, the macro delay, the vJoy Behavior and the initial vJoy axis values are saved in
    /// the profile (04 S49, D-04-NO-PROFILE-EDITS-RUNNING-VJOY).
    pub fn edit_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        if self.refuse_edit() {
            return;
        }
        change(&mut self.settings);
        self.note_edit();
        self.sync();
    }

    /// A Startup Mode that is neither a mode nor Last Active is Last Active (GL-039).
    pub(super) fn check_startup_mode(&mut self) {
        let name = self.settings.startup_mode.clone();
        if name == LAST_ACTIVE || self.mode_exists(&name) {
            return;
        }
        let said = format!(
            "Startup Mode '{name}' isn't a mode of this profile; Last Active is used instead."
        );
        log::warn!(target: "system", "{said}");
        // Said on screen too (gripe 87).
        self.load_warnings
            .push(LoadWarning::new(WarningKind::Repaired, said));
        self.settings.startup_mode = LAST_ACTIVE.to_owned();
    }

    pub(super) fn warn_unlisted_modes(&mut self) {
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for input in self.groups.iter().flat_map(|(_, items)| items) {
            if !input.bindings.is_empty() && !self.mode_exists(&input.mode) {
                *counts.entry(input.mode.clone()).or_default() += 1;
            }
        }
        if counts.is_empty() {
            return;
        }
        let listed: Vec<String> = counts
            .iter()
            .map(|(mode, n)| format!("{mode} ({n} input{})", if *n == 1 { "" } else { "s" }))
            .collect();
        self.load_warnings.push(LoadWarning::new(
            WarningKind::Note,
            format!(
                "Some bindings are in modes this profile doesn't list, so they don't show or \
                 run: {}.",
                listed.join(", ")
            ),
        ));
    }
}
