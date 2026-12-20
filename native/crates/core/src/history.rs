// SPDX-License-Identifier: GPL-3.0-only

//! Tools > History without the window: the writer (`gremlin/history.py`) and
//! what the window shows and does for an entry (`gremlin/history_restore.py`:
//! describe, restore, tags, filters).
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
//! The writer is Python's: a History store made with [`History::shared`]
//! starts a bounded program thread ([`crate::threads`]) when something is
//! queued, which writes the queue and ends after [`IDLE`] with nothing to
//! do; `flush` writes on the calling thread, a read waits (bounded) for the
//! writer, `close` stops it at quit. A store made with [`History::new`] has no
//! writer thread: `flush` and the reads write what is queued. Reads use the
//! incremental cache of `_lines` (only what was appended since is parsed).
//!
//! Differences from Python (reported on page 14): the window's row/word diff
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
/// The writer ends after this long with nothing queued (`_IDLE`).
pub const IDLE: Duration = Duration::from_secs(1);
/// The longest a read or a flush waits for the writer (`_SETTLE`).
pub const SETTLE: Duration = Duration::from_secs(2);
/// How much of the end of the read text is kept to tell a rewritten file (`_TAIL`).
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
    /// Its change time (ns) and size; `None` when it is not there (the read cache's
    /// stat, `_lines`). The default knows none: the file is read whole each time.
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
    /// Replaces the file with text (written safely).
    fn write_area(&self, area: &str, text: &str) -> io::Result<()>;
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
    /// Which file the area file is (`st_ino`, `st_dev`): a file replaced under its name is
    /// read again from its start (`_lines`). `None`: not known (every read counts as the
    /// same file, as before).
    fn area_identity(&self, _area: &str) -> Option<(u128, u64)> {
        None
    }
}

mod files;
pub use files::{write_bytes as safe_write_bytes, FolderFiles};

// ---- what the app provides ----------------------------------------------------

/// What History needs from the rest of the program. Each method is the one
/// thing the Python code reaches into another module for.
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
    /// `device_library.history_text(side)`.
    fn library_text(&self, side: Option<&Entry>) -> String;
    /// `device_library.restore_history(entry, side)`.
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
    /// `_restore_input`: puts the input back into the open profile.
    fn restore_input(&self, entry: &Entry, side: Option<&Entry>) -> (bool, String);
    /// `_restore_module`: the module file with its pictures (`kept` is History's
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
    /// `_restore_settings`, step 1: every value worked out first (a value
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

// ---- Python-alike helpers --------------------------------------------------------

/// Python truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

use crate::py_repr::value_str as py_str_owner;

/// `str(v)`.
fn py_str(v: &Value) -> String {
    py_str_owner(v)
}

/// A value as History's Before and After show it (gripe 100): a switch reads Off / On, not
/// Python's False / True.
pub fn shown_value(v: &Value) -> String {
    match v {
        Value::Bool(true) => "On".to_owned(),
        Value::Bool(false) => "Off".to_owned(),
        other => py_str(other),
    }
}

/// "button" -> "Button".
fn capitalize_word(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// A property value as the action lines show it: a switch (stored as text, "True" or
/// "False") reads Off / On.
fn shown_property(value: &str) -> &str {
    match value {
        "True" | "true" => "On",
        "False" | "false" => "Off",
        other => other,
    }
}

/// `str(v or "")`.
fn py_or_empty(v: Option<&Value>) -> String {
    match v {
        Some(v) if truthy(v) => py_str(v),
        _ => String::new(),
    }
}

/// `_norm`: case, spacing and a GUID's braces don't matter.
fn norm(v: Option<&Value>) -> String {
    py_or_empty(v)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(['{', '}'])
        .to_lowercase()
}

/// `_id`: a device id for comparing.
fn id_of(v: Option<&Value>) -> String {
    norm(v).replace('-', "")
}

fn str_of<'a>(m: &'a Entry, key: &str) -> &'a str {
    m.get(key).and_then(Value::as_str).unwrap_or("")
}

fn obj(v: Option<&Value>) -> Option<&Entry> {
    v.and_then(Value::as_object)
}

/// A side the window reads as an object; any other type reads as not there.
fn side_of(v: Option<&Value>) -> Option<&Entry> {
    obj(v)
}

/// Python `round` (half to even) for display sizes.
fn py_round(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Python `float(v)` for a stored value: a number, a bool, or a string of
/// one (surrounding spaces allowed); None where Python would raise.
fn py_float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::String(s) => crate::pyfloat::python_float(s),
        _ => None,
    }
}

/// Python `int(v or 0)` for a stored count; 0 where Python would raise.
fn py_int_or_zero(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::Bool(b)) => i64::from(*b),
        Some(Value::String(s)) => crate::pyfloat::python_int(s).unwrap_or(0),
        _ => 0,
    }
}

