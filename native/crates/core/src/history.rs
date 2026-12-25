// SPDX-License-Identifier: GPL-3.0-only

//! Tools > History without the window: the writer and
//! what the window shows and does for an entry
//! (describe, restore, tags, filters).
//!
//! Spec: 08-history-pack-automap S1-S27 (what is kept, store, limits) and
//! S38-S48 (Restore). History is for configuration only: callers record
//! saved changes here, never debug or screen-saver lines.
//!
//! No Qt and no Windows calls. Files go through [`HistoryFiles`] (a folder;
//! [`FolderFiles`] is the real one). Everything that belongs to another
//! subsystem (the open profile, module files, settings, the Device Library,
//! the plug-in names, Options limits, the local time zone) goes through
//! [`HistoryHost`]; the app implements it, tests use a recording fake.
//!
//! The writer is the old program's: a History store made with [`History::shared`]
//! starts a bounded program thread ([`crate::threads`]) when something is
//! queued, which writes the queue and ends after [`IDLE`] with nothing to
//! do; `flush` writes on the calling thread, a read waits (bounded) for the
//! writer, `close` stops it at quit. A store made with [`History::new`] has no
//! writer thread: `flush` and the reads write what is queued. Reads use the
//! incremental cache of the parsed lines (only what was appended since is parsed).
//!
//! Differences from the old program (reported on page 14): the window's row/word diff
//! (`text_diff`) is a UI matter and is not part of `describe`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::ThreadId;
use std::time::Duration;

use serde_json::{Map, Value};
use sha1::{Digest, Sha1};

use crate::clock::Clock;
use crate::fingerprint::history_picture_name;
use crate::history_modules::py_eq;
use crate::stores::{history_line, history_parse, history_unpack_text};
use crate::sync::Event;
use crate::threads::{self, ThreadHandle};

/// One History entry (a JSON object; unknown fields stay).
pub type Entry = Map<String, Value>;

/// The areas, in the order the files are read (`history.AREAS`).
pub const AREAS: [(&str, &str); 5] = [
    ("profile", "Profile"),
    ("modules", "Module files"),
    ("device-mapping-editor", "Device Mapping Editor"),
    ("settings", "Settings"),
    ("history", "History"),
];
pub const CLEARED_KIND: &str = "cleared";
pub const GROUP_KIND: &str = "group";
pub const RESTORE_KIND: &str = "restore";
/// Files outside Gremlin's folders a plugin changed through the host (15 S27): the entry's
/// sides are `{"files": [{"path", "exists", "sha256", "keptFile"?}]}`.
pub const PLUGIN_FILE_KIND: &str = "plugin-file";
/// The area name a plugin file entry shows.
pub const PLUGIN_FILE_AREA: &str = "Plugins";
pub const KEEP_DAYS: i64 = 90;
pub const MAX_MEGABYTES: i64 = 20;
/// Whole-profile copies kept per profile (the newest saves).
pub const SNAPSHOTS: usize = 20;
/// The writer ends after this long with nothing queued.
pub const IDLE: Duration = Duration::from_secs(1);
/// The longest a read or a flush waits for the writer.
pub const SETTLE: Duration = Duration::from_secs(2);

/// The longest one `flush` call lasts: [`SETTLE`] for each item it found queued, up to this (S24).
pub const FLUSH_CAP: Duration = Duration::from_secs(8);
/// How much of the end of the read text is kept to tell a rewritten file.
const TAIL: usize = 64;
pub const REFUSED_RUNNING: &str = "Stop the profile first, then clear History again.";
pub const LIBRARY_AREA: &str = "Device Library";
pub const LIBRARY_NOTE: &str =
    "Restoring puts back the Device Library's list and its configurations together.";
pub const CLEARED_NOTE: &str = "Everything in History before this point was deleted. \
Nothing before it can be restored or undone.";

/// Marks `made_by` gives a title (`history.BY_MARKS`; any other who is "(by who)").
fn by_mark(who: &str) -> String {
    match who {
        "api" => "(by API)".to_string(),
        other => format!("(by {other})"),
    }
}

fn area_name_of(area: &str) -> String {
    AREAS
        .iter()
        .find(|(a, _)| *a == area)
        .map(|(_, n)| (*n).to_string())
        .unwrap_or_else(|| area.to_string())
}

fn is_area(area: &str) -> bool {
    AREAS.iter().any(|(a, _)| *a == area)
}

