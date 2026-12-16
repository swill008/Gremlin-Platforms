// SPDX-License-Identifier: GPL-3.0-only

//! History of module files: each save or delete of a device's module file
//! (`gremlin/history_modules.py`).
//!
//! Only the module store calls these: its writes call [`ModuleHistory::before_change`]
//! first (the pictures the file names are kept before anything replaces them) and
//! [`ModuleHistory::note_write`] after; its deletes and Start Fresh go through
//! [`ModuleHistory::deleting`] ([`ModuleHistory::delete_before`] before,
//! [`ModuleHistory::note_delete`] after). An entry keeps the file as it was and as it
//! became, and the pictures it uses (kept once each by content), so it can be put back. A
//! change to the Device Mapping Editor's view only (zoom, pan, grid, guides, print area)
//! isn't kept: it changes all the time. A save that changes only the device map is filed
//! under Device Mapping Editor, others under Module files.
//!
//! The entries go to a [`History`] the caller owns (its writer thread, in the app); the
//! app gives the two facts this file reads from the module store through
//! [`ModuleHistoryEnv`].
//!
//! The pending-layout part of the store (`_held_parts_of`, `_drop_replaced`) is not here:
//! it belongs to the module store's pending changes (see `module_store`).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::device_zip::normal_ref;
use crate::history::History;
use crate::module_file_io::py_path_text;
use crate::modules::{ID_FILE, MODULE_FILE, RESERVED};
use crate::py_repr::value_str;
use crate::sync::lock;

/// What the Device Mapping Editor writes (`MAP_KEYS`). The device's photo is the bottom
/// background picture, inside `nodes` (07 S127). The background's view settings are program
/// settings, never in the file (08 S9).
pub const MAP_KEYS: [&str; 8] = [
    "nodes",
    "space",
    "page",
    "pageW",
    "pageH",
    "photoWell",
    "kind",
    "device",
];

/// What a change means in words (`_WORDS`), in this order.
const WORDS: [(&str, &str); 5] = [
    ("claim", "checked controls and names"),
    ("layout", "Device Bindings layout"),
    ("calibration", "calibration"),
    ("view", "Output View Appearance"),
    ("nodes", "Device Map"),
];

/// What this file reads from the module store.
pub trait ModuleHistoryEnv: Send + Sync {
    /// The modules folder (`store.folder()`), resolved or not.
    fn modules_folder(&self) -> PathBuf;
    /// `store.named_refs(doc)`: the pictures a module document names, as stored.
    fn named_refs(&self, doc: &Value) -> BTreeSet<String>;
}

/// The pictures each side of a change names (`_picture_refs` of the old and new file);
/// `None`: worked out from the side's document with the env when needed.
#[derive(Debug, Clone, Default)]
pub struct SideRefs {
    pub old: Option<Vec<String>>,
    pub new: Option<Vec<String>>,
}

/// A module file deleted or about to be (`delete_before`'s dict).
#[derive(Debug, Clone, PartialEq)]
pub struct DeleteBefore {
    pub text: Option<String>,
    pub pictures: Vec<Value>,
    /// Read now: a delete of the whole folder takes `device.json` with it.
    pub device_id: String,
}

/// History of module files. Clones share the pictures kept with each file's last save.
#[derive(Clone)]
pub struct ModuleHistory {
    env: Arc<dyn ModuleHistoryEnv>,
    /// The pictures kept with each file's last save, by file: the next save's "before"
    /// (by then the pictures on disk may already be the new ones) (`_last_pictures`; its
    /// lock is `_pictures_lock`: the save thread sets it, the History thread reads and
    /// replaces it, one at a time, GL-187).
    last: Arc<Mutex<HashMap<String, Vec<Value>>>>,
}

