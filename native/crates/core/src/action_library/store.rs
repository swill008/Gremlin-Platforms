// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library store (16 S154, S169-S176, S178, S183-S187, S205; 10 S84): the built-in
//! flows, and Mine and Imported as one `.gflow` file each in the Action Library folder. The one
//! owner of that folder: every read and write of a flow file goes through here.
//!
//! The store has no handle on the profile, the profile model, its edit lock, Undo or History, so
//! it works while the profile is running (S175), Save as Flow changes nothing in the profile
//! (S179) and nothing it does is written to Tools › History (S174). Every call holds the store's
//! own lock only; the files are a few kilobytes, so calls run on the caller's thread.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::clock::Clock;
use crate::file_refs::Places;
use crate::library_build::write_problem;
use crate::naming::clean_lower;
use crate::os_errors::plain_reason;

use super::flow::{FlowFault, SavedFlow};
use super::gflow::{read_gflow, write_gflow, FileUse, FlowFileError, FolderFacts};
use super::names::{
    copy_name, free_file_name, free_name, is_gflow_name, item_name, numbered_name, same_name,
};

mod move_with; // Move... (contract A 3.7): the store's steps around the Device Library's folder setting

/// Which group a row is in (16 S154, S162). Built-in rows come from the program; the others from
/// the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemOrigin {
    BuiltIn,
    Mine,
    Imported,
}

impl ItemOrigin {
    /// The word a folder file's `<origin>` holds (`mine`, `imported`); a built-in has no file.
    pub fn word(self) -> &'static str {
        match self {
            ItemOrigin::BuiltIn => "builtIn",
            ItemOrigin::Mine => "mine",
            ItemOrigin::Imported => "imported",
        }
    }

    /// The origin a folder file's word names: `mine` or `imported` only.
    pub fn of_word(word: &str) -> Option<ItemOrigin> {
        match word {
            "mine" => Some(ItemOrigin::Mine),
            "imported" => Some(ItemOrigin::Imported),
            _ => None,
        }
    }
}

/// One item's identity. A folder item is its file name (question A-Q5 a: from the item's name),
/// so two items may share a name (S183, S210) and still differ.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ItemKey {
    /// Its place in 16 S208's order, from 0.
    BuiltIn(u32),
    /// Its file name in the folder, e.g. "Short long press.gflow".
    File(String),
}

const BUILT_IN_KEY: &str = "builtIn:";
const FILE_KEY: &str = "file:";

impl ItemKey {
    /// The one text form of a key (B's form; every group, the row JSON and the API use it):
    /// `builtIn:<n>` and `file:<file name>`, e.g. `builtIn:3`,
    /// `file:Short toggles, long repeats.gflow`. B's `RowKey` adds only `plain:<tag>` for Plain
    /// actions, which are not store items.
    pub fn text(&self) -> String {
        match self {
            ItemKey::BuiltIn(n) => format!("{BUILT_IN_KEY}{n}"),
            ItemKey::File(file) => format!("{FILE_KEY}{file}"),
        }
    }

    /// The reverse of [`text`](Self::text); None for any other text (a shown name, a `plain:`
    /// key, `builtIn:x`, `file:` with no name).
    pub fn parse(text: &str) -> Option<ItemKey> {
        if let Some(n) = text.strip_prefix(BUILT_IN_KEY) {
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            return n.parse::<u32>().ok().map(ItemKey::BuiltIn);
        }
        text.strip_prefix(FILE_KEY)
            .filter(|file| !file.is_empty())
            .map(|file| ItemKey::File(file.to_owned()))
    }
}

/// A key serializes as its [`ItemKey::text`] (a JSON string), never as an object.
impl serde::Serialize for ItemKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

/// When an item was first saved, duplicated or imported (16 S154's "newest first"): whole
/// seconds since 1970 UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SavedAt(pub u64);

impl SavedAt {
    /// The time `at`, in whole seconds (before 1970: 0).
    pub fn of(at: SystemTime) -> SavedAt {
        SavedAt(at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
    }
}

/// One row of the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryItem {
    pub key: ItemKey,
    pub origin: ItemOrigin,
    pub flow: SavedFlow,
    /// None for built-ins.
    pub saved: Option<SavedAt>,
}