thread_local! {
    static BY: RefCell<Option<String>> = const { RefCell::new(None) };
    static CAPTURE: RefCell<Option<Vec<Entry>>> = const { RefCell::new(None) };
}

/// Runs `f` with entries recorded on this thread marked as made by `who`
/// (`history.made_by`).
pub fn made_by<R>(who: &str, f: impl FnOnce() -> R) -> R {
    let previous = BY.with(|b| b.replace(Some(who.to_string())));
    let out = f();
    BY.with(|b| *b.borrow_mut() = previous);
    out
}

fn current_by() -> Option<String> {
    BY.with(|b| b.borrow().clone())
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---- files -------------------------------------------------------------------

/// The History folder: one `<area>.jsonl` per area and the kept pictures.
pub trait HistoryFiles: Send + Sync {
    /// The area file's bytes; `None` when it is not there.
    fn read_area(&self, area: &str) -> Option<Vec<u8>>;
    /// Its change time (ns) and size; `None` when it is not there (what the read
    /// cache uses to tell a changed file). The default knows none: the file is read whole each time.
    fn area_stat(&self, _area: &str) -> Option<(u128, u64)> {
        None
    }
    /// The area file's bytes from `offset` on; `None` when it is not there.
    fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
        let data = self.read_area(area)?;
        Some(data.get(offset..).unwrap_or_default().to_vec())
    }
    /// True when the file is not empty and does not end with a line end.
    fn ends_cut(&self, area: &str) -> bool;
    /// Appends text (making the folder when needed).
    fn append_area(&self, area: &str, text: &str) -> io::Result<()>;
    /// Replaces the file with these bytes (written safely).
    fn write_area(&self, area: &str, data: &[u8]) -> io::Result<()>;
    fn remove_area(&self, area: &str) -> io::Result<()>;
    fn area_size(&self, area: &str) -> u64;
    fn kept_read(&self, name: &str) -> Option<Vec<u8>>;
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()>;
    /// (name, size) of every file in the kept-files folder.
    fn kept_list(&self) -> Vec<(String, u64)>;
    fn kept_remove(&self, name: &str) -> io::Result<()>;
    /// The area file as a log line names it (`str(path)`).
    fn area_file(&self, area: &str) -> String {
        format!("{area}.jsonl")
    }
    /// `files_folder()`: the kept-files folder made (before a copy is kept).
    fn make_files_folder(&self) {}
}

mod files;
pub use files::FolderFiles;

mod describe;
mod describe_text;
mod filters;
mod helpers;
mod prune;
mod record;
mod restore;
mod store;
mod writer;

pub use filters::{matches, thing};
use helpers::*;
pub use helpers::{at_shown, shown_value, size_text};
pub use prune::{
    clear_area, is_kept_copy_name, kept_copy_whole, prune_area, prune_area_keeping, writable_line,
    Limit, PruneError, PruneStep, Unwritable,
};

#[cfg(test)]
mod facade_rules_tests;
#[cfg(test)]
mod tests;

// ---- what the app provides ----------------------------------------------------