/// Python `float(entry.get("at") or 0)`.
fn at_of(entry: &Entry) -> f64 {
    match entry.get("at") {
        Some(v) if truthy(v) => py_float(v).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Python `entry.get("at", 0)` read by `_when`: a missing `at` is 0, an
/// unreadable one is None (shown as "").
pub fn at_shown(entry: &Entry) -> Option<f64> {
    entry.get("at").map_or(Some(0.0), py_float)
}

// ---- local time -------------------------------------------------------------------

/// (year, month, day, hour, minute, second) of a Unix time shifted by `offset`.
fn civil(at: f64, offset: i64) -> Option<(i64, u32, u32, u32, u32, u32)> {
    if !at.is_finite() || at.abs() >= 1e11 {
        return None;
    }
    let secs = at.floor() as i64 + offset;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    Some((
        y,
        m,
        d,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
        (rem % 60) as u32,
    ))
}

fn days_of(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

// ---- the store --------------------------------------------------------------------

enum Item {
    Entry(Entry),
    Work(Box<dyn FnOnce(&History) + Send>),
}

/// What is waiting to be written, and how many items are not finished (queued or
/// being written: Python's `unfinished_tasks`).
#[derive(Default)]
struct Queue {
    items: VecDeque<Item>,
    unfinished: usize,
}

/// What `_lines` knows of one area's file: the entries read, up to `offset`.
struct Read {
    /// (`st_ino`, `st_dev`), then (`st_mtime_ns`, `st_size`): Python's `stat` tuple.
    identity: Option<(u128, u64)>,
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

/// The session's clean-up (`_prune_once`): what the writer does when it first starts.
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

/// The History store.
pub struct History {
    files: Box<dyn HistoryFiles>,
    host: Arc<dyn HistoryHost>,
    clock: Arc<dyn Clock>,
    queue: Mutex<Queue>,
    not_empty: Condvar,
    all_done: Condvar,
    /// Who is writing an item (`_handle_lock`, an `RLock`): the thread that holds it asks
    /// again without waiting.
    handle: Mutex<Option<ThreadId>>,
    handle_free: Condvar,
    writer_thread: Mutex<Option<ThreadId>>,
    /// This store as an `Arc`, for the writer thread (set by [`History::shared`]).
    me: Weak<History>,
    writer: Mutex<Option<ThreadHandle>>,
    stop: Arc<Event>,
    reads: Mutex<HashMap<String, Read>>,
    write: Mutex<()>,
    group: Mutex<Option<Group>>,
    closing: AtomicBool,
    /// The session's clean-up, run once when the writer first starts (`_prune_once`).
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
    pub closes_panes: bool,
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

/// A kept copy named by its content: 40 lower-case hex before the first dot (`_HASH_NAME`).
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

impl History {
    pub fn new(
        files: Box<dyn HistoryFiles>,
        host: Arc<dyn HistoryHost>,
        clock: Arc<dyn Clock>,
    ) -> History {
        History::build(files, host, clock, Weak::new())
    }

    /// A store with a writer thread (started when something is queued, ended when
    /// idle, stopped by [`History::close`]).
    pub fn shared(
        files: Box<dyn HistoryFiles>,
        host: Arc<dyn HistoryHost>,
        clock: Arc<dyn Clock>,
    ) -> Arc<History> {
        Arc::new_cyclic(|me| History::build(files, host, clock, me.clone()))
    }

    fn build(
        files: Box<dyn HistoryFiles>,
        host: Arc<dyn HistoryHost>,
        clock: Arc<dyn Clock>,
        me: Weak<History>,
    ) -> History {
        History {
            files,
            host,
            clock,
            queue: Mutex::new(Queue::default()),
            not_empty: Condvar::new(),
            all_done: Condvar::new(),
            me,
            writer: Mutex::new(None),
            stop: Arc::new(Event::new()),
            reads: Mutex::new(HashMap::new()),
            handle: Mutex::new(None),
            handle_free: Condvar::new(),
            writer_thread: Mutex::new(None),
            write: Mutex::new(()),
            group: Mutex::new(None),
            run_marks: Mutex::new(HashMap::new()),
            closing: AtomicBool::new(false),
            cleanup: Mutex::new(Cleanup::Host),
            parsed: AtomicU64::new(0),
            kept_now: Mutex::new(HashSet::new()),
            seq: AtomicU64::new(0),
            written: Mutex::new(Vec::new()),
            cleared: Mutex::new(Vec::new()),
            apply_now: Mutex::new(HashMap::new()),
        }
    }

    fn now(&self) -> f64 {
        self.clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }

    /// A 32-hex id (Python's `uuid4().hex` shape): unique per entry.
    fn new_id(&self) -> String {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        let mut h = Sha1::new();
        h.update(self.now().to_bits().to_le_bytes());
        h.update(n.to_le_bytes());
        h.update(format!("{:?}", std::thread::current().id()));
        h.update((self as *const History as usize).to_le_bytes());
        let mut id = hex::encode(h.finalize());
        id.truncate(32);
        id
    }

    // ---- recording -----------------------------------------------------------

    fn make(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> Entry {
        let mut e = Entry::new();
        e.insert("id".into(), self.new_id().into());
        e.insert(
            "at".into(),
            serde_json::Number::from_f64(self.now()).map_or(Value::Null, Value::Number),
        );
        let area = if is_area(area) { area } else { "settings" };
        e.insert("area".into(), area.into());
        e.insert("kind".into(), kind.into());
        let mut title = title.to_string();
        let who = current_by();
        if let Some(who) = &who {
            let mark = by_mark(who);
            if !title.ends_with(&mark) {
                title = format!("{title} {mark}");
            }
        }
        e.insert("title".into(), title.into());
        e.insert("subject".into(), subject);
        e.insert("before".into(), before);
        e.insert("after".into(), after);
        if let Some(who) = who {
            e.insert("by".into(), who.into());
        }
        e
    }

    /// Queues one entry; returns its id (`history.record`).
    pub fn record(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> String {
        let entry = self.make(area, title, subject, before, after, kind);
        let id = str_of(&entry, "id").to_string();
        let Some(item) = self.held(Item::Entry(entry)) else {
            return id;
        };
        self.enqueue(item);
        id
    }

    /// Writes an entry at once: for work `later` runs (`history.write_now`).
    pub fn write_now(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> String {
        let entry = self.make(area, title, subject, before, after, kind);
        let id = str_of(&entry, "id").to_string();
        let captured = CAPTURE.with(|c| {
            if let Some(held) = c.borrow_mut().as_mut() {
                held.push(entry.clone());
                true
            } else {
                false
            }
        });
        if !captured {
            self.append(&entry);
        }
        id
    }

    /// Runs `work` on the writer (the next `flush`), so the save stays quick.
    pub fn later(&self, work: impl FnOnce(&History) + Send + 'static) {
        let work: Box<dyn FnOnce(&History) + Send> = match current_by() {
            Some(who) => Box::new(move |h: &History| made_by(&who, || work(h))),
            None => Box::new(work),
        };
        let Some(item) = self.held(Item::Work(work)) else {
            return;
        };
        self.enqueue(item);
    }

    /// Queues `item` and wakes the writer; at quit it is written at once.
    fn enqueue(&self, item: Item) {
        if self.closing.load(Ordering::SeqCst) {
            self.handle_item(item);
            return;
        }
        {
            let mut q = lock(&self.queue);
            q.items.push_back(item);
            q.unfinished += 1;
        }
        self.not_empty.notify_all();
        self.wake_writer();
    }

    // ---- one action, one entry (10 S51, 08 S12a) ------------------------------------

    /// Opens a group named `title`; returns its token ("" when one is open:
    /// what this records joins that one, and `extra` is added to it).
    pub fn begin_group(&self, title: &str, area: &str, extra: Option<Entry>) -> String {
        let mut guard = lock(&self.group);
        if let Some(open) = guard.as_mut() {
            if let Some(extra) = extra {
                if open.thread == std::thread::current().id() {
                    let mut merged = extra;
                    for (k, v) in &open.extra {
                        merged.insert(k.clone(), v.clone());
                    }
                    open.extra = merged;
                }
            }
            return String::new();
        }
        let token = self.new_id();
        *guard = Some(Group {
            token: token.clone(),
            title: title.to_string(),
            area: area.to_string(),
            thread: std::thread::current().id(),
            items: Vec::new(),
            extra: extra.unwrap_or_default(),
        });
        token
    }

    /// Renames the open group `token` opened (its title is known only when the work is done).
    pub fn set_group_title(&self, token: &str, title: &str) {
        let mut guard = lock(&self.group);
        if let Some(g) = guard.as_mut() {
            if !token.is_empty() && g.token == token {
                g.title = title.to_string();
            }
        }
    }

    /// Notes inputs of the profile at `path` whose changes a group entry already holds, each
    /// with the actions the run left on it; [`Self::take_run_marks`] hands them to the save,
    /// which skips an input only while it still has those actions (an input edited again
    /// after the run is a change of its own).
    pub fn mark_run_inputs(&self, path: &str, marks: Vec<(RunKey, Value)>) {
        lock(&self.run_marks)
            .entry(path.to_string())
            .or_default()
            .extend(marks);
    }

    /// The inputs [`Self::mark_run_inputs`] noted for `path`, cleared by the call.
    pub fn take_run_marks(&self, path: &str) -> HashMap<RunKey, Value> {
        lock(&self.run_marks).remove(path).unwrap_or_default()
    }

    /// The group entry an Auto Mapping Tool run wrote: the one begun with `run` in its extra.
    /// Written by History's writer, so the queue is flushed first.
    pub fn run_entry(&self, run: &str) -> Option<Entry> {
        self.flush();
        self.entries(Some("profile"))
            .into_iter()
            .find(|e| e.get("run").and_then(Value::as_str) == Some(run))
    }

    /// Whether the run's entry can still be taken back: it is in History, can be restored to
    /// before, and no Restore to before it has been made yet (here or in the History window).
    pub fn can_undo_run(&self, run: &str) -> bool {
        let Some(entry) = self.run_entry(run) else {
            return false;
        };
        let id = str_of(&entry, "id").to_string();
        if !self.describe(&entry).can_restore_before {
            return false;
        }
        !self
            .entries(None)
            .iter()
            .any(|e| str_of(e, "of") == id && str_of(e, "restore") == "before")
    }

    /// Takes the run back: the entry's Restore to before this change (08 S97).
    pub fn undo_run(&self, run: &str) -> RestoreResult {
        if !self.can_undo_run(run) {
            return RestoreResult {
                ok: false,
                message: "This run can't be undone anymore.".into(),
                ask: false,
            };
        }
        match self.run_entry(run) {
            Some(entry) => self.restore(str_of(&entry, "id"), "before", true),
            None => RestoreResult {
                ok: false,
                message: "This run can't be undone anymore.".into(),
                ask: false,
            },
        }
    }

    /// The open group is no longer a restore's (a Restore that failed).
    pub fn drop_link(&self, token: &str) {
        let mut guard = lock(&self.group);
        if let Some(g) = guard.as_mut() {
            if !token.is_empty() && g.token == token {
                g.extra = Entry::new();
            }
        }
    }

    /// Ends the group `begin_group` opened; what it held is written as one entry.
    pub fn end_group(&self, token: &str) {
        let mine = {
            let guard = lock(&self.group);
            match guard.as_ref() {
                Some(g) if !token.is_empty() && g.token == token => {
                    g.thread == std::thread::current().id()
                }
                _ => return,
            }
        };
        if mine {
            self.host.save_settings_now();
        }
        let group = {
            let mut guard = lock(&self.group);
            match guard.as_ref() {
                Some(g) if g.token == token => guard.take(),
                _ => None,
            }
        };
        let Some(group) = group else { return };
        if !group.items.is_empty() || truthy(group.extra.get("of").unwrap_or(&Value::Null)) {
            self.later(move |h| h.write_group(group));
        }
    }

    /// Takes `item` into the open group when it is recorded on its thread;
    /// otherwise hands it back.
    fn held(&self, item: Item) -> Option<Item> {
        let mut guard = lock(&self.group);
        match guard.as_mut() {
            Some(g) if g.thread == std::thread::current().id() => {
                g.items.push(item);
                None
            }
            _ => Some(item),
        }
    }

    fn write_group(&self, group: Group) {
        let mut parts: Vec<Entry> = Vec::new();
        CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
        for item in group.items {
            match item {
                Item::Work(work) => work(self),
                Item::Entry(e) => CAPTURE.with(|c| {
                    if let Some(p) = c.borrow_mut().as_mut() {
                        p.push(e);
                    }
                }),
            }
        }
        if let Some(found) = CAPTURE.with(|c| c.borrow_mut().take()) {
            parts = found;
        }
        let extra = group.extra;
        let merge = |mut entry: Entry| {
            for (k, v) in &extra {
                entry.insert(k.clone(), v.clone());
            }
            entry
        };
        if parts.is_empty() {
            if truthy(extra.get("of").unwrap_or(&Value::Null)) {
                let e = self.make(
                    &group.area,
                    &group.title,
                    Value::Object(Entry::new()),
                    Value::Null,
                    Value::Null,
                    RESTORE_KIND,
                );
                self.append(&merge(e));
            }
            return;
        }
        if parts.len() == 1 {
            let mut entry = parts.remove(0);
            if !group.title.is_empty() {
                entry.insert("title".into(), group.title.into());
            }
            self.append(&merge(entry));
            return;
        }
        let e = self.group_entry(&group.area, &group.title, &parts);
        self.append(&merge(e));
    }

    /// One entry for several: before/after list each part's side.
    pub fn group_entry(&self, area: &str, title: &str, parts: &[Entry]) -> Entry {
        let side = |which: &str| -> Value {
            Value::Array(
                parts
                    .iter()
                    .map(|p| {
                        let mut m = Entry::new();
                        for key in ["area", "kind", "title", "subject"] {
                            m.insert(key.into(), p.get(key).cloned().unwrap_or(Value::Null));
                        }
                        m.insert("side".into(), p.get(which).cloned().unwrap_or(Value::Null));
                        Value::Object(m)
                    })
                    .collect(),
            )
        };
        let mut subject = Entry::new();
        subject.insert(
            "parts".into(),
            Value::Array(
                parts
                    .iter()
                    .map(|p| Value::String(py_or_empty(p.get("title"))))
                    .collect(),
            ),
        );
        let mut devices: Vec<Value> = Vec::new();
        for part in parts {
            if let Some(list) = obj(part.get("subject")).and_then(|s| s.get("devices")) {
                for dev in list.as_array().into_iter().flatten() {
                    if dev.is_object() && !devices.iter().any(|d| py_eq(d, dev)) {
                        devices.push(dev.clone());
                    }
                }
            }
        }
        if !devices.is_empty() {
            subject.insert("devices".into(), Value::Array(devices));
        }
        self.make(
            area,
            title,
            Value::Object(subject),
            side("before"),
            side("after"),
            GROUP_KIND,
        )
    }

    // ---- writing -----------------------------------------------------------------

    /// One item, written; a work item that panics is a log line (`_handle`).
    fn handle_item(&self, item: Item) {
        match item {
            Item::Work(work) => {
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self)));
                if run.is_err() {
                    log::error!("History: could not record a change");
                }
            }
            Item::Entry(e) => self.append(&e),
        }
    }

    /// The handle lock, waiting up to `timeout`; `Some(true)` when taken now,
    /// `Some(false)` when this thread held it already (a re-entry), `None` on timeout.
    fn take_handle(&self, timeout: Duration) -> Option<bool> {
        let me = std::thread::current().id();
        let state = lock(&self.handle);
        if *state == Some(me) {
            return Some(false);
        }
        let (mut state, timed_out) = self
            .handle_free
            .wait_timeout_while(state, timeout, |owner| owner.is_some())
            .unwrap_or_else(PoisonError::into_inner);
        if timed_out.timed_out() && state.is_some() {
            return None;
        }
        *state = Some(me);
        Some(true)
    }

    fn release_handle(&self, taken: bool) {
        if taken {
            *lock(&self.handle) = None;
            self.handle_free.notify_one();
        }
    }

    /// Writes one queued item, if there is one; false when the queue was empty.
    fn write_next(&self) -> bool {
        let item = {
            let mut q = lock(&self.queue);
            match q.items.pop_front() {
                Some(i) => i,
                None => return false,
            }
        };
        self.handle_item(item);
        let mut q = lock(&self.queue);
        q.unfinished = q.unfinished.saturating_sub(1);
        if q.unfinished == 0 {
            self.all_done.notify_all();
        }
        true
    }

    /// Writes every queued entry now, on this thread (at quit, in tests). Bounded:
    /// a writer stuck on one item never holds up quit (S24).
    pub fn flush(&self) {
        loop {
            let Some(guard) = self.take_handle(SETTLE) else {
                log::warn!("History: the writer is still busy; not waiting for it");
                return;
            };
            let more = self.write_next();
            self.release_handle(guard);
            if !more {
                return;
            }
        }
    }

    /// Before reading: what is queued gets written. While the writer runs it does
    /// that and this waits for it (bounded); with no writer it is written here.
    fn settle(&self) {
        let writer = lock(&self.writer).clone();
        let own = *lock(&self.writer_thread) == Some(std::thread::current().id());
        match writer {
            Some(w) if w.is_alive() && !own => {
                let q = lock(&self.queue);
                let (_q, timed_out) = self
                    .all_done
                    .wait_timeout_while(q, SETTLE, |q| q.unfinished > 0)
                    .unwrap_or_else(PoisonError::into_inner);
                if timed_out.timed_out() {
                    log::warn!("History: the writer is busy; listing what is written");
                }
            }
            _ => self.flush(),
        }
    }

    /// Starts the writer thread when there is none (`_wake_writer`). A store made by
    /// [`History::new`] has none: its queue is written by `flush` and the reads.
    fn wake_writer(&self) {
        let Some(me) = self.me.upgrade() else {
            return;
        };
        let mut writer = lock(&self.writer);
        if writer.as_ref().is_some_and(ThreadHandle::is_alive) {
            return;
        }
        self.stop.clear();
        let stop = threads::stop_on(&self.stop);
        let wake = {
            let this = Arc::clone(&me);
            Box::new(move || {
                let _g = lock(&this.queue);
                this.not_empty.notify_all();
            })
        };
        let stop_and_wake: threads::StopFn = Box::new(move || {
            stop();
            wake();
        });
        match threads::start("History", move || me.run_writer(), Some(stop_and_wake)) {
            Ok(handle) => *writer = Some(handle),
            Err(e) => log::warn!("History: could not start the writer: {e}"),
        }
    }

    /// The writer thread's loop (`_run`): the limits once, then the queue until
    /// nothing more comes.
    fn run_writer(&self) {
        *lock(&self.writer_thread) = Some(std::thread::current().id());
        self.prune_once();
        loop {
            let wait = if self.stop.is_set() {
                Duration::from_millis(50)
            } else {
                IDLE
            };
            if !self.wait_for_item(wait) {
                // Nothing more came: end. Decided under the lock a new writer is
                // started with, so an entry queued now is not left behind.
                let mut writer = lock(&self.writer);
                if lock(&self.queue).items.is_empty() {
                    *lock(&self.writer_thread) = None;
                    *writer = None;
                    return;
                }
                continue;
            }
            // Taken only under the handle lock, as flush() does: an item is never
            // held here while flush() writes later ones first (AUD-THREADS-06).
            let Some(guard) = self.take_handle(SETTLE) else {
                continue;
            };
            self.write_next();
            self.release_handle(guard);
        }
    }

    /// True once something is queued (left there), false after `timeout`.
    fn wait_for_item(&self, timeout: Duration) -> bool {
        let q = lock(&self.queue);
        if !q.items.is_empty() {
            return true;
        }
        let (q, _) = self
            .not_empty
            .wait_timeout(q, timeout)
            .unwrap_or_else(PoisonError::into_inner);
        !q.items.is_empty()
    }

    /// At quit: writes what is queued, and anything recorded from now on at once;
    /// waits (bounded) for a writer still writing. Never fails: quit goes on.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        self.flush();
        let writer = lock(&self.writer).clone();
        let own = *lock(&self.writer_thread) == Some(std::thread::current().id());
        if let Some(w) = writer.filter(|_| !own) {
            self.stop.set();
            {
                let _g = lock(&self.queue);
                self.not_empty.notify_all();
            }
            if !w.wait(SETTLE) {
                log::warn!("History: the writer did not end in time");
            }
        }
        self.flush();
    }

    /// Appends one line to the entry's area file (`_append`). A write that fails is a
    /// log line and an "error" trace, never an error out of the writer.
    pub fn append(&self, entry: &Entry) {
        let area = str_of(entry, "area").to_string();
        let path = self.files.area_file(&area);
        let ok = {
            let _w = lock(&self.write);
            // A line cut short by a crash: this entry starts on a line of its own.
            let cut = self.files.ends_cut(&area);
            let written = match writable_line(entry) {
                Ok(line) => {
                    let line = if cut { format!("\n{line}") } else { line };
                    self.files
                        .append_area(&area, &line)
                        .map_err(|e| e.to_string())
                }
                Err(mut e) => {
                    // Python's write of "\n" + line: the position counts the line end.
                    if cut {
                        e.start += 1;
                        e.end += 1;
                    }
                    Err(e.text())
                }
            };
            match written {
                Ok(()) => true,
                Err(e) => {
                    log::warn!("History: could not write {path}: {e}");
                    false
                }
            }
        };
        self.host.traced(&path, ok);
        if ok {
            let listeners = lock(&self.written);
            for l in listeners.iter() {
                l();
            }
        }
    }

    /// Told after each entry is written (the window's "N new changes").
    pub fn add_written_listener(&self, listener: impl Fn() + Send + 'static) {
        lock(&self.written).push(Box::new(listener));
    }

    /// Told after every clearing of History.
    pub fn add_cleared_listener(&self, listener: impl Fn() + Send + 'static) {
        lock(&self.cleared).push(Box::new(listener));
    }

    // ---- reading -----------------------------------------------------------------

    /// The file's entries, oldest first, from the read cache: only what was appended
    /// since is read and parsed; a file rewritten (clean-up) or replaced is read again
    /// (`_lines`, GL-041). A file system with no `area_stat` is read whole.
    fn lines(&self, area: &str) -> Vec<Entry> {
        let Some(now) = self.files.area_stat(area) else {
            return self.lines_fresh(area);
        };
        let identity = self.files.area_identity(area);
        // By the file's full name, as Python's `_read` (the folder can change).
        let key = self.files.area_file(area);
        let mut reads = lock(&self.reads);
        let known = reads
            .get(&key)
            .map(|k| (k.stat, k.offset, k.tail.clone(), k.identity));
        if let Some((stat, _, _, id)) = &known {
            if *stat == now && *id == identity {
                return reads
                    .get(&key)
                    .map(|k| k.entries.clone())
                    .unwrap_or_default();
            }
        }
        let (mut start, mut found) = (0usize, Vec::new());
        // The same file (Python's `known["stat"][:2] == now[:2]`), grown or not shrunk.
        if let Some((_, offset, _, id)) = &known {
            if *id == identity && now.1 as usize >= *offset {
                start = *offset;
                found = reads
                    .get(&key)
                    .map(|k| k.entries.clone())
                    .unwrap_or_default();
            }
        }
        let from = start.saturating_sub(TAIL);
        let Some(mut data) = self.files.read_area_from(area, from) else {
            reads.remove(&key);
            return Vec::new();
        };
        if start > 0 {
            // Still the same text up to where it was read last time?
            let head = start - from;
            let same = known
                .as_ref()
                .is_some_and(|(_, _, tail, _)| data.len() >= head && data[..head] == tail[..]);
            if same {
                data.drain(..head);
            } else {
                start = 0;
                found = Vec::new();
                let Some(all) = self.files.read_area_from(area, 0) else {
                    reads.remove(&key);
                    return Vec::new();
                };
                data = all;
            }
        }
        // Whole lines only: a line still being written (or cut by a crash) is read
        // again, with what comes after it, next time.
        let whole = data.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.parsed.fetch_add(whole as u64, Ordering::Relaxed);
        found.extend(history_parse(&String::from_utf8_lossy(&data[..whole])));
        let offset = start + whole;
        let mut tail = data[whole.saturating_sub(TAIL)..whole].to_vec();
        if start > 0 && tail.len() < TAIL {
            if let Some((_, _, old, _)) = &known {
                let mut joined = old.clone();
                joined.extend_from_slice(&tail);
                tail = joined;
            }
        }
        let keep_from = tail.len().saturating_sub(TAIL);
        let tail = tail[keep_from..].to_vec();
        let entries = found.clone();
        reads.insert(
            key,
            Read {
                identity,
                stat: now,
                offset,
                tail,
                entries,
            },
        );
        found
    }

    /// The file read whole, into new objects the caller may change (`fresh`).
    fn lines_fresh(&self, area: &str) -> Vec<Entry> {
        match self.files.read_area(area) {
            Some(data) => history_parse(&String::from_utf8_lossy(&data)),
            None => Vec::new(),
        }
    }

    /// Every entry (of one area, or all), newest first.
    pub fn entries(&self, area: Option<&str>) -> Vec<Entry> {
        self.settle();
        let mut found: Vec<Entry> = Vec::new();
        match area {
            Some(a) => found.extend(self.lines(a)),
            None => {
                for (a, _) in AREAS {
                    found.extend(self.lines(a));
                }
            }
        }
        found.sort_by(|a, b| at_of(b).total_cmp(&at_of(a)));
        found
    }

    pub fn entry(&self, entry_id: &str) -> Option<Entry> {
        self.entries(None)
            .into_iter()
            .find(|e| str_of(e, "id") == entry_id)
    }

    // ---- pictures ----------------------------------------------------------------

    /// Keeps a copy of a file's content (once per content); returns its name,
    /// "" when it can't be written (`history.keep_file`).
    pub fn keep_file(&self, content: &[u8], file_name: &str) -> String {
        let name = history_picture_name(content, file_name);
        self.files.make_files_folder();
        let have = self
            .files
            .kept_read(&name)
            .is_some_and(|d| whole(&name, &d));
        if !have && self.files.kept_write(&name, content).is_err() {
            return String::new();
        }
        lock(&self.kept_now).insert(name.clone());
        name
    }

    // ---- limits ------------------------------------------------------------------

    /// The session's clean-up, once (`_prune_once`); a failure is a log line.
    fn prune_once(&self) {
        let cleanup = std::mem::replace(&mut *lock(&self.cleanup), Cleanup::Done);
        let result = match cleanup {
            Cleanup::Host => {
                let (days, megabytes) = self.host.limits().unwrap_or((KEEP_DAYS, MAX_MEGABYTES));
                let oldest = self.now() - (i128::from(days) * 86_400) as f64;
                self.prune_with(oldest, Limit::Int(i128::from(megabytes) * 1024 * 1024))
            }
            Cleanup::Given(oldest, limit) => self.prune_with(oldest, limit),
            Cleanup::Done => Ok(()),
        };
        if let Err(e) = result {
            log::error!("History: pruning failed: {}", e.text());
        }
    }

    /// What the writer's first start does: `Some((oldest, limit))` cleans up with them,
    /// `None` not at all (the session's clean-up is done, or not wanted).
    pub fn set_session_cleanup(&self, cleanup: Option<(f64, Limit)>) {
        *lock(&self.cleanup) = match cleanup {
            Some((oldest, limit)) => Cleanup::Given(oldest, limit),
            None => Cleanup::Done,
        };
    }

    /// Drops entries older than the day limit, then the oldest until each file
    /// is under its size limit; then the kept files no entry needs.
    pub fn prune(&self) {
        let (days, megabytes) = self.host.limits().unwrap_or((KEEP_DAYS, MAX_MEGABYTES));
        let oldest = self.now() - (i128::from(days) * 86_400) as f64;
        if let Err(e) = self.prune_with(oldest, Limit::Int(i128::from(megabytes) * 1024 * 1024)) {
            log::error!("History: pruning failed: {}", e.text());
        }
    }

    /// `history.prune()` with its limits worked out: stops at the first file it can't
    /// write, as Python's raised (no kept file is removed then).
    pub fn prune_with(&self, oldest: f64, limit: Limit) -> Result<(), PruneError> {
        let mut needed: HashSet<String> = lock(&self.kept_now).clone();
        let _w = lock(&self.write);
        for (area, _) in AREAS {
            let Some(data) = self.files.read_area(area) else {
                continue;
            };
            let text_before = String::from_utf8_lossy(&data).into_owned();
            match prune_area(&text_before, oldest, limit) {
                PruneStep::Same(refs) => needed.extend(refs),
                PruneStep::Write(text, refs) => {
                    self.files.write_area(area, &text).map_err(PruneError::Os)?;
                    needed.extend(refs);
                }
                PruneStep::Fail(error) => return Err(PruneError::Unwritable(error)),
            }
        }
        for (name, _) in self.files.kept_list() {
            if !needed.contains(&name) {
                let _ = self.files.kept_remove(&name);
            }
        }
        Ok(())
    }

    // ---- Clear History (08 S12b) ---------------------------------------------------

    /// What Clear History would delete: (entries, bytes).
    pub fn summary(&self) -> (u64, u64) {
        self.settle();
        let mut count = 0;
        let mut size = 0;
        for (area, _) in AREAS {
            if self.files.read_area(area).is_none() {
                continue;
            }
            size += self.files.area_size(area);
            count += self.lines(area).iter().filter(|e| !is_cleared(e)).count() as u64;
        }
        size += self
            .files
            .kept_list()
            .iter()
            .filter(|(n, _)| is_kept_name(n))
            .map(|(_, s)| *s)
            .sum::<u64>();
        (count, size)
    }

    /// Deletes every entry and kept copy, then records one "History cleared"
    /// entry. Refused while a profile runs. Returns (ok, error, entries, bytes).
    pub fn clear_all(&self) -> (bool, String, u64, u64) {
        match self.clear_all_now(self.host.profile_running()) {
            Ok(result) => result,
            Err(e) => {
                log::error!("History: Clear History failed: {}", e.text());
                (false, e.text(), 0, 0)
            }
        }
    }

    /// `clear_all()` with whether a profile runs known: waits for the writer as long as it
    /// takes (Python's lock), deletes History's own files only, keeps the earlier "History
    /// cleared" entries, then records one. An entry Python couldn't encode stops it there
    /// (Python raised `UnicodeEncodeError`).
    pub fn clear_all_now(&self, running: bool) -> Result<(bool, String, u64, u64), Unwritable> {
        if running {
            return Ok((false, REFUSED_RUNNING.to_string(), 0, 0));
        }
        let (entries, bytes) = self.summary();
        let mut errors: Vec<String> = Vec::new();
        {
            let taken = loop {
                if let Some(taken) = self.take_handle(SETTLE) {
                    break taken;
                }
            };
            let _w = lock(&self.write);
            let mut cleared = || -> Result<(), Unwritable> {
                for (area, _) in AREAS {
                    let Some(data) = self.files.read_area(area) else {
                        continue;
                    };
                    let file = format!("{area}.jsonl");
                    let result = match clear_area(&String::from_utf8_lossy(&data))? {
                        Some(text) => self.files.write_area(area, &text),
                        None => self.files.remove_area(area),
                    };
                    if let Err(e) = result {
                        errors.push(format!("{file}: {e}"));
                    }
                }
                let kept: Vec<String> = self
                    .files
                    .kept_list()
                    .into_iter()
                    .map(|(name, _)| name)
                    .filter(|name| is_kept_name(name))
                    .collect();
                // `iterdir()` order: the folder's own, as `read_dir` gives it.
                for name in kept {
                    if let Err(e) = self.files.kept_remove(&name) {
                        errors.push(format!("{name}: {e}"));
                    }
                }
                Ok(())
            };
            let result = cleared();
            if result.is_ok() {
                lock(&self.kept_now).clear();
            }
            self.release_handle(taken);
            result?;
        }
        lock(&self.reads).clear();
        if !errors.is_empty() {
            let shown: Vec<String> = errors.iter().map(|e| crate::py_repr::str_repr(e)).collect();
            log::warn!(
                "History: not all of it could be cleared: [{}]",
                shown.join(", ")
            );
        }
        let mut subject = Entry::new();
        subject.insert("entries".into(), entries.into());
        subject.insert("bytes".into(), bytes.into());
        let e = self.make(
            "history",
            "History cleared",
            Value::Object(subject),
            Value::Null,
            Value::Null,
            CLEARED_KIND,
        );
        self.append(&e);
        for l in lock(&self.cleared).iter() {
            l();
        }
        Ok(if errors.is_empty() {
            (true, String::new(), entries, bytes)
        } else {
            (
                false,
                format!("Some of History couldn't be deleted: {}", errors.join("; ")),
                entries,
                bytes,
            )
        })
    }

    // ---- the writer, for the tests ------------------------------------------

    /// The entry `record` would queue (`_make`), not queued.
    pub fn make_entry(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> Entry {
        self.make(area, title, subject, before, after, kind)
    }

    /// True when the open group is `token` and this thread opened it (`end_group`'s
    /// `mine`: the settings changed in it are saved first).
    pub fn group_is_mine(&self, token: &str) -> bool {
        lock(&self.group).as_ref().is_some_and(|g| {
            !token.is_empty() && g.token == token && g.thread == std::thread::current().id()
        })
    }

    /// `_lines(area)`: one area file's entries, oldest first, from the read cache.
    pub fn area_lines(&self, area: &str) -> Vec<Entry> {
        self.lines(area)
    }

    /// `_settle()`: what is queued gets written before reading.
    pub fn settle_now(&self) {
        self.settle();
    }

    /// True while the writer thread runs (Python's `_writer is not None`).
    pub fn writer_running(&self) -> bool {
        lock(&self.writer)
            .as_ref()
            .is_some_and(ThreadHandle::is_alive)
    }

    /// Ends the writer now (it writes what is queued first), waiting up to `timeout`;
    /// the next entry starts a new one. False when it did not end in time.
    pub fn stop_writer(&self, timeout: Duration) -> bool {
        let Some(writer) = lock(&self.writer).clone() else {
            return true;
        };
        self.stop.set();
        {
            let _g = lock(&self.queue);
            self.not_empty.notify_all();
        }
        writer.wait(timeout)
    }

    /// At quit (`_closing`): entries recorded from now on are written at once. False
    /// queues them again (Python's flag, which its tests set back).
    pub fn set_closing(&self, closing: bool) {
        self.closing.store(closing, Ordering::SeqCst);
    }

    /// Bytes of area files the read cache has parsed (it parses only what was appended).
    pub fn parsed_bytes(&self) -> u64 {
        self.parsed.load(Ordering::Relaxed)
    }

    // ---- restore (history_restore.py) ----------------------------------------------

    /// Puts the setting back through `callback` (01 Q7, GL-115).
    pub fn register_apply_now(&self, key: (&str, &str, &str), callback: ApplyNow) {
        lock(&self.apply_now).insert(
            (key.0.to_string(), key.1.to_string(), key.2.to_string()),
            callback,
        );
    }

    fn apply_at_once(&self, section: &str, group: &str, name: &str, value: &Value) -> bool {
        let map = lock(&self.apply_now);
        map.get(&(section.to_string(), group.to_string(), name.to_string()))
            .is_some_and(|cb| cb(value))
    }

    /// `_when`: "2026-10-09 19:47" in local time, "" when it can't be shown.
    pub fn when(&self, at: impl Into<Option<f64>>) -> String {
        let Some(at) = at.into() else {
            return String::new();
        };
        match civil(at, self.host.local_offset(at)) {
            Some((y, mo, d, h, mi, _)) => format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}"),
            None => String::new(),
        }
    }

    /// `_time`: "19:47".
    pub fn time(&self, at: impl Into<Option<f64>>) -> String {
        let Some(at) = at.into() else {
            return String::new();
        };
        match civil(at, self.host.local_offset(at)) {
            Some((_, _, _, h, mi, _)) => format!("{h:02}:{mi:02}"),
            None => String::new(),
        }
    }

    /// `_day`: "Today", "Yesterday" or "2026-10-09".
    pub fn day(&self, at: impl Into<Option<f64>>) -> String {
        let Some(at) = at.into() else {
            return String::new();
        };
        let Some((y, m, d, ..)) = civil(at, self.host.local_offset(at)) else {
            return String::new();
        };
        let now = self.now();
        let Some((ty, tm, td, ..)) = civil(now, self.host.local_offset(now)) else {
            return String::new();
        };
        let (day, today) = (days_of(y, m, d), days_of(ty, tm, td));
        if day == today {
            "Today".into()
        } else if day == today - 1 {
            "Yesterday".into()
        } else {
            format!("{y:04}-{m:02}-{d:02}")
        }
    }

    fn unpacked(&self, side: Option<&Value>) -> Option<String> {
        let packed = side_of(side).and_then(|s| s.get("packed"));
        let text = match packed {
            Some(Value::String(s)) => s.as_str(),
            Some(v) if !truthy(v) => "",
            None => "",
            // A non-string "packed" can't be unpacked.
            Some(_) => return None,
        };
        history_unpack_text(text).ok().flatten()
    }

    pub fn title_of(&self, entry: &Entry) -> String {
        let keys = obj(entry.get("subject")).and_then(|s| s.get("keys"));
        if str_of(entry, "area") == "settings" {
            if let Some(Value::Array(list)) = keys {
                if !list.is_empty() {
                    let names: Vec<String> = list.iter().map(py_str).collect();
                    return self.host.settings_history_title(&names);
                }
            }
        }
        match entry.get("title") {
            None => String::new(),
            Some(v) => py_str(v),
        }
    }

    fn settings_text(&self, side: Option<&Value>) -> String {
        let Some(side) = side_of(side) else {
            return String::new();
        };
        side.iter()
            .map(|(key, value)| {
                let parts: Vec<&str> = key.split('/').collect();
                let shown = if parts.len() == 3 {
                    self.host.shown_choice(parts[0], parts[1], parts[2], value)
                } else {
                    shown_value(value)
                };
                let leaf = key.rsplit('/').next().unwrap_or(key);
                format!("{}: {shown}", self.host.entry_title(leaf, key))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn module_text(&self, side: Option<&Value>, parts: &[String]) -> String {
        let Some(side) = side_of(side) else {
            return "No file.".into();
        };
        let Some(text) = side.get("text").filter(|t| !t.is_null()) else {
            return "No file.".into();
        };
        let Ok(Value::Object(doc)) = crate::pyjson::parse(&py_str(text)) else {
            return "Can't be read.".into();
        };
        let shown: Option<Vec<String>> = if parts.is_empty() {
            None
        } else {
            Some(
                parts
                    .iter()
                    .filter(|k| doc.contains_key(*k))
                    .cloned()
                    .collect(),
            )
        };
        let out = self.host.module_text(&doc, shown.as_deref());
        if out.is_empty() {
            "Not set.".into()
        } else {
            out
        }
    }

    fn plugin_label(&self, tag: &str) -> String {
        self.host.plugin_name(tag)
    }

    fn input_text(&self, doc: Option<&Value>) -> String {
        let doc = match doc {
            Some(d) if truthy(d) => d,
            _ => return "No actions.".into(),
        };
        let Some(map) = doc.as_object() else {
            return "Can't be read.".into();
        };
        let blocks = match map.get("actions") {
            None => Vec::new(),
            Some(Value::Array(a)) => a.clone(),
            Some(v) if !truthy(v) => Vec::new(),
            Some(_) => return "Can't be read.".into(),
        };
        let Some(input) = map.get("input").and_then(Value::as_str) else {
            return "Can't be read.".into();
        };
        let Ok(node_doc) = roxmltree::Document::parse(input) else {
            return "Can't be read.".into();
        };
        let mut docs = Vec::new();
        for block in &blocks {
            let Some(text) = block.as_str() else {
                return "Can't be read.".into();
            };
            match roxmltree::Document::parse(text) {
                Ok(d) => docs.push(d),
                Err(_) => return "Can't be read.".into(),
            }
        }
        let mut actions: HashMap<String, roxmltree::Node> = HashMap::new();
        for d in &docs {
            let root = d.root_element();
            actions.insert(root.attribute("id").unwrap_or("").to_lowercase(), root);
        }
        let mut lines = Vec::new();
        for config in elem_children(node_doc.root_element(), "action-configuration") {
            let root_id = child_text(config, "root-action").trim().to_lowercase();
            if let Some(node) = actions.get(&root_id) {
                self.action_lines(*node, &actions, 0, &mut lines);
            }
        }
        if lines.is_empty() {
            "No actions.".into()
        } else {
            lines.join("\n")
        }
    }

    fn action_lines(
        &self,
        node: roxmltree::Node,
        actions: &HashMap<String, roxmltree::Node>,
        depth: usize,
        out: &mut Vec<String>,
    ) {
        // Gripe 100: plain words. A Map to vJoy reads "vJoy 1 · Button 3" (device, then the
        // control it sends to); every other setting reads its name and a value, with a
        // switch as Off / On.
        let mut props = Vec::new();
        let (mut vjoy_device, mut vjoy_type, mut vjoy_input) = (None, None, None);
        for prop in elem_children(node, "property") {
            let name = child_text(prop, "name").trim().to_string();
            if name == "action-label" || name == "activation-mode" || name.is_empty() {
                continue;
            }
            let value = child_text(prop, "value").trim().to_string();
            match name.as_str() {
                "vjoy-device-id" => vjoy_device = Some(value),
                "vjoy-input-type" => vjoy_type = Some(value),
                "vjoy-input-id" => vjoy_input = Some(value),
                _ => props.push(format!(
                    "{} {}",
                    name.replace('-', " "),
                    shown_property(&value)
                )),
            }
        }
        if vjoy_device.is_some() || vjoy_type.is_some() || vjoy_input.is_some() {
            let mut target = String::new();
            if let Some(device) = &vjoy_device {
                target = format!("vJoy {device}");
            }
            if vjoy_type.is_some() || vjoy_input.is_some() {
                let kind = vjoy_type
                    .as_deref()
                    .map(capitalize_word)
                    .unwrap_or_default();
                let input = vjoy_input.as_deref().unwrap_or_default();
                let control = format!("{kind} {input}").trim().to_owned();
                target = if target.is_empty() {
                    control
                } else {
                    format!("{target} \u{b7} {control}")
                };
            }
            props.insert(0, target);
        }
        let mut line =
            "  ".repeat(depth) + &self.plugin_label(node.attribute("type").unwrap_or(""));
        if !props.is_empty() {
            line += &format!(" ({})", props.join(", "));
        }
        out.push(line);
        if depth > 100 {
            return;
        }
        for element in node.descendants().skip(1).filter(|n| n.is_element()) {
            let text = elem_text(element).trim().to_lowercase();
            if is_uuid(&text) {
                if let Some(next) = actions.get(&text) {
                    self.action_lines(*next, actions, depth + 1, out);
                }
            }
        }
    }

    fn parts_of(&self, entry: &Entry) -> Vec<Entry> {
        let empty = Vec::new();
        let befores = entry
            .get("before")
            .and_then(Value::as_array)
            .unwrap_or(&empty);
        let afters = entry
            .get("after")
            .and_then(Value::as_array)
            .unwrap_or(&empty);
        befores
            .iter()
            .zip(afters)
            .filter_map(|(first, second)| {
                let (first, second) = (first.as_object()?, second.as_object()?);
                let mut m = Entry::new();
                m.insert("id".into(), entry.get("id").cloned().unwrap_or(Value::Null));
                m.insert("at".into(), entry.get("at").cloned().unwrap_or(Value::Null));
                for key in ["area", "kind", "title", "subject"] {
                    m.insert(key.into(), first.get(key).cloned().unwrap_or(Value::Null));
                }
                m.insert(
                    "before".into(),
                    first.get("side").cloned().unwrap_or(Value::Null),
                );
                m.insert(
                    "after".into(),
                    second.get("side").cloned().unwrap_or(Value::Null),
                );
                Some(m)
            })
            .collect()
    }

    fn is_library(&self, entry: &Entry) -> bool {
        match str_of(entry, "kind") {
            "library" => true,
            GROUP_KIND => self
                .parts_of(entry)
                .iter()
                .any(|p| str_of(p, "kind") == "library"),
            _ => false,
        }
    }

    pub fn area_label(&self, entry: &Entry) -> String {
        if self.is_library(entry) {
            return LIBRARY_AREA.into();
        }
        if str_of(entry, "kind") == PLUGIN_FILE_KIND {
            return PLUGIN_FILE_AREA.into();
        }
        area_name_of(&py_or_empty(entry.get("area")))
    }

    /// What the window shows for an entry, and what can be put back.
    pub fn describe(&self, entry: &Entry) -> Described {
        let kind = str_of(entry, "kind");
        let area = str_of(entry, "area");
        let before = entry.get("before");
        let after = entry.get("after");
        let note: String;
        let mut panes = false;
        let mut danger = false;
        let texts: (String, String);
        let can: (bool, bool);
        if kind == CLEARED_KIND {
            let subject = obj(entry.get("subject"));
            let num = |k: &str| py_int_or_zero(subject.and_then(|s| s.get(k)));
            let count = num("entries");
            let deleted = format!(
                "{count} change{} and {} of kept copies deleted.",
                if count == 1 { "" } else { "s" },
                size_text(num("bytes"))
            );
            texts = (deleted.clone(), deleted);
            can = (false, false);
            note = CLEARED_NOTE.into();
            danger = true;
        } else if kind == GROUP_KIND {
            let parts: Vec<Described> = self
                .parts_of(entry)
                .iter()
                .map(|p| self.describe(p))
                .collect();
            let join = |which: fn(&Described) -> &String| {
                parts
                    .iter()
                    .map(|p| format!("{}\n{}", p.title, which(p)))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            };
            texts = (join(|p| &p.before), join(|p| &p.after));
            can = (
                parts.iter().any(|p| p.can_restore_before),
                parts.iter().any(|p| p.can_restore_after),
            );
            note = if self.is_library(entry) {
                LIBRARY_NOTE.into()
            } else {
                "Puts back every part of it at once.".into()
            };
            panes = parts.iter().any(|p| p.closes_panes);
        } else if area == "profile" && kind == "input" {
            texts = (self.input_text(before), self.input_text(after));
            can = (true, true);
            note = "Goes back into the open profile. Save the profile to keep it.".into();
            panes = true;
        } else if area == "profile" && kind == "section" {
            let show = |v: Option<&Value>| match v {
                Some(v) if truthy(v) => py_str(v),
                _ => "Not in the profile.".to_string(),
            };
            texts = (show(before), show(after));
            can = (false, false);
            note =
                "To put this back, use Restore on the profile's save above it in the list.".into();
        } else if kind == PLUGIN_FILE_KIND {
            texts = (plugin_files_text(before), plugin_files_text(after));
            can = (
                plugin_files_restorable(before),
                plugin_files_restorable(after),
            );
            note = "Restoring writes the files right away. A copy of what it replaces is kept \
in the plugin's backups folder first."
                .into();
        } else if area == "profile" {
            let size: Vec<usize> = [before, after]
                .iter()
                .map(|s| self.unpacked(*s).map_or(0, |t| t.chars().count()))
                .collect();
            let show = |n: usize| {
                if n > 0 {
                    format!("The whole profile ({} KB).", py_round(n as f64 / 1024.0))
                } else {
                    "Not kept.".to_string()
                }
            };
            texts = (show(size[0]), show(size[1]));
            can = (size[0] > 0, size[1] > 0);
            note = "Restoring writes a copy next to the profile. Open it with File › Load Profile."
                .into();
        } else if area == "settings" {
            texts = (self.settings_text(before), self.settings_text(after));
            can = (
                side_of(before).is_some_and(|s| !s.is_empty()),
                side_of(after).is_some_and(|s| !s.is_empty()),
            );
            note = "Restoring saves it right away.".into();
        } else if kind == "library" {
            let (b, a) = (side_of(before), side_of(after));
            texts = (self.host.library_text(b), self.host.library_text(a));
            can = (b.is_some(), a.is_some());
            note = LIBRARY_NOTE.into();
        } else {
            let parts: Vec<String> = match obj(entry.get("subject")).and_then(|s| s.get("parts")) {
                Some(Value::Array(a)) => a.iter().map(py_str).collect(),
                _ => Vec::new(),
            };
            texts = (
                self.module_text(before, &parts),
                self.module_text(after, &parts),
            );
            let has = |s: Option<&Value>| {
                side_of(s).is_some_and(|m| m.get("text").is_some_and(|t| !t.is_null()))
            };
            can = (has(before), has(after));
            note = "Restoring saves it right away, with its images.".into();
        }
        let effect = self.effect(entry, "before", can.0);
        let effect_after = self.effect(entry, "after", can.1);
        Described {
            title: self.title_of(entry),
            when: self.when(at_shown(entry)),
            area: self.area_label(entry),
            danger,
            before: texts.0,
            after: texts.1,
            can_restore_before: can.0,
            can_restore_after: can.1,
            note,
            closes_panes: panes,
            effect,
            effect_after,
        }
    }

    fn thing_words(&self, entry: &Entry) -> String {
        let kind = str_of(entry, "kind");
        let area = str_of(entry, "area");
        let subject = obj(entry.get("subject")).cloned().unwrap_or_default();
        let name_or = |key: &str, default: &str| {
            let v = py_or_empty(subject.get(key));
            if v.is_empty() {
                default.to_string()
            } else {
                v
            }
        };
        if area == "profile" && kind == "input" {
            return format!(
                "this input's actions in {}",
                name_or("profileName", "the profile")
            );
        }
        if area == "profile" {
            return name_or("profileName", "the profile");
        }
        if area == "settings" {
            let keys: Vec<String> = match subject.get("keys") {
                Some(Value::Array(a)) => a.iter().map(py_str).collect(),
                _ => Vec::new(),
            };
            let names: Vec<String> = keys
                .iter()
                .map(|k| self.host.entry_title(k.rsplit('/').next().unwrap_or(k), k))
                .collect();
            return if names.len() == 1 {
                format!("the setting {}", names[0])
            } else if names.is_empty() {
                "these settings".into()
            } else {
                format!("the settings {}", names.join(", "))
            };
        }
        if kind == "library" {
            return "the Device Library's setups and files this change touched".into();
        }
        let mut device = py_or_empty(subject.get("device"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if device.is_empty() {
            let file = py_or_empty(subject.get("fileName"));
            if !file.is_empty() {
                device = Path::new(&file)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
            }
        }
        if device.is_empty() {
            "the module file".into()
        } else {
            format!("{device}'s module file")
        }
    }

    fn effect(&self, entry: &Entry, which: &str, can: bool) -> String {
        let kind = str_of(entry, "kind");
        let area = str_of(entry, "area");
        if kind == CLEARED_KIND {
            return "There's nothing to restore, because History before this point was deleted."
                .into();
        }
        if area == "profile" && kind == "section" {
            return "This part can't be restored on its own. Restore the profile's \
save above it in the list."
                .into();
        }
        if !can {
            return format!("There's no version from {which} this change to restore.");
        }
        if kind == PLUGIN_FILE_KIND {
            return format!(
                "Puts the files this change touched back as they were {which} it and writes \
them right away. A copy of what they hold now is kept first."
            );
        }
        let when = format!("as it was {which} this change");
        if kind == GROUP_KIND {
            return format!(
                "Puts back all {} parts of this change, {when}, at once.",
                self.parts_of(entry).len()
            );
        }
        let thing = self.thing_words(entry);
        if area == "profile" && kind == "input" {
            return format!(
                "Puts {thing} back {when}, into the open profile. Save the profile to keep it."
            );
        }
        if area == "profile" {
            return format!(
                "Writes {thing} {when} as a copy next to it, to open with File › Load \
Profile. The profile itself isn't changed."
            );
        }
        if area == "settings" {
            return format!("Sets {thing} back {when} and saves it right away.");
        }
        if kind == "library" {
            return format!(
                "Puts {thing} back {when} and saves it right away. Later changes stay."
            );
        }
        format!("Puts {thing} back {when}, with its images, and saves it right away.")
    }

    // ---- restore ---------------------------------------------------------------------

    fn profile_path(entry: &Entry) -> PathBuf {
        let p = py_or_empty(obj(entry.get("subject")).and_then(|s| s.get("profile")));
        PathBuf::from(if p.is_empty() {
            "profile.xml".into()
        } else {
            p
        })
    }

    fn restore_profile(&self, entry: &Entry, side: Option<&Value>, which: &str) -> (bool, String) {
        let Some(text) = self.unpacked(side).filter(|t| !t.is_empty()) else {
            return (
                false,
                "That version of the profile isn't kept anymore.".into(),
            );
        };
        let original = Self::profile_path(entry);
        let at = at_of(entry);
        let stamp = civil(at, self.host.local_offset(at))
            .map(|(y, mo, d, h, mi, s)| format!("{y:04}-{mo:02}-{d:02} {h:02}.{mi:02}.{s:02}"))
            .unwrap_or_default();
        let stem = original
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let suffix = original
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        // Its own name: Before and After (and two saves in one second) never
        // overwrite each other or another file.
        let base = format!("{stem} (history {stamp} {which})");
        let mut copy = original.with_file_name(format!("{base}{suffix}"));
        let mut number = 2;
        while self.host.file_exists(&copy) {
            copy = original.with_file_name(format!("{base} {number}{suffix}"));
            number += 1;
        }
        if let Err(e) = self.host.write_profile_copy(&copy, &text) {
            return (false, format!("It couldn't be restored: {e}"));
        }
        (
            true,
            format!(
                "Written as {}. Open it with File › Load Profile. It stays next to the \
profile until you delete it.",
                copy.display()
            ),
        )
    }

    /// AD6: the folders a profile Restore of this entry would write into that
    /// are neither the profiles folder nor the profile's own folder.
    fn outside_folders(&self, entry: &Entry) -> Vec<PathBuf> {
        let items: Vec<Entry> = if str_of(entry, "kind") == GROUP_KIND {
            self.parts_of(entry)
        } else {
            vec![entry.clone()]
        };
        let mut found: Vec<PathBuf> = Vec::new();
        for item in items {
            if str_of(&item, "area") != "profile" || str_of(&item, "kind") == "input" {
                continue;
            }
            let original = Self::profile_path(&item);
            let folder = original.parent().map(Path::to_path_buf).unwrap_or_default();
            if self.host.file_exists(&original) || self.host.inside_profiles_dir(&folder) {
                continue;
            }
            if !found.contains(&folder) {
                found.push(folder);
            }
        }
        found
    }

    fn restore_settings(&self, side: Option<&Entry>) -> (bool, String) {
        // Every value is worked out first: one that can't be read puts back nothing.
        let values = match self.host.settings_values(side) {
            Ok(v) => v,
            Err(message) => return (false, message),
        };
        for (section, group, name, value) in &values {
            if !self.apply_at_once(section, group, name, value) {
                self.host.set_setting(section, group, name, value);
            }
        }
        self.host.settings_changed();
        (true, "Settings restored.".into())
    }

    fn restore_group(&self, entry: &Entry, which: &str) -> (bool, String) {
        let mut parts = self.parts_of(entry);
        if which == "before" {
            parts.reverse();
        }
        let token = self.begin_group(&self.restore_title(entry, which), "modules", None);
        // A step of the Device Library holds a Library entry; its files are worded for it.
        let library_step = parts.iter().any(|p| str_of(p, "kind") == "library");
        let mut messages: Vec<String> = Vec::new();
        let mut failed: Option<String> = None;
        for part in &parts {
            let d = self.describe(part);
            let can = if which == "before" {
                d.can_restore_before
            } else {
                d.can_restore_after
            };
            if !can {
                continue;
            }
            let (ok, message) = self.restore_one_in(part, which, library_step);
            if !ok {
                failed = Some(message);
                break;
            }
            // Parts that say the same (two Library entries) say it once.
            if !messages.contains(&message) {
                messages.push(message);
            }
        }
        self.end_group(&token);
        match failed {
            Some(m) => (false, m),
            None if messages.is_empty() => (true, "Restored.".into()),
            None => (true, messages.join(" ")),
        }
    }

    fn restore_one(&self, entry: &Entry, which: &str) -> (bool, String) {
        self.restore_one_in(entry, which, false)
    }

    /// `restore_one`; `library_step`: the entry is a part of a Device Library step.
    fn restore_one_in(&self, entry: &Entry, which: &str, library_step: bool) -> (bool, String) {
        let side = entry.get(which);
        let area = str_of(entry, "area");
        let kind = str_of(entry, "kind");
        if kind == GROUP_KIND {
            return self.restore_group(entry, which);
        }
        if area == "profile" && kind == "input" {
            return self.host.restore_input(entry, side_of(side));
        }
        if kind == PLUGIN_FILE_KIND {
            return self.host.restore_plugin_files(entry, which, self);
        }
        if area == "profile" {
            return self.restore_profile(entry, side, which);
        }
        if area == "settings" {
            return self.restore_settings(side_of(side));
        }
        if kind == "library" {
            return self.host.restore_library(entry, side_of(side));
        }
        match side_of(side) {
            Some(s) if s.get("text").is_some_and(|t| !t.is_null()) => {
                if library_step {
                    self.host.restore_module_in_library_step(
                        entry,
                        s,
                        self,
                        Self::restore_word(which),
                    )
                } else {
                    self.host.restore_module(entry, s, self)
                }
            }
            _ => (false, "There's no file to restore.".into()),
        }
    }

    /// Puts back the "before" or "after" version of an entry. A profile copy
    /// for a folder outside the usual ones is asked about first (AD6).
    pub fn restore(&self, entry_id: &str, which: &str, outside_ok: bool) -> RestoreResult {
        let fail = |m: &str| RestoreResult {
            ok: false,
            message: m.to_string(),
            ask: false,
        };
        let Some(entry) = self.entry(entry_id) else {
            return fail("That change isn't in History anymore.");
        };
        let d = self.describe(&entry);
        if !(if which == "before" {
            d.can_restore_before
        } else {
            d.can_restore_after
        }) {
            return fail("That version can't be restored.");
        }
        let outside = if outside_ok {
            Vec::new()
        } else {
            self.outside_folders(&entry)
        };
        if !outside.is_empty() {
            let where_ = outside
                .iter()
                .map(|f| f.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return RestoreResult {
                ok: false,
                ask: true,
                message: format!(
                    "Write the restored profile to {where_}? It is outside your profiles \
folder and the profile's own folder."
                ),
            };
        }
        // One entry for the restore, linked to the entry it restored (a
        // restore of a restore names the first original).
        let of = entry.get("of").filter(|v| truthy(v));
        let original_id = of.map_or_else(|| entry_id.to_string(), py_str);
        let original = if of.is_some() {
            self.entry(&original_id)
        } else {
            Some(entry.clone())
        };
        let mut extra = Entry::new();
        extra.insert("of".into(), original_id.clone().into());
        extra.insert("restore".into(), which.into());
        let token = self.begin_group(
            &self.restore_title(original.as_ref().unwrap_or(&entry), which),
            &py_or_default(entry.get("area"), "modules"),
            Some(extra),
        );
        let (ok, message) = self.restore_one(&entry, which);
        if !ok {
            self.drop_link(&token);
        }
        self.end_group(&token);
        RestoreResult {
            ok,
            message,
            ask: false,
        }
    }

    /// "Restored" for a restore to before, "Reapplied" for one to after.
    pub fn restore_word(which: &str) -> &'static str {
        if which == "after" {
            "Reapplied"
        } else {
            "Restored"
        }
    }

    /// The entry's title without a restore's prefix nor its made_by() mark.
    pub fn original_title(entry: &Entry) -> String {
        let mut title = py_or_empty(entry.get("title"));
        let who = py_or_empty(entry.get("by"));
        if who == "api" {
            let mark = format!(" {}", by_mark("api"));
            if let Some(t) = title.strip_suffix(&mark) {
                title = t.to_string();
            }
        }
        loop {
            let mut changed = false;
            for prefix in ["Restored: ", "Reapplied: "] {
                if let Some(t) = title.strip_prefix(prefix) {
                    title = t.to_string();
                    changed = true;
                }
            }
            if !changed {
                return title;
            }
        }
    }

    /// "Restored: <original title>" or "Reapplied: <original title>", never stacked.
    pub fn restore_title(&self, entry: &Entry, which: &str) -> String {
        format!(
            "{}: {}",
            Self::restore_word(which),
            Self::original_title(entry)
        )
    }

    /// `history_restore._matches`: does the entry fit the window's filter?
    pub fn matches_filter(&self, entry: &Entry, wanted: &Entry) -> bool {
        matches(self.host.as_ref(), entry, wanted)
    }

    /// An entry that records a Restore (hidden in the window).
    pub fn is_restore(entry: &Entry) -> bool {
        entry.get("of").is_some_and(truthy)
    }

    /// Each restored entry's tag from its latest restore: "Restored · 19:47"
    /// or "Reapplied · 19:48".
    pub fn tags(&self, entries: &[Entry]) -> HashMap<String, String> {
        let mut tags: HashMap<String, (f64, String)> = HashMap::new();
        for item in entries {
            if !Self::is_restore(item) {
                continue;
            }
            let at = at_of(item);
            let word = Self::restore_word(&py_or_default(item.get("restore"), "before"));
            let mut ids: Vec<String> = match item.get("ofAll") {
                Some(Value::Array(a)) => a.iter().map(py_str).collect(),
                _ => Vec::new(),
            };
            ids.push(py_str(item.get("of").unwrap_or(&Value::Null)));
            for id in ids {
                if tags.get(&id).is_none_or(|t| t.0 < at) {
                    tags.insert(id, (at, format!("{word} · {}", self.time(at))));
                }
            }
        }
        tags.into_iter().map(|(k, v)| (k, v.1)).collect()
    }
}

/// `str(v or default)`.
fn py_or_default(v: Option<&Value>, default: &str) -> String {
    let s = py_or_empty(v);
    if s.is_empty() {
        default.to_string()
    } else {
        s
    }
}

fn is_cleared(entry: &Entry) -> bool {
    str_of(entry, "kind") == CLEARED_KIND
}

/// Only the newest SNAPSHOTS saves of each profile keep the whole profile
/// (kept as Python has it: it looks at `kind == "profile"`).
fn trim_snapshots(kept: &mut [Entry]) {
    let mut order: Vec<usize> = (0..kept.len()).collect();
    order.sort_by(|a, b| at_of(&kept[*b]).total_cmp(&at_of(&kept[*a])));
    let mut seen: HashMap<String, usize> = HashMap::new();
    for i in order {
        if str_of(&kept[i], "kind") != "profile" {
            continue;
        }
        let name = py_or_empty(obj(kept[i].get("subject")).and_then(|s| s.get("profile")));
        let n = seen.entry(name).or_insert(0);
        *n += 1;
        if *n > SNAPSHOTS {
            kept[i].insert("before".into(), Value::Null);
            kept[i].insert("after".into(), Value::Null);
        }
    }
}

/// Kept file names an entry points at ({"keptFile": name} anywhere), walked
/// without recursion.
fn file_refs(value: &Value, found: &mut HashSet<String>) {
    let mut stack = vec![value];
    while let Some(item) = stack.pop() {
        match item {
            Value::Object(m) => {
                if let Some(Value::String(name)) = m.get("keptFile") {
                    if !name.is_empty() {
                        found.insert(name.clone());
                    }
                }
                stack.extend(m.values());
            }
            Value::Array(a) => stack.extend(a.iter()),
            _ => {}
        }
    }
}

// ---- the file texts the clean-up and Clear History write -------------

/// A History line Python can't write: `json.dumps(ensure_ascii=False)` keeps a lone
/// surrogate, and encoding the line as UTF-8 raises `UnicodeEncodeError` at it.
#[derive(Debug, Clone, PartialEq)]
pub struct Unwritable {
    /// The line (the held surrogates shown as their escapes).
    pub line: String,
    /// Code point index of the first lone surrogate in Python's line, and the end of
    /// the run of surrogates that follow it (exclusive), as Python's error names them.
    pub start: usize,
    pub end: usize,
    /// The surrogates of the run (`0xD800`...).
    pub units: Vec<u32>,
}

impl Unwritable {
    /// `str(UnicodeEncodeError)` as Python words it.
    pub fn text(&self) -> String {
        if self.end - self.start == 1 {
            format!(
                "'utf-8' codec can't encode character '\\u{:04x}' in position {}: surrogates not allowed",
                self.units.first().copied().unwrap_or(0),
                self.start
            )
        } else {
            format!(
                "'utf-8' codec can't encode characters in position {}-{}: surrogates not allowed",
                self.start,
                self.end - 1
            )
        }
    }
}

/// A character no History text holds: where a held lone surrogate stands while its
/// position in the line is found.
const SENTINEL: char = '\u{10FFFF}';

/// The held lone surrogates of a string, each replaced by [`SENTINEL`]; their units in
/// order.
fn mark_surrogates(text: &str, units: &mut Vec<u32>) -> Option<String> {
    let prefix = crate::pyjson::SURROGATE_PREFIX;
    if !text.contains(prefix) {
        return None;
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at]);
        let after = &rest[at + prefix.len()..];
        match after.get(..4).and_then(|h| u32::from_str_radix(h, 16).ok()) {
            Some(unit) => {
                units.push(unit);
                out.push(SENTINEL);
                rest = &after[4..];
            }
            None => {
                out.push_str(prefix);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Some(out)
}

/// The value with every held lone surrogate (keys and strings, in document order) as
/// [`SENTINEL`].
fn marked(value: &Value, units: &mut Vec<u32>) -> Value {
    match value {
        Value::String(s) => Value::String(mark_surrogates(s, units).unwrap_or_else(|| s.clone())),
        Value::Array(a) => Value::Array(a.iter().map(|v| marked(v, units)).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, v)| {
                    let key = mark_surrogates(k, units).unwrap_or_else(|| k.clone());
                    (key, marked(v, units))
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `json.dumps(entry, ensure_ascii=False) + "\n"`, or where Python's `.encode("utf-8")`
/// of it fails.
pub fn writable_line(entry: &Entry) -> Result<String, Unwritable> {
    let line = history_line(entry);
    if !line.contains('\\') {
        return Ok(line);
    }
    let mut units = Vec::new();
    let shown = history_line(match &marked(&Value::Object(entry.clone()), &mut units) {
        Value::Object(m) => m,
        _ => return Ok(line),
    });
    if units.is_empty() {
        return Ok(line);
    }
    let chars: Vec<char> = shown.chars().collect();
    let Some(start) = chars.iter().position(|c| *c == SENTINEL) else {
        return Ok(line);
    };
    let run = chars[start..]
        .iter()
        .take_while(|c| **c == SENTINEL)
        .count();
    Err(Unwritable {
        line,
        start,
        end: start + run,
        units: units.into_iter().take(run).collect(),
    })
}

/// Why the clean-up stopped: a file it could not write (Python's `OSError`), or an entry
/// Python could not encode.
#[derive(Debug)]
pub enum PruneError {
    Os(io::Error),
    Unwritable(Unwritable),
}

impl PruneError {
    /// `str(exception)` as Python words it.
    pub fn text(&self) -> String {
        match self {
            PruneError::Os(e) => e.to_string(),
            PruneError::Unwritable(e) => e.text(),
        }
    }
}

/// What the clean-up does to one area file.
#[derive(Debug, Clone, PartialEq)]
pub enum PruneStep {
    /// The file stays as it is; the kept files its entries need.
    Same(HashSet<String>),
    /// The file is rewritten with this text; the kept files its entries need.
    Write(String, HashSet<String>),
    /// Python's clean-up raised here: nothing more is written, no kept file removed.
    Fail(Unwritable),
}

/// The size an area file may have (`megabytes * 1024 * 1024`): Python's int, or a
/// float when the limit came as one (a float Options value or a test's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    Int(i128),
    Float(f64),
}

impl Limit {
    /// `total <= limit` as Python compares an int with an int or a float.
    fn holds(self, total: i128) -> bool {
        match self {
            Limit::Int(limit) => total <= limit,
            Limit::Float(limit) => (total as f64) <= limit,
        }
    }
}

/// One area file's clean-up (`history.prune`'s loop body): entries older than
/// `oldest` (`clock.now() - days * 86400`) go ("History cleared" ones stay), only the
/// newest [`SNAPSHOTS`] whole profiles of each profile stay whole, then the oldest go
/// until the file fits `limit`. `text` is the file's text as read (`_text`).
pub fn prune_area(text: &str, oldest: f64, limit: Limit) -> PruneStep {
    let mut kept: Vec<Entry> = history_parse(text)
        .into_iter()
        .filter(|e| at_of(e) >= oldest || is_cleared(e))
        .collect();
    trim_snapshots(&mut kept);
    let mut lines: Vec<String> = Vec::with_capacity(kept.len());
    for entry in &kept {
        match writable_line(entry) {
            Ok(line) => lines.push(line),
            Err(e) => return PruneStep::Fail(e),
        }
    }
    let mut total: i128 = lines.iter().map(|l| l.len() as i128).sum();
    let mut dropped: HashSet<usize> = HashSet::new();
    for (i, item) in kept.iter().enumerate() {
        if limit.holds(total) {
            break;
        }
        if is_cleared(item) {
            continue;
        }
        total -= lines[i].len() as i128;
        dropped.insert(i);
    }
    let new_text: String = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !dropped.contains(i))
        .map(|(_, l)| l.as_str())
        .collect();
    let mut needed = HashSet::new();
    for (i, item) in kept.iter().enumerate() {
        if !dropped.contains(&i) {
            file_refs(&Value::Object(item.clone()), &mut needed);
        }
    }
    if new_text == text {
        PruneStep::Same(needed)
    } else {
        PruneStep::Write(new_text, needed)
    }
}

/// What Clear History leaves of one area file (`clear_all`): its "History cleared"
/// entries, or `None` when it has none (the file is deleted).
pub fn clear_area(text: &str) -> Result<Option<String>, Unwritable> {
    let mut out = String::new();
    let mut any = false;
    for entry in history_parse(text).iter().filter(|e| is_cleared(e)) {
        out.push_str(&writable_line(entry)?);
        any = true;
    }
    Ok(any.then_some(out))
}

/// `_whole`: a kept copy named by its content (40 lower-case hex before the first dot) is
/// the content its name says; any other name has nothing to check.
pub fn kept_copy_whole(name: &str, data: &[u8]) -> bool {
    whole(name, data)
}

/// `_KEPT_NAME`: one of History's own kept copies (Clear History deletes only these).
pub fn is_kept_copy_name(name: &str) -> bool {
    is_kept_name(name)
}

pub fn size_text(size: i64) -> String {
    if size >= 1024 * 1024 {
        format!("{} MB", py_round(size as f64 / (1024.0 * 1024.0)))
    } else if size >= 1024 {
        format!("{} KB", py_round(size as f64 / 1024.0))
    } else {
        format!("{size} bytes")
    }
}

fn is_uuid(s: &str) -> bool {
    let groups: Vec<&str> = s.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn elem_children<'a, 'i>(
    node: roxmltree::Node<'a, 'i>,
    tag: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> {
    node.children()
        .filter(move |n| n.is_element() && n.tag_name().name() == tag)
}

/// ElementTree's `.text`: the text before the first child element.
fn elem_text<'a>(node: roxmltree::Node<'a, '_>) -> &'a str {
    match node.first_child() {
        Some(c) if c.is_text() => c.text().unwrap_or(""),
        _ => "",
    }
}

/// `findtext(tag)`: the first matching child's text, "" when none.
fn child_text<'a>(node: roxmltree::Node<'a, '_>, tag: &'static str) -> &'a str {
    elem_children(node, tag).next().map_or("", elem_text)
}

// ---- filters (`_matches`, `_thing`) ----------------------------------------------------

fn subjects_of(entry: &Entry) -> Vec<Entry> {
    let mut found = vec![obj(entry.get("subject")).cloned().unwrap_or_default()];
    if str_of(entry, "kind") == "group" {
        for side in ["after", "before"] {
            for part in entry
                .get(side)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(s) = obj(part.as_object().and_then(|p| p.get("subject"))) {
                    found.push(s.clone());
                }
            }
        }
    }
    found
}

/// 08 S43: a module-file entry (it has a fileName) of the device with this id.
fn of_device_id(subject: &Entry, device_id: &str, name: &str) -> bool {
    if !subject.get("fileName").is_some_and(truthy) {
        return false;
    }
    let theirs = id_of(subject.get("deviceId"));
    if !theirs.is_empty() {
        return !device_id.is_empty() && theirs == id_of(Some(&Value::String(device_id.into())));
    }
    !name.is_empty() && norm(subject.get("device")) == norm(Some(&Value::String(name.into())))
}

/// 10 S56: a change to the device's module file, or a Device Library change
/// that lists it.
fn about_device(subject: &Entry, want: &Entry) -> bool {
    let file_name = norm(want.get("fileName"));
    if !file_name.is_empty() && norm(subject.get("fileName")) == file_name {
        return true;
    }
    let device_id = {
        let a = py_or_empty(want.get("deviceId"));
        if a.is_empty() {
            py_or_empty(want.get("guid"))
        } else {
            a
        }
    };
    let want_name = py_or_empty(want.get("name"));
    if (!device_id.is_empty() || !want_name.is_empty())
        && of_device_id(subject, &device_id, &want_name)
    {
        return true;
    }
    let (guid, name) = (norm(want.get("guid")), norm(want.get("name")));
    for dev in subject
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(dev) = dev.as_object() else { continue };
        let theirs = norm(dev.get("guid"));
        if !guid.is_empty() && !theirs.is_empty() {
            if theirs == guid {
                return true;
            }
        } else if !name.is_empty() && norm(dev.get("name")) == name {
            return true;
        }
    }
    false
}

/// `_matches`: does the entry fit the window's filter?
pub fn matches(host: &dyn HistoryHost, entry: &Entry, wanted: &Entry) -> bool {
    let subject = obj(entry.get("subject")).cloned().unwrap_or_default();
    for (key, value) in wanted {
        match key.as_str() {
            "area" => {
                if truthy(value) && entry.get("area") != Some(value) {
                    return false;
                }
            }
            "profile" => {
                let theirs = py_or_empty(subject.get("profile"));
                if !host.same_path(&theirs, &py_or_empty(Some(value))) {
                    return false;
                }
            }
            "ofDevice" => {
                let empty = Entry::new();
                let want = value.as_object().unwrap_or(&empty);
                if !subjects_of(entry).iter().any(|s| about_device(s, want)) {
                    return false;
                }
            }
            "deviceName" => {}
            "deviceId" => {
                if subject.get("deviceId").is_some_and(truthy) {
                    if id_of(subject.get("deviceId")) != id_of(Some(value)) {
                        return false;
                    }
                } else if !of_device_id(&subject, "", &py_or_empty(wanted.get("deviceName"))) {
                    return false;
                }
            }
            other => {
                if norm(subject.get(other)) != norm(Some(value)) {
                    return false;
                }
            }
        }
    }
    true
}

/// The files of a plugin file entry's side, one per line: the file's name, then its folder;
/// "Not there." for a file that did not exist on that side.
fn plugin_files_text(side: Option<&Value>) -> String {
    let files = side_of(side)
        .and_then(|s| s.get("files"))
        .and_then(Value::as_array);
    let Some(files) = files.filter(|f| !f.is_empty()) else {
        return "No files.".into();
    };
    files
        .iter()
        .map(|f| {
            let path = Path::new(f.get("path").and_then(Value::as_str).unwrap_or(""));
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let folder = path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let exists = f.get("exists").and_then(Value::as_bool).unwrap_or(false);
            if exists {
                format!("{name}\n{folder}")
            } else {
                format!("{name}\n{folder}\nNot there.")
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Every file of the side can be put back: it was not there (removed again) or a copy of
/// it is kept.
fn plugin_files_restorable(side: Option<&Value>) -> bool {
    let files = side_of(side)
        .and_then(|s| s.get("files"))
        .and_then(Value::as_array);
    files.is_some_and(|files| {
        !files.is_empty()
            && files.iter().all(|f| {
                !f.get("exists").and_then(Value::as_bool).unwrap_or(false)
                    || f.get("keptFile")
                        .and_then(Value::as_str)
                        .is_some_and(|k| !k.is_empty())
            })
    })
}

/// `_thing`: what an entry changed, for folding repeated changes into one
/// row; "" never folds.
pub fn thing(entry: &Entry) -> String {
    let kind = str_of(entry, "kind");
    let area = py_or_empty(entry.get("area"));
    let subject = obj(entry.get("subject")).cloned().unwrap_or_default();
    if matches!(
        kind,
        GROUP_KIND | CLEARED_KIND | RESTORE_KIND | PLUGIN_FILE_KIND
    ) {
        return String::new();
    }
    if area == "profile" && kind == "input" {
        let parts = ["profile", "deviceId", "inputType", "inputId", "mode"];
        return format!(
            "input|{}",
            parts
                .iter()
                .map(|k| norm(subject.get(*k)))
                .collect::<Vec<_>>()
                .join("|")
        );
    }
    if area == "profile" {
        // `f"profile|{kind}|..."`: a missing kind reads "None".
        let kind = entry.get("kind").map_or_else(|| "None".to_string(), py_str);
        return format!("profile|{kind}|{}", norm(subject.get("profile")));
    }
    if area == "settings" {
        let mut keys: Vec<String> = match subject.get("keys") {
            Some(Value::Array(a)) => a.iter().map(py_str).collect(),
            _ => Vec::new(),
        };
        keys.sort();
        return if keys.is_empty() {
            String::new()
        } else {
            format!("settings|{}", keys.join(","))
        };
    }
    if kind == "library" {
        return format!("library|{}", norm(entry.get("title")));
    }
    let device = {
        let id = id_of(subject.get("deviceId"));
        if id.is_empty() {
            norm(subject.get("fileName"))
        } else {
            id
        }
    };
    if device.is_empty() {
        String::new()
    } else {
        format!("module|{device}")
    }
}

// ---- tests ------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    //! Mirror the Python unit tests: test_history_store.py (append and read
    //! back, damaged line, limits, a picture kept once), test_history_clear.py
    //! (clear keeps "cleared" entries, refused while running), and
    //! test_history_restore.py (settings, whole profile copy, filters, an
    //! input), plus describe texts computed with Python
    //! (`history_restore.describe`) for the golden sample entries.
    use super::*;
    use crate::clock::VirtualClock;
    use serde_json::json;
    use std::sync::atomic::AtomicUsize;

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_folder() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("gremlin_history_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[derive(Default)]
    struct FakeHost {
        running: bool,
        calls: Mutex<Vec<String>>,
        existing: Mutex<HashSet<PathBuf>>,
        written: Mutex<Vec<(PathBuf, String)>>,
        limits: Option<(i64, i64)>,
    }

    impl HistoryHost for FakeHost {
        fn limits(&self) -> Option<(i64, i64)> {
            self.limits
        }
        fn local_offset(&self, _at: f64) -> i64 {
            0
        }
        fn profile_running(&self) -> bool {
            self.running
        }
        fn plugin_name(&self, tag: &str) -> String {
            match tag {
                "map-to-vjoy" => "Map to vJoy".into(),
                other => other.into(),
            }
        }
        fn module_text(&self, doc: &Entry, _shown: Option<&[String]>) -> String {
            py_or_empty(doc.get("name"))
        }
        fn entry_title(&self, name: &str, _key: &str) -> String {
            name.to_string()
        }
        fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Value) -> String {
            py_str(value)
        }
        fn settings_history_title(&self, keys: &[String]) -> String {
            format!("Changed {}", keys.join(", "))
        }
        fn library_text(&self, _side: Option<&Entry>) -> String {
            "library".into()
        }
        fn restore_plugin_files(
            &self,
            _e: &Entry,
            which: &str,
            kept: &dyn KeptFiles,
        ) -> (bool, String) {
            let had = kept.kept_file("missing.binds").is_some();
            lock(&self.calls).push(format!("plugin-file:{which}:{had}"));
            (true, "Restored Custom.4.2.binds.".into())
        }
        fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
            lock(&self.calls).push("library".into());
            (
                true,
                "Restored the Device Library change; later changes stay.".into(),
            )
        }
        fn restore_input(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
            lock(&self.calls).push("input".into());
            (
                true,
                "Restored into the open profile. Save the profile to keep it.".into(),
            )
        }
        fn restore_module(&self, _e: &Entry, side: &Entry, kept: &dyn KeptFiles) -> (bool, String) {
            let pic = side
                .get("pictures")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|p| p.get("keptFile"))
                .and_then(Value::as_str)
                .and_then(|n| kept.kept_file(n));
            lock(&self.calls).push(format!("module:{}", pic.map_or(0, |p| p.len())));
            (true, "Restored x.".into())
        }
        fn restore_module_in_library_step(
            &self,
            _e: &Entry,
            _side: &Entry,
            _kept: &dyn KeptFiles,
            word: &str,
        ) -> (bool, String) {
            lock(&self.calls).push("module-in-library-step".into());
            (true, format!("{word} Twin Stick/module.json."))
        }
        fn settings_values(
            &self,
            side: Option<&Entry>,
        ) -> Result<Vec<(String, String, String, Value)>, String> {
            let mut out = Vec::new();
            for (k, v) in side.into_iter().flatten() {
                let p: Vec<&str> = k.splitn(3, '/').collect();
                out.push((p[0].into(), p[1].into(), p[2].into(), v.clone()));
            }
            Ok(out)
        }
        fn set_setting(&self, s: &str, g: &str, n: &str, value: &Value) {
            lock(&self.calls).push(format!("set {s}/{g}/{n}={value}"));
        }
        fn file_exists(&self, path: &Path) -> bool {
            lock(&self.existing).contains(path)
        }
        fn inside_profiles_dir(&self, folder: &Path) -> bool {
            folder.starts_with("profiles")
        }
        fn write_profile_copy(&self, path: &Path, text: &str) -> io::Result<()> {
            lock(&self.written).push((path.to_path_buf(), text.to_string()));
            Ok(())
        }
        fn save_settings_now(&self) {}
    }

    fn setup(host: FakeHost) -> (History, Arc<FakeHost>, PathBuf, Arc<VirtualClock>) {
        let dir = temp_folder();
        let host = Arc::new(host);
        let clock = Arc::new(VirtualClock::new(
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_100_000),
            std::time::Duration::ZERO,
        ));
        let h = History::new(
            Box::new(FolderFiles::new(&dir)),
            host.clone(),
            clock.clone(),
        );
        (h, host, dir, clock)
    }

    fn entry(v: Value) -> Entry {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn an_entry_is_appended_and_read_back() {
        // test_history_store.py::test_an_entry_is_appended_and_read_back
        let (h, _, dir, _) = setup(FakeHost::default());
        let id = h.record(
            "settings",
            "Changed an option",
            json!({"keys": ["a/b/c"]}),
            json!({"a/b/c": 1}),
            json!({"a/b/c": 2}),
            "save",
        );
        assert_eq!(id.len(), 32);
        let all = h.entries(None);
        assert_eq!(all.len(), 1);
        assert_eq!(str_of(&all[0], "id"), id);
        assert_eq!(str_of(&all[0], "title"), "Changed an option");
        assert!(dir.join("settings.jsonl").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unknown_area_is_filed_under_settings_and_made_by_marks_the_title() {
        let (h, _, dir, _) = setup(FakeHost::default());
        made_by("api", || {
            h.record(
                "nowhere",
                "Did it",
                json!({}),
                Value::Null,
                Value::Null,
                "save",
            );
        });
        let e = &h.entries(Some("settings"))[0];
        assert_eq!(str_of(e, "title"), "Did it (by API)");
        assert_eq!(str_of(e, "by"), "api");
        assert_eq!(History::original_title(e), "Did it");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_line_is_skipped_and_the_next_entry_starts_on_its_own_line() {
        // test_history_store.py::test_a_damaged_line_is_skipped; S21
        let (h, _, dir, _) = setup(FakeHost::default());
        h.record(
            "settings",
            "one",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        h.flush();
        let path = dir.join("settings.jsonl");
        let mut data = std::fs::read(&path).unwrap();
        data.extend_from_slice(b"{\"id\": \"cut");
        std::fs::write(&path, data).unwrap();
        h.record(
            "settings",
            "two",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        let titles: Vec<String> = h
            .entries(None)
            .iter()
            .map(|e| str_of(e, "title").to_string())
            .collect();
        assert_eq!(titles.len(), 2);
        assert!(titles.contains(&"one".to_string()) && titles.contains(&"two".to_string()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_entries_and_unneeded_pictures_go() {
        // test_history_store.py::test_old_entries_and_unneeded_pictures_go
        let (h, _, dir, clock) = setup(FakeHost {
            limits: Some((1, 20)),
            ..Default::default()
        });
        let keep = h.keep_file(b"png-bytes", "C:\\a\\Photo.PNG");
        assert!(keep.ends_with(".png") && keep.len() == 44);
        let stale = FolderFiles::new(&dir);
        stale.kept_write(&"b".repeat(40), b"stale").unwrap();
        let old = json!({"id": "old", "at": 1_000_000.0, "area": "settings", "kind": "save", "title": "old", "subject": {}, "before": null, "after": null});
        let fresh = json!({"id": "new", "at": 1_780_099_990.0, "area": "settings", "kind": "save", "title": "new", "subject": {}, "before": null, "after": {"keptFile": keep}});
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.jsonl"), format!("{old}\n{fresh}\n")).unwrap();
        h.prune();
        let ids: Vec<String> = h
            .entries(None)
            .iter()
            .map(|e| str_of(e, "id").to_string())
            .collect();
        assert_eq!(ids, vec!["new"]);
        let names: Vec<String> = stale.kept_list().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, vec![keep]);
        let _ = clock;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_past_its_size_loses_its_oldest_entries() {
        // test_history_store.py::test_a_file_past_its_size_loses_its_oldest_entries
        let (h, _, dir, _) = setup(FakeHost {
            limits: Some((90, 1)),
            ..Default::default()
        });
        std::fs::create_dir_all(&dir).unwrap();
        let big = "x".repeat(400_000);
        let mut text = String::new();
        for i in 0..4 {
            let e = json!({"id": format!("e{i}"), "at": 1_780_099_000.0 + i as f64, "area": "settings", "kind": "save", "title": big, "subject": {}, "before": null, "after": null});
            text.push_str(&format!("{e}\n"));
        }
        std::fs::write(dir.join("settings.jsonl"), text).unwrap();
        h.prune();
        let ids: Vec<String> = h
            .entries(None)
            .iter()
            .map(|e| str_of(e, "id").to_string())
            .collect();
        assert_eq!(ids, vec!["e3", "e2"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_picture_is_kept_once_and_a_cut_short_copy_is_written_again() {
        // test_history_store.py::test_a_picture_is_kept_once_and_put_back;
        // test_history_robust.py::test_a_cut_short_kept_copy_is_*
        let (h, _, dir, _) = setup(FakeHost::default());
        let a = h.keep_file(b"data", "x.jpg");
        let b = h.keep_file(b"data", "y.jpg");
        assert_eq!(a, b);
        assert_eq!(h.kept_file(&a).unwrap(), b"data");
        FolderFiles::new(&dir).kept_write(&a, b"dat").unwrap();
        assert!(h.kept_file(&a).is_none());
        assert_eq!(h.keep_file(b"data", "x.jpg"), a);
        assert_eq!(h.kept_file(&a).unwrap(), b"data");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_golden_history_sample_reads_and_describes_as_python_does() {
        // test/golden_files/stores/samples/history; the texts were computed
        // with gremlin.history_restore.describe on the same lines.
        let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../test/golden_files/stores/samples/history");
        let (h, _, dir, _) = setup(FakeHost::default());
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["modules", "profile", "settings"] {
            std::fs::copy(
                sample.join(format!("{name}.jsonl")),
                dir.join(format!("{name}.jsonl")),
            )
            .unwrap();
        }
        let all = h.entries(None);
        let ids: Vec<&str> = all.iter().map(|e| str_of(e, "id")).collect();
        assert_eq!(ids[0], "00000000000000000000000000000003");
        assert_eq!(ids.len(), 3);
        let settings = h.describe(&all[0]);
        assert_eq!(settings.title, "Changed global/general/count");
        assert_eq!(settings.before, "count: 1");
        assert_eq!(settings.after, "count: 2");
        assert_eq!(settings.note, "Restoring saves it right away.");
        assert!(settings.can_restore_before && settings.can_restore_after);
        assert_eq!(settings.area, "Settings");
        assert_eq!(settings.when, "2026-05-28 20:26");
        // A profile line whose sides are plain strings (not {"packed": ...}) is "Not kept."
        let profile = h.describe(&all[1]);
        assert_eq!(
            (profile.before.as_str(), profile.after.as_str()),
            ("Not kept.", "Not kept.")
        );
        assert!(!profile.can_restore_before);
        assert_eq!(
            profile.effect,
            "There's no version from before this change to restore."
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn describe_texts_for_cleared_group_input_and_module() {
        let (h, _, dir, _) = setup(FakeHost::default());
        let cleared = entry(
            json!({"id": "c", "at": 0, "area": "history", "kind": "cleared", "title": "History cleared", "subject": {"entries": 1, "bytes": 2048}}),
        );
        let d = h.describe(&cleared);
        assert_eq!(d.before, "1 change and 2 KB of kept copies deleted.");
        assert!(d.danger && !d.can_restore_before);
        assert_eq!(
            d.effect,
            "There's nothing to restore, because History before this point was deleted."
        );
        let size = |n| size_text(n);
        assert_eq!(size(1_572_864), "2 MB");
        assert_eq!(size(2560), "2 KB"); // 2.5 rounds half to even, as Python does
        assert_eq!(size(10), "10 bytes");

        let action = r#"<action id="11111111-1111-1111-1111-111111111111" type="map-to-vjoy"><property><name>vjoy-device-id</name><value>1</value></property><property><name>vjoy-input-id</name><value>3</value></property><property><name>vjoy-input-type</name><value>button</value></property><property><name>button-inverted</name><value>False</value></property><property><name>action-label</name><value>x</value></property></action>"#;
        let input = r#"<button id="1"><action-configuration><root-action>11111111-1111-1111-1111-111111111111</root-action></action-configuration></button>"#;
        let e = entry(
            json!({"id": "i", "at": 0, "area": "profile", "kind": "input",
            "title": "Added", "subject": {"profileName": "P"},
            "before": null, "after": {"input": input, "actions": [action]}}),
        );
        let d = h.describe(&e);
        assert_eq!(d.before, "No actions.");
        // Gripe 100: "vJoy 1 \u{b7} Button 3" and Off / On, not "vjoy device id 1, ... False".
        assert_eq!(
            d.after,
            "Map to vJoy (vJoy 1 \u{b7} Button 3, button inverted Off)"
        );
        assert!(d.closes_panes);
        assert_eq!(d.effect_after, "Puts this input's actions in P back as it was after this change, into the open profile. Save the profile to keep it.");
        let bad = entry(
            json!({"id": "i", "area": "profile", "kind": "input", "before": {"input": "<a", "actions": []}, "after": 5}),
        );
        let d = h.describe(&bad);
        assert_eq!(
            (d.before.as_str(), d.after.as_str()),
            ("Can't be read.", "Can't be read.")
        );

        let module = entry(
            json!({"id": "m", "at": 0, "area": "modules", "kind": "save", "title": "Saved X",
            "subject": {"device": "Stick"}, "before": null, "after": {"text": "{\"name\": \"Stick\"}"}}),
        );
        let d = h.describe(&module);
        assert_eq!((d.before.as_str(), d.after.as_str()), ("No file.", "Stick"));
        assert_eq!((d.can_restore_before, d.can_restore_after), (false, true));
        assert_eq!(d.effect_after, "Puts Stick's module file back as it was after this change, with its images, and saves it right away.");
        assert_eq!(d.note, "Restoring saves it right away, with its images.");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_go_back_through_apply_now_or_the_host() {
        // test_history_restore.py::test_settings_go_back
        let (h, host, dir, _) = setup(FakeHost::default());
        h.register_apply_now(("global", "general", "ui-scale"), Box::new(|_| true));
        let id = h.record(
            "settings",
            "Changed",
            json!({"keys": ["global/general/count", "global/general/ui-scale"]}),
            json!({"global/general/count": 1, "global/general/ui-scale": 1.0}),
            json!({"global/general/count": 2, "global/general/ui-scale": 1.5}),
            "save",
        );
        let r = h.restore(&id, "before", false);
        assert!(r.ok, "{r:?}");
        assert_eq!(r.message, "Settings restored.");
        assert_eq!(
            *lock(&host.calls),
            vec!["set global/general/count=1".to_string()]
        );
        // The restore is one entry linked to the original, tagged on it.
        let all = h.entries(None);
        let restore = all.iter().find(|e| History::is_restore(e)).unwrap();
        assert_eq!(str_of(restore, "title"), "Restored: Changed");
        assert_eq!(str_of(restore, "restore"), "before");
        assert_eq!(
            h.tags(&all).get(&id).map(String::as_str),
            Some("Restored · 00:13")
        );
        // A restore of a restore names the first original, never stacked.
        assert_eq!(h.restore_title(restore, "after"), "Reapplied: Changed");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_whole_profile_is_written_as_a_copy_and_outside_folders_ask() {
        // test_history_restore.py::test_a_whole_profile_is_written_as_a_copy;
        // test_history_robust.py::test_a_profile_restore_anywhere_else_asks_and_writes_nothing
        let (h, host, dir, _) = setup(FakeHost::default());
        let packed = crate::stores::history_pack_text("<profile>x</profile>");
        let id = h.record(
            "profile",
            "Saved P",
            json!({"profile": "profiles/P.xml", "profileName": "P"}),
            Value::Null,
            json!({"packed": packed}),
            "save",
        );
        let d = h.describe(&h.entry(&id).unwrap());
        assert_eq!(d.after, "The whole profile (0 KB).");
        assert_eq!((d.can_restore_before, d.can_restore_after), (false, true));
        let r = h.restore(&id, "before", false);
        assert!(!r.ok);
        assert_eq!(r.message, "That version can't be restored.");
        let r = h.restore(&id, "after", false);
        assert!(r.ok, "{r:?}");
        let written = lock(&host.written).clone();
        assert_eq!(written.len(), 1);
        assert_eq!(
            written[0].0,
            Path::new("profiles").join("P (history 2026-05-30 00.13.20 after).xml")
        );
        assert_eq!(written[0].1, "<profile>x</profile>");
        // The same copy name exists: a number is added.
        lock(&host.existing).insert(written[0].0.clone());
        assert!(h
            .restore(&id, "after", false)
            .message
            .contains("after) 2.xml"));
        // A folder that is neither the profiles folder nor where the file is: ask.
        let far = h.record(
            "profile",
            "Saved Q",
            json!({"profile": "elsewhere/Q.xml"}),
            Value::Null,
            json!({"packed": packed}),
            "save",
        );
        let r = h.restore(&far, "after", false);
        assert!(r.ask && !r.ok);
        assert!(r
            .message
            .starts_with("Write the restored profile to elsewhere?"));
        assert_eq!(lock(&host.written).len(), 2);
        assert!(h.restore(&far, "after", true).ok);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_module_goes_back_with_its_kept_picture_and_a_group_restores_each_part() {
        // test_history_restore.py::test_a_module_file_and_its_picture_go_back; 10 S51
        let (h, host, dir, _) = setup(FakeHost::default());
        let pic = h.keep_file(b"12345", "p.png");
        let token = h.begin_group("Removed X", "modules", None);
        h.record(
            "modules",
            "Deleted the module file of X",
            json!({"device": "X"}),
            json!({"text": "{}", "pictures": [{"ref": "p.png", "keptFile": pic}]}),
            Value::Null,
            "save",
        );
        h.record(
            "settings",
            "Library list",
            json!({"keys": ["global/a/b"]}),
            json!({"global/a/b": 1}),
            json!({"global/a/b": 2}),
            "save",
        );
        h.end_group(&token);
        let all = h.entries(None);
        assert_eq!(all.len(), 1);
        let group = &all[0];
        assert_eq!(str_of(group, "kind"), "group");
        assert_eq!(
            group["subject"]["parts"],
            json!(["Deleted the module file of X", "Library list"])
        );
        let d = h.describe(group);
        assert_eq!((d.can_restore_before, d.can_restore_after), (true, true));
        assert_eq!(
            d.effect,
            "Puts back all 2 parts of this change, as it was before this change, at once."
        );
        assert_eq!(
            d.before,
            "Deleted the module file of X\nNot set.\n\nChanged global/a/b\nb: 1"
        );
        let r = h.restore(str_of(group, "id"), "before", false);
        assert!(r.ok, "{r:?}");
        // Last step first: the setting, then the module file with its 5-byte picture.
        assert_eq!(
            *lock(&host.calls),
            vec!["set global/a/b=1".to_string(), "module:5".to_string()]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_library_step_says_its_change_once_and_words_its_file_as_restored() {
        // Full check 2026-12-14 (D4): the Library sentence came twice and the file read
        // "Put back Twin Stick/module.json." (gripe 100: every History restore now says
        // "Restored").
        let (h, _host, dir, _) = setup(FakeHost::default());
        let token = h.begin_group("Renamed Twin Stick", "modules", None);
        let lib = |a: &str, b: &str| {
            (
                json!({"files": [], "text": a}),
                json!({"files": [], "text": b}),
            )
        };
        let (b1, a1) = lib("1", "2");
        h.record(
            "modules",
            "Renamed Twin Stick",
            json!({}),
            b1,
            a1,
            "library",
        );
        h.record(
            "modules",
            "Changed the module file of Twin Stick",
            json!({"device": "Twin Stick"}),
            json!({"text": "{}"}),
            json!({"text": "{\"a\": 1}"}),
            "save",
        );
        let (b2, a2) = lib("2", "3");
        h.record(
            "modules",
            "Renamed Twin Stick again",
            json!({}),
            b2,
            a2,
            "library",
        );
        h.end_group(&token);
        let all = h.entries(None);
        assert_eq!(all.len(), 1);
        let r = h.restore(str_of(&all[0], "id"), "before", false);
        assert!(r.ok, "{r:?}");
        assert_eq!(
            r.message,
            "Restored the Device Library change; later changes stay. Restored Twin Stick/module.json."
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_input_restore_goes_through_the_host_and_a_missing_entry_is_said() {
        // test_history_restore.py::test_an_input_goes_back_into_the_open_profile
        let (h, host, dir, _) = setup(FakeHost::default());
        let id = h.record(
            "profile",
            "Changed",
            json!({"profileName": "P"}),
            json!({"input": "<a/>", "actions": []}),
            json!({"input": "<a/>", "actions": []}),
            "input",
        );
        let r = h.restore(&id, "after", false);
        assert!(r.ok);
        assert_eq!(*lock(&host.calls), vec!["input".to_string()]);
        let r = h.restore("nope", "after", false);
        assert_eq!(r.message, "That change isn't in History anymore.");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 15 S27: a plugin file entry reads as its files, can be put back both ways when its
    /// copies are kept, never folds, and its Restore goes to the host's plugin file restore.
    /// Fails on the old code: kind `plugin-file` fell through to the module file branch
    /// ("There's no file to restore.").
    #[test]
    fn a_plugin_file_entry_restores_through_the_host() {
        let (h, host, dir, _) = setup(FakeHost::default());
        let before = json!({"files": [
            {"path": "E:\\B\\Custom.4.2.binds", "exists": true, "sha256": "aa", "keptFile": "k1.binds"},
            {"path": "E:\\B\\New.4.2.binds", "exists": false, "sha256": ""}
        ]});
        let after = json!({"files": [
            {"path": "E:\\B\\Custom.4.2.binds", "exists": true, "sha256": "bb", "keptFile": "k2.binds"},
            {"path": "E:\\B\\New.4.2.binds", "exists": true, "sha256": "cc", "keptFile": "k3.binds"}
        ]});
        let id = h.record(
            "settings",
            "Rebind Landing Gear in Elite",
            json!({"plugin": "elite-dangerous", "backup": "E:\\backups\\x"}),
            before,
            after,
            PLUGIN_FILE_KIND,
        );
        h.flush();
        let entry = h.entry(&id).expect("recorded");
        let d = h.describe(&entry);
        assert!(d.can_restore_before && d.can_restore_after);
        assert_eq!(d.area, PLUGIN_FILE_AREA);
        assert!(d.before.contains("Custom.4.2.binds") && d.before.contains("Not there."));
        assert_eq!(thing(&entry), "");
        let r = h.restore(&id, "before", false);
        assert!(r.ok, "{r:?}");
        assert_eq!(r.message, "Restored Custom.4.2.binds.");
        assert_eq!(
            *lock(&host.calls),
            vec!["plugin-file:before:false".to_string()]
        );
        // A side whose existing file has no kept copy can't be put back.
        let id = h.record(
            "settings",
            "Rebind",
            json!({}),
            json!({"files": [{"path": "E:\\B\\A.binds", "exists": true, "sha256": "aa"}]}),
            json!({"files": []}),
            PLUGIN_FILE_KIND,
        );
        h.flush();
        let d = h.describe(&h.entry(&id).expect("recorded"));
        assert!(!d.can_restore_before && !d.can_restore_after);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn filters_match_a_device_id_however_written() {
        // test_history_restore.py::test_filters_match_a_device_id_however_written
        let host = FakeHost::default();
        let e =
            entry(json!({"area": "profile", "subject": {"deviceId": "abcdef", "mode": "Default"}}));
        assert!(matches(
            &host,
            &e,
            &entry(json!({"deviceId": "{ABCD-EF}", "mode": "default"}))
        ));
        assert!(!matches(
            &host,
            &e,
            &entry(json!({"deviceId": "{ABCD-00}"}))
        ));
        assert!(matches(&host, &e, &entry(json!({"area": "profile"}))));
        assert!(!matches(&host, &e, &entry(json!({"area": "settings"}))));
        // An old module entry has no id: its device name decides.
        let old = entry(
            json!({"area": "modules", "subject": {"fileName": "s.json", "device": "Stick  X"}}),
        );
        assert!(matches(
            &host,
            &old,
            &entry(json!({"deviceId": "G", "deviceName": "stick x"}))
        ));
        let lib = entry(
            json!({"area": "modules", "kind": "library", "subject": {"devices": [{"guid": "{AB-CD}", "name": "n"}]}}),
        );
        assert!(matches(
            &host,
            &lib,
            &entry(json!({"ofDevice": {"guid": "ab-cd"}}))
        ));
        assert!(!matches(
            &host,
            &lib,
            &entry(json!({"ofDevice": {"guid": "ffff"}}))
        ));
    }

    #[test]
    fn repeated_changes_fold_by_thing() {
        let e = entry(json!({"area": "settings", "kind": "save", "subject": {"keys": ["b", "a"]}}));
        assert_eq!(thing(&e), "settings|a,b");
        let m =
            entry(json!({"area": "modules", "kind": "save", "subject": {"deviceId": "{AB-CD}"}}));
        assert_eq!(thing(&m), "module|abcd");
        assert_eq!(thing(&entry(json!({"kind": "group"}))), "");
    }

    #[test]
    fn clear_deletes_history_keeps_cleared_entries_and_is_refused_while_running() {
        // test_history_clear.py::test_clear_deletes_history_only,
        // ::test_refused_while_a_profile_runs, ::test_cleared_entries_stay_*
        let (h, _, dir, _) = setup(FakeHost {
            running: true,
            ..Default::default()
        });
        let (ok, msg, n, b) = h.clear_all();
        assert!(!ok && msg == REFUSED_RUNNING && n == 0 && b == 0);
        let (h, _, dir2, _) = setup(FakeHost::default());
        h.keep_file(b"abc", "a.png");
        h.record(
            "settings",
            "one",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        h.record(
            "profile",
            "two",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        let told = Arc::new(AtomicUsize::new(0));
        let t2 = told.clone();
        h.add_cleared_listener(move || {
            t2.fetch_add(1, Ordering::SeqCst);
        });
        let (ok, _, entries, bytes) = h.clear_all();
        assert!(ok);
        assert_eq!(entries, 2);
        assert!(bytes > 0);
        assert_eq!(told.load(Ordering::SeqCst), 1);
        let all = h.entries(None);
        assert_eq!(all.len(), 1);
        assert_eq!(str_of(&all[0], "kind"), CLEARED_KIND);
        assert!(FolderFiles::new(&dir2).kept_list().is_empty());
        // A second clearing keeps the first "cleared" entry and adds one.
        let (ok, ..) = h.clear_all();
        assert!(ok);
        assert_eq!(h.entries(None).len(), 2);
        // Pruning never removes them, whatever their age.
        h.prune();
        assert_eq!(h.entries(None).len(), 2);
        let d = h.describe(&h.entries(None)[0]);
        assert_eq!(d.area, "History");
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(dir2);
    }

    #[test]
    fn close_writes_at_once_and_time_helpers_follow_the_clock() {
        // test_audit_saving.py::test_history_close_writes_at_once
        let (h, _, dir, _) = setup(FakeHost::default());
        h.record(
            "settings",
            "queued",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        assert!(!dir.join("settings.jsonl").exists());
        h.close();
        assert!(dir.join("settings.jsonl").is_file());
        h.record(
            "settings",
            "after quit",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        assert_eq!(h.entries(None).len(), 2);
        let now = 1_780_100_000.0;
        assert_eq!(h.day(now), "Today");
        assert_eq!(h.day(now - 86_400.0), "Yesterday");
        assert_eq!(h.day(now - 3.0 * 86_400.0), "2026-05-27");
        assert_eq!(h.when(f64::NAN), "");
        let _ = std::fs::remove_dir_all(dir);
    }

    // ---- the writer thread and the read cache (RUST-HISTORY-WRITER) ----------------

    fn shared(host: FakeHost) -> (Arc<History>, PathBuf) {
        let dir = temp_folder();
        let clock = Arc::new(VirtualClock::new(
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_100_000),
            std::time::Duration::ZERO,
        ));
        let h = History::shared(Box::new(FolderFiles::new(&dir)), Arc::new(host), clock);
        // The limits are not what these tests are about.
        h.set_session_cleanup(None);
        (h, dir)
    }

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let real = crate::clock::SystemClock;
        let end = real.monotonic() + Duration::from_secs(5);
        while !done() && real.monotonic() < end {
            real.sleep(Duration::from_millis(10));
        }
        assert!(done(), "{what}");
    }

    fn writer_gone(h: &History) -> bool {
        lock(&h.writer).as_ref().is_none_or(|w| !w.is_alive())
    }

    #[test]
    fn the_writer_writes_what_is_queued_and_ends_by_itself() {
        // test_history_store.py::test_an_entry_is_appended_and_read_back,
        // ::test_the_writer_ends_by_itself
        let (h, dir) = shared(FakeHost::default());
        let first = h.record(
            "profile",
            "Saved profile",
            json!({}),
            json!("x"),
            json!("y"),
            "save",
        );
        let second = h.record(
            "modules",
            "Saved Stick",
            json!({}),
            json!({}),
            json!({"a": 1}),
            "save",
        );
        // A read waits for the writer, then lists what it wrote.
        let ids: Vec<String> = h
            .entries(None)
            .iter()
            .map(|e| str_of(e, "id").to_string())
            .collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&first) && ids.contains(&second));
        assert!(dir.join("profile.jsonl").is_file());
        assert!(dir.join("modules.jsonl").is_file());
        wait_until("the writer ends when idle", || writer_gone(&h));
        // Later work starts a new writer.
        h.record(
            "settings",
            "again",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        assert_eq!(h.entries(Some("settings")).len(), 1);
        h.close();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_flush_beside_the_writer_keeps_the_order() {
        // test_history_quit_order.py::test_flush_beside_the_writer_keeps_the_order
        let (h, dir) = shared(FakeHost::default());
        let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        // flush() is mid-item (holding the handle lock) when two more are queued and
        // the writer wakes for them.
        let held = h.take_handle(SETTLE).expect("taken");
        for name in ["first", "second"] {
            let order = Arc::clone(&order);
            h.later(move |_| lock(&order).push(name));
        }
        crate::clock::SystemClock.sleep(Duration::from_millis(100));
        h.flush();
        h.release_handle(held);
        wait_until("both written", || lock(&order).len() == 2);
        assert_eq!(*lock(&order), ["first", "second"]);
        h.close();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn close_stops_the_writer_and_later_entries_are_written_at_once() {
        // test_audit_saving.py::test_history_close_writes_at_once, with the writer
        let (h, dir) = shared(FakeHost::default());
        h.record(
            "settings",
            "queued",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        h.close();
        assert!(dir.join("settings.jsonl").is_file());
        assert!(writer_gone(&h));
        h.record(
            "settings",
            "after quit",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        assert!(writer_gone(&h), "no writer is started after close");
        assert_eq!(h.entries(None).len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn work_that_panics_is_a_log_line_and_the_writer_goes_on() {
        // history._handle: "History: could not record a change"
        let (h, dir) = shared(FakeHost::default());
        h.later(|_| panic!("boom"));
        h.record(
            "settings",
            "after",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
        assert_eq!(h.entries(None).len(), 1);
        h.close();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Files that note where each read of an area file starts.
    struct Counting {
        inner: FolderFiles,
        reads: Arc<Mutex<Vec<usize>>>,
    }

    impl HistoryFiles for Counting {
        fn read_area(&self, area: &str) -> Option<Vec<u8>> {
            lock(&self.reads).push(0);
            self.inner.read_area(area)
        }
        fn area_stat(&self, area: &str) -> Option<(u128, u64)> {
            self.inner.area_stat(area)
        }
        fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
            lock(&self.reads).push(offset);
            self.inner.read_area_from(area, offset)
        }
        fn ends_cut(&self, area: &str) -> bool {
            self.inner.ends_cut(area)
        }
        fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
            self.inner.append_area(area, text)
        }
        fn write_area(&self, area: &str, text: &str) -> io::Result<()> {
            self.inner.write_area(area, text)
        }
        fn remove_area(&self, area: &str) -> io::Result<()> {
            self.inner.remove_area(area)
        }
        fn area_size(&self, area: &str) -> u64 {
            self.inner.area_size(area)
        }
        fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
            self.inner.kept_read(name)
        }
        fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
            self.inner.kept_write(name, data)
        }
        fn kept_list(&self) -> Vec<(String, u64)> {
            self.inner.kept_list()
        }
        fn kept_remove(&self, name: &str) -> io::Result<()> {
            self.inner.kept_remove(name)
        }
    }

    fn line(id: &str, at: f64, pad: &str) -> String {
        format!(
            "{{\"id\": \"{id}\", \"at\": {at}, \"area\": \"profile\", \"pad\": \"{pad}\"}}
"
        )
    }

    #[test]
    fn the_read_cache_parses_only_what_was_appended() {
        // history._lines (GL-041)
        let dir = temp_folder();
        std::fs::create_dir_all(&dir).unwrap();
        let reads = Arc::new(Mutex::new(Vec::new()));
        let h = History::new(
            Box::new(Counting {
                inner: FolderFiles::new(&dir),
                reads: Arc::clone(&reads),
            }),
            Arc::new(FakeHost::default()),
            Arc::new(VirtualClock::new(
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_100_000),
                std::time::Duration::ZERO,
            )),
        );
        let ids = |h: &History| -> Vec<String> {
            h.lines("profile")
                .iter()
                .map(|e| str_of(e, "id").to_string())
                .collect()
        };
        let path = dir.join("profile.jsonl");
        assert!(ids(&h).is_empty(), "no file, no entries");
        lock(&reads).clear();
        let first = line("a", 1.0, &"p".repeat(100)) + &line("b", 2.0, "q");
        std::fs::write(&path, &first).unwrap();
        assert_eq!(ids(&h), ["a", "b"]);
        assert_eq!(*lock(&reads), [0]);
        // Unchanged: nothing is read.
        assert_eq!(ids(&h), ["a", "b"]);
        assert_eq!(lock(&reads).len(), 1);
        // Appended, the last line cut short: only whole lines are read, from just
        // before the old end (to check the text is the same up to there).
        let c = line("c", 3.0, "r");
        let d = line("d", 4.0, "s");
        let (d_head, d_tail) = d.split_at(10);
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        io::Write::write_all(&mut f, format!("{c}{d_head}").as_bytes()).unwrap();
        drop(f);
        assert_eq!(ids(&h), ["a", "b", "c"]);
        assert_eq!(*lock(&reads), [0, first.len() - TAIL]);
        // The cut line is finished: it is read again with what came after it.
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        io::Write::write_all(&mut f, d_tail.as_bytes()).unwrap();
        drop(f);
        assert_eq!(ids(&h), ["a", "b", "c", "d"]);
        assert_eq!(lock(&reads)[2], first.len() + c.len() - TAIL);
        // A file replaced by another with other text before the old end: read again.
        let other = line("x", 5.0, &"z".repeat(300));
        std::fs::write(&path, &other).unwrap();
        assert_eq!(ids(&h), ["x"]);
        assert_eq!(lock(&reads).last(), Some(&0));
        // A shorter file: read again.
        std::fs::write(&path, line("y", 6.0, "")).unwrap();
        assert_eq!(ids(&h), ["y"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stored_text_numbers_are_read_as_python() {
        assert_eq!(py_float(&json!("1_0.5")), Some(10.5));
        assert_eq!(py_int_or_zero(Some(&json!("1_0"))), 10);
        assert_eq!(py_int_or_zero(Some(&json!("\u{ff17}"))), 7);
    }
}

#[cfg(test)]
mod facade_rules_tests {
    //! The clean-up and Clear History file-text rules.
    use super::*;

    const NOW: f64 = 1_765_000_000.25;

    fn line(id: &str, at: f64, extra: &str) -> String {
        format!("{{\"id\": \"{id}\", \"at\": {at:?}, \"area\": \"settings\"{extra}}}\n")
    }

    #[test]
    fn prune_area_drops_old_entries_keeps_cleared_and_names_kept_files() {
        let text = [
            line("old", NOW - 100.0 * 86_400.0, ""),
            line("cleared", 1.0, ", \"kind\": \"cleared\""),
            line("new", NOW - 1.0, ", \"after\": {\"keptFile\": \"a.png\"}"),
        ]
        .concat();
        let oldest = NOW - 90.0 * 86_400.0;
        match prune_area(&text, oldest, Limit::Int(20 * 1024 * 1024)) {
            PruneStep::Write(new, needed) => {
                assert_eq!(
                    new,
                    [
                        line("cleared", 1.0, ", \"kind\": \"cleared\""),
                        line("new", NOW - 1.0, ", \"after\": {\"keptFile\": \"a.png\"}")
                    ]
                    .concat()
                );
                assert_eq!(needed, HashSet::from(["a.png".to_string()]));
            }
            other => panic!("{other:?}"),
        }
        let kept = line("new", NOW - 1.0, "");
        assert!(matches!(
            prune_area(&kept, oldest, Limit::Int(20 * 1024 * 1024)),
            PruneStep::Same(_)
        ));
    }

    #[test]
    fn prune_area_fits_a_float_limit_oldest_first() {
        let text: String = (0..4)
            .map(|i| {
                line(
                    &format!("e{i}"),
                    NOW + f64::from(i),
                    &format!(", \"pad\": \"{}\"", "x".repeat(100)),
                )
            })
            .collect();
        let each = text.len() / 4;
        let limit = Limit::Float(each as f64 * 2.5);
        match prune_area(&text, 0.0, limit) {
            PruneStep::Write(new, _) => assert_eq!(new.lines().count(), 2),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_lone_surrogate_fails_where_python_encodes() {
        let text = format!(r#"{{"id": "r", "at": {NOW:?}, "title": "lone \ud800"}}"#) + "\n";
        match prune_area(&text, 0.0, Limit::Int(1 << 20)) {
            PruneStep::Fail(e) => {
                assert_eq!((e.start, e.end), (48, 49));
                assert_eq!(
                    e.text(),
                    r"'utf-8' codec can't encode character '\ud800' in position 48: surrogates not allowed"
                );
            }
            other => panic!("{other:?}"),
        }
        let two = concat!(
            r#"{"id": "r", "kind": "cleared", "t": "\udc00\udc01"}"#,
            "\n"
        );
        let e = clear_area(two).unwrap_err();
        assert_eq!(e.end - e.start, 2);
        assert!(e.text().contains("characters in position"));
    }

    #[test]
    fn clear_area_keeps_only_cleared_entries() {
        let text = [
            line("a", 1.0, ""),
            line("c", 2.0, ", \"kind\": \"cleared\""),
        ]
        .concat();
        assert_eq!(
            clear_area(&text).unwrap(),
            Some(line("c", 2.0, ", \"kind\": \"cleared\""))
        );
        assert_eq!(clear_area(&line("a", 1.0, "")).unwrap(), None);
        assert_eq!(clear_area("").unwrap(), None);
    }

    #[test]
    fn kept_names_and_whole_copies() {
        let data = b"picture";
        let name = format!("{}.png", hex::encode(Sha1::digest(data)));
        assert!(named_by_content(&name) && kept_copy_whole(&name, data));
        assert!(!kept_copy_whole(&name, b"changed"));
        assert!(!named_by_content("plain.png") && kept_copy_whole("plain.png", b""));
        assert!(is_kept_copy_name(&name) && !is_kept_copy_name("own notes.txt"));
        assert!(!is_kept_copy_name(&format!(
            "{}.toolongextension",
            "f".repeat(40)
        )));
    }
}
