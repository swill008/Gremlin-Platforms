// SPDX-License-Identifier: GPL-3.0-only

//! The module store's write path (`gremlin/modules/store.py`: `_write`, `write_file`,
//! `_sync_id_file`, `_write_id`, `update_path`): the one place a module file is written,
//! with History hooked here only.
//!
//! A write is atomic ([`module_file_io::write_bytes`]); for a module file History keeps the
//! old and the new text and the pictures ([`ModuleHistory`]) after the write went through;
//! `device.json` follows the module file. What belongs to the app (the output claims
//! refresh, the "module files changed" notice, the error dialog, the live trace line, the
//! pending layout changes the Device Mapping Editor holds) is reached through
//! [`ModuleStoreHooks`]: every method has a do-nothing default.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::clock::Clock;
use crate::device_zip::dumps_indent2;
use crate::history::History;
use crate::history_modules::{truthy, ModuleHistory};
use crate::imported_setup::IMPORT_MARK;
use crate::module_file_io::{self, Encoding, ModuleFileDamaged, Newline, WriteError};
use crate::modules::{guid_key, plain_slug, stored_guid_key, ID_FILE};
use crate::py_repr::value_str;

/// The pending layout changes of one module file (`_held_parts_of`): each held change's key
/// and the file's layout and claim now (`_parts`), as Python's `json.dumps(sort_keys=True)`
/// texts. The app owns them; the store only hands them back after the write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldParts(pub Vec<(String, (String, String))>);

impl HeldParts {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What a write reaches into the app for.
pub trait ModuleStoreHooks: Send + Sync {
    /// `registry.trace(action, window, function, path, result)`: a line in the live debug
    /// log.
    fn trace(&self, _action: &str, _who: &str, _function: &str, _path: &Path, _result: &str) {}

    /// `module_file.report_refused`: shows the refused-save message in the error dialog
    /// (`module_file_io::refused_report` has its two texts).
    fn report_refused(&self, _error: &ModuleFileDamaged) {}

    /// `_held_parts_of(path)`: the held layout changes of the device that uses this file
    /// (none while a pending save runs).
    fn held_parts_of(&self, _path: &Path) -> HeldParts {
        HeldParts::default()
    }

    /// `_drop_replaced(held, parts_of_text(text))`: drops each held change whose file
    /// changed under it, tells the pages and says so (`text` None: the file is gone or
    /// unreadable).
    fn drop_replaced(&self, _held: &HeldParts, _text: Option<&str>) {}

    /// `_saved()`: Run's output claims take effect at once (`output.refresh()`) and
    /// `notify_module_files()` goes out.
    fn saved(&self) {}

    /// `_dirs_changed()`: a `device.json` changed; the folder index is built again at the
    /// next lookup.
    fn dirs_changed(&self) {}

    /// A device's folder was made for a stick (02 S13, 03 S132): its name may now be
    /// "<name> (N)" (the stick's id is `guid`).
    fn folder_made(&self, _name: &str, _guid: &str) {}

    /// A device's folder an undone import made was removed (the stick's id key).
    fn folder_gone(&self, _key: &str) {}

    /// `notify_module_files()`: a module file was renamed, saved, deleted or moved aside;
    /// `moduleFilesChanged` goes out once for a burst, on the main thread.
    fn notify_module_files(&self) {}

    /// A log line the store writes (`syslog.warning`).
    fn warn(&self, _message: &str) {}

    /// A log line the store writes at error level (`syslog.exception`; no Python traceback,
    /// user 2026-12-12).
    fn error(&self, _message: &str) {}

