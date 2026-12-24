// SPDX-License-Identifier: GPL-3.0-only

//! LIB-VIEW: the owners the Device Library window reads and changes through, for the window's
//! Rust backend (`gremlin_ui::backends::device_library`): [`AppLibraryOwners`] implements
//! `LibraryOwners` over the Library's owner ([`LibraryHost`]: the list, setups, packs, Copy,
//! Swap and the profiles they change), the module store ([`LibraryStore`]), History, the
//! open profile (through the host) and the disk (`DiskExport`), and the few things only the
//! running program does ([`LibraryOs`]: forgetting a device, the vJoy numbers, the divider,
//! moving the Library's folder). Permanent: the program's assembly builds one over the real owners.
#![cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::device_pack::PackImport;
use gremlin_core::fingerprint::sha1_hex;
use gremlin_core::history::History;
use gremlin_core::library::{DeviceRow, HistoryPort, LibResult, LibraryRoot, MoveError};
use gremlin_core::library_build::{as_uri, DiskExport, Exported};
use gremlin_core::library_copy::{Choices, OpResult};
use gremlin_core::library_profiles::ProfileRow;
use gremlin_core::modules::{guid_key, plain_slug};
use gremlin_core::stores::{DevicePack, PackMembers};
use gremlin_ui::backends::device_library::{LibraryOwners, Settings, SettingsChange};
use gremlin_ui::device_library_ops::LibraryError;
use serde_json::{json, Map, Value};

use crate::library_host::{HistorySteps, LibraryHost, StoreWorld};
use crate::library_store::{find_picture, LibraryStore};

/// What only the running program does for the Device Library window.
pub trait LibraryOs: Send + Sync {
    /// `device_forget.forget_device(name, guid)`.
    fn forget(&self, name: &str, guid: &str);
    /// `output.vjoy_ids()`.
    fn vjoy_ids(&self) -> Vec<i64>;
    /// `window_placement.split_ratio(name, default)`.
    fn split_ratio(&self, name: &str, default: f64) -> f64;
    /// `window_placement.save_split(name, value)`.
    fn save_split(&self, name: &str, value: f64);
    /// `device_library._move_to(target)`: Move… (S36): the Library goes into a new folder;
    /// `Err` says why it wasn't moved.
    fn move_folder(&self, target: &str) -> Result<(), MoveError>;
    /// A Copy, Restore or Undo added or removed Logical Device inputs: the pages follow.
    fn logical_changed(&self);
}

/// The Device Library window's owners over the app's.
pub struct AppLibraryOwners {
    host: Arc<LibraryHost>,
    store: Arc<LibraryStore>,
    history: Arc<History>,
    steps: HistorySteps,
    export: DiskExport,
    clock: Arc<dyn Clock>,
    /// The modules folder.
    modules: PathBuf,
    /// The Library's folder (`device_library.folder()`).
    folder: LibraryRoot,
    /// Where saved setups' photos are taken out to be shown (not in the Library, so its
    /// size and Tidy never count them).
    photo_cache: PathBuf,
    os: Arc<dyn LibraryOs>,
    /// What looking again need not read again (`configs.rs`).
    memo: Mutex<configs::Memo>,
}

