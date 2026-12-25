// SPDX-License-Identifier: GPL-3.0-only

//! The saved state: the XML text, the saved snapshot, unsaved-change checks, `save`, and the
//! profile settings.

use super::*;

impl ProfileModel {
    // ---- saved state -------------------------------------------------------------

    /// The profile as it is saved: every box the file holds ([`profile_xml::write`]), the
    /// unfinished and broken ones kept as they are (04 S11, to-do 271): the same text for a
    /// recovery copy, the Run's copy, a Device Pack, History and the unsaved-changes compare; the
    /// file adds the editor's views ([`Self::file_text`], D-16-VIEWS).
    pub fn xml_text(&self) -> String {
        profile_xml::write(&self.writable())
    }

    /// The places the chart first laid out items with no saved place at (16 S99), by id.
    pub fn first_places(&self) -> &HashMap<String, crate::flow::Place> {
        &self.first_places
    }

    /// Keeps the places the chart first laid these items out at (16 S99: laid out once, then
    /// they stay). An item already kept keeps its first place. A profile with no unsaved change
    /// stays so: the places are part of what it holds, written at the next save.
    pub fn keep_first_places(&mut self, places: &[(String, crate::flow::Place)]) {
        let new: Vec<(String, crate::flow::Place)> = places
            .iter()
            .filter(|(id, _)| !self.first_places.contains_key(id))
            .cloned()
            .collect();
        if new.is_empty() {
            return;
        }
        let clean = self.saved_snapshot.is_some() && !self.looks_unsaved();
        self.first_places.extend(new);
        if clean {
            let text = self.xml_text();
            self.set_saved(text);
        }
    }

    /// Keeps the places of the boxes the first layout moved right to make room for a box the
    /// program added to their row (16 S99, L16; `Laid::room`): a box with a saved place gets the
    /// new one, a box laid out before gets it as its first place. A profile with no unsaved
    /// change stays so, as with [`ProfileModel::keep_first_places`].
    pub fn keep_room(&mut self, places: &[(String, crate::flow::Place)]) {
        if places.is_empty() {
            return;
        }
        let clean = self.saved_snapshot.is_some() && !self.looks_unsaved();
        for (id, place) in places {
            let saved = self
                .box_index(id)
                .map(|index| &mut self.doc.library[index])
                .filter(|element| crate::flow::place_of(element).is_some());
            match saved {
                Some(element) => crate::flow::set_place(element, Some(*place)),
                None => {
                    self.first_places.insert(id.clone(), *place);
                }
            }
        }
        if clean {
            let text = self.xml_text();
            self.set_saved(text);
        }
    }

    /// The document as it is saved: an OSC input's uid worked out from its type and number
    /// (`InputItem.to_xml`) and the first places of items with no place of their own (16 S99:
    /// boxes, starts and inherited chips, a chip's with its lane) are applied on a copy.
    pub(super) fn writable(&self) -> Cow<'_, Profile> {
        let osc_fill = self.osc.is_some()
            && self.doc.inputs.iter().any(|i| {
                i.osc_uid.is_none() && is_osc_device(&i.device_id) && !i.bindings.is_empty()
            });
        let placed = crate::flow_layout::places_of(&self.doc);
        let first = self.first_places.keys().any(|id| !placed.contains_key(id));
        if !osc_fill && !first {
            return Cow::Borrowed(&self.doc);
        }
        let mut doc = self.doc.clone();
        if first {
            for binding in doc.inputs.iter_mut().flat_map(|i| &mut i.bindings) {
                if binding.place.is_none() {
                    binding.place = self.first_places.get(&binding.id).copied();
                }
            }
            for action in &mut doc.library {
                let id = action.attribute("id").unwrap_or_default().to_owned();
                if let (None, Some(place)) =
                    (crate::flow::place_of(action), self.first_places.get(&id))
                {
                    crate::flow::set_place(action, Some(*place));
                }
            }
            for (id, place) in &self.first_places {
                if let crate::flow::Item::Chip { mode } = crate::flow::item_of(id) {
                    doc.lane_places.entry(mode.to_owned()).or_insert(*place);
                }
            }
        }
        if let Some(osc) = self.osc.as_ref().filter(|_| osc_fill) {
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

    /// Writes the profile as it is, unfinished boxes included (04 S11): device names of the
    /// profile's inputs are filled in first (`name_of` gives a connected device's name), then
    /// `write` gets the file's bytes (UTF-8 with a byte order mark: [`Self::file_text`], the
    /// editor's views included), then the profile counts as saved. The saved snapshot and
    /// [`Saved`]'s texts are [`Self::xml_text`], with no views (D-16-VIEWS).
    pub fn save(
        &mut self,
        path: &Path,
        name_of: impl Fn(&str) -> Option<String>,
        write: impl FnOnce(&Path, &[u8]) -> Result<()>,
    ) -> Result<Saved> {
        self.update_device_names(name_of);
        let text = self.xml_text();
        let mut bytes = "\u{feff}".as_bytes().to_vec();
        bytes.extend_from_slice(self.file_text().as_bytes());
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
        crate::log::open_line(&said);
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