/// 16 S183: what Save does when Mine already holds the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameClash {
    Ask,
    Replace,
    KeepBoth,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// 13 S179's words.
    #[error("Built-in items are read-only.")]
    ReadOnly,
    /// The file went (deleted by hand since the last read). Words: question A-Q12 a.
    #[error("That's no longer in the Action Library.")]
    Gone,
    #[error("A flow needs a name.")]
    NoName,
    /// 16 S183's question; C asks it and calls again with Replace or KeepBoth. Also Rename's
    /// refusal of a name another Mine item holds (question A-Q11 a).
    #[error("A flow called {0} is already in Mine.")]
    NameTaken(String),
    /// Rename's refusal of a name another Imported item holds (question A-Q11 a: "or in
    /// Imported").
    #[error("A flow called {0} is already in Imported.")]
    NameInImported(String),
    /// A flow handed to Save that breaks the rules of a kept flow (`SavedFlow::check`; e.g. a box
    /// of a kind this program doesn't have).
    #[error("That flow can't be saved: {0}.")]
    Broken(FlowFault),
    /// A file couldn't be written or removed: `library_build::write_problem`'s words.
    #[error("{0}")]
    Disk(String),
}

/// 16 S186, S187: one file that wasn't imported, with the whole sentence to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportError {
    /// The file name as chosen.
    pub file: String,
    /// "<file> can't be imported: <reason>.", or S187's "Only .gflow files can be added here."
    pub sentence: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub added: Vec<ItemKey>,
    pub refused: Vec<ImportError>,
}

/// A folder file left out of the list (16 S176).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub file: String,
    pub reason: FlowFileError,
}

/// What [`ActionLibrary::follow_move`] copied, for [`ActionLibrary::undo_move`] (the setting
/// couldn't be kept) or [`ActionLibrary::finish_move`] (the old copies go).
#[derive(Debug)]
#[must_use]
pub struct FolderMove {
    pub old: PathBuf,
    pub new: PathBuf,
    /// The copies made in `new`.
    pub copied: Vec<PathBuf>,
    /// The files of `old` they were copied from, in the same order.
    sources: Vec<PathBuf>,
}

/// S187's sentence.
pub const ONLY_GFLOW: &str = "Only .gflow files can be added here.";

/// A folder file read and kept.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FolderItem {
    file: String,
    origin: ItemOrigin,
    flow: SavedFlow,
    saved: SavedAt,
}

/// What a file was when it was last read (16 S170, risk 7: only files that changed are read
/// again).
#[derive(Clone, Debug, PartialEq, Eq)]
struct FileState {
    size: u64,
    modified: Option<SystemTime>,
}

struct Seen {
    state: FileState,
    read: Result<(SavedFlow, FolderFacts), FlowFileError>,
}

#[derive(Default)]
struct State {
    folder: PathBuf,
    /// The readable folder files, in file name order.
    files: Vec<FolderItem>,
    /// Each file's last read, by file name.
    cache: HashMap<String, Seen>,
    /// A file with no `<saved>`: its modified time at its first read (Revision notes).
    first_times: HashMap<String, SavedAt>,
    skipped: Vec<Skipped>,
    /// The file states already noted in the log (16 S176, detail k).
    noted: HashSet<(String, u64, Option<SystemTime>)>,
}

/// The Action Library store.
pub struct ActionLibrary {
    state: Mutex<State>,
    version: String,
    places: Places,
    built_ins: Vec<SavedFlow>,
    note: Arc<dyn Fn(&str) + Send + Sync>,
    changed: Arc<dyn Fn() + Send + Sync>,
    clock: Arc<dyn Clock>,
}