impl AppLibraryOwners {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        host: Arc<LibraryHost>,
        store: Arc<LibraryStore>,
        history: Arc<History>,
        clock: Arc<dyn Clock>,
        modules: PathBuf,
        folder: PathBuf,
        photo_cache: PathBuf,
        os: Arc<dyn LibraryOs>,
    ) -> Self {
        Self {
            host,
            store,
            steps: HistorySteps::new(Arc::clone(&history)),
            history,
            export: DiskExport {
                modules: modules.clone(),
                ..DiskExport::default()
            },
            clock,
            modules,
            folder: LibraryRoot::new(folder),
            photo_cache,
            os,
            memo: Mutex::new(configs::Memo::default()),
        }
    }

    /// The folders hidden in a device file Export Saved Setup or Export Current Setup writes.
    #[must_use]
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the program's Library wiring (feature qt)")
    )]
    pub fn places(mut self, places: gremlin_core::file_refs::Places) -> Self {
        self.export.places = places;
        self
    }

    /// The folder the Library's files are read from, shared with them: Move… switches it.
    #[must_use]
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the program's Library wiring (feature qt)")
    )]
    pub fn sharing_root(mut self, root: LibraryRoot) -> Self {
        self.folder = root;
        self
    }

    /// The module-store side of an operation.
    fn with_world<R>(&self, f: impl FnOnce(&StoreWorld<'_>) -> R) -> R {
        let packs = PackImport::new(&*self.store, &*self.store);
        let world = StoreWorld {
            packs: &packs,
            sticks: &*self.store,
            swap: &*self.store,
            gmap: &*self.store,
        };
        f(&world)
    }

    /// The answer, after the rest of the program heard what it changed.
    fn told(&self, out: OpResult) -> OpResult {
        if out.logical_changed {
            self.os.logical_changed();
        }
        out
    }

    /// `_counts(buttons, axes, hats, source)`.
    fn counts(buttons: usize, axes: usize, hats: usize, source: &str) -> Value {
        json!({"buttons": buttons, "axes": axes, "hats": hats, "from": source})
    }

    /// A `claim` object's buttons, axes and hats.
    fn claim_counts(claim: Option<&Value>, source: &str) -> Option<Value> {
        let claim = claim.and_then(Value::as_object)?;
        let len = |key: &str| claim.get(key).and_then(Value::as_array).map_or(0, Vec::len);
        Some(Self::counts(
            len("buttons"),
            len("axes"),
            len("hats"),
            source,
        ))
    }

    fn mtime_ns(path: &Path) -> Option<u128> {
        let modified = std::fs::metadata(path).ok()?.modified().ok()?;
        modified
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_nanos())
    }

    /// `photo(setup_key)`'s work: the file, or why not.
    fn take_photo(&self, key: &str) -> Result<String, String> {
        let pack = self.host.library().pack_path(key).ok_or_else(String::new)?;
        // The same pack (path, time, size) shows the same photo: nothing is read again.
        let seen = configs::stamp_of_file(Path::new(&pack));
        if let Some((was, file)) = self.memo().photos.get(&pack) {
            if *was == seen && (file.is_empty() || Path::new(file).is_file()) {
                return Ok(file.clone());
            }
        }
        let taken = self.extract_photo(&pack)?;
        self.memo().photos.insert(pack, (seen, taken.clone()));
        Ok(taken)
    }

    /// `take_photo`'s reading of the pack.
    fn extract_photo(&self, pack: &str) -> Result<String, String> {
        let stamp = std::fs::metadata(pack).map_err(|_| String::new())?;
        let bytes = std::fs::read(pack).map_err(|e| e.to_string())?;
        let members = PackMembers::read(&bytes).map_err(|e| e.to_string())?;
        let module = members
            .get("module.json")
            .ok_or_else(|| "'module.json'".to_owned())?;
        let doc: Value = gremlin_core::pyjson::parse(&String::from_utf8_lossy(module))
            .map_err(|e| e.to_string())?;
        let names: Vec<&str> = members.names();
        let packs = PackImport::new(&*self.store, &*self.store);
        let doc_map = doc.as_object().cloned().unwrap_or_default();
        let shown = packs.shown_photo_ref(&doc_map, &|r| names.contains(&r));
        if shown.is_empty() || !names.contains(&shown.as_str()) {
            return Ok(String::new());
        }
        let mtime = Self::mtime_ns(Path::new(pack)).unwrap_or(0);
        let tag = sha1_hex(
            format!("{pack}|{}|{mtime}|{shown}", stamp.len()).as_bytes(),
            40,
        );
        let ext = Path::new(&shown)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        let dest = self.photo_cache.join(format!("{}{ext}", &tag[..16]));
        if !dest.is_file() {
            let data = members.get(&shown).ok_or_else(|| format!("'{shown}'"))?;
            // The one shared save (01 S242): a picture cut short never stays in the cache.
            gremlin_core::module_file_io::write_bytes(&dest, data, self.clock.as_ref())
                .map_err(|e| e.error.to_string())?;
        }
        Ok(dest.display().to_string())
    }
}