/// What History needs from the rest of the program. Each method is the one
/// thing the old code reached into another module for.
pub trait HistoryHost: Send + Sync {
    /// Options > History: (days to keep, largest file in MB), already >= 1;
    /// `None` gives the defaults (90, 20).
    fn limits(&self) -> Option<(i64, i64)> {
        None
    }
    /// Seconds to add to a Unix time for local clock time (the time zone and
    /// daylight saving at that moment).
    fn local_offset(&self, at: f64) -> i64;
    fn profile_running(&self) -> bool {
        false
    }
    /// `PluginManager().tag_map[tag].name`; the tag itself when unknown.
    fn plugin_name(&self, tag: &str) -> String {
        tag.to_string()
    }
    /// `device_pack.module_text(doc, shown)`: a module file in the Device
    /// Pack's words. `shown` is the parts to show (`None`: all).
    fn module_text(&self, doc: &Entry, shown: Option<&[String]>) -> String;
    /// `settings_layout.entry_title(name, key)`.
    fn entry_title(&self, name: &str, key: &str) -> String;
    /// `settings_layout.shown_choice((section, group, name), value)`.
    fn shown_choice(&self, section: &str, group: &str, name: &str, value: &Value) -> String;
    /// `config.settings_history_title(keys)`.
    fn settings_history_title(&self, keys: &[String]) -> String;
    /// The Library's History text of one side.
    fn library_text(&self, side: Option<&Entry>) -> String;
    /// The Library's History restore of one side.
    fn restore_library(&self, entry: &Entry, side: Option<&Entry>) -> (bool, String);
    /// Puts back the files a plugin changed (kind `plugin-file`, 15 S27) as `which`
    /// ("before" or "after") has them; `kept` holds their copies.
    fn restore_plugin_files(
        &self,
        _entry: &Entry,
        _which: &str,
        _kept: &dyn KeptFiles,
    ) -> (bool, String) {
        (false, "These files can't be restored here.".into())
    }
    /// Puts the input back into the open profile.
    fn restore_input(&self, entry: &Entry, side: Option<&Entry>) -> (bool, String);
    /// The module file with its pictures (`kept` is History's
    /// kept copies; the restore is recorded by the module store itself).
    fn restore_module(&self, entry: &Entry, side: &Entry, kept: &dyn KeptFiles) -> (bool, String);
    /// The same restore as a part of a Device Library step: the message reads
    /// "<word> <folder>/<file>." ("Restored" or "Reapplied"). The default is
    /// `restore_module`'s own words.
    fn restore_module_in_library_step(
        &self,
        entry: &Entry,
        side: &Entry,
        kept: &dyn KeptFiles,
        _word: &str,
    ) -> (bool, String) {
        self.restore_module(entry, side, kept)
    }
    /// Restore of settings, step 1: every value worked out first (a value
    /// that can't be read is an error and nothing is applied).
    fn settings_values(
        &self,
        side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String>;
    /// An ordinary setting set (`Configuration.set`).
    fn set_setting(&self, section: &str, group: &str, name: &str, value: &Value);
    /// `signal.configChanged.emit()` after settings were put back.
    fn settings_changed(&self) {}
    /// Settings changed inside a group are saved (and so recorded) now.
    fn save_settings_now(&self) {}
    /// One write of an area file, for the activity log (`trace("SAVE", "History",
    /// "record", path, "ok" | "error")`); `path` as [`HistoryFiles::area_file`] names it.
    fn traced(&self, _path: &str, _ok: bool) {}
    /// A profile path as the entry names it equals another (`util.same_path`).
    fn same_path(&self, a: &str, b: &str) -> bool {
        a == b
    }
    fn file_exists(&self, path: &Path) -> bool;
    /// `util.is_inside(folder, util.profiles_dir())`.
    fn inside_profiles_dir(&self, folder: &Path) -> bool;
    /// Writes a profile copy as UTF-8 with a byte-order mark.
    fn write_profile_copy(&self, path: &Path, text: &str) -> io::Result<()>;
}

/// History's kept copies, as a restore reads them.
pub trait KeptFiles {
    /// The kept copy's bytes; `None` when gone or not whole.
    fn kept_file(&self, name: &str) -> Option<Vec<u8>>;
}

/// A callback for a setting that acts at once when put back
/// (`register_apply_now`): returns false for "set it as an ordinary setting".
pub type ApplyNow = Box<dyn Fn(&Value) -> bool + Send + Sync>;

// ---- the store --------------------------------------------------------------------

enum Item {
    Entry(Entry),
    Work(Box<dyn FnOnce(&History) + Send>),
}

/// What is waiting to be written, and how many items are not finished (queued or
/// being written: the old `unfinished_tasks`).
#[derive(Default)]
struct Queue {
    items: VecDeque<Item>,
    unfinished: usize,
    /// How many items were ever queued, and how many ever taken out to be written: a flush's
    /// mark is `pushed` at its call, and it is done once `popped` reaches it (S24).
    pushed: u64,
    popped: u64,
}

/// What the line cache knows of one area's file: the entries read, up to `offset`.
struct Read {
    /// (`st_mtime_ns`, `st_size`).
    stat: (u128, u64),
    offset: usize,
    tail: Vec<u8>,
    entries: Vec<Entry>,
}

struct Group {
    token: String,
    title: String,
    area: String,
    thread: ThreadId,
    items: Vec<Item>,
    extra: Entry,
}

/// The session's clean-up: what the writer does when it first starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cleanup {
    /// With the host's Options limits ([`HistoryHost::limits`]) and the store's clock.
    Host,
    /// Entries older than `oldest`, files past `limit` (as the caller worked them out).
    Given(f64, Limit),
    /// Done, or not wanted.
    Done,
}