impl ActionLibrary {
    /// `folder`: the Action Library folder (`DataFolders::action_library_dir`); it need not exist
    /// (made at the first write). `built_ins`: from `load_built_ins(STARTER)`. `note`: where the
    /// one log line of S176 goes (the app passes `log::warn!`; tests a recorder). `changed`:
    /// called after each change of the list, outside the lock (the app sends
    /// `Topic::ActionLibraryChanged`). `clock`: where a new `SavedAt` comes from. Reads the
    /// folder once.
    pub fn new(
        folder: PathBuf,
        program_version: String,
        places: Places,
        built_ins: Vec<SavedFlow>,
        note: Arc<dyn Fn(&str) + Send + Sync>,
        changed: Arc<dyn Fn() + Send + Sync>,
        clock: Arc<dyn Clock>,
    ) -> ActionLibrary {
        let library = ActionLibrary {
            state: Mutex::new(State {
                folder,
                ..State::default()
            }),
            version: program_version,
            places,
            built_ins,
            note,
            changed,
            clock,
        };
        let notes = {
            let mut state = library.lock();
            scan(&mut state)
        };
        library.send_notes(&notes);
        library
    }

    /// Built-in in 16 S208's order, then Mine, then Imported, each of these two newest first by
    /// `saved` (16 S154), then by name without case, then by file name. Rename, Edit Description
    /// and Replace keep an item's time, so they never move it. A folder file with no `<saved>`
    /// takes its file's modified time once, at its first read.
    pub fn items(&self) -> Vec<LibraryItem> {
        let state = self.lock();
        let mut out: Vec<LibraryItem> = self
            .built_ins
            .iter()
            .enumerate()
            .map(|(n, flow)| LibraryItem {
                key: ItemKey::BuiltIn(u32::try_from(n).unwrap_or(u32::MAX)),
                origin: ItemOrigin::BuiltIn,
                flow: flow.clone(),
                saved: None,
            })
            .collect();
        for origin in [ItemOrigin::Mine, ItemOrigin::Imported] {
            out.extend(sorted_group(&state, origin).into_iter().map(folder_row));
        }
        out
    }

    pub fn get(&self, key: &ItemKey) -> Option<LibraryItem> {
        match key {
            ItemKey::BuiltIn(n) => {
                let flow = self.built_ins.get(usize::try_from(*n).ok()?)?;
                Some(LibraryItem {
                    key: key.clone(),
                    origin: ItemOrigin::BuiltIn,
                    flow: flow.clone(),
                    saved: None,
                })
            }
            ItemKey::File(file) => {
                let state = self.lock();
                state.files.iter().find(|f| &f.file == file).map(folder_row)
            }
        }
    }

    /// Rows by shown name (13 S124, S176, S179): every item whose name equals `name` after
    /// cleaning, compared without case, in [`items`](Self::items) order. B and C answer
    /// `bad_args` listing them when there are several in Mine and Imported (16 S210).
    pub fn named(&self, name: &str) -> Vec<LibraryItem> {
        self.items()
            .into_iter()
            .filter(|item| same_name(&item.flow.name, name))
            .collect()
    }

    /// 16 S170 "read again when it gets focus": reads the folder again; true when the list
    /// changed (then `changed` runs). Each file of S176 is noted once per (file name, size,
    /// modified time), so focus after focus logs nothing new.
    pub fn reload(&self) -> bool {
        let (notes, changed) = {
            let mut state = self.lock();
            let before = state.files.clone();
            let notes = scan(&mut state);
            (notes, state.files != before)
        };
        self.send_notes(&notes);
        if changed {
            (self.changed)();
        }
        changed
    }

    /// The files left out on the last read (16 S176). The window says nothing of them; tests and
    /// `test.*` read it.
    pub fn skipped(&self) -> Vec<Skipped> {
        self.lock().skipped.clone()
    }

    /// The folder now (Show in Folder, 16 S171).
    pub fn folder(&self) -> PathBuf {
        self.lock().folder.clone()
    }

    /// One item's file; None for a built-in and for a key the folder doesn't hold.
    pub fn path_of(&self, key: &ItemKey) -> Option<PathBuf> {
        let ItemKey::File(file) = key else {
            return None;
        };
        let state = self.lock();
        state
            .files
            .iter()
            .any(|f| &f.file == file)
            .then(|| state.folder.join(file))
    }

    /// True when Mine holds `name` (cleaned, without case): C asks S183's question before
    /// calling [`save_to_mine`](Self::save_to_mine).
    pub fn mine_has(&self, name: &str) -> bool {
        let state = self.lock();
        in_group(&state, &[ItemOrigin::Mine], name, None)
    }