#[allow(clippy::too_many_arguments)]
impl LibraryOwners for AppLibraryOwners {
    fn has(&self, name: &str) -> bool {
        matches!(
            name,
            "library"
                | "history"
                | "forget"
                | "profiles"
                | "copy"
                | "swap"
                | "vjoy_ids"
                | "undo_change"
        )
    }

    fn started(&self) -> f64 {
        self.clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }

    fn recorded_since(&self, since: f64) -> Vec<Map<String, Value>> {
        self.history
            .entries(None)
            .into_iter()
            .filter(|e| e.get("at").and_then(Value::as_f64).unwrap_or(0.0) >= since)
            .collect()
    }

    fn put_back(&self, ids: &[String], which: &str, title: &str) -> Result<Vec<String>, String> {
        // "before": newest first, "after": oldest first.
        let order: Vec<&String> = if which == "before" {
            ids.iter().collect()
        } else {
            ids.iter().rev().collect()
        };
        let token = if order.len() > 1 {
            self.steps.begin_group(title, which, ids)
        } else {
            String::new()
        };
        let mut notes = Vec::new();
        for id in order {
            match self.steps.restore(id, which) {
                Ok(note) => {
                    if !note.is_empty() {
                        notes.push(note);
                    }
                }
                Err(message) => {
                    self.steps.end_group(&token);
                    return Err(message);
                }
            }
        }
        self.steps.end_group(&token);
        Ok(notes)
    }

    fn begin_group(&self, title: &str) -> String {
        self.history.begin_group(title, "modules", None)
    }

    fn end_group(&self, token: &str) {
        self.history.end_group(token);
    }

    fn devices(&self) -> Vec<DeviceRow> {
        self.host.library().devices()
    }

    fn settings(&self) -> Settings {
        let s = self.host.library().settings();
        Settings {
            keep: s.keep,
            default_parts: s.default_parts,
            folder: self.folder.get().display().to_string(),
        }
    }

    fn set_settings(&self, change: &SettingsChange) -> Result<(), LibraryError> {
        if let Some(target) = &change.folder {
            if Path::new(target) != self.folder.get() {
                self.os
                    .move_folder(target)
                    .map_err(|e| LibraryError::Refused(e.detail().to_owned()))?;
                self.memo().clear_files();
            }
        }
        if change.keep.is_none() && change.default_parts.is_none() {
            return Ok(());
        }
        let out = self
            .host
            .library()
            .set_settings(change.keep, change.default_parts.as_deref());
        if out.ok {
            Ok(())
        } else {
            Err(refused_by_library(out.error))
        }
    }

    fn note_seen(&self, guids: &[String]) {
        self.host.library().note_seen(guids);
    }

    fn inputs(&self, key: &str) -> Value {
        let Some(row) = self.host.library().device(key) else {
            return json!({});
        };
        if row.state == "connected" && !row.guid.is_empty() {
            if let Some(found) = self.store.input_ids(&row.guid) {
                let size = |kind: &str| found.get(kind).map_or(0, |set| set.len());
                return Self::counts(size("button"), size("axis"), size("hat"), "device");
            }
        }
        if !row.module.is_empty() {
            let doc = self
                .store
                .read(&self.modules.join(&row.module).join("module.json"));
            if let Some(found) = Self::claim_counts(doc.get("claim"), "module file") {
                return found;
            }
        }
        for setup in &row.setups {
            let Ok(bytes) = std::fs::read(&setup.pack) else {
                continue;
            };
            let Ok(pack) = DevicePack::read(&bytes) else {
                continue;
            };
            let claim = pack.module.as_ref().and_then(|m| m.get("claim"));
            if let Some(found) = Self::claim_counts(claim, "saved setup") {
                return found;
            }
        }
        json!({})
    }

    fn photo(&self, key: &str) -> String {
        match self.take_photo(key) {
            Ok(path) => path,
            Err(why) => {
                if !why.is_empty() {
                    log::warn!(target: "system", "Device Library: photo of {key} not shown ({why})");
                }
                String::new()
            }
        }
    }

