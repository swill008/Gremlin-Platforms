// SPDX-License-Identifier: GPL-3.0-only

//! Module files in memory for the page backends' tests (the Device Bindings and Keyboard
//! pages' held layouts): the module store's documents by device id, as `LayoutFiles` and
//! `ModuleStoreOwner`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gremlin_core::error::Result as CoreResult;
use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::modules::guid_key;
use gremlin_core::owners::{Doc, FileOwner, ModuleStoreOwner};
use serde_json::{json, Map, Value};

/// Module files in memory, by the device's id; `None`: a damaged file (it is there, and reads
/// as `{}`).
#[derive(Default)]
pub(crate) struct MemFiles(Mutex<HashMap<String, Option<Map<String, Value>>>>);

impl MemFiles {
    /// `path.write_text(text)`: a JSON object is a document, anything else a damaged file.
    pub(crate) fn write_text(&self, guid: &str, text: &str) {
        let doc = serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|v| v.as_object().cloned());
        self.0.lock().unwrap().insert(guid_key(guid), doc);
    }
    /// The device's file is there (damaged or not).
    pub(crate) fn file_exists_for(&self, guid: &str) -> bool {
        self.0.lock().unwrap().contains_key(&guid_key(guid))
    }
    /// The path `LayoutFiles::path` gives the device's file.
    pub(crate) fn path_of(&self, guid: &str) -> PathBuf {
        PathBuf::from(format!("mem/{}/module.json", guid_key(guid)))
    }
    pub(crate) fn delete(&self, guid: &str) {
        self.0.lock().unwrap().remove(&guid_key(guid));
    }
}

impl LayoutFiles for MemFiles {
    fn path(&self, guid: &str, _name: &str) -> Option<PathBuf> {
        Some(PathBuf::from(format!("mem/{}/module.json", guid_key(guid))))
    }
    fn doc(&self, guid: &str, _name: &str) -> Option<Map<String, Value>> {
        Some(
            self.0
                .lock()
                .unwrap()
                .get(&guid_key(guid))
                .cloned()
                .flatten()
                .unwrap_or_default(),
        )
    }
    fn file_exists(&self, guid: &str, _name: &str) -> bool {
        self.0.lock().unwrap().contains_key(&guid_key(guid))
    }
}

impl FileOwner for MemFiles {
    fn owner_name(&self) -> &'static str {
        "memory store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

/// The module store over the same files: a write is made under the lock, as the store's is.
impl ModuleStoreOwner for MemFiles {
    fn read_path(&self, path: &Path) -> Doc {
        self.0
            .lock()
            .unwrap()
            .get(
                &path
                    .parent()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            )
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        let key = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut files = self.0.lock().unwrap();
        match files.get_mut(&key) {
            Some(Some(doc)) => Ok(change(doc)),
            _ => Ok(false),
        }
    }
    fn delete_path(&self, _path: &Path, _who: &str) -> CoreResult<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, guid: &str) -> CoreResult<PathBuf> {
        self.0
            .lock()
            .unwrap()
            .entry(guid_key(guid))
            .or_insert_with(|| Some(Map::new()));
        Ok(PathBuf::from(format!("mem/{}", guid_key(guid))))
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

pub(crate) fn pairs(list: &Value) -> Vec<(String, String)> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p[0].as_str().unwrap().to_owned(),
                p[1].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

pub(crate) fn pairs_json(list: &[(String, String)]) -> Value {
    json!(list.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>())
}

/// What `store.pending_layout(guid)` gave: `{"layout": dict | None, "names": dict}`.
pub(crate) fn pending_json(held: &HeldLayouts, guid: &str) -> Value {
    match held.pending_layout(guid) {
        None => Value::Null,
        Some(p) => json!({
            "layout": p.layout.map_or(Value::Null, |l| l.to_value()),
            "names": Value::Object(p.names.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
        }),
    }
}