    /// 16 S178, S183, S205: adds `flow` (normalized here) to Mine and answers its key, to select
    /// it. `Ask` with the name taken: `Err(NameTaken)`. `Replace`: the Mine item of that name gets
    /// the new flow in its file and keeps its old `<saved>` time, so its place in Mine's order
    /// stays (S183). `KeepBoth`: "<name> (2)", "(3)", ... the next free in Mine. A new item (no
    /// clash, or `KeepBoth`) gets the clock's time now.
    pub fn save_to_mine(&self, flow: SavedFlow, clash: NameClash) -> Result<ItemKey, StoreError> {
        let mut flow = flow.normalized(&self.places);
        flow.texts = None;
        kept(&flow)?;
        let mut state = self.lock();
        let replaced = sorted_group(&state, ItemOrigin::Mine)
            .into_iter()
            .find(|f| same_name(&f.flow.name, &flow.name))
            .map(|f| (f.file.clone(), f.saved));
        let key = match (replaced, clash) {
            (Some(_), NameClash::Ask) => return Err(StoreError::NameTaken(flow.name)),
            (Some((file, saved)), NameClash::Replace) => {
                if !state.folder.join(&file).is_file() {
                    return self.gone(state);
                }
                self.write(&mut state, &file, &flow, ItemOrigin::Mine, saved)?;
                file
            }
            (Some(_), NameClash::KeepBoth) => {
                flow.name = numbered_name(&flow.name, &|n| {
                    in_group(&state, &[ItemOrigin::Mine], n, None)
                });
                self.add_file(&mut state, &flow, ItemOrigin::Mine)?
            }
            (None, _) => self.add_file(&mut state, &flow, ItemOrigin::Mine)?,
        };
        self.after_write(state);
        Ok(ItemKey::File(key))
    }

    /// 16 S173: a copy in Mine named "<name> (copy)", then "(copy 2)", ... the next free in Mine,
    /// with the same description, Level and boxes; works on Built-in, Imported and Mine. A
    /// built-in's texts are not copied (S165). The copy gets the clock's time now (S154: a
    /// duplicate goes on top). A folder item is read from its file, not the list; gone or no
    /// longer readable: `Gone` (16 S176, 13 S179).
    pub fn duplicate_to_mine(&self, key: &ItemKey) -> Result<ItemKey, StoreError> {
        let mut state = self.lock();
        let Some(item) = self.current(&state, key) else {
            return self.gone(state);
        };
        let mut flow = item.flow;
        flow.texts = None;
        flow.name = copy_name(&flow.name, &|n| {
            in_group(&state, &[ItemOrigin::Mine], n, None)
        });
        let file = self.add_file(&mut state, &flow, ItemOrigin::Mine)?;
        self.after_write(state);
        Ok(ItemKey::File(file))
    }

    /// 16 S172: one line, cut to 40 characters; Mine and Imported keep their group and their
    /// `<saved>` time. Built-in: `ReadOnly`. A name its group already holds for another item:
    /// `NameTaken` (Mine) or `NameInImported` (question A-Q11 a). Answers the item's key (it
    /// changes with the file name, question A-Q5 a).
    pub fn rename(&self, key: &ItemKey, name: &str) -> Result<ItemKey, StoreError> {
        let file = writable(key)?;
        let name = item_name(name);
        if name.is_empty() {
            return Err(StoreError::NoName);
        }
        let mut state = self.lock();
        let Some(item) = self.present(&state, file).cloned() else {
            return self.gone(state);
        };
        if in_group(&state, &[item.origin], &name, Some(file)) {
            return Err(match item.origin {
                ItemOrigin::Imported => StoreError::NameInImported(name),
                _ => StoreError::NameTaken(name),
            });
        }
        let mut flow = item.flow.clone();
        flow.name = name;
        let wanted = super::names::export_file_name(&flow.name);
        let new_file = if wanted.to_lowercase() == file.to_lowercase() {
            file.to_owned()
        } else {
            let names = folder_names(&state.folder);
            free_file_name(&flow.name, &|candidate| {
                names.contains(&candidate.to_lowercase())
            })
        };
        self.write(&mut state, &new_file, &flow, item.origin, item.saved)?;
        if new_file != *file {
            if let Err(e) = fs::remove_file(state.folder.join(file)) {
                let _ = fs::remove_file(state.folder.join(&new_file));
                return Err(disk(&state.folder.join(file), &e));
            }
        }
        self.after_write(state);
        Ok(ItemKey::File(new_file))
    }