    fn device_photo(&self, folder: &str) -> String {
        if folder.is_empty() {
            return String::new();
        }
        let base = if Path::new(folder).is_absolute() {
            PathBuf::from(folder)
        } else {
            self.modules.join(folder)
        };
        let doc = self.store.read(&base.join("module.json"));
        if doc.is_empty() {
            return String::new();
        }
        let packs = PackImport::new(&*self.store, &*self.store);
        let shown = packs.shown_photo_ref(&doc, &|r| find_picture(&base, r).is_some());
        let found = if shown.is_empty() {
            None
        } else {
            find_picture(&base, &shown)
        };
        let Some(found) = found else {
            return String::new();
        };
        match Self::mtime_ns(&found) {
            Some(stamp) => format!("{}?t={stamp}", as_uri(&found)),
            None => {
                log::warn!(target: "system", "Device Library: photo of {folder} not shown");
                String::new()
            }
        }
    }

    fn search(&self, text: &str) -> Vec<String> {
        self.host.library().search(text)
    }

    fn size_bytes(&self) -> u64 {
        self.host.library().size_bytes()
    }

    fn removal_plan(&self, key: &str) -> LibResult {
        self.host.library().removal_plan(key)
    }

    fn last_change(&self) -> Option<Map<String, Value>> {
        self.host.library().last_change()
    }

    fn rename(&self, key: &str, name: &str) -> LibResult {
        self.host.library().rename(key, name)
    }

    fn reset_name(&self, key: &str) -> LibResult {
        self.host.library().reset_name(key)
    }

    fn describe(&self, key: &str, text: &str) -> LibResult {
        self.host.library().describe(key, text)
    }

    fn keep(&self, key: &str, title: &str, description: &str) -> LibResult {
        self.host.library().keep(key, title, description)
    }