/// `Path.resolve()` (not strict): symlinks of the part that exists, then the rest as given;
/// no `\\?\` form.
pub fn resolve(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut head = absolute.clone();
    let found = loop {
        if let Ok(real) = head.canonicalize() {
            break Some(real);
        }
        match (head.file_name().map(ToOwned::to_owned), head.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                head = parent.to_path_buf();
            }
            _ => break None,
        }
    };
    let Some(mut real) = found else {
        return absolute;
    };
    for name in rest.into_iter().rev() {
        real.push(name);
    }
    let text = real.to_string_lossy();
    if let Some(unc) = text.strip_prefix("\\\\?\\UNC\\") {
        return PathBuf::from(format!("\\\\{unc}"));
    }
    match text.strip_prefix("\\\\?\\") {
        Some(plain) => PathBuf::from(plain),
        None => real,
    }
}

/// Paths compared as Python's `WindowsPath` does: case ignored.
fn same_path(a: &Path, b: &Path) -> bool {
    let text = |p: &Path| {
        let text = py_path_text(p);
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text
        }
    };
    text(a) == text(b)
}

fn doc_of(text: Option<&str>) -> Option<Map<String, Value>> {
    match crate::pyjson::parse(text?) {
        Ok(Value::Object(doc)) => Some(doc),
        _ => None,
    }
}

fn read(path: &Path) -> Option<String> {
    // `Path.read_text`: line ends are read as newlines.
    String::from_utf8(fs::read(path).ok()?)
        .ok()
        .map(|text| crate::module_file_io::universal_newlines(&text))
}

/// Python equality of two JSON values: `1 == 1.0 == True`, dicts without regard to order.
pub(crate) fn py_eq(a: &Value, b: &Value) -> bool {
    fn number(v: &Value) -> Option<f64> {
        match v {
            Value::Number(n) => n.as_f64(),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| py_eq(v, w)))
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(v, w)| py_eq(v, w))
        }
        (Value::Number(x), Value::Number(y)) => match (x.as_i64(), y.as_i64()) {
            (Some(i), Some(j)) => i == j,
            _ => match (x.as_u64(), y.as_u64()) {
                (Some(i), Some(j)) => i == j,
                _ => x.as_f64() == y.as_f64(),
            },
        },
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => x == y,
            _ => a == b,
        },
    }
}

/// `_changed_keys`: the top-level keys whose value differs (sorted).
pub fn changed_keys(
    old: Option<&Map<String, Value>>,
    new: Option<&Map<String, Value>>,
) -> BTreeSet<String> {
    let empty = Map::new();
    let (old, new) = (old.unwrap_or(&empty), new.unwrap_or(&empty));
    old.keys()
        .chain(new.keys())
        // `old.get(key) != new.get(key)`: a missing key and a null are the same.
        .filter(|key| {
            !py_eq(
                old.get(*key).unwrap_or(&Value::Null),
                new.get(*key).unwrap_or(&Value::Null),
            )
        })
        .cloned()
        .collect()
}

/// Python's `bool(value)`.
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::Bool(true)) => true,
    }
}

