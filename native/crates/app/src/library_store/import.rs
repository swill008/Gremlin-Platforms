// SPDX-License-Identifier: GPL-3.0-only

//! GAP-IMPORT: what Module Setup's "Import from", its Undo and Start Fresh read and write
//! through the module store (`core::module_import::ImportEnv`), over the module folders and
//! the store's one writer, and the store's delete (Delete File and Delete Device).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use gremlin_core::device_pack::PackStore;
use gremlin_core::device_zip;
use gremlin_core::module_import::{ImportEnv, Limits};
#[cfg(feature = "qt")]
use gremlin_core::modules::DeviceContext;
use gremlin_core::modules::{self, guid_key};
use gremlin_core::owners::Doc;
#[cfg(feature = "qt")]
use gremlin_core::owners::ModuleStoreOwner;
use serde_json::Value;

use super::{pictures, LibraryStore, PICTURES};

#[cfg(feature = "qt")]
impl LibraryStore {
    /// What the folder lookup knows of the connected devices, their twin names and aliases.
    pub(crate) fn device_context(&self) -> DeviceContext {
        self.ctx()
    }

    /// `store.delete(name, guid, pictures=, who=)`: the module file, or with `pictures` the
    /// whole folder and the edit folders; the reason it failed, or "".
    pub(crate) fn delete_files(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String {
        ModuleStoreOwner::delete(&*self.host, name, guid, pictures, who)
    }
}

impl ImportEnv for LibraryStore {
    fn module_files(&self) -> Vec<PathBuf> {
        LibraryStore::module_files(self)
    }

    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.dir_for(name, guid)
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.file_for(name, guid)
    }

    /// `store._named_dir(name)`: the existing device folder called `name` (case ignored).
    fn named_dir(&self, name: &str) -> Option<PathBuf> {
        let want = name.to_lowercase();
        modules::read_folders(&self.folder)
            .into_iter()
            .map(|f| f.path)
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase() == want)
            })
    }

    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        self.ensure(name, guid)
    }

    /// `registry.read_doc(path)`: None when the file is missing, can't be read, is not UTF-8,
    /// is not JSON or is not an object.
    fn read_doc(&self, path: &Path) -> Option<Doc> {
        let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
        match gremlin_core::pyjson::parse(&text) {
            Ok(Value::Object(doc)) => Some(doc),
            _ => None,
        }
    }

    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()> {
        self.replace_file(path, data, who, force)
    }

    fn delete_path(&self, path: &Path, who: &str) -> io::Result<()> {
        self.host.store().delete_path(path, who)
    }

    /// `store.copy_pictures(src_dir, refs, dest_dir)`: into the device folder's `pictures/`.
    fn copy_pictures(
        &self,
        src_dir: &Path,
        refs: &[String],
        dest_dir: &Path,
    ) -> io::Result<BTreeMap<String, String>> {
        let dest = dest_dir.join(PICTURES);
        let (moved, writes) = pictures::plan_copy(src_dir, refs, &dest);
        for (name, data) in writes {
            LibraryStore::put_picture_at(self, &dest.join(name), &data)?;
        }
        Ok(moved)
    }

    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        device_zip::named_refs_with(doc, &|d| self.makes_photo(d, None))
    }

    /// `store.connected_input_ids(guid)`: the buttons, axes and hats the connected device
    /// reports; else the owner's whole stored list of a device that isn't plugged in (03 S151);
    /// None when only the selected controls are known.
    fn connected_limits(&self, guid: &str) -> Option<Limits> {
        let key = guid_key(guid);
        if key.is_empty() {
            return None;
        }
        let Some(device) = self
            .outside
            .live()
            .into_iter()
            .map(|d| d.live)
            .find(|d| guid_key(&d.guid) == key)
        else {
            let stored = self.stored_controls(guid)?;
            let set = |ids: &[u32]| ids.iter().map(|n| i64::from(*n)).collect::<BTreeSet<i64>>();
            return Some(Limits {
                buttons: set(&stored.buttons),
                axes: set(&stored.axes),
                hats: set(&stored.hats),
            });
        };
        let upto = |count: i64| (1..=count).collect::<BTreeSet<i64>>();
        let mut axes: BTreeSet<i64> = device
            .axis_indices
            .iter()
            .copied()
            .filter(|n| *n > 0)
            .collect();
        if axes.is_empty() {
            axes = upto(device.axis_count);
        }
        Some(Limits {
            buttons: upto(device.button_count),
            axes,
            hats: upto(device.hat_count),
        })
    }

    fn device_kind(&self, guid: &str, name: &str) -> String {
        super::kind_of(&self.ctx(), guid, name).to_owned()
    }

    fn archive_stamp(&self) -> String {
        PackStore::archive_stamp(self)
    }

    /// `time.strftime('%Y%m%d-%H%M%S')`, local time.
    fn bad_stamp(&self) -> String {
        let m = self.outside.moment();
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            m.year, m.month, m.day, m.hour, m.minute, m.second
        )
    }

    fn move_aside_path(&self, path: &Path, stamp: &str) -> io::Result<PathBuf> {
        self.host.move_aside_path(path, stamp)
    }

    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.host
            .store()
            .hooks()
            .trace(action, who, function, path, result);
    }

    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        PackStore::dir_of_id(self, key)
    }

    fn dirs_changed(&self) {
        PackStore::dirs_changed(self);
    }

    fn folder_gone(&self, key: &str) {
        PackStore::folder_gone(self, key);
    }
}