    /// `_reload_internal(path)`: after a module file was replaced as a whole, the internal
    /// devices kept in their own module file (the Logical Device, OSC) read it again.
    fn reload_internal(&self, _path: &Path) {}
}

/// Why [`ModuleStore::replace`] wrote nothing.
#[derive(Debug)]
pub enum ReplaceError {
    /// The module file there is damaged (Python's `ModuleFileDamaged`).
    Damaged(ModuleFileDamaged),
    /// The write failed (Python's `OSError`).
    Io(WriteError),
}

/// Hooks that do nothing.
pub struct NoHooks;

impl ModuleStoreHooks for NoHooks {}

/// `_text_of(data)`: the bytes as the text a module file holds (a byte-order mark dropped,
/// line ends `\n`); `None` when they are not UTF-8.
pub fn text_of(data: &[u8]) -> Option<String> {
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(data);
    Some(std::str::from_utf8(data).ok()?.replace("\r\n", "\n"))
}

/// `_norm(key)`: an id key compared: `name:` keys as they are, ids by `guid_key`.
pub fn norm_key(key: &str) -> String {
    let text = key.trim();
    if text.is_empty() {
        return String::new();
    }
    if text.to_lowercase().starts_with("name:") {
        let rest: String = text.chars().skip(5).collect();
        return format!("name:{}", plain_slug(&rest));
    }
    guid_key(&stored_guid_key(text))
}

/// `_read_json(path)`: the file's object, `{}` when it can't be read.
fn read_json(path: &Path) -> Map<String, Value> {
    let Ok(bytes) = std::fs::read(path) else {
        return Map::new();
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return Map::new();
    };
    match crate::pyjson::parse(&text) {
        Ok(Value::Object(doc)) => doc,
        _ => Map::new(),
    }
}

/// `str(value or "")`.
fn text_or_empty(value: Option<&Value>) -> String {
    match value {
        Some(v) if truthy(Some(v)) => value_str(v),
        _ => String::new(),
    }
}

/// What a write needs of History (the four calls `_write` makes on `history_modules`). The
/// store never holds the History owner itself: [`FolderModuleHistory`] is the Rust
/// implementation over `core::history::History`; a test, or test mode, gives its own.
pub trait ModuleHistoryPort: Send + Sync {
    /// `history_modules.is_module_file(path)`.
    fn is_module_file(&self, path: &Path) -> bool;
    /// `history_modules.text_before(path)`: the file's text now, before the write.
    fn text_before(&self, path: &Path) -> Option<String>;
    /// `history_modules.before_change(path)`: keeps the pictures the file names now.
    fn before_change(&self, path: &Path);
    /// `history_modules.note_write(path, text, old)`: after the write went through.
    fn note_write(&self, path: &Path, text: &str, old: Option<&str>);
    /// `with history_modules.deleting(path, moved_to): delete()`: History records the
    /// delete once it went through (a delete that failed, or left the file, is no entry).
    /// A file that is not a module file is deleted with no entry.
    fn deleting(
        &self,
        path: &Path,
        moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()>;
}

/// [`ModuleHistoryPort`] over the Rust History and its module-file rules.
pub struct FolderModuleHistory {
    history: Arc<History>,
    module_history: ModuleHistory,
}

impl FolderModuleHistory {
    pub fn new(history: Arc<History>, module_history: ModuleHistory) -> Self {
        Self {
            history,
            module_history,
        }
    }

    pub fn module_history(&self) -> &ModuleHistory {
        &self.module_history
    }
}

impl ModuleHistoryPort for FolderModuleHistory {
    fn is_module_file(&self, path: &Path) -> bool {
        self.module_history.is_module_file(path)
    }

    fn text_before(&self, path: &Path) -> Option<String> {
        self.module_history.text_before(path)
    }

    fn before_change(&self, path: &Path) {
        self.module_history.before_change(&self.history, path);
    }

    fn note_write(&self, path: &Path, text: &str, old: Option<&str>) {
        self.module_history
            .note_write(&self.history, path, text, old);
    }

    fn deleting(
        &self,
        path: &Path,
        moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let before = self.module_history.delete_before(&self.history, path);
        delete()?;
        if !path.exists() {
            self.module_history
                .note_delete(&self.history, path, before, moved_to);
        }
        Ok(())
    }
}

/// No History: nothing is a module file, nothing is kept. Test mode's module store (it has
/// no History owner) and the writers of `device.json` only.
pub struct NoModuleHistory;

impl ModuleHistoryPort for NoModuleHistory {
    fn is_module_file(&self, _path: &Path) -> bool {
        false
    }

    fn text_before(&self, _path: &Path) -> Option<String> {
        None
    }

    fn before_change(&self, _path: &Path) {}

    fn note_write(&self, _path: &Path, _text: &str, _old: Option<&str>) {}

