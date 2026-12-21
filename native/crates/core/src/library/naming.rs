// SPDX-License-Identifier: GPL-3.0-only

//! Records, names and descriptions (S7, S13).

use super::*;

impl Library {
    /// `_record`: the list's record for a device, made when there is none.
    /// Returns its index in `devices`.
    pub(super) fn record(&self, doc: &mut Map<String, Value>, name: &str, guid: &str) -> usize {
        let at = match_record(devices_of(doc), name, guid);
        let at = at.unwrap_or_else(|| {
            let mut key = library_device_key(name, guid);
            if devices_of(doc).iter().any(|r| st(r, "key") == key) {
                key = (self.new_key)("dev");
            }
            let rec = json!({
                "key": key,
                "name": clean(name),
                "ownName": clean(name),
                "description": "",
                "guid": stored_guid_key(guid),
                "kind": "setup",
                "seen": "",
                "setups": [],
            });
            let list = devices_mut(doc);
            list.push(rec);
            list.len() - 1
        });
        if !guid.is_empty() {
            let rec = &mut devices_mut(doc)[at];
            if !truthy(rec.get("guid")) {
                if let Some(o) = rec.as_object_mut() {
                    o.insert("guid".into(), json!(stored_guid_key(guid)));
                }
            }
        }
        at
    }

    /// `_pack_record`: a Not connected device for a pack whose device isn't in
    /// the Library (S35), a record of its own, known by the id in the file: the sticks of
    /// two people stay apart (S70). `guid` "": the file has none, and the name decides.
    pub(super) fn pack_record(
        &self,
        doc: &mut Map<String, Value>,
        name: &str,
        guid: &str,
    ) -> usize {
        let existing = devices_of(doc).iter().position(|r| {
            guid.is_empty()
                && st(r, "kind") == "pack"
                && !truthy(r.get("guid"))
                && collapsed(&st(r, "name")) == collapsed(name)
        });
        if let Some(i) = existing {
            return i;
        }
        let mut taken: HashSet<String> = devices_of(doc).iter().map(|r| st(r, "key")).collect();
        taken.extend(self.view(doc).into_iter().map(|r| r.key));
        let key = library_device_key(name, guid);
        let key = if taken.contains(&key) {
            (self.new_key)("dev")
        } else {
            key
        };
        let rec = json!({
            "key": key,
            "name": clean(name),
            "ownName": clean(name),
            "description": "",
            "guid": stored_guid_key(guid),
            "kind": "pack",
            "seen": "",
            "setups": [],
        });
        let list = devices_mut(doc);
        list.push(rec);
        list.len() - 1
    }

    // ---- names ----

    /// `own_name`: the device's own name, which finds its module file.
    pub fn own_name(&self, name: &str, guid: &str) -> String {
        let name = clean(name);
        let want = stored_guid_key(guid);
        if want.is_empty() {
            return name;
        }
        for m in self.env.set_up() {
            if !m.name.is_empty() && stored_guid_key(&m.guid) == want {
                return clean(&m.name);
            }
        }
        for (own, plugged) in self.env.connected() {
            if !own.is_empty() && stored_guid_key(&plugged) == want {
                return own;
            }
        }
        for rec in devices_of(&self.read()) {
            if rec.is_object() && stored_guid_key(&st(rec, "guid")) == want {
                let own = clean(&st_or(
                    Some(rec),
                    "ownName",
                    &st_or(Some(rec), "name", &name),
                ));
                return if own.is_empty() { name } else { own };
            }
        }
        name
    }

    /// `shown`: the name the user reads for a device in autosave names, Undo
    /// labels and messages (S7, S17, S41); a twin with its short id.
    pub fn shown(&self, name: &str, guid: &str) -> String {
        let want = stored_guid_key(guid);
        let label = clean(name);
        if want.is_empty() {
            return label;
        }
        let rows = self.view(&self.read());
        let label = match rows.iter().find(|r| stored_guid_key(&r.guid) == want) {
            Some(r) if !r.name.is_empty() => clean(&r.name),
            _ => {
                let own = self.own_name(name, guid);
                let base = if own.is_empty() { label.clone() } else { own };
                let alias = self.env.alias(guid, &base);
                if alias.is_empty() {
                    label
                } else {
                    alias
                }
            }
        };
        let others: HashSet<String> = rows
            .iter()
            .filter(|r| collapsed(&r.name) == collapsed(&label))
            .map(|r| stored_guid_key(&r.guid))
            .filter(|g| *g != want && !g.is_empty())
            .collect();
        if !others.is_empty() && !short_id(guid).is_empty() {
            format!("{label} [{}]", short_id(guid))
        } else {
            label
        }
    }

