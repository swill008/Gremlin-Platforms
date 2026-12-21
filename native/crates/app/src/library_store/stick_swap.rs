// SPDX-License-Identifier: GPL-3.0-only

//! `StickPort` (Copy) and `SwapStore` (Swap) for the Library store.

use super::*;

// ---- StickPort ---------------------------------------------------------------------

impl StickPort for LibraryStore {
    /// `library_copy._connected`: plugged in, or a copyable stick with a module here (03 S150;
    /// the owner answers Some for exactly those). A stick only seen in a pack is refused.
    fn copy_target_ok(&self, guid: &str) -> bool {
        let key = guid_key(guid);
        !key.is_empty()
            && can_copy(&self.ctx(), guid, "")
            && (self
                .outside
                .live()
                .iter()
                .any(|d| guid_key(&d.live.guid) == key)
                || self.outside.known_controls(guid, "").is_some())
    }

    /// `library_copy._copyable`.
    fn copyable(&self, guid: &str) -> bool {
        guid_key(guid).is_empty() || can_copy(&self.ctx(), guid, "")
    }

    /// `device_library.is_built_in_guid`.
    fn is_built_in_guid(&self, guid: &str) -> bool {
        let want = guid_key(guid);
        !want.is_empty() && is_input_kind(kind_of(&self.ctx(), &want, ""))
    }

    fn device_name(&self, guid: &str, held: &str) -> String {
        self.outside.device_name(guid, held)
    }

    fn match_known_device(&self, name: &str, guid: &str) -> Option<String> {
        self.match_known(name, guid).map(|r| r.name)
    }

    /// `library_copy._special`.
    fn is_special(&self, uid: &str) -> bool {
        let key = guid_key(uid);
        is_input_kind(kind_of(&self.ctx(), uid, ""))
            || key == guid_key(UUID_INVALID)
            || key == guid_key(UUID_VIRTUAL)
    }

    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        self.outside.vjoy_allows(vjoy, kind, number)
    }

    fn script_text(&self, path: &str) -> Option<String> {
        let bytes = fs::read(path).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn module_file_exists(&self, own: &str, guid: &str) -> bool {
        self.file_for(own, guid).is_file()
    }

    fn delete_module_file(&self, own: &str, guid: &str) -> io::Result<()> {
        self.host
            .store()
            .delete_path(&self.file_for(own, guid), LIBRARY_WHO)
    }

    fn write_module_file(&self, own: &str, guid: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.ensure(own, guid)?.join(MODULE_FILE);
        self.replace_file(&path, bytes, LIBRARY_WHO, true)
    }

    fn picture_bytes(&self, own: &str, guid: &str, rel: &str) -> Option<Vec<u8>> {
        let found = pictures::find_picture(&self.dir_for(own, guid), rel)?;
        fs::read(found).ok()
    }

    fn put_picture(&self, own: &str, guid: &str, rel: &str, data: &[u8]) -> io::Result<()> {
        let dest = self.ensure(own, guid)?.join(rel);
        LibraryStore::put_picture_at(self, &dest, data)
    }
}

// ---- SwapStore ---------------------------------------------------------------------

impl SwapStore for LibraryStore {
    fn controls(&self, guid: &str) -> Option<Controls> {
        self.input_ids(guid)
    }

    /// `device_class.can("swap", uid)`.
    fn can_swap(&self, uid: &str) -> bool {
        can_copy(&self.ctx(), uid, "")
    }

    /// `library_swap._refused_word`.
    fn refused_word(&self, uid: &str) -> String {
        let kind = kind_of(&self.ctx(), uid, "");
        if kind == "xbox" {
            return "the Xbox controller".to_owned();
        }
        let name = match kind {
            "keyboard" => "Keyboard",
            "osc" => "OSC",
            "logical_device" => "Logical Device",
            "vjoy" => "vJoy",
            _ => "",
        };
        let upper =
            name.chars().any(char::is_alphabetic) && name.chars().all(|c| !c.is_lowercase());
        if kind == "vjoy" || upper {
            name.to_owned()
        } else {
            format!("the {name}")
        }
    }

    fn module_path(&self, name: &str, guid: &str) -> String {
        module_file_io::py_path_text(&self.file_for(name, guid))
    }

    fn read_module(&self, name: &str, guid: &str) -> Option<Vec<u8>> {
        let path = self.file_for(name, guid);
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    fn damage_of(&self, name: &str, guid: &str) -> String {
        module_file_io::damage_reason(&self.file_for(name, guid))
    }

    fn write_module(&self, name: &str, guid: &str, doc: &Map<String, Value>) -> io::Result<()> {
        self.write_json(&self.file_for(name, guid), doc, LIBRARY_WHO)
    }

    fn restore_module(&self, name: &str, guid: &str, data: Option<&[u8]>) -> io::Result<()> {
        let path = self.file_for(name, guid);
        match data {
            None => {
                if path.is_file() {
                    self.host.store().delete_path(&path, LIBRARY_WHO)?;
                }
                Ok(())
            }
            Some(bytes) => self.replace_file(&path, bytes, LIBRARY_WHO, true),
        }
    }

    fn pictures(&self, name: &str, guid: &str) -> Vec<String> {
        let dir = self.dir_for(name, guid).join(PICTURES);
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .map(|e| format!("{PICTURES}/{}", e.file_name().to_string_lossy()))
            .collect();
        out.sort();
        out
    }

    fn picture_exists(&self, name: &str, guid: &str, rel: &str) -> bool {
        pictures::picture_path(&self.dir_for(name, guid), rel).is_file()
    }

    /// `store.copy_pictures(from_dir, refs, to_dir)`.
    fn copy_pictures(
        &self,
        from: (&str, &str),
        refs: &[String],
        to: (&str, &str),
    ) -> io::Result<std::collections::BTreeMap<String, String>> {
        let src = self.dir_for(from.0, from.1);
        let dest = self.dir_for(to.0, to.1).join(PICTURES);
        let (moved, writes) = pictures::plan_copy(&src, refs, &dest);
        for (name, data) in writes {
            LibraryStore::put_picture_at(self, &dest.join(name), &data)?;
        }
        Ok(moved)
    }

    fn remove_picture(&self, name: &str, guid: &str, rel: &str) -> io::Result<()> {
        let dir = self.dir_for(name, guid);
        self.remove_picture_file(&dir.join(rel))
    }

    fn device_references(
        &self,
        profile: &gremlin_core::profile_model::ProfileModel,
    ) -> Vec<DeviceRef> {
        gremlin_core::health::device_references(profile)
    }
}