    fn deleting(
        &self,
        _path: &Path,
        _moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        delete()
    }
}

/// The module store's writer.
pub struct ModuleStore {
    history: Arc<dyn ModuleHistoryPort>,
    clock: Arc<dyn Clock>,
    hooks: Arc<dyn ModuleStoreHooks>,
    /// The devices (by id key, which a rename doesn't change; the key the store finds the
    /// folder by) whose Device Mapping Editor edit is open (07 S106). Memory only: a program
    /// that crashed leaves no mark behind.
    map_edits: Mutex<BTreeSet<String>>,
}

impl ModuleStore {
    /// A mapping editor edit of the device with id key `key` starts (`open`) or ends. No one
    /// removes the device's unused pictures while it is open.
    pub fn set_map_edit(&self, key: &str, open: bool) {
        let mut edits = self.map_edits.lock().unwrap_or_else(|e| e.into_inner());
        if open {
            edits.insert(key.to_owned());
        } else {
            edits.remove(key);
        }
    }

    /// True while a mapping editor edit of the device with id key `key` is open.
    pub fn map_edit_open(&self, key: &str) -> bool {
        self.map_edits
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(key)
    }

    /// A store over the Rust History.
    pub fn new(
        history: Arc<History>,
        module_history: ModuleHistory,
        clock: Arc<dyn Clock>,
        hooks: Arc<dyn ModuleStoreHooks>,
    ) -> Self {
        Self::with_history(
            Arc::new(FolderModuleHistory::new(history, module_history)),
            clock,
            hooks,
        )
    }

    /// A store over any [`ModuleHistoryPort`].
    pub fn with_history(
        history: Arc<dyn ModuleHistoryPort>,
        clock: Arc<dyn Clock>,
        hooks: Arc<dyn ModuleStoreHooks>,
    ) -> Self {
        ModuleStore {
            history,
            clock,
            hooks,
            map_edits: Mutex::new(BTreeSet::new()),
        }
    }

    /// `_write`: the one writer: atomic, with History for a module file (other files, such
    /// as the backups in `imported`, are not kept). An `Err` is a write that failed: no
    /// History entry (08 S13).
    pub fn write(&self, path: &Path, data: &[u8], text: Option<&str>) -> Result<(), WriteError> {
        module_file_io::begin_save();
        let is_module = self.history.is_module_file(path);
        let old = if is_module {
            self.history.text_before(path)
        } else {
            None
        };
        if is_module {
            // The pictures it names now, before anything replaces them (GL-082).
            self.history.before_change(path);
        }
        let held = if is_module {
            self.hooks.held_parts_of(path)
        } else {
            HeldParts::default()
        };
        module_file_io::write_bytes(path, data, self.clock.as_ref())?;
        if !is_module {
            return Ok(());
        }
        let text = text.map(str::to_owned).or_else(|| text_of(data));
        if let Some(text) = &text {
            self.history.note_write(path, text, old.as_deref());
            self.sync_id_file(path, text);
        }
        self.hooks.saved();
        if !held.is_empty() {
            self.hooks.drop_replaced(&held, text.as_deref());
        }
        Ok(())
    }

    /// `write_file`: writes any file atomically (History keeps a module file).
    pub fn write_file(&self, path: &Path, data: &[u8]) -> Result<(), WriteError> {
        self.write(path, data, None)
    }

