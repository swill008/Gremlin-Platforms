// SPDX-License-Identifier: GPL-3.0-only

//! Profiles that aren't open, for the Device Library (10 S33-S34). No UI.
//!
//! [`Profiles::profiles_using`] finds the profiles with bindings for some devices: the
//! saved ones in the profiles folder, the Recent list and the open one.
//! [`Profiles::read_profile`] reads one without opening it. [`Profiles`] is also the
//! [`ProfilePort`] Copy, Swap and Change vJoy Output use: `batch` makes one change across
//! several profiles. The open profile is changed in memory and left unsaved (as a Device
//! Pack import, 08 S74); the others are read, changed and saved (each save a History
//! entry). A profile that can't be read or written is named in the warnings and left as it
//! was; the rest still change. No backup copies: the caller's autosave is the way back
//! (D-10-STREAMLINE).
//!
//! What is not in Rust yet, or belongs to the app, is behind small traits: the profiles
//! folder and the Recent list ([`ProfileFiles`]), the open profile ([`OpenProfile`], with
//! [`OpenSlot`] as the plain holder) and History's record of a save ([`ProfileHistory`]).
//!
//! Threads (10 section 6): the open profile and anything shared are touched on the main
//! thread only. Inside [`responsive_enter`] / [`responsive_exit`] (the Device Library
//! window's changes, on the Qt thread) a saved profile's file work, reading and writing it,
//! runs on a program thread through [`background`] while the Qt thread keeps its event loop
//! going through the [`Pump`] the program installed ([`set_pump`]): the window repaints and
//! shows it is busy, user input waits. Anywhere else (a program thread, no pump, already
//! waiting) [`background`] simply runs the step where it is called.
//!
//! Left to the app: `profile.library.prune_for_save()` (unfinished actions
//! leave a profile before it is saved) and `update_for_uuids` (device names, given here
//! as `name_of`).

use std::cell::Cell;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::error::GremlinError;
use crate::flow::FlowGraph;
use crate::library_copy::{profile_name, uid, BatchResult, ChangeFn, ProfilePort};
use crate::module_store::text_of;
use crate::profile_model::{InputKey, InputSnapshot, LoadContext, ProfileModel};
use crate::sync::{lock, Event};
use crate::{clock, threads};
use serde_json::Value;

// ---- responsive() and background() (10 section 6) ----------------------------------

/// A step in the background longer than this is given up (`BACKGROUND_LIMIT_S`); the
/// program thread still ends by itself, and the caller names the step as not done.
pub const BACKGROUND_LIMIT: Duration = Duration::from_secs(300);
/// How often the waiting thread looks whether the step is done.
const LOOK: Duration = Duration::from_millis(10);

/// One turn of the event loop without user input (Qt's
/// `processEvents(ExcludeUserInputEvents)`: repaints, timers, queued calls). False: the
/// program is closing, stop waiting (the old nested loop answering -1).
pub type Pump = Arc<dyn Fn() -> bool + Send + Sync>;

/// The pump and the thread it belongs to (the Qt thread that installed it).
static PUMP: Mutex<Option<(ThreadId, Pump)>> = Mutex::new(None);