    fn save_configuration(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> LibResult {
        self.with_world(|world| {
            self.host
                .save_configuration(world, name, guid, profile, title, description)
        })
    }

    fn export_setup(&self, key: &str, dest: &Path) -> Exported {
        self.with_world(|world| self.host.export_setup(world, key, dest, &self.export))
    }

    fn look_at_file(&self, path: &Path) -> Value {
        self.look_at(path)
    }

    fn import_configuration(
        &self,
        path: &Path,
        stick: &(String, String),
        texts: &(String, String, String),
    ) -> LibResult {
        self.import_onto(path, stick, texts)
    }

    fn contents(&self, key: &str) -> Value {
        self.contents_answer(key)
    }

    fn map_doc(&self, key: &str, mode: &str, show: &str) -> Value {
        self.map_answer(key, mode, show)
    }

    fn compare(&self, left: &str, right: &str) -> Value {
        self.compare_answer(left, right)
    }

    fn edited(&self, device_key: &str) -> Value {
        self.edited_answer(device_key)
    }

    fn title_of(&self, setup_key: &str) -> String {
        self.setup_title_of(setup_key)
    }

    /// ONE-TIME (OT-8): the configuration's file, for the update window of one in the old layout
    /// (16 S303, 10 S85).
    fn pack_path(&self, key: &str) -> String {
        self.host.library().pack_path(key).unwrap_or_default()
    }

    fn delete(&self, key: &str) -> LibResult {
        self.host.library().delete(key)
    }

    fn remove_device(&self, key: &str) -> LibResult {
        self.host.library().remove_device(key)
    }

    fn delete_saved_setups(&self, key: &str) -> LibResult {
        self.host.library().delete_saved_setups(key)
    }

    fn delete_many(&self, keys: &[String]) -> LibResult {
        self.host.library().delete_many(keys)
    }

    fn export_current(&self, key: &str, dest: &Path) -> Exported {
        self.with_world(|world| self.host.export_current(world, key, dest, &self.export))
    }

    fn tidy_preview(&self, months: u32) -> Vec<(String, String, u64)> {
        self.host.library().tidy_preview(months)
    }

    fn tidy(&self, keys: &[String]) -> LibResult {
        self.host.library().tidy(keys)
    }

    fn plan_copy(
        &self,
        source: &str,
        name: &str,
        guid: &str,
        parts: &[String],
        paths: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult {
        self.with_world(|world| {
            self.host
                .plan_copy(world, source, name, guid, parts, paths, modes, choices)
        })
    }

    fn copy(
        &self,
        source: &str,
        name: &str,
        guid: &str,
        parts: &[String],
        paths: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult {
        self.told(self.with_world(|world| {
            self.host
                .copy(world, source, name, guid, parts, paths, modes, choices)
        }))
    }

    fn plan_output(
        &self,
        name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        other: bool,
        paths: &[String],
    ) -> OpResult {
        self.with_world(|world| {
            self.host
                .plan_output(world, name, guid, moves, other, paths)
        })
    }

    fn change_output(
        &self,
        name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        other: bool,
        paths: &[String],
    ) -> OpResult {
        self.with_world(|world| {
            self.host
                .change_output(world, name, guid, moves, other, paths)
        })
    }

    fn plan_active(&self, key: &str, choices: &Choices) -> OpResult {
        self.with_world(|world| self.host.plan_active(world, key, choices))
    }

    fn make_active(&self, key: &str, choices: &Choices, edits: &str) -> OpResult {
        self.told(self.with_world(|world| self.host.make_active(world, key, choices, edits)))
    }

    fn undo_change(&self, change: Option<&Map<String, Value>>, anyway: bool) -> OpResult {
        self.told(self.with_world(|world| self.host.undo_change(world, change, anyway)))
    }

    fn follow_profiles(&self, paths: &[String], last: &Map<String, Value>) -> Vec<String> {
        self.with_world(|world| self.host.follow_profiles(world, paths, last))
    }

    fn undo_last(&self) -> OpResult {
        self.undo_change(None, false)
    }

    fn plan_swap(
        &self,
        first: &(String, String),
        second: &(String, String),
        parts: &[String],
        paths: &[String],
    ) -> OpResult {
        self.with_world(|world| self.host.plan_swap(world, first, second, paths, parts))
    }

    fn swap(
        &self,
        first: &(String, String),
        second: &(String, String),
        parts: &[String],
        paths: &[String],
    ) -> OpResult {
        self.with_world(|world| self.host.swap(world, first, second, parts, paths))
    }

    fn open_profile_row(&self, guids: &[String], always_open: bool) -> Option<ProfileRow> {
        self.host.profiles().open_profile_row(guids, always_open)
    }

    fn saved_profiles_using(&self, guids: &[String], open_path: &str) -> Vec<ProfileRow> {
        self.host.profiles().saved_profiles_using(guids, open_path)
    }

    /// `library_profiles.responsive()` entered: the saved profiles' file work runs on a
    /// program thread while the Qt thread's event loop goes on (10 section 6).
    fn responsive_enter(&self) {
        gremlin_core::library_profiles::responsive_enter();
    }

    fn responsive_exit(&self) {
        gremlin_core::library_profiles::responsive_exit();
    }

    /// Home's card settings go by the device's name: a stick here with the same name keeps
    /// them (10 S70).
    fn forget(&self, name: &str, guid: &str) {
        let card = plain_slug(name);
        let shared = self.host.library().devices().iter().any(|row| {
            (row.state == "connected" || !row.module.is_empty())
                && guid_key(&row.guid) != guid_key(guid)
                && plain_slug(&row.own_name) == card
        });
        self.os.forget(if shared { "" } else { name }, guid);
    }

    fn vjoy_ids(&self) -> Vec<i64> {
        self.os.vjoy_ids()
    }

    fn split_ratio(&self, name: &str, default: f64) -> f64 {
        self.os.split_ratio(name, default)
    }

    fn save_split(&self, name: &str, value: f64) {
        self.os.save_split(name, value);
    }
}

/// The Library window's refusal for a change the Library owner turned down: its own text, or a
/// sentence when it gave none (lead decision 2026-12-21).
fn refused_by_library(text: String) -> LibraryError {
    if text.is_empty() {
        LibraryError::Refused("The Device Library couldn't make that change.".to_owned())
    } else {
        LibraryError::Refused(text)
    }
}

#[cfg(test)]
mod refused_text_tests {
    use super::*;

    #[test]
    fn an_empty_refusal_text_gets_the_fallback_sentence() {
        assert_eq!(
            refused_by_library(String::new()),
            LibraryError::Refused("The Device Library couldn't make that change.".to_owned())
        );
        assert_eq!(
            refused_by_library("no".to_owned()),
            LibraryError::Refused("no".to_owned())
        );
    }
}

mod configs;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod memo_tests;
#[cfg(test)]
mod tests;
