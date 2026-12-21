// SPDX-License-Identifier: GPL-3.0-only

//! `WireEnv` and `GmapEnv` for the Library store: the `.gmap` build.

use super::*;

// ---- GmapEnv -----------------------------------------------------------------------

impl WireEnv for LibraryStore {
    fn vjoy_module_name(&self, vjoy: i64) -> String {
        self.outside.wire().vjoy_module_name(vjoy)
    }
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        self.outside.vjoy_allows(vjoy, kind, number)
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.outside.wire().logical_uid_of(kind, number)
    }
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        self.outside.wire().osc_resolve(uid, kind, number)
    }
    fn osc_rows(&self) -> Vec<Value> {
        self.outside.wire().osc_rows()
    }
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.outside.wire().logical_identifier_of_uid(uid)
    }
    fn osc_target_name(&self, id: &str) -> Option<String> {
        self.outside.wire().osc_target_name(id)
    }
    fn osc_target(&self, id: &str) -> Option<OscTargetInfo> {
        self.outside.wire().osc_target(id)
    }
    fn vjoy_guid(&self, vjoy: i64) -> String {
        self.outside
            .live()
            .iter()
            .find(|dev| dev.live.is_virtual && dev.live.vjoy_id == vjoy)
            .map(|dev| guid_text(&dev.live.guid))
            .unwrap_or_default()
    }
    fn key_layout(&self) -> Option<&dyn gremlin_core::keys::KeyLayout> {
        self.outside.wire().key_layout()
    }
}

impl GmapEnv for LibraryStore {
    fn shown_name_of(&self, name: &str, guid: &str) -> String {
        self.ctx().shown_name_of(name, guid)
    }

    fn id_key(&self, name: &str, guid: &str) -> String {
        self.ctx().id_key(name, guid)
    }

    /// `store.direction_for`.
    fn direction_for(&self, name: &str, guid: &str) -> String {
        if is_output_name(name) {
            return "dest".to_owned();
        }
        let doc = self.read(&self.file_for(name, guid));
        let raw = match doc.get("direction") {
            Some(v) if device_zip::truthy(Some(v)) => device_text(v),
            _ => String::new(),
        };
        if raw.trim().to_lowercase() == "dest" {
            "dest".to_owned()
        } else {
            "source".to_owned()
        }
    }

    fn code_version(&self) -> String {
        self.outside.code_version()
    }

    fn now_iso(&self) -> String {
        self.outside.now_iso()
    }

    fn folder_name(&self, name: &str, guid: &str) -> String {
        dir_of_name(&self.dir_for(name, guid))
    }

    fn module_source(&self, name: &str, guid: &str) -> Option<ModuleSource> {
        let path = self.file_for(name, guid);
        if !path.is_file() {
            return None;
        }
        let state = module_file_io::damage_state(&path);
        Some(ModuleSource {
            bytes: fs::read(&path).unwrap_or_default(),
            doc: Value::Object(self.read(&path)),
            damaged: state.reason,
            busy: state.busy,
        })
    }

    fn picture(&self, name: &str, guid: &str, rel: &str) -> Option<Vec<u8>> {
        let path = pictures::picture_path(&self.dir_for(name, guid), rel);
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    /// An image outside the device's folder: a full path, a `file:` address, or one the
    /// program ships.
    fn source_picture(&self, _name: &str, _guid: &str, stored: &str) -> Option<Vec<u8>> {
        let text = stored.trim();
        let path = if text.to_lowercase().starts_with("file:") {
            gremlin_core::module_pictures::local_path(text)
        } else if Path::new(text).is_absolute() {
            PathBuf::from(text)
        } else {
            self.install_root.get()?.join(text.replace('\\', "/"))
        };
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    /// A sound an action plays: a kept one from its device's folder, any other from its path.
    fn sound(&self, stored: &str) -> Option<Vec<u8>> {
        let dir_of = |id: &str| {
            let folders = modules::read_folders(&self.folder);
            modules::dir_of_id(&folders, id).map(|f| f.path.clone())
        };
        let path = gremlin_core::device_sounds::sound_file(stored, &dir_of)?;
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }

    /// `device_library._with_folder`'s listing: every file of the module file's folder.
    fn folder_files(&self, name: &str, guid: &str) -> Result<Members, String> {
        let base = self
            .file_for(name, guid)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut stack = vec![base.clone()];
        while let Some(dir) = stack.pop() {
            let entries = fs::read_dir(&dir).map_err(|e| unreadable(&base, &e))?;
            for entry in entries {
                let entry = entry.map_err(|e| unreadable(&base, &e))?;
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    let data = fs::read(&path).map_err(|e| unreadable(&base, &e))?;
                    let rel = path
                        .strip_prefix(&base)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_default();
                    files.push((rel, data));
                }
            }
        }
        Ok(files)
    }

    fn is_output_name(&self, name: &str) -> bool {
        is_output_name(name)
    }

    fn makes_device_photo(&self, doc: &Value) -> bool {
        self.makes_photo(doc, None)
    }

    /// `device_zip._output_doc`'s store reads.
    fn output_module(&self, name: &str) -> Option<OutputModule> {
        let known = self.match_known(name, "");
        let guid = known.map(|k| k.guid).unwrap_or_default();
        let path = self.file_for(name, &guid);
        let doc = if path.is_file() {
            self.read(&path)
        } else {
            Doc::new()
        };
        if doc.is_empty() {
            return None;
        }
        Some(OutputModule {
            guid,
            slug: dir_name(&path),
            doc: Value::Object(doc),
        })
    }

    fn output_picture(&self, name: &str, rel: &str) -> Option<Vec<u8>> {
        let guid = self
            .match_known(name, "")
            .map(|k| k.guid)
            .unwrap_or_default();
        let base = self.dir_for(name, &guid);
        let path = pictures::picture_path(&base, rel);
        path.is_file().then(|| fs::read(path).ok()).flatten()
    }
}

fn dir_of_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// "<folder> couldn't be read (<plain reason>)." (`device_library._with_folder`; the reason is
/// in plain words, question 22 a).
fn unreadable(base: &Path, error: &io::Error) -> String {
    format!(
        "{} couldn't be read ({}).",
        dir_of_name(base),
        gremlin_core::os_errors::plain_reason(error)
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    /// Question 22 a: a folder that can't be read says so in the plain words every window
    /// shares, not `strerror`. Fails on the old code: it said "Permission denied".
    #[test]
    fn an_unreadable_folder_is_said_in_plain_words() {
        let error = io::Error::from_raw_os_error(5);
        let said = unreadable(Path::new("D:/Library/Stick A"), &error);
        assert_eq!(
            said,
            format!(
                "Stick A couldn't be read ({}).",
                gremlin_core::os_errors::plain_reason(&error)
            )
        );
        assert!(
            !said.contains("Permission denied") && !said.contains("Errno"),
            "{said}"
        );
    }
}