thread_local! {
    /// How deep this thread is inside responsive().
    static RESPONSIVE: Cell<usize> = const { Cell::new(0) };
    /// This thread is inside a background() wait (a step started from what
    /// the pump ran meanwhile runs where it is called).
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

/// Installs the event-loop pump for the calling thread (the program's Qt thread, at start);
/// `None` takes it away.
pub fn set_pump(pump: Option<Pump>) {
    let mine = pump.map(|p| (thread::current().id(), p));
    *lock(&PUMP) = mine;
}

/// The pump is one for the whole process: the tests that install one (here and in the
/// Library's pack tests) take turns.
#[cfg(test)]
pub(crate) static PUMP_TESTS: Mutex<()> = Mutex::new(());

/// `with responsive():` entered on this thread (the Device Library window's changes).
pub fn responsive_enter() {
    RESPONSIVE.with(|r| r.set(r.get() + 1));
}

/// `with responsive():` left.
pub fn responsive_exit() {
    RESPONSIVE.with(|r| r.set(r.get().saturating_sub(1)));
}

/// The pump, when this thread is inside responsive(), not already
/// waiting, and is the thread the pump belongs to.
fn pump_here() -> Option<Pump> {
    if RESPONSIVE.with(Cell::get) == 0 || WAITING.with(Cell::get) {
        return None;
    }
    let me = thread::current().id();
    lock(&PUMP)
        .as_ref()
        .filter(|(owner, _)| *owner == me)
        .map(|(_, pump)| Arc::clone(pump))
}

/// Marks this thread as waiting for as long as it lives (a pump that panics clears it too).
struct Waiting;

impl Waiting {
    fn begin() -> Waiting {
        WAITING.with(|w| w.set(true));
        Waiting
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        WAITING.with(|w| w.set(false));
    }
}

/// `background(name, fn)`: `f()`'s value. Called on the pump's thread inside responsive(),
/// `f` runs on a program thread (`Device Library <name>`, through the threads owner) while
/// this thread turns the event loop every [`LOOK`] (bounded waits on the program clock);
/// anywhere else it simply runs here. `f` must not touch the open profile or anything else
/// the main thread owns. `Err`: the step didn't finish within [`BACKGROUND_LIMIT`] (or the
/// program is closing, or no thread could be started); a panic in `f` comes back here.
pub fn background<T, F>(name: &str, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let Some(pump) = pump_here() else {
        return Ok(f());
    };
    let done = Arc::new(Event::new());
    let slot: Arc<Mutex<Option<thread::Result<T>>>> = Arc::new(Mutex::new(None));
    let (finished, out) = (Arc::clone(&done), Arc::clone(&slot));
    let started = threads::start(
        &format!("Device Library {name}"),
        move || {
            let value = panic::catch_unwind(AssertUnwindSafe(f));
            *lock(&out) = Some(value);
            finished.set();
        },
        None,
    );
    if let Err(error) = started {
        log::error!(target: "system", "Device Library: {name} couldn't start: {error}");
        return Err(format!("{name} couldn't start ({error})"));
    }
    {
        let _waiting = Waiting::begin();
        let clock = clock::program();
        let since = clock.monotonic();
        while !done.is_set() && clock.monotonic().saturating_sub(since) < BACKGROUND_LIMIT {
            if !pump() {
                break;
            }
            clock.wait_timeout(&done, LOOK);
        }
    }
    if !done.is_set() {
        log::error!(target: "system", "Device Library: {name} didn't finish in time");
        return Err(format!("{name} didn't finish in time"));
    }
    let value = lock(&slot).take();
    match value {
        Some(Ok(value)) => Ok(value),
        Some(Err(panicked)) => panic::resume_unwind(panicked),
        None => Err(format!("{name} gave no value")),
    }
}

// ---- the ports -------------------------------------------------------------------

/// The profiles folder, the Recent list and file access (`util.profiles_dir`,
/// `config recent-profiles`, `util.same_path`, `module_file.write_text`).
pub trait ProfileFiles: Send + Sync {
    /// The `*.xml` files of the profiles folder and its subfolders, sorted
    /// (`sorted(folder.rglob("*.xml"))`). `Err`: the folder couldn't be read (logged;
    /// the Recent list is still used).
    fn profile_files(&self) -> io::Result<Vec<String>>;
    /// The Recent list (`recent-profiles`), newest first as stored.
    fn recent(&self) -> Vec<String>;
    fn is_file(&self, path: &str) -> bool;
    fn read(&self, path: &str) -> io::Result<Vec<u8>>;
    /// Writes a file safely (a temporary file, then a swap).
    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()>;
    /// `util.path_key`: two spellings of one file give one key.
    fn key(&self, path: &str) -> String {
        path.replace('\\', "/").to_lowercase()
    }
}

/// `util.same_path`: the same file however written; an empty path is none.
fn same_path(files: &dyn ProfileFiles, a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && files.key(a) == files.key(b)
}

/// History's record of a profile save (`history_profile.record_save`, and Search's
/// `search_index.note_saved`).
pub trait ProfileHistory: Send + Sync {
    /// `search_index.note_saved(path)`: Search reads this file's rows again.
    fn note_saved(&self, _path: &str) {}
    /// `history_profile.record_save(path, before, text)`; called only when the text
    /// changed. `by_api`: the inputs the control API changed since the last save, whose
    /// entries are marked "(by API)" (13 S7).
    fn record_save(&self, path: &str, before: Option<&str>, text: &str, by_api: &[InputKey]);
}

/// The open profile, owned by the main thread's side of the app. The old program touched it on
/// the main thread only; the app's implementation does the same.
pub trait OpenProfile: Send + Sync {
    /// `f` gets the open profile (None: there is none).
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>));
    /// A change edited the open profile in memory: every page follows
    /// (`configChanged`, `profileChanged`) and what drives what is announced
    /// (`notify_bindings`, D-01-OWNER-NOTICES). Called once per batch step that changed
    /// it.
    fn announce(&self) {}
}