    /// 16 S172: any length; the `<saved>` time is kept. Built-in: `ReadOnly`.
    pub fn describe(&self, key: &ItemKey, description: &str) -> Result<(), StoreError> {
        let file = writable(key)?;
        let mut state = self.lock();
        let Some(item) = self.present(&state, file).cloned() else {
            return self.gone(state);
        };
        let mut flow = item.flow;
        flow.description = description.to_owned();
        self.write(&mut state, file, &flow, item.origin, item.saved)?;
        self.after_write(state);
        Ok(())
    }

    /// 16 S174: removes the item's file (not to the Recycle Bin; the spec says "remove the item's
    /// file"). Built-in: `ReadOnly`. B asks first.
    pub fn delete(&self, key: &ItemKey) -> Result<(), StoreError> {
        let file = writable(key)?;
        let state = self.lock();
        if self.present(&state, file).is_none() {
            return self.gone(state);
        }
        let path = state.folder.join(file);
        if let Err(e) = fs::remove_file(&path) {
            if e.kind() == std::io::ErrorKind::NotFound {
                return self.gone(state);
            }
            return Err(disk(&path, &e));
        }
        self.after_write(state);
        Ok(())
    }

    /// 16 S185-S187: each path in turn; a readable one is added to Imported (normalized, `texts`
    /// dropped) with the next free "(2)", "(3)" when Imported or Mine holds its name, never
    /// asked; the rest are named in `refused`. Each added item gets the clock's time now (an
    /// imported file's own `<saved>`, if any, is not kept).
    pub fn import_files(&self, paths: &[PathBuf]) -> ImportReport {
        let mut report = ImportReport::default();
        let mut notes = Vec::new();
        let mut state = self.lock();
        for path in paths {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let refuse = |reason: &str| ImportError {
                file: file.clone(),
                sentence: format!("{file} can't be imported: {reason}."),
            };
            if !is_gflow_name(&file) {
                report.refused.push(ImportError {
                    file: file.clone(),
                    sentence: ONLY_GFLOW.to_owned(),
                });
                continue;
            }
            let read = match fs::read(path) {
                Ok(bytes) => read_bytes(&bytes),
                Err(e) => {
                    report.refused.push(refuse(&plain_reason(&e)));
                    continue;
                }
            };
            let mut flow = match read {
                Ok((flow, _)) => flow.normalized(&self.places),
                Err(error) => {
                    report.refused.push(refuse(&error.to_string()));
                    continue;
                }
            };
            flow.texts = None;
            if let Err(fault) = flow.check() {
                report
                    .refused
                    .push(refuse(&FlowFileError::from(fault).to_string()));
                continue;
            }
            flow.name = free_name(&flow.name, &|n| {
                in_group(&state, &[ItemOrigin::Imported, ItemOrigin::Mine], n, None)
            });
            match self.add_file(&mut state, &flow, ItemOrigin::Imported) {
                Ok(added) => {
                    report.added.push(ItemKey::File(added));
                    // Read at once, so the next file's name is free of this one too.
                    notes.extend(scan(&mut state));
                }
                Err(error) => report.refused.push(refuse(&error.to_string())),
            }
        }
        drop(state);
        self.send_notes(&notes);
        if !report.added.is_empty() {
            (self.changed)();
        }
        report
    }