    /// `_sync_id_file`: `device.json` follows the module file: made when missing, and its id
    /// set to a non-empty `boundGuidLocal` that differs (the lookup authority).
    fn sync_id_file(&self, path: &Path, text: &str) {
        let doc = match crate::pyjson::parse(text) {
            Ok(Value::Object(doc)) => doc,
            _ => Map::new(),
        };
        let bound = stored_guid_key(&text_or_empty(doc.get("boundGuidLocal")));
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let id_path = folder.join(ID_FILE);
        let held = read_json(&id_path);
        let held_id = text_or_empty(held.get("id"));
        if !held.is_empty() && (bound.is_empty() || norm_key(&held_id) == norm_key(&bound)) {
            return;
        }
        let shown = [held.get("name"), doc.get("device")]
            .into_iter()
            .map(text_or_empty)
            .find(|t| !t.is_empty())
            .unwrap_or_else(|| {
                folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
        let key = if bound.is_empty() { held_id } else { bound };
        if self.write_id(&folder, &key, &shown).is_err() {
            self.hooks.warn(&format!(
                "{} could not be written",
                module_file_io::py_path_text(&id_path)
            ));
        }
    }

    /// `delete_path`: deletes one file (a module file is kept by History once it is gone,
    /// 08 S12). A missing file is fine; `Err` is the OS error (Python's `OSError`).
    pub fn delete_path(&self, path: &Path, who: &str) -> std::io::Result<()> {
        if !path.exists() {
            return Ok(());
        }
        if self.history.is_module_file(path) {
            let held = self.hooks.held_parts_of(path);
            self.history
                .deleting(path, None, &mut || std::fs::remove_file(path))?;
            self.hooks.saved();
            self.hooks.drop_replaced(&held, None);
        } else {
            std::fs::remove_file(path)?;
        }
        self.hooks.trace(
            "SAVE",
            if who.is_empty() { "Module files" } else { who },
            "delete",
            path,
            "removed",
        );
        // Told like a replaced file: the Logical Device and OSC read their file again.
        self.hooks.reload_internal(path);
        Ok(())
    }

    /// `move_aside_path(path)`: Start Fresh: moves the module file at `path` aside as
    /// `<name>.bad-<stamp>` (kept, not deleted, 03 S66) and records it in History (decision
    /// F3). `stamp` is `time.strftime('%Y%m%d-%H%M%S')`. The copy's path; `Err` is the OS
    /// error.
    pub fn move_aside_path(&self, path: &Path, stamp: &str) -> std::io::Result<PathBuf> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let copy = path.with_file_name(format!("{name}.bad-{stamp}"));
        let held = self.hooks.held_parts_of(path);
        self.history
            .deleting(path, Some(&copy), &mut || std::fs::rename(path, &copy))?;
        self.hooks.trace("SAVE", "Home", "startFresh", &copy, "ok");
        self.hooks.saved();
        self.hooks.drop_replaced(&held, None);
        self.hooks.reload_internal(path);
        Ok(copy)
    }

    /// What the store tells the app about (the folder functions use these).
    pub fn hooks(&self) -> &dyn ModuleStoreHooks {
        self.hooks.as_ref()
    }

    /// The History port the store writes through (`history_modules`: a picture change
    /// keeps the pictures the module file names first, `store._before_picture_change`).
    pub fn history(&self) -> &dyn ModuleHistoryPort {
        self.history.as_ref()
    }

    /// The store's clock.
    pub fn clock(&self) -> &dyn Clock {
        self.clock.as_ref()
    }

    /// `replace`: writes a whole file (import, Device Pack, Undo, History Restore, and the
    /// backups they keep). A damaged module file is not written over unless `force`: Undo and
    /// Restore put back exactly what was there.
    pub fn replace(
        &self,
        path: &Path,
        data: &[u8],
        who: &str,
        force: bool,
    ) -> Result<(), ReplaceError> {
        module_file_io::begin_save();
        if !force && self.history.is_module_file(path) {
            let reason = module_file_io::damage_reason(path);
            if !reason.is_empty() {
                return Err(ReplaceError::Damaged(ModuleFileDamaged::new(path, &reason)));
            }
        }
        let who = if who.is_empty() { "Module files" } else { who };
        if let Err(error) = self.write(path, data, None) {
            self.hooks.trace("SAVE", who, "replace", path, "error");
            return Err(ReplaceError::Io(error));
        }
        self.hooks.trace("SAVE", who, "replace", path, "ok");
        self.hooks.reload_internal(path);
        Ok(())
    }

    /// `_write_id`: a device folder's `device.json`.
    pub fn write_id(&self, folder: &Path, key: &str, shown: &str) -> Result<(), WriteError> {
        let mut doc = json!({"format": 1, "id": key, "name": shown});
        // The stick's real control numbers (03 S109, list 10) and the mark of an imported
        // setup (03 S153) stay.
        let mut held = read_json(&folder.join(ID_FILE));
        for kept in ["controls", IMPORT_MARK] {
            if let Some(value) = held.remove(kept) {
                doc[kept] = value;
            }
        }
        self.put_id_doc(folder, &doc)
    }

    /// The stick `guid` was answered Not Now for this imported setup (03 S153): its mark says
    /// so under `key`.
    pub fn note_not_now(&self, folder: &Path, key: &str, guid: &str) -> Result<(), WriteError> {
        let mut doc = read_json(&folder.join(ID_FILE));
        let Some(mark) = doc.get_mut(IMPORT_MARK).and_then(Value::as_object_mut) else {
            return Ok(());
        };
        if let Value::Array(sticks) = mark.entry(key).or_insert_with(|| json!([])) {
            sticks.push(guid.into());
        }
        self.put_id_doc(folder, &Value::Object(doc))
    }

    /// An imported setup was applied or left (03 S153): its mark goes.
    pub fn clear_import_mark(&self, folder: &Path) -> Result<(), WriteError> {
        let mut doc = read_json(&folder.join(ID_FILE));
        if doc.shift_remove(IMPORT_MARK).is_none() {
            return Ok(());
        }
        self.put_id_doc(folder, &Value::Object(doc))
    }

    /// Stores the real numbers of buttons, axes and hats (and which axes) of the stick this folder belongs to
    /// in `device.json` (03 S109, list 10): when the folder is written or its stick is seen
    /// with it. Nothing is written when the file holds them already, or has no id (it is not
    /// a device folder yet). Not a module file: no History line, nothing unsaved.
    pub fn note_controls(
        &self,
        folder: &Path,
        (buttons, axes, hats): (usize, usize, usize),
        axis_ids: Option<&[u32]>,
    ) -> Result<(), WriteError> {
        let mut doc = read_json(&folder.join(ID_FILE));
        if doc.is_empty() {
            return Ok(());
        }
        let mut controls = json!({"buttons": buttons, "axes": axes, "hats": hats});
        // Which axes they are, so an unplugged stick's list is whole (03 S151).
        if let Some(ids) = axis_ids {
            controls["axisIds"] = json!(ids);
        }
        if doc.get("controls") == Some(&controls) {
            return Ok(());
        }
        doc.insert("controls".into(), controls);
        self.put_id_doc(folder, &Value::Object(doc))
    }

    fn put_id_doc(&self, folder: &Path, doc: &Value) -> Result<(), WriteError> {
        let mut text = dumps_indent2(doc);
        text.push('\n');
        module_file_io::write_bytes(&folder.join(ID_FILE), text.as_bytes(), self.clock.as_ref())?;
        self.hooks.dirs_changed();
        Ok(())
    }

    /// `update_path`: reads the module file at `path` fresh, lets `change(doc)` edit it in
    /// place and writes it back. A damaged file is refused before `change` runs (so no
    /// picture is touched, 07 S12), said in the error dialog unless `report` is false, and
    /// left untouched (`Ok(false)`). `change` returning false writes nothing (`Ok(false)`).
    /// `Ok(true)` when written; `Err` when the write failed.
    pub fn update_path(
        &self,
        path: &Path,
        change: impl FnOnce(&mut Map<String, Value>) -> bool,
        who: &str,
        report: bool,
    ) -> Result<bool, WriteError> {
        module_file_io::begin_save();
        let mut doc = match module_file_io::load_for_update(path) {
            Ok(doc) => doc,
            Err(damaged) => {
                self.hooks.trace("READ", who, "update", path, "damaged");
                if report {
                    self.hooks.report_refused(&damaged);
                }
                return Ok(false);
            }
        };
        if !change(&mut doc) {
            return Ok(false);
        }
        let (data, text) = doc_bytes(&doc);
        match self.write(path, &data, Some(&text)) {
            Ok(()) => {
                self.hooks.trace("SAVE", who, "update", path, "ok");
                Ok(true)
            }
            Err(error) => {
                self.hooks.trace("SAVE", who, "update", path, "error");
                Err(error)
            }
        }
    }
}

/// `_doc_bytes`: the file's bytes (the system's line ends) and its text.
pub fn doc_bytes(doc: &Map<String, Value>) -> (Vec<u8>, String) {
    let mut text = dumps_indent2(&Value::Object(doc.clone()));
    text.push('\n');
    (
        module_file_io::encode(&text, Encoding::Utf8, Newline::System),
        text,
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn read_json_reads_python_only_values() {
        let dir =
            std::env::temp_dir().join(format!("gp-json-readers-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("device.json");
        std::fs::write(
            &path,
            r#"{"id": "x", "a": NaN, "b": 123456789012345678901234567890}"#,
        )
        .unwrap();
        assert!(read_json(&path).contains_key("a"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