/// A plain holder of the open profile (tests, the headless run).
#[derive(Default)]
pub struct OpenSlot {
    pub profile: Mutex<Option<ProfileModel>>,
    pub announced: Mutex<u32>,
}

impl OpenSlot {
    pub fn new(profile: Option<ProfileModel>) -> OpenSlot {
        OpenSlot {
            profile: Mutex::new(profile),
            announced: Mutex::new(0),
        }
    }
}

impl OpenProfile for OpenSlot {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        f(lock(&self.profile).as_mut());
    }

    fn announce(&self) {
        *lock(&self.announced) += 1;
    }
}

/// Real files: the profiles folder and a Recent list given at the start.
pub struct DiskFiles {
    pub folder: PathBuf,
    pub recent: Vec<String>,
}

fn collect_xml(folder: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_xml(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "xml") {
            out.push(path);
        }
    }
    Ok(())
}

impl ProfileFiles for DiskFiles {
    fn profile_files(&self) -> io::Result<Vec<String>> {
        if !self.folder.is_dir() {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        collect_xml(&self.folder, &mut found)?;
        found.sort();
        Ok(found
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect())
    }

    fn recent(&self) -> Vec<String> {
        self.recent.clone()
    }

    fn is_file(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    /// Through the one shared save (01 S242), on the program clock.
    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        crate::module_file_io::write_bytes(Path::new(path), bytes, clock::program().as_ref())
            .map_err(|e| e.error)
    }

    fn key(&self, path: &str) -> String {
        let resolved = fs::canonicalize(path).map_or_else(
            |_| path.to_owned(),
            |p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned(),
        );
        resolved.replace('\\', "/").to_lowercase()
    }
}

// ---- rows ------------------------------------------------------------------------

/// One profile with bindings for the devices (`{"path", "name", "open", "actions"}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRow {
    /// "" for an open profile that was never saved.
    pub path: String,
    pub name: String,
    pub open: bool,
    pub actions: i64,
    /// Why the file can't be read ("" for a readable one). Such a row is named and left
    /// unchanged (10 S34); it is only listed when its text names one of the devices.
    pub problem: String,
}

/// The device ids that are ids (normalised text), the others left out.
fn ids(guids: &[String]) -> HashSet<String> {
    guids.iter().filter_map(|g| uid(g)).collect()
}

/// Boxes bound to inputs of these devices (the binding starts not counted): each input's
/// starts reach them through their connections, a box once for the input.
fn action_count(profile: &ProfileModel, wanted: &HashSet<String>) -> i64 {
    let graph = FlowGraph::of(profile.document());
    let mut count = 0i64;
    for input in profile.inputs() {
        if !wanted.contains(&input.device_id) {
            continue;
        }
        let starts: Vec<&str> = input.bindings.iter().map(|b| b.id.as_str()).collect();
        count += graph.reach(&starts).len() as i64;
    }
    count
}

/// The text names one of these devices, in any spelling of its id.
fn text_names(text: &str, wanted: &HashSet<String>) -> bool {
    let flat = |text: &str| text.to_lowercase().replace(['{', '}', '-'], "");
    let text = flat(text);
    wanted.iter().any(|id| text.contains(&flat(id)))
}