    /// 16 S184: writes the item to `path` exactly as given (C's box adds `.gflow`), as
    /// `FileUse::Export` (no `<origin>`, no `<saved>`, no texts; OSC targets whole, Q4 a); works on a
    /// built-in. Answers the path written. A folder item is read from its file, not the list;
    /// gone or no longer readable: `Gone` (16 S176, 13 S179).
    pub fn export(&self, key: &ItemKey, path: &Path) -> Result<PathBuf, StoreError> {
        let state = self.lock();
        let Some(item) = self.current(&state, key) else {
            return self.gone(state);
        };
        drop(state);
        let text = write_gflow(&item.flow, FileUse::Export, &self.version);
        crate::module_file_io::write_bytes(path, text.as_bytes(), self.clock.as_ref())
            .map_err(|e| disk(path, &e.error))?;
        Ok(path.to_path_buf())
    }

    // ---- helpers ------------------------------------------------------------------------

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn send_notes(&self, notes: &[String]) {
        for line in notes {
            (self.note)(line);
        }
    }

    /// Reads the folder again after a write, then (outside the lock) notes and `changed`.
    fn after_write(&self, state: MutexGuard<'_, State>) {
        let _ = self.rescan(state);
        (self.changed)();
    }

    /// Reads the folder again; releases the lock, sends the notes; true when the list changed.
    fn rescan(&self, mut state: MutexGuard<'_, State>) -> bool {
        let before = state.files.clone();
        let notes = scan(&mut state);
        let changed = state.files != before;
        drop(state);
        self.send_notes(&notes);
        changed
    }

    /// The item's file went since the last read: the list is read again and the answer is
    /// `Gone`.
    fn gone<T>(&self, state: MutexGuard<'_, State>) -> Result<T, StoreError> {
        if self.rescan(state) {
            (self.changed)();
        }
        Err(StoreError::Gone)
    }

    /// The folder item `file`, when its file is still there.
    fn present<'s>(&self, state: &'s State, file: &str) -> Option<&'s FolderItem> {
        state
            .files
            .iter()
            .find(|f| f.file == file)
            .filter(|_| state.folder.join(file).is_file())
    }

    /// The item as it is now: a built-in from the program; a folder item read from its file
    /// again (not the list), None when the file went or can no longer be read.
    fn current(&self, state: &State, key: &ItemKey) -> Option<LibraryItem> {
        let ItemKey::File(file) = key else {
            return self.get(key);
        };
        let item = self.present(state, file)?;
        let bytes = fs::read(state.folder.join(file)).ok()?;
        let (flow, _) = read_bytes(&bytes).ok()?;
        Some(LibraryItem {
            flow,
            ..folder_row(item)
        })
    }

    /// A new folder file for `flow`, named from it, stamped with the clock's time now.
    fn add_file(
        &self,
        state: &mut State,
        flow: &SavedFlow,
        origin: ItemOrigin,
    ) -> Result<String, StoreError> {
        let names = folder_names(&state.folder);
        let file = free_file_name(&flow.name, &|candidate| {
            names.contains(&candidate.to_lowercase())
        });
        let saved = SavedAt::of(self.clock.now());
        self.write(state, &file, flow, origin, saved)?;
        Ok(file)
    }

    /// Writes one folder file through the one shared save (01 S242).
    fn write(
        &self,
        state: &mut State,
        file: &str,
        flow: &SavedFlow,
        origin: ItemOrigin,
        saved: SavedAt,
    ) -> Result<(), StoreError> {
        // Read again at the next scan, even if its size and time look the same.
        state.cache.remove(file);
        let path = state.folder.join(file);
        let text = write_gflow(flow, FileUse::Folder(origin, saved), &self.version);
        crate::module_file_io::write_bytes(&path, text.as_bytes(), self.clock.as_ref())
            .map_err(|e| disk(&path, &e.error))
    }
}

/// The row of a folder item.
fn folder_row(item: &FolderItem) -> LibraryItem {
    LibraryItem {
        key: ItemKey::File(item.file.clone()),
        origin: item.origin,
        flow: item.flow.clone(),
        saved: Some(item.saved),
    }
}

/// The file name of a key a write may change; a built-in is read-only.
fn writable(key: &ItemKey) -> Result<&str, StoreError> {
    match key {
        ItemKey::BuiltIn(_) => Err(StoreError::ReadOnly),
        ItemKey::File(file) => Ok(file),
    }
}

