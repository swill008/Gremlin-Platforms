// SPDX-License-Identifier: GPL-3.0-only

//! Reading and importing a device pack.

use super::*;

impl Library {
    /// A device file read on a program thread inside the Device Library's changes (10 section
    /// 6), or why it can't be read.
    pub(super) fn read_device_file(file_name: &str, data: &[u8]) -> Result<DevicePack, String> {
        // Not a zip at all: `zipfile.BadZipFile`'s own words, as the pack reader shows them.
        if !data.starts_with(b"PK") {
            // Gripe 92: plain words in the window, the exact cause in the log.
            log::warn!(target: "system", "{file_name} could not be read (File is not a zip file).");
            return Err(
                "This file can't be read. Check that it's the right file and try again.".to_owned(),
            );
        }
        let owned = data.to_vec();
        let read = background("read device file", move || {
            crate::device_zip::read_back(&owned)
        })
        .unwrap_or_else(Err);
        read.map_err(|why| {
            // A newer file or a too big one answers with its own text.
            if why.starts_with("This file was made by a newer")
                || why.starts_with("This file is too big to read")
            {
                return why;
            }
            log::warn!(target: "system", "{file_name} could not be read: {why}");
            plain_read_reason(FileKind::DeviceFile, &why)
        })
    }

    /// The device a file was made from: the name it was shown by, else its own, else `stem`;
    /// and its id as the list stores it, "" when the file has none.
    pub(super) fn made_from(pack: &DevicePack, stem: &str) -> (String, String) {
        let module = pack.module.as_ref();
        let name = [
            pack.gmap.get("device"),
            pack.gmap.get("deviceName"),
            module.and_then(|m| m.get("device")),
        ]
        .into_iter()
        .filter_map(|v| v.and_then(Value::as_str).map(clean))
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| stem.to_owned());
        let id = st(&pack.gmap, "id");
        let guid = if id.starts_with("name:") {
            String::new()
        } else {
            stored_guid_key(&id)
        };
        (name, guid)
    }

    /// What the import page shows of a device file (S76). Nothing is kept.
    pub fn look_at_pack(
        &self,
        file_name: &str,
        stem: &str,
        data: &[u8],
    ) -> Result<PackLook, String> {
        let pack = Self::read_device_file(file_name, data)?;
        let said = LabelTexts::of(&pack.gmap);
        let contents = crate::device_zip::contents(&pack);
        let (device, guid) = Self::made_from(&pack, stem);
        // The user's stick of that id; else the only one of that model (the device's own name,
        // not the one its maker gave it).
        let own = st(&pack.gmap, "deviceName");
        let model = collapsed(if own.trim().is_empty() { &device } else { &own });
        let mut mine = self.devices();
        mine.retain(|r| !r.module.is_empty() && !r.built_in);
        let by_id = mine
            .iter()
            .find(|r| !guid.is_empty() && stored_guid_key(&r.guid) == guid);
        let mut named = mine.iter().filter(|r| collapsed(&r.own_name) == model);
        let suggested = match (by_id, named.next(), named.next()) {
            (Some(row), _, _) | (None, Some(row), None) => row.key.clone(),
            _ => String::new(),
        };
        Ok(PackLook {
            name: said.name,
            made_by: said.made_by,
            description: said.description,
            made: said.made,
            device,
            guid,
            holds: contents.holds,
            modes: contents.modes,
            actions: contents.actions,
            suggested,
        })
    }

    /// `import_pack` (S35, S39, S76), after the file was read: the pack `data` (named
    /// `file_name`, `stem` without its extension) becomes a configuration with the name, Made
    /// by and description of `texts`, under the stick chosen; with none chosen, under the
    /// device the file has the id of, else a Not connected device of its own. It is only
    /// stored: nothing becomes active. `setups[0]` is the new one, `device` its device's key.
    pub fn import_pack(
        &self,
        file_name: &str,
        stem: &str,
        data: &[u8],
        texts: &ImportTexts,
    ) -> LibResult {
        let pack = match Self::read_device_file(file_name, data) {
            Ok(pack) => pack,
            Err(why) => return LibResult::bad(why),
        };
        let (made_from, guid) = Self::made_from(&pack, stem);
        let name = limited_name(&texts.name);
        let author = clean(&texts.made_by);
        let made = LabelTexts::of(&pack.gmap).made;
        let contents = crate::device_zip::contents(&pack);
        let title = format!("Imported {file_name} into the Device Library");
        let _action = self.fs.action(&title, false);
        let target = |doc: &mut Map<String, Value>| -> usize {
            if let Some((name, guid)) = &texts.onto {
                return self.record(doc, &self.own_name(name, guid), guid);
            }
            // Never by the name: a stick of the user's own can have the same one (S70).
            let row = self
                .view(doc)
                .into_iter()
                .find(|each| !guid.is_empty() && stored_guid_key(&each.guid) == guid);
            match &row {
                Some(row) => self.record(doc, &row.name, &row.guid),
                None => self.pack_record(doc, &made_from, &guid),
            }
        };
        // Under the lock only to find the device's folder; the pack is written without it
        // (LIB-BG-PACKS): the file work runs on a program thread while this thread keeps the
        // window going, and anything that reads the list meanwhile takes the lock.
        let device_name = {
            let _guard = lock(&self.lock);
            let mut doc = match self.load() {
                Ok(d) => d,
                Err(e) => return LibResult::bad(fail_text(&e)),
            };
            let at = target(&mut doc);
            st_or(Some(&devices_of(&doc)[at]), "name", &made_from)
        };
        let dest = self.unique_pack(&device_name, &name);
        let failed = self.write_pack(&dest, data.to_vec(), None);
        if !failed.is_empty() {
            return LibResult::bad(failed);
        }
        // The list as it is now (changes run one at a time, so the same device) gets it.
        let _guard = lock(&self.lock);
        let mut doc = match self.load() {
            Ok(d) => d,
            Err(e) => {
                self.remove_files(std::slice::from_ref(&dest));
                return LibResult::bad(fail_text(&e));
            }
        };
        let at = target(&mut doc);
        let created = self.iso();
        let reason = if author.is_empty() {
            "From a device file".to_owned()
        } else {
            format!("From {author}'s device file")
        };
        let profiles = if contents.modes.is_empty() {
            json!([])
        } else {
            json!([{"name": "", "path": "", "modes": contents.modes, "actions": contents.actions}])
        };
        let setup = json!({
            // LOCK-OK: new_key only makes a random key; takes no lock of its own
            "key": (self.new_key)("set"),
            "name": name,
            "description": texts.description.trim(),
            "madeBy": author,
            "made": made,
            "created": created,
            "origin": "pack",
            "own": false,
            "reason": reason,
            "holds": contents.holds,
            "profiles": profiles,
            "vjoys": contents.vjoys,
            "file": dest,
            "history": [{"at": created, "text": format!("Imported from {file_name}")}],
        });
        setups_mut(&mut devices_mut(&mut doc)[at]).push(setup.clone());
        if let Err(e) = self.save(&doc) {
            self.remove_files(std::slice::from_ref(&dest));
            return LibResult::bad(not_saved(&e));
        }
        let device_key = st(&devices_of(&doc)[at], "key");
        LibResult {
            titles: vec![title],
            device: device_key.clone(),
            setups: vec![setup_out(&self.fs, &device_key, &setup)],
            ..LibResult::good()
        }
    }
}