/// `" ".join(text.split())`: Python's whitespace.
fn squeezed(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The files of the device's `imported` folder (and its `pictures`), as refs, sorted.
fn imported_refs(module_path: &Path) -> Vec<String> {
    let Some(folder) = module_path.parent() else {
        return Vec::new();
    };
    let mut refs = Vec::new();
    for (dir, prefix) in [
        (folder.join("imported"), "imported/".to_owned()),
        (
            folder.join("imported").join("pictures"),
            "imported/pictures/".to_owned(),
        ),
    ] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_file()) {
                refs.push(format!("{prefix}{}", entry.file_name().to_string_lossy()));
            }
        }
    }
    refs.sort();
    refs
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn folder_name_of(path: &Path) -> String {
    path.parent()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A ref History keeps for a file of the device's `imported` folder (the backups an import
/// leaves, 08 S73): `imported/<file>` or `imported/pictures/<file>`, from the device folder.
pub const IMPORTED_REF: &str = "imported/";

/// `store.picture_path(device folder, ref)` for the refs History keeps (never `file:`).
fn picture_path(module_path: &Path, reference: &str) -> PathBuf {
    let folder = module_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    if reference.starts_with(IMPORTED_REF) {
        return folder.join(reference);
    }
    let text = normal_ref(reference);
    if text.is_empty() {
        return folder.join("pictures");
    }
    if Path::new(&text).is_absolute() {
        return PathBuf::from(text);
    }
    folder.join(text)
}

impl ModuleHistory {
    pub fn new(env: Arc<dyn ModuleHistoryEnv>) -> Self {
        ModuleHistory {
            env,
            last: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// True for `<modules>/<Device Folder>/module.json` (not a reserved folder)
    /// (`is_module_file`).
    pub fn is_module_file(&self, path: &Path) -> bool {
        if file_name_of(path) != MODULE_FILE {
            return false;
        }
        let Some(device_folder) = path.parent() else {
            return false;
        };
        let Some(modules) = device_folder.parent() else {
            return false;
        };
        let reserved = folder_name_of(path).to_lowercase();
        same_path(&resolve(modules), &resolve(&self.env.modules_folder()))
            && !RESERVED.contains(&reserved.as_str())
    }

    /// A module file's text before it is written (`None`: no file yet) (`text_before`).
    pub fn text_before(&self, path: &Path) -> Option<String> {
        if !self.is_module_file(path) || !path.is_file() {
            return None;
        }
        read(path)
    }

    /// Called before a module file or one of its pictures changes: the pictures the file
    /// names now are kept as the next save's "before" (once per file; later saves know them
    /// from the save before). The first save of a session read them after the write, so a
    /// picture replaced under the same name was kept as its own "before" (08 S8, GL-082)
    /// (`before_change`).
    pub fn before_change(&self, history: &History, path: &Path) {
        let key = py_path_text(path);
        let mut last = lock(&self.last);
        if last.contains_key(&key) {
            return;
        }
        if !self.is_module_file(path) || !path.is_file() {
            return;
        }
        let pictures = self.keep_pictures(history, path, doc_of(read(path).as_deref()).as_ref());
        last.insert(key, pictures);
    }

    /// [`ModuleHistory::before_change`] with the checks done and `refs` (the pictures the
    /// file names now) known.
    pub fn before_change_with(&self, history: &History, path: &Path, refs: &[String]) {
        let key = py_path_text(path);
        let mut last = lock(&self.last);
        if last.contains_key(&key) {
            return;
        }
        let pictures = self.keep_refs(history, path, refs);
        last.insert(key, pictures);
    }

    /// Whether the pictures of the file's last save are known (`str(path) in
    /// _last_pictures`).
    pub fn knows_pictures(&self, path: &Path) -> bool {
        lock(&self.last).contains_key(&py_path_text(path))
    }

    /// A module file was written with `text` (`old`: [`ModuleHistory::text_before`] it).
    /// Called after the write: a write that failed is no History entry (`note_write`).
    pub fn note_write(&self, history: &History, path: &Path, text: &str, old: Option<&str>) {
        if !self.is_module_file(path) {
            return;
        }
        if old == Some(text) {
            return;
        }
        let device_id = self.device_id(path);
        self.note_write_with(history, path, text, old, &device_id, SideRefs::default());
    }

    /// [`ModuleHistory::note_write`] with the checks done and the pictures each side names
    /// known: queues the comparison on History's writer.
    pub fn note_write_with(
        &self,
        history: &History,
        path: &Path,
        text: &str,
        old: Option<&str>,
        device_id: &str,
        refs: SideRefs,
    ) {
        let (this, path) = (self.clone(), path.to_path_buf());
        let (old, text) = (old.map(str::to_owned), text.to_owned());
        let device_id = device_id.to_owned();
        history.later(move |h| {
            this.record(
                h,
                &path,
                old.as_deref(),
                Some(&text),
                "save",
                None,
                None,
                &device_id,
                &refs,
            );
        });
    }

    /// A module file about to be deleted, as it is (`None`: not a module file, or no file).
    /// Its pictures are kept now: they go with it (`delete_before`).
    pub fn delete_before(&self, history: &History, path: &Path) -> Option<DeleteBefore> {
        if !self.is_module_file(path) || !path.is_file() {
            return None;
        }
        let old = read(path);
        let mut pictures = self.keep_pictures(history, path, doc_of(old.as_deref()).as_ref());
        // The folder may go whole after this (Delete Device, Remove from Library): its import
        // backups are kept too, so Undo and Restore put every piece back (10 S52).
        pictures.extend(self.keep_refs(history, path, &imported_refs(path)));
        Some(DeleteBefore {
            text: old,
            pictures,
            device_id: self.device_id(path),
        })
    }

    /// A module file was deleted (`before`: [`ModuleHistory::delete_before`] it), or moved
    /// aside by Start Fresh (`moved_to`: where it went). Called after the delete: a delete
    /// that failed is no History entry (`note_delete`).
    pub fn note_delete(
        &self,
        history: &History,
        path: &Path,
        before: Option<DeleteBefore>,
        moved_to: Option<&Path>,
    ) {
        let Some(before) = before else {
            return;
        };
        self.note_delete_with(history, path, before, moved_to, SideRefs::default());
    }

    /// [`ModuleHistory::note_delete`] with the pictures known (the pictures kept before the
    /// delete are `before.pictures`).
    pub fn note_delete_with(
        &self,
        history: &History,
        path: &Path,
        before: DeleteBefore,
        moved_to: Option<&Path>,
        refs: SideRefs,
    ) {
        lock(&self.last).remove(&py_path_text(path));
        let (this, path) = (self.clone(), path.to_path_buf());
        let moved_to = moved_to.map(Path::to_path_buf);
        history.later(move |h| {
            this.record(
                h,
                &path,
                before.text.as_deref(),
                None,
                "delete",
                Some(before.pictures),
                moved_to.as_deref(),
                &before.device_id,
                &refs,
            );
        });
    }

    /// Around a module file's delete: History records it once the delete went through (a
    /// locked file that stays is no "Deleted" entry); `moved_to`: Start Fresh moves the file
    /// there instead (kept, not deleted) (`deleting`).
    pub fn deleting<R>(
        &self,
        history: &History,
        path: &Path,
        moved_to: Option<&Path>,
        delete: impl FnOnce() -> R,
    ) -> R {
        let before = self.delete_before(history, path);
        let result = delete();
        if !path.exists() {
            self.note_delete(history, path, before, moved_to);
        }
        result
    }

    /// The id key in the device folder's `device.json` ("" when none) (`_device_id`).
    pub fn device_id(&self, path: &Path) -> String {
        let id_path = path.parent().map(|p| p.join(ID_FILE)).unwrap_or_default();
        doc_of(read(&id_path).as_deref())
            .and_then(|doc| doc.get("id").cloned())
            .filter(|id| truthy(Some(id)))
            .map(|id| value_str(&id).trim().to_owned())
            .unwrap_or_default()
    }

    /// `_picture_refs`: the pictures the file names, sorted, none of them `file:` URLs.
    fn picture_refs(&self, doc: Option<&Map<String, Value>>) -> Vec<String> {
        let Some(doc) = doc.filter(|d| !d.is_empty()) else {
            return Vec::new();
        };
        let mut refs: Vec<String> = self
            .env
            .named_refs(&Value::Object(doc.clone()))
            .into_iter()
            .filter(|r| !r.is_empty() && !r.starts_with("file:"))
            .collect();
        refs.sort();
        refs
    }

    /// `_keep_pictures`: every picture the file names, kept or not (`keptFile` ""): Restore
    /// then names the ones it can't put back.
    fn keep_pictures(
        &self,
        history: &History,
        module_path: &Path,
        doc: Option<&Map<String, Value>>,
    ) -> Vec<Value> {
        self.keep_refs(history, module_path, &self.picture_refs(doc))
    }

    /// `_keep_pictures` for the pictures `refs` (already sorted, as `_picture_refs`).
    pub fn keep_refs(&self, history: &History, module_path: &Path, refs: &[String]) -> Vec<Value> {
        refs.iter()
            .map(|reference| {
                let path = picture_path(module_path, reference);
                let name = if path.is_file() {
                    keep_file(history, &path)
                } else {
                    String::new()
                };
                json!({"ref": reference, "keptFile": name})
            })
            .collect()
    }

    /// `_record`: one entry (runs on History's writer, from `later`).
    #[allow(
        clippy::too_many_arguments,
        reason = "the arguments of Python's _record"
    )]
    fn record(
        &self,
        history: &History,
        path: &Path,
        old_text: Option<&str>,
        new_text: Option<&str>,
        kind: &str,
        old_pictures: Option<Vec<Value>>,
        moved_to: Option<&Path>,
        device_id: &str,
        refs: &SideRefs,
    ) {
        let (old, new) = (doc_of(old_text), doc_of(new_text));
        let folder = folder_name_of(path);
        let changed = changed_keys(old.as_ref(), new.as_ref());
        if kind == "save" && changed.iter().all(|k| k == "ui") {
            return; // the Device Mapping Editor's view only
        }
        // Spaces as typed in the file ("EVO OT L  ") don't reach the title.
        let from = new
            .as_ref()
            .filter(|d| !d.is_empty())
            .or(old.as_ref().filter(|d| !d.is_empty()));
        let shown = from
            .and_then(|d| d.get("device"))
            .filter(|d| truthy(Some(d)))
            .map_or_else(|| folder.clone(), value_str);
        let device = squeezed(&shown);
        let (title, area);
        if kind == "delete" && moved_to.is_some() {
            let moved = moved_to.map(file_name_of).unwrap_or_default();
            title =
                format!("Started fresh: the damaged module file of {device} was kept as {moved}");
            area = "modules";
        } else if kind == "delete" {
            title = format!("Deleted the module file of {device}");
            area = "modules";
        } else {
            let mut words: Vec<&str> = Vec::new();
            for (key, word) in WORDS {
                if changed.contains(key) && !words.contains(&word) {
                    words.push(word);
                }
            }
            title = if old_text.is_none() {
                format!("Created the module file of {device}")
            } else if words.is_empty() {
                format!("Saved {device}")
            } else {
                format!("Saved {device}: {}", words.join(", "))
            };
            area = if changed
                .iter()
                .all(|k| k == "ui" || MAP_KEYS.contains(&k.as_str()))
            {
                "device-mapping-editor"
            } else {
                "modules"
            };
        }
        let key = py_path_text(path);
        let (before, after) = {
            let mut last = lock(&self.last);
            let pictures = match old_pictures {
                Some(pictures) => pictures,
                None => match last.get(&key) {
                    Some(pictures) => pictures.clone(),
                    None => {
                        let named = refs
                            .old
                            .clone()
                            .unwrap_or_else(|| self.picture_refs(old.as_ref()));
                        self.keep_refs(history, path, &named)
                    }
                },
            };
            let before = json!({"text": old_text, "pictures": pictures});
            let after = new_text.map(|text| {
                let named = refs
                    .new
                    .clone()
                    .unwrap_or_else(|| self.picture_refs(new.as_ref()));
                json!({"text": text, "pictures": self.keep_refs(history, path, &named)})
            });
            let kept = after
                .as_ref()
                .and_then(|a| a.get("pictures"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            last.insert(key.clone(), kept);
            (before, after)
        };
        let mut subject = json!({
            "device": device,
            // 08 S43: Restore finds the device's folder by this id.
            "deviceId": device_id,
            "folder": folder,
            "file": key,
            "fileName": format!("{folder}/{}", file_name_of(path)),
            "parts": changed.iter().collect::<Vec<_>>(),
        });
        if let (Some(moved_to), Some(map)) = (moved_to, subject.as_object_mut()) {
            map.insert("movedTo".into(), py_path_text(moved_to).into());
        }
        history.write_now(
            area,
            &title,
            subject,
            if old_text.is_some() {
                before
            } else {
                Value::Null
            },
            after.unwrap_or(Value::Null),
            kind,
        );
    }
}

/// `history.keep_file(path)`: the file's name in History's files folder, "" when it can't be
/// read.
fn keep_file(history: &History, path: &Path) -> String {
    match fs::read(path) {
        Ok(data) => history.keep_file(&data, &file_name_of(path)),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn doc_of_reads_python_only_values() {
        assert!(doc_of(Some(
            r#"{"a": NaN, "b": 123456789012345678901234567890, "c": "\ud800"}"#
        ))
        .is_some());
        assert!(doc_of(Some("[1]")).is_none());
    }
}