/// The rules of a kept flow, as the store's answers.
fn kept(flow: &SavedFlow) -> Result<(), StoreError> {
    match flow.check() {
        Ok(()) => Ok(()),
        Err(FlowFault::NoName) => Err(StoreError::NoName),
        Err(fault) => Err(StoreError::Broken(fault)),
    }
}

/// `library_build::write_problem`'s words for a file that couldn't be written or removed.
fn disk(path: &Path, error: &std::io::Error) -> StoreError {
    StoreError::Disk(write_problem(path, &plain_reason(error)))
}

/// True when an item of `origins` other than `except` (a file name) is called `name`.
fn in_group(state: &State, origins: &[ItemOrigin], name: &str, except: Option<&str>) -> bool {
    state.files.iter().any(|f| {
        origins.contains(&f.origin)
            && Some(f.file.as_str()) != except
            && same_name(&f.flow.name, name)
    })
}

/// One group's folder items in `items()` order.
fn sorted_group(state: &State, origin: ItemOrigin) -> Vec<&FolderItem> {
    let mut group: Vec<&FolderItem> = state.files.iter().filter(|f| f.origin == origin).collect();
    group.sort_by(|a, b| {
        b.saved
            .cmp(&a.saved)
            .then_with(|| clean_lower(&a.flow.name).cmp(&clean_lower(&b.flow.name)))
            .then_with(|| a.file.cmp(&b.file))
    });
    group
}

/// Every name in `folder`, lower-cased (a missing folder: none).
fn folder_names(folder: &Path) -> HashSet<String> {
    fs::read_dir(folder)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

/// The `*.gflow` files directly in `folder`, by name.
fn flow_files(folder: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(folder) else {
        return Vec::new();
    };
    rd.filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| is_gflow_name(name))
        .collect()
}

/// A file's bytes as a flow file: UTF-8 (a byte order mark accepted), else damaged.
fn read_bytes(bytes: &[u8]) -> Result<(SavedFlow, FolderFacts), FlowFileError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| FlowFileError::Damaged("it isn't UTF-8 text".to_owned()))?;
    read_gflow(text)
}

/// Reads the folder: only files whose size or modified time changed are read again. Answers the
/// log lines for files left out that weren't noted in this state before (16 S176).
fn scan(state: &mut State) -> Vec<String> {
    let mut names = flow_files(&state.folder);
    names.sort();
    let mut cache = std::mem::take(&mut state.cache);
    let mut files = Vec::new();
    let mut skipped = Vec::new();
    let mut notes = Vec::new();
    let mut kept_cache = HashMap::new();
    for name in names {
        let path = state.folder.join(&name);
        let meta = fs::metadata(&path).ok();
        let file_state = FileState {
            size: meta.as_ref().map_or(0, |m| m.len()),
            modified: meta.as_ref().and_then(|m| m.modified().ok()),
        };
        let seen = match cache.remove(&name) {
            Some(seen) if seen.state == file_state => seen,
            _ => Seen {
                state: file_state.clone(),
                read: match fs::read(&path) {
                    Ok(bytes) => read_bytes(&bytes),
                    Err(e) => Err(FlowFileError::Damaged(plain_reason(&e).into_owned())),
                },
            },
        };
        match &seen.read {
            Ok((flow, facts)) => {
                let saved = match facts.saved {
                    Some(saved) => saved,
                    None => *state
                        .first_times
                        .entry(name.clone())
                        .or_insert_with(|| SavedAt::of(file_state.modified.unwrap_or(UNIX_EPOCH))),
                };
                files.push(FolderItem {
                    file: name.clone(),
                    origin: facts.origin.unwrap_or(ItemOrigin::Imported),
                    flow: flow.clone(),
                    saved,
                });
            }
            Err(reason) => {
                let noted = (name.clone(), file_state.size, file_state.modified);
                if state.noted.insert(noted) {
                    notes.push(format!(
                        "Action Library: {name} can't be read: {}; it is left out of the list.",
                        reason.log_reason()
                    ));
                }
                skipped.push(Skipped {
                    file: name.clone(),
                    reason: reason.clone(),
                });
            }
        }
        kept_cache.insert(name, seen);
    }
    state.cache = kept_cache;
    state.files = files;
    state.skipped = skipped;
    notes
}
