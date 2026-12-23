// SPDX-License-Identifier: GPL-3.0-only

//! Setups: the active one, replacing, History lines, when sticks were seen and the last change.

use super::*;

impl Library {
    /// Which configuration of a device is the active one (S81), None: none. Part of the change
    /// open now; nothing is written when it is so already.
    pub fn set_active(&self, device_key: &str, active: Option<&Active>) -> LibResult {
        let _action = self.fs.action("", false);
        let _guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => return LibResult::bad(fail_text(&e)),
        };
        let Some(at) = find_record(&doc, device_key) else {
            return if active.is_none() {
                LibResult::good()
            } else {
                Self::gone()
            };
        };
        let rec = &mut devices_mut(&mut doc)[at];
        if active_of(rec).as_ref() == active {
            return LibResult::good();
        }
        match active {
            None => drop_active(rec, None),
            Some(a) => {
                if !setups_of(rec).iter().any(|s| st(s, "key") == a.setup) {
                    return Self::gone();
                }
                if let Some(o) = rec.as_object_mut() {
                    o.insert("active".into(), active_json(a));
                }
            }
        }
        match self.save(&doc) {
            Ok(()) => LibResult::good(),
            Err(e) => LibResult::bad(not_saved(&e)),
        }
    }

    /// The contents of a configuration become those of `draft` (S81, "Replace with my edits").
    /// Its key, name, description, Made by and place in the list stay. What it held stays as an
    /// autosaved configuration, for [`put_replaced_back`](Self::put_replaced_back); `keys` is
    /// the configuration's and that one's.
    pub fn replace_setup(&self, key: &str, draft: &SetupDraft) -> LibResult {
        self.changing("", false, || self.replace_now(key, draft))
    }

    pub(super) fn replace_now(&self, key: &str, draft: &SetupDraft) -> LibResult {
        let (device_name, name) = {
            let _guard = lock(&self.lock);
            let doc = match self.load() {
                Ok(d) => d,
                Err(e) => return LibResult::bad(fail_text(&e)),
            };
            let Some((d, s)) = find_setup(&doc, key) else {
                return Self::gone();
            };
            let rec = &devices_of(&doc)[d];
            (
                st_or(Some(rec), "ownName", &st(rec, "name")),
                st(&setups_of(rec)[s], "name"),
            )
        };
        // The new pack is written without the Library's lock, as in `keep_setups`.
        let dest = self.unique_pack(&device_name, &name);
        let failed = self.write_pack(&dest, draft.pack.clone(), draft.entry.clone());
        if !failed.is_empty() {
            return LibResult::bad(failed);
        }
        let mut titles = Vec::new();
        let held_key = (self.new_key)("set");
        let done = self.editing(|doc| {
            let Some((d, s)) = find_setup(doc, key) else {
                return Err(GONE.to_owned());
            };
            let rec = &mut devices_mut(doc)[d];
            let device = st(rec, "key");
            let setup = &mut setups_mut(rec)[s];
            let title = title_of(setup);
            titles.push(format!("Replaced configuration {title} with your edits"));
            let held = self.held_contents(setup, key, &held_key, &title);
            let made = if draft.made.is_empty() {
                self.iso()
            } else {
                draft.made.clone()
            };
            if let Some(o) = setup.as_object_mut() {
                put_contents(o, draft, &dest);
                o.insert("made".into(), json!(made));
                // The user's settings now, whoever the file came from: an export hides their
                // paths again (08 S138).
                o.insert("origin".into(), json!(draft.origin));
                o.insert("own".into(), json!(true));
                o.insert("reason".into(), json!(""));
            }
            self.history_line(setup, "Replaced with your edits");
            let row = setup_out(&self.fs, &device, setup);
            setups_mut(rec).push(held);
            Ok(row)
        });
        match done {
            Ok(row) => LibResult {
                titles,
                keys: vec![key.to_owned(), held_key],
                device: row.device.clone(),
                paths: vec![row.pack.clone()],
                setups: vec![row],
                ..LibResult::good()
            },
            Err(e) => {
                self.remove_files(&[dest]);
                LibResult::bad(e)
            }
        }
    }

    /// The autosaved configuration that takes over what `setup` holds, its file too.
    pub(super) fn held_contents(
        &self,
        setup: &Value,
        key: &str,
        held_key: &str,
        title: &str,
    ) -> Value {
        let now = self.iso();
        let why = format!("Autosave: before replacing \u{201c}{title}\u{201d}");
        let mut whose = Map::new();
        copy_fields(&mut whose, setup, &WHOSE);
        whose.insert("key".into(), json!(key));
        let mut held = Map::new();
        copy_fields(&mut held, setup, &CONTENTS);
        for (field, value) in [
            ("key", json!(held_key)),
            ("name", json!(why)),
            ("description", json!("")),
            ("madeBy", json!(st(setup, "madeBy"))),
            ("created", json!(now)),
            ("origin", json!("autosave")),
            ("own", json!(false)),
            ("reason", json!(why)),
            ("replaced", Value::Object(whose)),
            ("history", json!([{"at": now, "text": why}])),
        ] {
            held.insert(field.into(), value);
        }
        Value::Object(held)
    }

    /// Undo of [`replace_setup`](Self::replace_setup): the configuration holds again what the
    /// autosaved one `held_key` kept of it, which goes, as the replaced contents do.
    pub fn put_replaced_back(&self, key: &str, held_key: &str) -> LibResult {
        self.changing("", false, || {
            let done = self.editing(|doc| {
                let gone = || {
                    "The autosaved configuration with its earlier contents is no longer in the Device Library."
                        .to_owned()
                };
                let (Some((d, _)), Some((held_d, h))) =
                    (find_setup(doc, key), find_setup(doc, held_key))
                else {
                    return Err(gone());
                };
                let rec = &mut devices_mut(doc)[d];
                let active = active_of(rec).is_some_and(|a| a.setup == held_key);
                let mine = |held: &Value| {
                    !truthy(held.get("own"))
                        && held.get("replaced").is_some_and(|r| st(r, "key") == key)
                };
                if d != held_d || active || !mine(&setups_of(rec)[h]) {
                    return Err(gone());
                }
                let held = setups_mut(rec).remove(h);
                let Some(setup) = setups_mut(rec).iter_mut().find(|s| st(s, "key") == key) else {
                    return Err(gone());
                };
                let edits = st(setup, "file");
                if let Some(o) = setup.as_object_mut() {
                    copy_fields(o, &held, &CONTENTS);
                    copy_fields(o, &held["replaced"], &WHOSE);
                }
                self.history_line(setup, "Put back by Undo");
                Ok(edits)
            });
            match done {
                Ok(edits) => {
                    self.remove_files(&[edits]);
                    LibResult::good()
                }
                Err(e) => LibResult::bad(e),
            }
        })
    }

    /// `add_history`: a line in a configuration's own log (no History entry).
    pub fn add_history(&self, setup_key: &str, text: &str) -> LibResult {
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            if let Some((d, s)) = find_setup(doc, setup_key) {
                self.history_line(&mut setups_mut(&mut devices_mut(doc)[d])[s], text);
            }
            Ok(())
        });
        r.map_or_else(LibResult::bad, |()| LibResult::good())
    }

    pub(super) fn history_line(&self, setup: &mut Value, text: &str) {
        let entry = json!({"at": self.iso(), "text": text});
        if let Some(o) = setup.as_object_mut() {
            match o.get_mut("history") {
                Some(Value::Array(a)) => a.push(entry),
                _ => {
                    o.insert("history".into(), json!([entry]));
                }
            }
        }
    }

    /// `editing` for a caller that already holds the lock.
    pub(super) fn editing_unlocked<T>(
        &self,
        f: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut doc = self.load().map_err(|e| fail_text(&e))?;
        let out = f(&mut doc)?;
        self.save(&doc).map_err(|e| not_saved(&e))?;
        Ok(out)
    }

    // ---- when sticks were seen (S8) and the last change (S41) ----

    /// `note_seen`: the sticks plugged in now (and just unplugged) were seen
    /// now, kept by device id; no device is added to the list.
    pub fn note_seen(&self, guids: &[String]) {
        let mut keys: Vec<String> = guids
            .iter()
            .map(|g| stored_guid_key(g))
            .filter(|g| !g.is_empty())
            .collect();
        keys.sort();
        keys.dedup();
        if keys.is_empty() {
            return;
        }
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            let mut seen = match doc.get("seen") {
                Some(Value::Object(o)) => o.clone(),
                _ => Map::new(),
            };
            let now = self.iso();
            for k in &keys {
                seen.insert(k.clone(), json!(now));
            }
            doc.insert("seen".into(), Value::Object(seen));
            Ok(())
        });
        if let Err(e) = r {
            log::warn!("Device Library: when sticks were seen not kept ({e})");
        }
    }

    /// When each stick of `guids` was last seen (S8), one answer per guid in their order, as the
    /// Library keeps it: the newer of its time in the seen list and its record's,
    /// "YYYY-MM-DDTHH:MM:SS" in local time; none when the Library never saw it. The file is read
    /// once for all of them, and not at all for none (the Trace tab's last-seen times, 01 S146
    /// (3)).
    pub fn seen_at(&self, guids: &[String]) -> Vec<Option<String>> {
        if guids.is_empty() {
            return Vec::new();
        }
        let doc = {
            let _guard = lock(&self.lock);
            self.read()
        };
        guids.iter().map(|guid| seen_in(&doc, guid)).collect()
    }

    /// `set_last_change`: what Undo puts back.
    #[cfg(test)]
    pub fn set_last_change(
        &self,
        op: &str,
        autosave_keys: &[String],
        label: &str,
        detail: Option<Value>,
        undone: bool,
    ) -> LibResult {
        self.set_last_change_open(op, autosave_keys, label, detail, undone, None)
    }

    /// [`set_last_change`](Self::set_last_change) with `open`: the open profile as the change
    /// left it (its path, what its file held, which loaded profile it is; 10 S41).
    pub fn set_last_change_open(
        &self,
        op: &str,
        autosave_keys: &[String],
        label: &str,
        detail: Option<Value>,
        undone: bool,
        open: Option<Value>,
    ) -> LibResult {
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            let mut last = Map::new();
            last.insert("op".into(), json!(op));
            last.insert("autosaves".into(), json!(autosave_keys));
            last.insert("label".into(), json!(label));
            last.insert("at".into(), json!(self.iso()));
            last.insert("undone".into(), json!(undone));
            if let Some(d) = detail.filter(|d| truthy(Some(d))) {
                last.insert("detail".into(), d);
            }
            if let Some(open) = open.clone() {
                last.insert("open".into(), open);
            }
            doc.insert("lastChange".into(), Value::Object(last));
            Ok(())
        });
        r.map_or_else(LibResult::bad, |()| LibResult::good())
    }

    /// The open profile was saved under another path (Save Profile As, also a first save:
    /// `from` is "" then). Undo and Redo of a change made before this follow the profile to
    /// its new path (10 S41). Kept in `library.json` next to `lastChange`; the newest
    /// [`MAX_PROFILE_RENAMES`] stay, older ones are dropped as a new one is written
    /// (a change that old can't be undone by then: the autosaves it needs are gone too).
    /// The active configurations whose bindings are in that profile follow it (S82); for a
    /// first save only those marked with its `model` (`ProfilePort::open_model`), not another
    /// never-saved profile's. Nothing is written when the path stayed the same, and no History
    /// entry is made.
    pub fn note_profile_renamed(&self, from: &str, to: &str, model: &str) -> LibResult {
        if from == to {
            return LibResult::good();
        }
        let _quiet = self.fs.action("", true);
        let r = self.editing(|doc| {
            let mut list: Vec<Value> = match doc.get("profileRenames") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            let mut record = json!({"from": from, "to": to, "at": self.iso()});
            if from.is_empty() && !model.is_empty() {
                record["model"] = json!(model);
            }
            list.push(record);
            if list.len() > MAX_PROFILE_RENAMES {
                let over = list.len() - MAX_PROFILE_RENAMES;
                list.drain(..over);
            }
            doc.insert("profileRenames".into(), Value::Array(list));
            for rec in devices_mut(doc) {
                let follows = active_of(rec).is_some_and(|a| {
                    let held = if a.profile == "." { "" } else { &a.profile };
                    let same = !held.is_empty() || a.model == model;
                    !a.bindings.is_empty() && same && held.to_lowercase() == from.to_lowercase()
                });
                if let (true, Some(Value::Object(active))) = (follows, rec.get_mut("active")) {
                    active.insert("profile".into(), json!(to));
                    active.remove("model");
                }
            }
            Ok(())
        });
        r.map_or_else(LibResult::bad, |()| LibResult::good())
    }

    /// The profile renames made at or after `since` (a change's "at"), oldest first. An empty
    /// `since` is every record.
    pub fn profile_renames_since(&self, since: &str) -> Vec<ProfileRename> {
        let doc = self.read();
        let Some(Value::Array(list)) = doc.get("profileRenames") else {
            return Vec::new();
        };
        list.iter()
            .filter(|r| st(r, "at").as_str() >= since)
            .map(|r| ProfileRename {
                from: st(r, "from"),
                to: st(r, "to"),
                model: st(r, "model"),
            })
            .collect()
    }

    /// `last_change`.
    pub fn last_change(&self) -> Option<Map<String, Value>> {
        self.read()
            .get("lastChange")
            .and_then(Value::as_object)
            .cloned()
    }

    // ---- keeping configurations (S12, S16-S20) ----

    /// A new file in the device's Library folder, relative.
    pub(super) fn unique_pack(&self, device_name: &str, setup_name: &str) -> String {
        let base = file_name(device_name);
        let setup_name = if setup_name.is_empty() {
            "Configuration"
        } else {
            setup_name
        };
        let stem = format!("{} {}", file_name(setup_name), self.stamp());
        let mut dest = format!("{base}/{stem}{GMAP_EXT}");
        let mut n = 2;
        while self.fs.exists(&dest) {
            dest = format!("{base}/{stem} {n}{GMAP_EXT}");
            n += 1;
        }
        dest
    }

    /// `_bg("write device file", _write_pack, dest, data, entry)`: writes the pack and reads
    /// it back (and `entry`'s bytes, when given); "" or why it failed. Inside
    /// the Device Library's changes the file work runs on a program thread while the window
    /// keeps repainting (10 section 6), so callers never hold the Library's lock here: a
    /// repaint or timer that reads the list on this thread would wait for it (LIB-BG-PACKS).
    pub(super) fn write_pack(
        &self,
        rel: &str,
        data: Vec<u8>,
        entry: Option<(String, Vec<u8>)>,
    ) -> String {
        let leaf = rel.rsplit('/').next().unwrap_or(rel).to_owned();
        let fs = self.fs.for_step(rel);
        let owned = rel.to_owned();
        background("write device file", move || {
            write_and_read_back(&*fs, &owned, &data, entry.as_ref())
        })
        .unwrap_or_else(|why| format!("{leaf} couldn't be written ({why})."))
    }

    pub(super) fn remove_files(&self, rels: &[String]) {
        for rel in rels {
            let _ = self.fs.remove_file(rel);
        }
    }
}

/// When the Library document `doc` last saw `guid`: the newer of its time in the seen list and
/// its record's ([`Library::seen_at`]).
fn seen_in(doc: &Map<String, Value>, guid: &str) -> Option<String> {
    let key = stored_guid_key(guid);
    if key.is_empty() {
        return None;
    }
    let noted = doc
        .get("seen")
        .and_then(|seen| seen.get(&key))
        .and_then(Value::as_str);
    let recorded = doc
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|rec| {
            rec.get("guid")
                .and_then(Value::as_str)
                .is_some_and(|g| stored_guid_key(g) == key)
        })
        .filter_map(|rec| rec.get("seen").and_then(Value::as_str));
    noted
        .into_iter()
        .chain(recorded)
        .filter(|time| !time.is_empty())
        .max()
        .map(str::to_owned)
}