    /// `rename` (S7, S13): a device or a configuration. Renaming an autosave makes it
    /// the user's own. A configuration can go without a name (S73), a device can't.
    pub fn rename(&self, key: &str, name: &str) -> LibResult {
        self.rename_or_reset(key, Some(clean(name)))
    }

    /// `reset_name` (10 S68): takes the user's name off a device; it goes back to its own
    /// name through the same path as a rename (folder first, the same refusal, the same
    /// History entry and Undo).
    pub fn reset_name(&self, key: &str) -> LibResult {
        self.rename_or_reset(key, None)
    }

    /// The one path of `rename` and `reset_name`: `name` None is a reset.
    pub(super) fn rename_or_reset(&self, key: &str, name: Option<String>) -> LibResult {
        let reset = name.is_none();
        let mut name = name.unwrap_or_default();
        // `with _LOCK:` (the Home card's name first), then `with _editing():` the change.
        let _gate = self.fs.gate();
        let _guard = lock(&self.lock);
        let before = match self.load() {
            Ok(d) => d,
            Err(e) => return LibResult::bad(fail_text(&e)),
        };
        // The name the device has now, read before the alias changes it: History's
        // title and the record are found by it.
        let mut old_name = String::new();
        let mut renamed = None;
        if find_setup(&before, key).is_none() {
            if !reset && name.is_empty() {
                return LibResult::bad("Type a name.");
            }
            let rows = self.view(&before);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Self::gone();
            };
            old_name = row.name.clone();
            if !row.guid.is_empty() {
                let alias_before = self.env.alias(&row.guid, "");
                if reset && alias_before.is_empty() {
                    return LibResult::bad(
                        "This device hasn't been renamed, so there's nothing to reset.",
                    );
                }
                // An unplugged device has only its folder to say its name, and the rename gave
                // the folder the user's: it takes the device's own name first (S68).
                let want = stored_guid_key(&row.guid);
                let plugged = self
                    .env
                    .connected()
                    .iter()
                    .any(|(_, guid)| stored_guid_key(guid) == want);
                if reset && !plugged && !row.own_name.is_empty() {
                    let refused = self.env.set_alias(&row.guid, &row.own_name);
                    if !refused.is_empty() {
                        return LibResult::bad(refused);
                    }
                }
                let refused = self.env.set_alias(&row.guid, &name);
                if !refused.is_empty() {
                    return LibResult::bad(refused);
                }
                if reset {
                    // The name it went back to: its module's, else the plugged-in
                    // one, else the record's (the one naming rule, 02 S151).
                    name = self.own_name(&old_name, &row.guid);
                }
                renamed = Some(NameChange {
                    guid: row.guid.clone(),
                    alias_before,
                    name_before: old_name.clone(),
                    alias_after: if reset { String::new() } else { name.clone() },
                    name_after: name.clone(),
                });
            } else if reset {
                return LibResult::bad(
                    "This device hasn't been renamed, so there's nothing to reset.",
                );
            }
        } else if reset {
            return LibResult::bad("Only a device can have its name reset.");
        } else {
            name = limited_name(&name);
        }
        self.changing("", false, || {
            // S67a: the entry holds the name before and after, so Undo puts it back.
            if let Some(change) = renamed {
                self.fs.note_name(change);
            }
            self.rename_unlocked(key, &old_name, &name, reset)
        })
    }

    /// S67a: a rename's name put back (or given again) by History's Restore of its entry:
    /// the user's name as it was on that side, through the one rename owner (`set_alias`:
    /// the folder and its `device.json` first, refused while a file in it is open). With
    /// no user's name on that side the device takes that side's name first (its folder and
    /// `device.json` follow) and the user's name is then removed. Only while the name is
    /// still as the entry's other side left it: a later rename stays. "" when done.
    pub(super) fn put_name_back(
        &self,
        side: &Map<String, Value>,
        other: &Map<String, Value>,
    ) -> String {
        let Some(want) = side.get("name").filter(|v| v.is_object()) else {
            return String::new();
        };
        let guid = st(want, "guid");
        if guid.is_empty() {
            return String::new();
        }
        let alias = clean(&st(want, "alias"));
        let name = clean(&st(want, "name"));
        let was = other.get("name").filter(|v| v.is_object());
        let left = was.map(|o| clean(&st(o, "alias"))).unwrap_or_default();
        let now = clean(&self.env.alias(&guid, ""));
        if now != left || now == alias {
            return String::new();
        }
        let first = if alias.is_empty() { &name } else { &alias };
        if !first.is_empty() {
            let refused = self.env.set_alias(&guid, first);
            if !refused.is_empty() {
                return refused;
            }
        }
        if alias.is_empty() {
            let refused = self.env.set_alias(&guid, "");
            if !refused.is_empty() {
                return refused;
            }
        }
        let shown_now = was.map(|o| clean(&st(o, "name"))).unwrap_or_default();
        self.fs.note_name(NameChange {
            guid,
            alias_before: now,
            name_before: shown_now,
            alias_after: alias,
            name_after: name,
        });
        String::new()
    }

    /// `rename`'s change of the list, the lock held.
    pub(super) fn rename_unlocked(
        &self,
        key: &str,
        old_name: &str,
        name: &str,
        reset: bool,
    ) -> LibResult {
        let mut titles = Vec::new();
        let done = self.editing_unlocked(|doc| {
            if let Some((d, s)) = find_setup(doc, key) {
                let setup = &mut setups_mut(&mut devices_mut(doc)[d])[s];
                let old = title_of(setup);
                let (title, line) = if name.is_empty() {
                    (
                        format!("Removed the name of configuration {old}"),
                        "Name removed".to_owned(),
                    )
                } else {
                    (
                        format!("Renamed configuration {old} to {name}"),
                        format!("Renamed to {name}"),
                    )
                };
                titles.push(title);
                if let Some(o) = setup.as_object_mut() {
                    o.insert("name".into(), json!(name));
                    o.insert("own".into(), json!(true));
                }
                self.history_line(setup, &line);
                return Ok(());
            }
            let rows = self.view(doc);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Err(GONE.to_owned());
            };
            titles.push(if reset {
                format!("Reset the name of {old_name} to {name} in the Device Library")
            } else {
                format!("Renamed {old_name} to {name} in the Device Library")
            });
            let at = self.record(doc, old_name, &row.guid);
            if let Some(o) = devices_mut(doc)[at].as_object_mut() {
                o.insert("name".into(), json!(name));
            }
            Ok(())
        });
        match done {
            Ok(()) => LibResult {
                titles,
                ..LibResult::good()
            },
            Err(e) => LibResult::bad(e),
        }
    }

    /// `describe`: a description for a device or a configuration.
    pub fn describe(&self, key: &str, text: &str) -> LibResult {
        self.changing("", false, || self.describe_now(key, text))
    }

    pub(super) fn describe_now(&self, key: &str, text: &str) -> LibResult {
        let text = text.trim().to_owned();
        let mut titles = Vec::new();
        let done = self.editing(|doc| {
            if let Some((d, s)) = find_setup(doc, key) {
                let setup = &mut setups_mut(&mut devices_mut(doc)[d])[s];
                titles.push(format!(
                    "Edited the description of configuration {}",
                    title_of(setup)
                ));
                if let Some(o) = setup.as_object_mut() {
                    o.insert("description".into(), json!(text));
                    o.insert("own".into(), json!(true));
                }
                self.history_line(setup, "Description edited");
                return Ok(());
            }
            let rows = self.view(doc);
            let Some(row) = rows.iter().find(|r| r.key == key) else {
                return Err(GONE.to_owned());
            };
            titles.push(format!("Edited the description of {}", row.name));
            let at = self.record(doc, &row.name, &row.guid);
            if let Some(o) = devices_mut(doc)[at].as_object_mut() {
                o.insert("description".into(), json!(text));
            }
            Ok(())
        });
        match done {
            Ok(()) => LibResult {
                titles,
                ..LibResult::good()
            },
            Err(e) => LibResult::bad(e),
        }
    }

    /// An autosaved configuration becomes the user's own under the name and description
    /// typed (S75), so the autosave limit never removes it.
    pub fn keep(&self, key: &str, name: &str, description: &str) -> LibResult {
        self.changing("", false, || self.keep_now(key, name, description))
    }

    pub(super) fn keep_now(&self, key: &str, name: &str, description: &str) -> LibResult {
        let name = limited_name(name);
        let mut titles = Vec::new();
        let done = self.editing(|doc| {
            let Some((d, s)) = find_setup(doc, key) else {
                return Err(GONE.to_owned());
            };
            let setup = &mut setups_mut(&mut devices_mut(doc)[d])[s];
            if st(setup, "origin") != "autosave" {
                return Err("Only an autosaved configuration can be kept for good.".to_owned());
            }
            titles.push(format!(
                "Kept autosaved configuration {} as your own",
                title_of(setup)
            ));
            if let Some(o) = setup.as_object_mut() {
                o.insert("name".into(), json!(name));
                o.insert("description".into(), json!(description.trim()));
                o.insert("own".into(), json!(true));
            }
            self.history_line(setup, "Kept as your own");
            Ok(())
        });
        match done {
            Ok(()) => LibResult {
                titles,
                ..LibResult::good()
            },
            Err(e) => LibResult::bad(e),
        }
    }
}