/// An input of a profile: device id, input type, input id, mode.
pub type RunKey = (String, String, String, String);

/// The handle lock's state: a reentrant lock (the thread that holds it asks again without
/// waiting) handed out in turn, oldest waiter first. A writer that lets it go and asks again at
/// once waits behind a flush that was already waiting, so the flush gets it within its bound
/// while the writer goes on (S24).
#[derive(Default)]
struct Handle {
    owner: Option<ThreadId>,
    /// The waiting threads' tickets, oldest first.
    waiting: VecDeque<u64>,
    next: u64,
}

/// History's writer held one item past [`SETTLE`] (S24): an answer that needs the queue written
/// isn't known yet. The writer goes on; asking again later answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StillWriting;

impl StillWriting {
    /// What the user is told.
    pub const TEXT: &'static str = "History is still writing; try again in a moment.";
}

/// The History store.
pub struct History {
    files: Box<dyn HistoryFiles>,
    host: Arc<dyn HistoryHost>,
    clock: Arc<dyn Clock>,
    queue: Mutex<Queue>,
    not_empty: Condvar,
    all_done: Condvar,
    /// Who is writing an item, and who waits for it in turn.
    handle: Mutex<Handle>,
    handle_free: Condvar,
    writer_thread: Mutex<Option<ThreadId>>,
    /// This store as an `Arc`, for the writer thread (set by [`History::shared`]).
    me: Weak<History>,
    writer: Mutex<Option<ThreadHandle>>,
    stop: Arc<Event>,
    reads: Mutex<HashMap<String, Read>>,
    /// The areas whose file was last read with a byte that isn't UTF-8 replaced (H2).
    replaced: Mutex<HashSet<String>>,
    write: Mutex<()>,
    group: Mutex<Option<Group>>,
    closing: AtomicBool,
    /// The session's clean-up, run once when the writer first starts.
    cleanup: Mutex<Cleanup>,
    /// Bytes of area files parsed by the read cache (only what was appended is).
    parsed: AtomicU64,
    kept_now: Mutex<HashSet<String>>,
    seq: AtomicU64,
    written: Mutex<Vec<Box<dyn Fn() + Send>>>,
    cleared: Mutex<Vec<Box<dyn Fn() + Send>>>,
    apply_now: Mutex<HashMap<(String, String, String), ApplyNow>>,
    /// Inputs an Auto Mapping Tool run recorded as its group entry, by profile path: the next
    /// save of that profile writes no per-input entry for them (08 S140).
    run_marks: Mutex<HashMap<String, HashMap<RunKey, Value>>>,
}

/// What the window shows for an entry (`describe`), without the row diff.
#[derive(Debug, Clone, PartialEq)]
pub struct Described {
    pub title: String,
    pub when: String,
    pub area: String,
    pub danger: bool,
    pub before: String,
    pub after: String,
    pub can_restore_before: bool,
    pub can_restore_after: bool,
    pub note: String,
    pub effect: String,
    pub effect_after: String,
}

/// The result of [`History::restore`].
#[derive(Debug, Clone, PartialEq)]
pub struct RestoreResult {
    pub ok: bool,
    pub message: String,
    /// A profile copy outside the usual folders: asked first, nothing written.
    pub ask: bool,
}

impl KeptFiles for History {
    fn kept_file(&self, name: &str) -> Option<Vec<u8>> {
        let leaf = Path::new(name).file_name()?.to_string_lossy().into_owned();
        let data = self.files.kept_read(&leaf)?;
        whole(&leaf, &data).then_some(data)
    }
}

/// The kept copy is the content its name (the SHA-1 of it) says; a name that
/// isn't a content hash has nothing to check (`history._whole`).
fn whole(name: &str, data: &[u8]) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    !named_by_content(name) || hex::encode(Sha1::digest(data)) == stem
}

/// A kept copy named by its content: 40 lower-case hex before the first dot.
pub fn named_by_content(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    stem.len() == 40 && stem.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A History kept-copy name: 40 hex, then an optional extension of 1-10 letters or digits.
fn is_kept_name(name: &str) -> bool {
    let (stem, ext) = match name.split_once('.') {
        Some((s, e)) => (s, Some(e)),
        None => (name, None),
    };
    stem.len() == 40
        && stem.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && ext.is_none_or(|e| {
            (1..=10).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}
