// SPDX-License-Identifier: GPL-3.0-only

//! Keeping configurations and autosaves (S12, S16-S20).

use super::*;

impl Library {
    /// The second half of the keep: writes each draft's `.gmap` into the
    /// device's folder, reads it back, lists the configurations, then applies
    /// the autosave limit. Nothing is kept when one fails (S20).
    /// `mark_deleted`: the device becomes Deleted (a "stick deleted" or
    /// "module file deleted" autosave). `title` is the History entry title
    /// (`Autosave: <reason>` or `Saved <device> to the Device Library`).
    pub fn keep_setups(
        &self,
        device_name: &str,
        guid: &str,
        drafts: &[SetupDraft],
        mark_deleted: bool,
        title: &str,
    ) -> LibResult {
        let device_name = self.own_name(device_name, guid);
        if device_name.is_empty() {
            return LibResult::bad("Choose a device.");
        }
        // One History entry: the new packs, the list and any autosave pruned.
        let _action = self.fs.action(title, false);
        // A list that can't be read is reported before any pack is written (the load first).
        let unreadable = self.list_error();
        if !unreadable.is_empty() {
            return LibResult::bad(unreadable);
        }
        // The packs are written without the Library's lock (LIB-BG-PACKS): the file work runs
        // on a program thread while this thread keeps the window going, and anything that
        // reads the list meanwhile takes the lock. Changes run one at a time (the action), so
        // the list is read again below rather than kept from before the writes.
        let mut written: Vec<String> = Vec::new();
        let mut kept: Vec<Value> = Vec::new();
        for draft in drafts {
            let dest = self.unique_pack(
                &device_name,
                if draft.origin == "autosave" {
                    "Autosave"
                } else {
                    &draft.name
                },
            );
            let failed = self.write_pack(&dest, draft.pack.clone(), draft.entry.clone());
            if !failed.is_empty() {
                self.remove_files(&written);
                return LibResult::bad(failed);
            }
            written.push(dest.clone());
            let created = self.iso();
            let mut setup = Map::new();
            // LOCK-OK: new_key only makes a random key; takes no lock of its own
            setup.insert("key".into(), json!((self.new_key)("set")));
            // An autosave's name is the program's own and says why it was kept: never cut.
            let name = if draft.own {
                limited_name(&draft.name)
            } else {
                draft.name.clone()
            };
            let made = if draft.made.is_empty() {
                &created
            } else {
                &draft.made
            };
            setup.insert("name".into(), json!(name));
            setup.insert("description".into(), json!(draft.description.trim()));
            setup.insert("madeBy".into(), json!(clean(&draft.made_by)));
            setup.insert("made".into(), json!(made));
            setup.insert("created".into(), json!(created));
            setup.insert("origin".into(), json!(draft.origin));
            setup.insert("own".into(), json!(draft.own));
            setup.insert(
                "reason".into(),
                json!(if draft.own { "" } else { draft.reason.as_str() }),
            );
            put_contents(&mut setup, draft, &dest);
            setup.insert(
                "history".into(),
                json!([{"at": created, "text": if draft.reason.is_empty() { "Saved" } else { draft.reason.as_str() }}]),
            );
            kept.push(Value::Object(setup));
        }
        // Only now the lock: the list as it is now (read again) gets the new configurations.
        let _guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => {
                self.remove_files(&written);
                return LibResult::bad(format!(
                    "The Device Library list can't be read: {}",
                    fail_text(&e)
                ));
            }
        };
        let keys: Vec<String> = kept.iter().map(|s| st(s, "key")).collect();
        let at = self.record(&mut doc, &device_name, guid);
        {
            let rec = &mut devices_mut(&mut doc)[at];
            if !rec.as_object().is_some_and(|o| o.contains_key("ownName")) {
                if let Some(o) = rec.as_object_mut() {
                    o.insert("ownName".into(), json!(device_name));
                }
            }
            if mark_deleted {
                let current = st_or(Some(rec), "name", &device_name);
                let new_name = self.env.alias(&st(rec, "guid"), &current);
                if let Some(o) = rec.as_object_mut() {
                    o.insert("kind".into(), json!("deleted"));
                    o.insert("name".into(), json!(new_name));
                }
                // The stick loses its settings, so it has no configuration now (S82).
                drop_active(rec, None);
            }
            if let Some(o) = rec.as_object_mut() {
                o.insert("seen".into(), json!(self.iso()));
            }
            setups_mut(rec).extend(kept);
        }
        if let Err(e) = self.save(&doc) {
            self.remove_files(&written);
            return LibResult::bad(not_saved(&e));
        }
        let saved = self.read();
        let found: Vec<(usize, usize)> =
            keys.iter().filter_map(|k| find_setup(&saved, k)).collect();
        if found.len() != keys.len() {
            return LibResult::bad("The Device Library list couldn't be read back.");
        }
        let rows: Vec<SetupRow> = found
            .iter()
            .map(|&(d, s)| {
                let rec = &devices_of(&saved)[d];
                setup_out(&self.fs, &st(rec, "key"), &setups_of(rec)[s])
            })
            .collect();
        let device_key = st(&devices_of(&doc)[at], "key");
        let mut warnings = Vec::new();
        // The limit only now, after the new ones are written and read back.
        let removed = match self.load() {
            Ok(mut again) => {
                let keep_keys: HashSet<String> = keys.iter().cloned().collect();
                let gone = self.apply_limits(&mut again, Some(&keep_keys));
                match self.save(&again) {
                    Ok(()) => gone,
                    Err(e) => {
                        warnings.push(format!(
                            "Old autosaves weren't removed ({}).",
                            fail_text(&e)
                        ));
                        Vec::new()
                    }
                }
            }
            Err(e) => {
                warnings.push(format!(
                    "Old autosaves weren't removed ({}).",
                    fail_text(&e)
                ));
                Vec::new()
            }
        };
        self.remove_files(&removed);
        LibResult {
            warnings,
            titles: vec![title.to_owned()],
            keys,
            device: device_key,
            paths: written.iter().map(|w| self.fs.display(w)).collect(),
            setups: rows,
            ..LibResult::good()
        }
    }
}