fn file_name_of(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

/// `read_profile` on this thread (a file only: safe on a program thread).
fn load_here(
    files: &dyn ProfileFiles,
    ctx: &LoadContext,
    path: &str,
) -> Result<ProfileModel, String> {
    let name = file_name_of(path);
    if !files.is_file(path) {
        return Err(format!("{name}: the file isn't there."));
    }
    let bytes = files
        .read(path)
        .map_err(|e| format!("{name} couldn't be read: {e}"))?;
    // The one decoder (04, new encoding statement): a declared encoding honoured, any other
    // refused by name, bad bytes replaced and said.
    let decoded = crate::file_text::decode(&bytes).map_err(|refused| {
        log::warn!(target: "system", "{name} couldn't be read: {refused}");
        format!("{name} couldn't be read: {refused}")
    })?;
    let text = decoded.text.as_ref();
    let mut model = ProfileModel::load(text, Some(PathBuf::from(path)), ctx).map_err(|e| {
        // XML that is not well formed: ElementTree's own words for it.
        // A `GremlinError` reads as `repr(value)` (`error.GremlinError.__str__`).
        let reason =
            crate::device_pack::xml_error::parse_error_text(text).unwrap_or_else(|| match &e {
                GremlinError::Profile(m) | GremlinError::Gremlin(m) => crate::py_repr::str_repr(m),
                other => other.to_string(),
            });
        // Gripe 92: plain words in the window, the exact cause in the log.
        log::warn!(target: "system", "{name} couldn't be read: {reason}");
        let plain = crate::device_pack::xml_error::plain_read_reason(
            crate::device_pack::xml_error::FileKind::Profile,
            &reason,
        );
        format!("{name} couldn't be read: {plain}")
    })?;
    if decoded.replaced {
        if crate::file_text::first_replaced_log(path) {
            log::warn!(target: "system", "{name}: {}", crate::error::CHARACTERS_REPLACED_SENTENCE);
        }
        model.note_characters_replaced();
    }
    Ok(model)
}

// ---- Profiles ----------------------------------------------------------------------

/// A connected device's name by id.
type NameOf = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The profiles of the Device Library: listing, reading and the batch change.
pub struct Profiles {
    files: Arc<dyn ProfileFiles>,
    open: Arc<dyn OpenProfile>,
    history: Arc<dyn ProfileHistory>,
    /// What a load needs (`Profile(bind=False)`: the Logical Device's and OSC's inputs
    /// are in their module files, so none are bound here).
    pub ctx: LoadContext,
    /// A connected device's name, for the device list a save fills in
    /// (`update_for_uuids`).
    name_of: NameOf,
}

impl Profiles {
    pub fn new(
        files: Arc<dyn ProfileFiles>,
        open: Arc<dyn OpenProfile>,
        history: Arc<dyn ProfileHistory>,
    ) -> Profiles {
        Profiles {
            files,
            open,
            history,
            ctx: LoadContext::default(),
            name_of: Box::new(|_| None),
        }
    }

    pub fn with_names(
        mut self,
        name_of: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Profiles {
        self.name_of = Box::new(name_of);
        self
    }

    /// `is_open_path`: path is the open profile's file ("" is the open profile when it
    /// was never saved).
    pub fn is_open_path(&self, path: &str) -> bool {
        let mut answer = false;
        self.open.with(&mut |current| {
            answer = current.is_some_and(|current| self.is_at(current, path));
        });
        answer
    }

    /// `current` (the open profile) is the profile at `path` ("": never saved).
    fn is_at(&self, current: &ProfileModel, path: &str) -> bool {
        if path.is_empty() || path == "." {
            current.fpath().is_none()
        } else {
            current
                .fpath()
                .is_some_and(|p| same_path(&*self.files, &p.to_string_lossy(), path))
        }
    }

    /// The profiles folder (and its subfolders), then the Recent list,
    /// each file once.
    fn candidates(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |path: String, files: &dyn ProfileFiles| {
            if seen.insert(files.key(&path)) {
                found.push(path);
            }
        };
        match self.files.profile_files() {
            Ok(list) => {
                for path in list {
                    add(path, &*self.files);
                }
            }
            Err(e) => log::error!(
                target: "system",
                "Device Library: the profiles folder couldn't be read: {e}"
            ),
        }
        for entry in self.files.recent() {
            if self.files.is_file(&entry) {
                add(entry, &*self.files);
            }
        }
        found
    }

    /// `open_profile_row`: the open profile's row as it is in memory (an unsaved one has
    /// path ""), or None. `always_open` keeps it with 0 actions when it has no bindings
    /// for these devices (10 S23, 08 S89, D-10-PROFILES).
    pub fn open_profile_row(&self, guids: &[String], always_open: bool) -> Option<ProfileRow> {
        let wanted = ids(guids);
        let mut row = None;
        self.open.with(&mut |current| {
            let Some(current) = current else { return };
            let count = action_count(current, &wanted);
            if count == 0 && !always_open {
                return;
            }
            let path = current
                .fpath()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            row = Some(ProfileRow {
                name: profile_name(&path),
                path,
                open: true,
                actions: count,
                problem: String::new(),
            });
        });
        row
    }

    /// The file's raw text names one of the devices (a damaged file can't be asked).
    fn mentions(&self, path: &str, wanted: &HashSet<String>) -> bool {
        self.files
            .read(path)
            .is_ok_and(|bytes| text_names(&String::from_utf8_lossy(&bytes), wanted))
    }

    /// The saved profiles that name the device anywhere: its inputs, another device's actions,
    /// a script, a kept sound (03 S153). The open one is left out.
    pub fn saved_profiles_naming(&self, guid: &str) -> Vec<String> {
        let wanted = ids(&[guid.to_owned()]);
        self.candidates()
            .into_iter()
            .filter(|path| !self.is_open_path(path) && self.mentions(path, &wanted))
            .collect()
    }

    /// The open profile's path ("" when it was never saved) when it names the device anywhere.
    pub fn open_profile_naming(&self, guid: &str) -> Option<String> {
        let wanted = ids(&[guid.to_owned()]);
        let mut found = None;
        self.open.with(&mut |current| {
            let Some(current) = current else { return };
            if text_names(&current.xml_text_keeping_unfinished(), &wanted) {
                found = Some(
                    current
                        .fpath()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
            }
        });
        found
    }

    /// A saved profile's file as it is, for [`put_back_file`](Self::put_back_file).
    pub fn file_bytes(&self, path: &str) -> io::Result<Vec<u8>> {
        self.files.read(path)
    }

    /// A saved profile's file goes back to what it was, with its own History entry.
    pub fn put_back_file(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        let now = self.files.read(path)?;
        self.files.write(path, bytes)?;
        self.history.note_saved(path);
        if let Some(text) = text_of(bytes) {
            self.history
                .record_save(path, text_of(&now).as_deref(), &text, &[]);
        }
        Ok(())
    }

    /// `saved_profiles_using`: the saved profiles (profiles folder, Recent list) with
    /// bindings for any of these devices, as on disk, leaving out `open_path`. A profile
    /// that can't be read is listed (with its `problem`) when its text names a device.
    pub fn saved_profiles_using(&self, guids: &[String], open_path: &str) -> Vec<ProfileRow> {
        let wanted = ids(guids);
        let mut rows = Vec::new();
        if wanted.is_empty() {
            return rows;
        }
        for path in self.candidates() {
            if same_path(&*self.files, open_path, &path) {
                continue;
            }
            let profile = match self.load(&path) {
                Ok(profile) => profile,
                Err(why) => {
                    // Gripe 38: a damaged profile that names one of the devices is listed,
                    // so it can be named and left unchanged; one that doesn't is no concern.
                    if self.mentions(&path, &wanted) {
                        rows.push(ProfileRow {
                            name: profile_name(&path),
                            path,
                            open: false,
                            actions: 0,
                            problem: why,
                        });
                    }
                    continue;
                }
            };
            let count = action_count(&profile, &wanted);
            if count != 0 {
                rows.push(ProfileRow {
                    name: profile_name(&path),
                    path,
                    open: false,
                    actions: count,
                    problem: String::new(),
                });
            }
        }
        rows
    }

    /// `profiles_using`: the open profile first, as it is now in memory, then the saved
    /// ones as on disk. `always_open`: the open profile is listed even with no bindings
    /// for them (0 actions).
    pub fn profiles_using(&self, guids: &[String], always_open: bool) -> Vec<ProfileRow> {
        if ids(guids).is_empty() && !always_open {
            return Vec::new();
        }
        let mut rows = Vec::new();
        rows.extend(self.open_profile_row(guids, always_open));
        let mut open_path = String::new();
        self.open.with(&mut |current| {
            if let Some(p) = current.and_then(|c| c.fpath().map(Path::to_path_buf)) {
                open_path = p.to_string_lossy().into_owned();
            }
        });
        rows.extend(self.saved_profiles_using(guids, &open_path));
        rows
    }

    /// The profile at `path` read without opening it, or why it can't be
    /// (missing, damaged, a version this program can't read).
    pub fn read_profile(&self, path: &str) -> Result<ProfileModel, String> {
        self.load(path)
    }

    /// `read_profile` through `background("read profile", _read_here, path)`: inside the
    /// Device Library's changes the file is read and parsed on a program thread.
    fn load(&self, path: &str) -> Result<ProfileModel, String> {
        let files = Arc::clone(&self.files);
        let ctx = self.ctx.clone();
        let owned = path.to_owned();
        let name = file_name_of(path);
        background("read profile", move || load_here(&*files, &ctx, &owned))
            .unwrap_or_else(|why| Err(format!("{name} couldn't be read: {why}.")))
    }

    /// `save_profile`: saves a profile that isn't open, written safely, with a History
    /// entry. One whose read replaced characters is refused ([`crate::file_text::kept_as_it_was`]).
    pub fn save_profile(&self, profile: &mut ProfileModel, path: &str) -> Result<(), GremlinError> {
        if profile.characters_replaced() {
            return Err(GremlinError::profile(crate::file_text::kept_as_it_was(
                &file_name_of(path),
            )));
        }
        // The file is written through background("save profile", ...): a program thread
        // inside the Device Library's changes.
        let saved = profile.save(Path::new(path), &*self.name_of, |p, bytes| {
            let files = Arc::clone(&self.files);
            let (target, bytes) = (p.to_string_lossy().into_owned(), bytes.to_vec());
            background("save profile", move || files.write(&target, &bytes))
                .unwrap_or_else(|why| Err(io::Error::new(io::ErrorKind::TimedOut, why)))
                .map_err(|source| GremlinError::Io {
                    context: p.display().to_string(),
                    source,
                })
        })?;
        self.history.note_saved(path);
        if saved.before.as_deref() != Some(saved.text.as_str()) {
            self.history
                .record_save(path, saved.before.as_deref(), &saved.text, &saved.by_api);
        }
        log::debug!(target: "system", "SAVE Profile to_xml {path} ok");
        Ok(())
    }

    // ---- Batch ---------------------------------------------------------------------

    /// `Batch.apply` for one path: the reason it failed, or "".
    fn apply_one(
        &self,
        path: &str,
        label: &str,
        change: &mut ChangeFn<'_>,
        result: &mut BatchResult,
    ) -> String {
        if self.is_open_path(path) {
            if let Some(problem) = self.apply_open(path, label, change, result) {
                return problem;
            }
            // Another profile was opened since the check (a load landed in between): the
            // change goes to the file at `path`, written whole.
        }
        self.apply_saved(path, change, result)
    }

    /// The change in the open profile, when it is still the one at `path`: the reason it
    /// failed, or ""; None, changing nothing, when another profile is open by now. The
    /// check and the change are one step on the open profile, so a load can't come between.
    fn apply_open(
        &self,
        path: &str,
        label: &str,
        change: &mut ChangeFn<'_>,
        result: &mut BatchResult,
    ) -> Option<String> {
        let mut problem = String::new();
        let mut changed_path = None;
        let mut still_open = false;
        self.open.with(&mut |current| {
            let Some(profile) = current.filter(|p| self.is_at(p, path)) else {
                return;
            };
            still_open = true;
            let name = profile_name(
                &profile
                    .fpath()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
            let before = profile.xml_text();
            let was_clean = profile.saved_snapshot() == Some(before.as_str());
            let kept: Vec<(InputKey, Option<InputSnapshot>)> = profile
                .inputs()
                .map(|i| {
                    let key = key_of(i);
                    let snap = profile.input_snapshot(&key);
                    (key, snap)
                })
                .collect();
            let answer = change(profile, true);
            if answer.failed {
                let why = if answer.error.is_empty() {
                    "it couldn't be changed".to_owned()
                } else {
                    answer.error
                };
                put_back(profile, &before, &kept, was_clean, &self.ctx, label);
                problem = format!("{name} (open) wasn't changed: {why}");
                return;
            }
            result.notes.extend(answer.notes);
            result.warnings.extend(answer.warnings);
            profile.note_edit();
            changed_path = Some(
                profile
                    .fpath()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
        });
        if let Some(changed) = changed_path {
            result.changed.push(changed);
            self.open.announce();
        }
        still_open.then_some(problem)
    }

    fn apply_saved(
        &self,
        path: &str,
        change: &mut ChangeFn<'_>,
        result: &mut BatchResult,
    ) -> String {
        let name = file_name_of(path);
        let mut profile = match self.load(path) {
            Ok(p) => p,
            Err(e) => return format!("{e} It was left as it was."),
        };
        let answer = change(&mut profile, false);
        if answer.failed {
            let why = if answer.error.is_empty() {
                "it couldn't be changed".to_owned()
            } else {
                answer.error
            };
            return format!("{name} wasn't changed: {why}");
        }
        if Some(profile.xml_text().as_str()) == profile.saved_snapshot() {
            // Nothing to save: the file stays as it is.
            result.notes.extend(answer.notes);
            result.warnings.extend(answer.warnings);
            return String::new();
        }
        if profile.characters_replaced() {
            // Nothing lost silently: the file keeps the characters this read couldn't.
            let refused = crate::file_text::kept_as_it_was(&name);
            log::warn!(target: "system", "{path}: {refused}");
            return refused;
        }
        if let Err(e) = self.save_profile(&mut profile, path) {
            log::error!(target: "system", "Copy/Swap: {path} couldn't be saved: {e}");
            return format!("{name} couldn't be saved ({e}); it was left as it was.");
        }
        result.notes.extend(answer.notes);
        result.warnings.extend(answer.warnings);
        result.changed.push(path.to_owned());
        String::new()
    }
}

fn key_of(input: &crate::profile_xml::Input) -> InputKey {
    InputKey::new(
        &input.device_id,
        crate::event::InputType::from_name(&input.input_type)
            .unwrap_or(crate::event::InputType::Invalid),
        input.input_id.trim().parse().unwrap_or(0),
        &input.mode,
    )
}

/// After a change that failed, the open profile's inputs go back to what
/// they were: inputs the change added leave, inputs it removed or edited get their
/// snapshots back. (The old `Library.change` also put the structure back; here the
/// inputs carry their actions, so putting them back is the whole way back.)
fn put_back(
    profile: &mut ProfileModel,
    before: &str,
    kept: &[(InputKey, Option<InputSnapshot>)],
    was_clean: bool,
    ctx: &LoadContext,
    label: &str,
) {
    if profile.xml_text() == before {
        return;
    }
    let now: Vec<InputKey> = profile.inputs().map(key_of).collect();
    for key in &now {
        if !kept.iter().any(|(k, _)| k == key) {
            profile.drop_inputs(&key.device_id, std::slice::from_ref(key));
        }
    }
    for (key, snap) in kept {
        let missing = profile.input(key).is_none();
        if missing {
            profile.get_or_create_input(key);
        }
        if missing || profile.input_snapshot(key).as_ref() != snap.as_ref() {
            if let Err(e) = profile.put_input(key, snap.as_ref(), false) {
                log::error!(
                    target: "system",
                    "Device Library: an input couldn't be put back: {e}"
                );
            }
        }
    }
    if profile.xml_text() == before {
        return;
    }
    // Put back, but not in the order they had (an input put back goes last). A profile
    // that was saved is read again from its own text so it is exactly as it was; one with
    // unsaved edits keeps the put-back inputs (the same meaning).
    if was_clean {
        if let Ok(mut again) =
            ProfileModel::load(before, profile.fpath().map(Path::to_path_buf), ctx)
        {
            std::mem::swap(profile, &mut again);
            return;
        }
    }
    log::error!(
        target: "system",
        "Device Library: the open profile couldn't be put back fully ({label})"
    );
}

/// Which run of the program this is: a loaded profile's number counts only in its own run.
fn run_mark() -> &'static str {
    static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RUN.get_or_init(|| {
        let started = clock::program()
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        format!("{}-{started}", std::process::id())
    })
}

/// Which loaded profile is open in `open` (`ProfilePort::open_model`); None: none is open.
pub fn open_model_of(open: &dyn OpenProfile) -> Option<String> {
    let mut found = None;
    open.with(&mut |current| {
        found = current.map(|c| format!("{}-{}", run_mark(), c.id()));
    });
    found
}

impl Profiles {
    /// What a profile's file holds now, as a short mark; "" when there is no file.
    fn disk_mark(&self, path: &str) -> String {
        self.files
            .read(path)
            .map(|bytes| crate::fingerprint::sha1_hex(&bytes, 40))
            .unwrap_or_default()
    }
}

impl ProfilePort for Profiles {
    fn open_model(&self) -> Option<String> {
        open_model_of(self.open.as_ref())
    }

    fn open_path(&self) -> Option<String> {
        let mut path = None;
        self.open.with(&mut |current| {
            path = current.map(|c| {
                c.fpath()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
        });
        path
    }

    fn running(&self) -> bool {
        let mut running = false;
        self.open.with(&mut |current| {
            running = current.is_some_and(|c| c.edits_locked());
        });
        running
    }

    fn open_mark(&self) -> Option<Value> {
        let model = self.open_model()?;
        let path = self.open_path()?;
        let disk = if path.is_empty() {
            String::new()
        } else {
            self.disk_mark(&path)
        };
        Some(serde_json::json!({"path": path, "disk": disk, "model": model}))
    }

    fn got_change(&self, path: &str, mark: &Value) -> bool {
        let text = |key: &str| mark.get(key).and_then(Value::as_str).unwrap_or_default();
        let same_profile = || self.open_model().as_deref() == Some(text("model"));
        if path.is_empty() {
            // No file to look in: only the never-saved profile the change was made in.
            return !text("path").is_empty() || same_profile();
        }
        if self.files.key(path) != self.files.key(text("path")) {
            return true;
        }
        (self.is_open_path(path) && same_profile()) || self.disk_mark(path) != text("disk")
    }

    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        if self.is_open_path(path) {
            let mut seen = false;
            self.open.with(&mut |current| {
                if let Some(c) = current {
                    f(c);
                    seen = true;
                }
            });
            if seen {
                return Ok(());
            }
        }
        f(&self.load(path)?);
        Ok(())
    }

    /// `Batch(paths, label).apply(change)`.
    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        let mut result = BatchResult {
            ok: true,
            ..BatchResult::default()
        };
        let mut seen = HashSet::new();
        let mut once = Vec::new();
        for path in paths {
            let key = if self.is_open_path(path) {
                "<open>".to_owned()
            } else {
                path.to_lowercase()
            };
            if seen.insert(key) {
                once.push(path.clone());
            }
        }
        let mut problems = Vec::new();
        for path in &once {
            let problem = self.apply_one(path, label, change, &mut result);
            if !problem.is_empty() {
                problems.push(problem.clone());
                result.failed_in(path, problem);
            }
        }
        result.finish(label, &problems);
        result
    }

    /// The open profile, or a file.
    fn exists(&self, stored: &str) -> bool {
        if stored.trim().is_empty() {
            return false;
        }
        if self.is_open_path(stored) {
            return true;
        }
        stored != "." && self.files.is_file(stored)
    }

    fn is_the_open_profile(&self, path: &str) -> bool {
        Profiles::is_open_path(self, path)
    }
}

#[cfg(test)]
mod tests;
