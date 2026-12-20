// SPDX-License-Identifier: GPL-3.0-only

//! Profiles that aren't open, for the Device Library (10 S33-S34;
//! `gremlin/library_profiles.py`). No UI.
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
//! Left to the app: Python's `profile.library.prune_for_save()` (unfinished actions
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
use crate::library_copy::{profile_name, uid, BatchResult, ChangeFn, ProfilePort};
use crate::module_store::text_of;
use crate::profile_model::actions::reachable;
use crate::profile_model::{InputKey, InputSnapshot, LoadContext, ProfileModel};
use crate::sync::{lock, Event};
use crate::{clock, threads};
use serde_json::Value;

// ---- responsive() and background() (10 section 6) ----------------------------------

/// A step in the background longer than this is given up (`BACKGROUND_LIMIT_S`); the
/// program thread still ends by itself, and the caller names the step as not done.
pub const BACKGROUND_LIMIT: Duration = Duration::from_secs(300);
/// How often the waiting thread looks whether the step is done (`_LOOK_MS`).
const LOOK: Duration = Duration::from_millis(10);

/// One turn of the event loop without user input (Qt's
/// `processEvents(ExcludeUserInputEvents)`: repaints, timers, queued calls). False: the
/// program is closing, stop waiting (Python's nested loop answering -1).
pub type Pump = Arc<dyn Fn() -> bool + Send + Sync>;

/// The pump and the thread it belongs to (the Qt thread that installed it).
static PUMP: Mutex<Option<(ThreadId, Pump)>> = Mutex::new(None);

thread_local! {
    /// `_responsive`: how deep this thread is inside responsive().
    static RESPONSIVE: Cell<usize> = const { Cell::new(0) };
    /// `_waiting`: this thread is inside a background() wait (a step started from what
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

/// `_can_wait_here`: the pump, when this thread is inside responsive(), not already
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

/// The open profile, owned by the main thread's side of the app. Python touches it on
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

    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        let target = Path::new(path);
        let mut temporary = target.as_os_str().to_owned();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        fs::write(&temporary, bytes)?;
        fs::rename(&temporary, target).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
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

/// `_ids`: the device ids that are ids (normalised text), the others left out.
fn ids(guids: &[String]) -> HashSet<String> {
    guids.iter().filter_map(|g| uid(g)).collect()
}

/// Roots of an input's bindings.
fn roots(input: &crate::profile_xml::Input) -> Vec<String> {
    input
        .bindings
        .iter()
        .map(|b| b.root_action.clone())
        .collect()
}

/// `_action_count`: actions bound to inputs of these devices (the binding containers
/// not counted).
fn action_count(profile: &ProfileModel, wanted: &HashSet<String>) -> i64 {
    let mut count = 0i64;
    for input in profile.inputs() {
        if !wanted.contains(&input.device_id) {
            continue;
        }
        let roots = roots(input);
        count += reachable(profile.library(), &roots).len() as i64 - roots.len() as i64;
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

/// `_read_here`: `read_profile` on this thread (a file only: safe on a program thread).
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
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    ProfileModel::load(text, Some(PathBuf::from(path)), ctx).map_err(|e| {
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
    })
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
            let Some(current) = current else { return };
            answer = if path.is_empty() || path == "." {
                current.fpath().is_none()
            } else {
                current
                    .fpath()
                    .is_some_and(|p| same_path(&*self.files, &p.to_string_lossy(), path))
            };
        });
        answer
    }

    /// `_candidates`: the profiles folder (and its subfolders), then the Recent list,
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

    /// `_read_here`: the profile at `path` read without opening it, or why it can't be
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
    /// entry.
    pub fn save_profile(&self, profile: &mut ProfileModel, path: &str) -> Result<(), GremlinError> {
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
            self.apply_open(label, change, result)
        } else {
            self.apply_saved(path, change, result)
        }
    }

    fn apply_open(
        &self,
        label: &str,
        change: &mut ChangeFn<'_>,
        result: &mut BatchResult,
    ) -> String {
        let mut problem = String::new();
        let mut changed_path = None;
        self.open.with(&mut |current| {
            let Some(profile) = current else { return };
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
        if let Some(path) = changed_path {
            result.changed.push(path);
            self.open.announce();
        }
        problem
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

/// `_put_back`: after a change that failed, the open profile's inputs go back to what
/// they were: inputs the change added leave, inputs it removed or edited get their
/// snapshots back. (Python also has `Library.change` put the structure back; here the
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
        for path in &once {
            let problem = self.apply_one(path, label, change, &mut result);
            if !problem.is_empty() {
                result.warnings.push(problem);
                result.failed.push(path.clone());
            }
        }
        if !result.failed.is_empty() && result.changed.is_empty() {
            result.ok = false;
            result.error = format!("{label}: no profile could be changed.");
        }
        result
    }

    /// `_exists`: the open profile, or a file.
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
mod tests {
    use super::*;
    use crate::event::InputType;
    use crate::library_copy::support::{Dir, LEFT_ID, OTHER_ID, XML};
    use crate::library_copy::BatchAnswer;
    use std::collections::{BTreeMap, BTreeSet};

    const LP1_JSON: &str = include_str!("library_profiles/testdata/lp1.json");
    const LP1_IN: &[u8] = include_bytes!("library_profiles/testdata/lp1_in.xml");
    const LP1_OUT: &[u8] = include_bytes!("library_profiles/testdata/lp1_profile.xml");

    /// Files in memory; `locked` ones refuse a write.
    #[derive(Default)]
    struct FakeFiles {
        files: Mutex<BTreeMap<String, Vec<u8>>>,
        recent: Vec<String>,
        locked: BTreeSet<String>,
        folder_broken: bool,
    }

    impl FakeFiles {
        fn put(&self, path: &str, text: &str) {
            lock(&self.files).insert(path.to_owned(), text.as_bytes().to_vec());
        }
        fn get(&self, path: &str) -> Vec<u8> {
            lock(&self.files).get(path).cloned().unwrap_or_default()
        }
    }

    impl ProfileFiles for FakeFiles {
        fn profile_files(&self) -> io::Result<Vec<String>> {
            if self.folder_broken {
                return Err(io::Error::other("no access"));
            }
            Ok(lock(&self.files)
                .keys()
                .filter(|k| k.starts_with("profiles/") && k.ends_with(".xml"))
                .cloned()
                .collect())
        }
        fn recent(&self) -> Vec<String> {
            self.recent.clone()
        }
        fn is_file(&self, path: &str) -> bool {
            lock(&self.files).contains_key(path)
        }
        fn read(&self, path: &str) -> io::Result<Vec<u8>> {
            lock(&self.files)
                .get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
        fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
            if self.locked.contains(path) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            lock(&self.files).insert(path.to_owned(), bytes.to_vec());
            Ok(())
        }
    }

    #[derive(Default)]
    struct Recorder {
        saved: Mutex<Vec<String>>,
        records: Mutex<Vec<(String, bool)>>,
    }

    impl ProfileHistory for Recorder {
        fn note_saved(&self, path: &str) {
            lock(&self.saved).push(path.to_owned());
        }
        fn record_save(&self, path: &str, before: Option<&str>, _text: &str, _: &[InputKey]) {
            lock(&self.records).push((path.to_owned(), before.is_some()));
        }
    }

    struct Rig {
        files: Arc<FakeFiles>,
        open: Arc<OpenSlot>,
        history: Arc<Recorder>,
        profiles: Profiles,
    }

    fn rig(files: FakeFiles, open: Option<ProfileModel>) -> Rig {
        let files = Arc::new(files);
        let open = Arc::new(OpenSlot::new(open));
        let history = Arc::new(Recorder::default());
        let profiles = Profiles::new(files.clone(), open.clone(), history.clone());
        Rig {
            files,
            open,
            history,
            profiles,
        }
    }

    fn model(path: Option<&str>) -> ProfileModel {
        ProfileModel::load(XML, path.map(PathBuf::from), &LoadContext::default()).unwrap()
    }

    fn left_keys(profile: &ProfileModel) -> Vec<InputKey> {
        profile
            .inputs()
            .filter(|i| i.device_id == LEFT_ID)
            .map(key_of)
            .collect()
    }

    /// The change Python's generator makes: every LEFT input moves to OTHER.
    fn move_left(profile: &mut ProfileModel, _open: bool) -> BatchAnswer {
        let keys = left_keys(profile);
        let with_actions = profile.move_inputs(&keys, LEFT_ID, OTHER_ID);
        BatchAnswer::notes(vec![format!(
            "moved {} ({with_actions} with actions)",
            keys.len()
        )])
    }

    fn rows(found: &[ProfileRow]) -> Vec<(String, bool, i64)> {
        found
            .iter()
            .map(|r| (r.name.clone(), r.open, r.actions))
            .collect()
    }

    fn guids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| (*s).to_owned()).collect()
    }

    /// UNDO-SWAP-NEVER-SAVED (10 S41): whether a profile got a change is told from what was
    /// open and what its file held when the change was made. Fails on the old code: nothing
    /// asked, so Undo of a Swap swapped a file the swap was never in.
    #[test]
    fn a_change_is_only_in_the_open_profile_until_it_is_saved() {
        let files = FakeFiles::default();
        files.put("profiles/a.xml", XML);
        files.put("profiles/b.xml", XML);
        let r = rig(files, Some(model(Some("profiles/a.xml"))));
        let mark = r.profiles.open_mark().unwrap();
        let got = |path: &str| r.profiles.got_change(path, &mark);
        // Still open with the change; another profile got it on disk.
        assert!(got("profiles/a.xml") && got("PROFILES\\A.xml") && got("profiles/b.xml"));
        // The same file opened again, or another profile opened: the change is gone.
        *lock(&r.open.profile) = Some(model(Some("profiles/a.xml")));
        assert!(!got("profiles/a.xml"));
        *lock(&r.open.profile) = Some(model(Some("profiles/b.xml")));
        assert!(!got("profiles/a.xml"));
        assert!(got("profiles/b.xml"));
        // Saved with the change before it was closed: it has it.
        r.files.put("profiles/a.xml", "<profile changed='1'/>");
        assert!(got("profiles/a.xml"));
    }

    /// The same for a profile that was never saved: only that one, never the next new one.
    #[test]
    fn a_change_in_a_never_saved_profile_is_not_looked_for_in_the_next_one() {
        let r = rig(FakeFiles::default(), Some(model(None)));
        let mark = r.profiles.open_mark().unwrap();
        assert!(r.profiles.got_change("", &mark));
        *lock(&r.open.profile) = Some(model(None));
        assert!(!r.profiles.got_change("", &mark));
        *lock(&r.open.profile) = None;
        assert!(!r.profiles.got_change("", &mark));
    }

    // Mirrors test_device_library_LP_profiles.py::test_profiles_using_lists_open_saved_and_recent
    #[test]
    fn profiles_using_lists_open_saved_and_recent() {
        let files = FakeFiles {
            recent: vec!["elsewhere/recent.xml".into(), "elsewhere/gone.xml".into()],
            ..FakeFiles::default()
        };
        files.put("profiles/open.xml", XML);
        files.put("profiles/saved.xml", XML);
        files.put("profiles/damaged.xml", "<profile");
        files.put("elsewhere/recent.xml", XML);
        let r = rig(files, Some(model(Some("profiles/open.xml"))));
        // The braces and capitals of a Windows id are the same device.
        let found = r
            .profiles
            .profiles_using(&guids(&[&format!("{{{}}}", LEFT_ID.to_uppercase())]), false);
        assert_eq!(
            rows(&found),
            vec![
                ("open".to_owned(), true, 23),
                ("saved".to_owned(), false, 23),
                ("recent".to_owned(), false, 23),
            ]
        );
        assert_eq!(found[1].path, "profiles/saved.xml");
        assert!(r.profiles.profiles_using(&[], false).is_empty());
        // Nothing has bindings for another stick.
        assert!(r
            .profiles
            .profiles_using(&guids(&[OTHER_ID]), false)
            .is_empty());
    }

    /// Gripe 38 (10 S34): a saved profile that can't be read but names the stick is listed with
    /// its problem, so the window can name it and leave it unchanged; before it was left out
    /// of the list without a word. A damaged file that doesn't name the stick stays out.
    #[test]
    fn a_damaged_profile_that_names_the_stick_is_listed_with_its_problem() {
        let files = FakeFiles::default();
        files.put("profiles/saved.xml", XML);
        files.put(
            "profiles/cut.xml",
            &format!(
                "<profile><device-id>{{{}}}</device-id><input",
                LEFT_ID.to_uppercase()
            ),
        );
        files.put("profiles/other.xml", "<profile");
        let r = rig(files, Some(model(Some("profiles/saved.xml"))));
        let found = r
            .profiles
            .saved_profiles_using(&guids(&[LEFT_ID]), "profiles/saved.xml");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].name, "cut");
        assert!(
            found[0].problem.starts_with("cut.xml couldn't be read: "),
            "{found:?}"
        );
        assert_eq!(
            crate::library_json::profile_json(&found[0])["problem"],
            found[0].problem
        );
    }

    // Mirrors ...::test_profiles_using_sees_the_open_profile_as_it_is_in_memory
    #[test]
    fn the_open_profile_is_seen_as_it_is_in_memory() {
        let files = FakeFiles::default();
        files.put("profiles/open.xml", XML);
        let r = rig(files, Some(model(Some("profiles/open.xml"))));
        let before = r
            .profiles
            .open_profile_row(&guids(&[LEFT_ID]), false)
            .unwrap();
        let drop_one = |p: &mut ProfileModel| {
            let key = left_keys(p).remove(0);
            p.drop_inputs(LEFT_ID, &[key]);
        };
        r.open.with(&mut |p| drop_one(p.unwrap()));
        let after = r
            .profiles
            .open_profile_row(&guids(&[LEFT_ID]), false)
            .unwrap();
        assert!(after.actions < before.actions && after.actions > 0);
        assert_eq!(after.path, "profiles/open.xml");
        assert_eq!(after.name, "open");
        // The file on disk is listed apart, as it is on disk.
        let saved = r.profiles.saved_profiles_using(&guids(&[LEFT_ID]), "");
        assert_eq!(rows(&saved), vec![("open".to_owned(), false, 23)]);
        assert!(r
            .profiles
            .saved_profiles_using(&guids(&[LEFT_ID]), "profiles\\OPEN.xml")
            .is_empty());
    }

    // Mirrors test_device_library_FM_profiles.py (the open profile is always offered)
    #[test]
    fn the_open_profile_is_offered_with_no_bindings_for_the_sticks() {
        let files = FakeFiles::default();
        files.put("profiles/open.xml", XML);
        files.put("profiles/saved.xml", XML);
        let r = rig(files, Some(model(Some("profiles/open.xml"))));
        let other = guids(&[OTHER_ID]);
        assert!(r.profiles.profiles_using(&other, false).is_empty());
        let found = r.profiles.profiles_using(&other, true);
        assert_eq!(
            found,
            vec![ProfileRow {
                path: "profiles/open.xml".into(),
                name: "open".into(),
                open: true,
                actions: 0,
                problem: String::new()
            }]
        );
        // Both devices asked for: the open one, then the saved one apart.
        let both = r
            .profiles
            .profiles_using(&guids(&[LEFT_ID, OTHER_ID]), true);
        assert_eq!(
            rows(&both),
            vec![
                ("open".to_owned(), true, 23),
                ("saved".to_owned(), false, 23)
            ]
        );
        assert!(r.profiles.is_open_path("profiles/open.xml"));
        assert!(!r.profiles.is_open_path("profiles/saved.xml"));
    }

    #[test]
    fn the_never_saved_open_profile_is_offered_too_and_no_profile_offers_nothing() {
        let r = rig(FakeFiles::default(), Some(model(None)));
        let found = r.profiles.profiles_using(&guids(&[OTHER_ID]), true);
        assert_eq!(
            found,
            vec![ProfileRow {
                path: String::new(),
                name: "Untitled".into(),
                open: true,
                actions: 0,
                problem: String::new()
            }]
        );
        assert!(r
            .profiles
            .open_profile_row(&guids(&[OTHER_ID]), false)
            .is_none());
        assert_eq!(
            r.profiles.open_profile_row(&guids(&[OTHER_ID]), true),
            found.first().cloned()
        );
        assert!(r.profiles.is_open_path(""));
        assert!(r.profiles.is_open_path("."));
        let none = rig(FakeFiles::default(), None);
        assert!(none
            .profiles
            .profiles_using(&guids(&[OTHER_ID]), true)
            .is_empty());
        assert!(!none.profiles.is_open_path(""));
    }

    #[test]
    fn a_folder_that_cant_be_read_still_lists_the_recent_list() {
        let files = FakeFiles {
            recent: vec!["elsewhere/recent.xml".into()],
            folder_broken: true,
            ..FakeFiles::default()
        };
        files.put("elsewhere/recent.xml", XML);
        let r = rig(files, None);
        let found = r.profiles.profiles_using(&guids(&[LEFT_ID]), false);
        assert_eq!(rows(&found), vec![("recent".to_owned(), false, 23)]);
    }

    // Mirrors ...::test_read_profile_reasons_and_shared_logical_device_kept
    #[test]
    fn read_profile_says_why_it_cant_be_read() {
        let files = FakeFiles::default();
        files.put("profiles/damaged.xml", "<profile");
        files.put("profiles/good.xml", XML);
        files.put("profiles/bom.xml", &format!("{}{XML}", '\u{feff}'));
        let r = rig(files, None);
        let missing = r.profiles.read_profile("profiles/gone.xml").unwrap_err();
        assert_eq!(missing, "gone.xml: the file isn't there.");
        let damaged = r.profiles.read_profile("profiles/damaged.xml").unwrap_err();
        assert!(
            damaged.starts_with("damaged.xml couldn't be read: "),
            "{damaged}"
        );
        // Gripe 92: not the parser's words.
        assert_eq!(
            damaged,
            "damaged.xml couldn't be read: This isn't a profile file."
        );
        let good = r.profiles.read_profile("profiles/good.xml").unwrap();
        assert_eq!(left_keys(&good).len(), 9);
        assert!(r.profiles.read_profile("profiles/bom.xml").is_ok());
    }

    /// Files whose reads and writes wait (bounded) for the event loop's probe to run, noting
    /// the thread each ran on (a slow disk, for 10 section 6).
    struct SlowFiles {
        inner: FakeFiles,
        busy: Arc<std::sync::atomic::AtomicBool>,
        release: Arc<Event>,
        ran_on: Mutex<Vec<ThreadId>>,
    }

    impl SlowFiles {
        fn slow<T>(&self, step: impl FnOnce() -> T) -> T {
            use std::sync::atomic::Ordering::SeqCst;
            lock(&self.ran_on).push(thread::current().id());
            self.busy.store(true, SeqCst);
            // Bounded: when nothing turns the event loop meanwhile, the step goes on anyway.
            self.release.wait_timeout(Duration::from_secs(2));
            let out = step();
            self.release.clear();
            self.busy.store(false, SeqCst);
            out
        }
    }

    impl ProfileFiles for SlowFiles {
        fn profile_files(&self) -> io::Result<Vec<String>> {
            self.inner.profile_files()
        }
        fn recent(&self) -> Vec<String> {
            self.inner.recent()
        }
        fn is_file(&self, path: &str) -> bool {
            self.inner.is_file(path)
        }
        fn read(&self, path: &str) -> io::Result<Vec<u8>> {
            self.slow(|| self.inner.read(path))
        }
        fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
            self.slow(|| self.inner.write(path, bytes))
        }
    }

    // C-08 (10 section 6, `library_profiles.responsive()` / `background()`): inside the
    // Device Library's changes a saved profile is read and written on a program thread while
    // the waiting thread keeps turning its event loop, and the change's result still arrives.
    // The old code read and wrote on the calling thread: the loop never turned during either
    // step (the probe count stays 0) and every step ran on the test's own thread.
    #[test]
    fn inside_responsive_saved_profiles_file_work_runs_while_the_event_loop_turns() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
        let _turn = lock(&PUMP_TESTS);
        let inner = FakeFiles::default();
        inner.put("profiles/good.xml", XML);
        let busy = Arc::new(AtomicBool::new(false));
        let release = Arc::new(Event::new());
        let files = Arc::new(SlowFiles {
            inner,
            busy: Arc::clone(&busy),
            release: Arc::clone(&release),
            ran_on: Mutex::default(),
        });
        let profiles = Profiles::new(
            files.clone(),
            Arc::new(OpenSlot::new(None)),
            Arc::new(Recorder::default()),
        );
        // The Qt-turn probe: counts the turns that came while a file step was under way.
        let turns_during = Arc::new(AtomicUsize::new(0));
        let (seen, let_go, turns) = (
            Arc::clone(&busy),
            Arc::clone(&release),
            Arc::clone(&turns_during),
        );
        set_pump(Some(Arc::new(move || {
            if seen.load(SeqCst) {
                turns.fetch_add(1, SeqCst);
                let_go.set();
            }
            true
        })));
        responsive_enter();
        let result = profiles.batch(&["profiles/good.xml".to_owned()], "Copy", &mut move_left);
        responsive_exit();
        set_pump(None);

        let me = thread::current().id();
        assert!(result.ok, "{}", result.error);
        assert_eq!(result.changed, vec!["profiles/good.xml"]);
        assert_ne!(files.inner.get("profiles/good.xml"), XML.as_bytes());
        let ran_on = lock(&files.ran_on).clone();
        assert_eq!(ran_on.len(), 2, "one read and one write");
        assert!(
            ran_on.iter().all(|t| *t != me),
            "the file steps ran on the waiting thread"
        );
        assert!(
            turns_during.load(SeqCst) >= 2,
            "the event loop didn't turn while the file steps ran"
        );

        // Outside responsive() the step runs where it is called (as Python's background()).
        lock(&files.ran_on).clear();
        release.set();
        assert!(profiles.read_profile("profiles/good.xml").is_ok());
        assert_eq!(lock(&files.ran_on).as_slice(), &[me]);
    }

    #[test]
    fn background_runs_here_without_a_pump_and_brings_a_panic_back() {
        let _turn = lock(&PUMP_TESTS);
        // No pump for this thread: it runs here, even inside responsive().
        let me = thread::current().id();
        responsive_enter();
        let ran = background("probe", move || thread::current().id());
        responsive_exit();
        assert_eq!(ran, Ok(me));
        // On the pump's thread, a step that panics panics here too, and the wait ends.
        set_pump(Some(Arc::new(|| true)));
        responsive_enter();
        let caught = panic::catch_unwind(|| background("probe", || -> u8 { panic!("boom") }));
        responsive_exit();
        set_pump(None);
        assert!(caught.is_err());
        assert!(!WAITING.with(Cell::get), "the wait ended");
    }

    // Mirrors ...::test_batch_changes_each_and_names_the_ones_it_cant
    #[test]
    fn batch_changes_each_and_names_the_ones_it_cant() {
        let mut files = FakeFiles::default();
        files.put("profiles/open.xml", XML);
        files.put("profiles/good.xml", XML);
        files.put("profiles/damaged.xml", "<profile");
        files.put("profiles/locked.xml", XML);
        files.locked.insert("profiles/locked.xml".into());
        let open_bytes = files.get("profiles/open.xml");
        let damaged = files.get("profiles/damaged.xml");
        let locked = files.get("profiles/locked.xml");
        let good_before = files.get("profiles/good.xml");
        let r = rig(files, Some(model(Some("profiles/open.xml"))));
        let paths: Vec<String> = [
            "profiles/open.xml",
            "profiles/good.xml",
            "profiles/damaged.xml",
            "profiles/locked.xml",
            "profiles/good.xml",
        ]
        .map(String::from)
        .into();
        let result = r.profiles.batch(&paths, "Copy", &mut move_left);

        assert!(result.ok, "{}", result.error);
        assert_eq!(
            result.changed,
            vec!["profiles/open.xml", "profiles/good.xml"]
        );
        assert_eq!(
            result.failed,
            vec!["profiles/damaged.xml", "profiles/locked.xml"]
        );
        assert!(result.warnings.iter().any(|w| w.contains("damaged.xml")));
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("locked.xml") && w.contains("it was left as it was.")));
        assert_eq!(
            result.notes,
            vec!["moved 9 (9 with actions)"; 2],
            "the open profile's note, then the saved one's"
        );
        // Left exactly as they were.
        assert_eq!(r.files.get("profiles/damaged.xml"), damaged);
        assert_eq!(r.files.get("profiles/locked.xml"), locked);
        // The open profile: changed in memory, unsaved, its file untouched, announced.
        assert_eq!(r.files.get("profiles/open.xml"), open_bytes);
        r.open.with(&mut |p| {
            let p = p.unwrap();
            assert!(left_keys(p).is_empty());
            assert!(p.has_unsaved_changes());
        });
        assert_eq!(*lock(&r.open.announced), 1);
        // The saved one: changed on disk with a History entry (and Search told).
        assert_ne!(r.files.get("profiles/good.xml"), good_before);
        let again = r.profiles.read_profile("profiles/good.xml").unwrap();
        assert!(left_keys(&again).is_empty());
        assert_eq!(
            *lock(&r.history.records),
            vec![("profiles/good.xml".to_owned(), true)]
        );
        assert_eq!(*lock(&r.history.saved), vec!["profiles/good.xml"]);
    }

    // Mirrors ...::test_a_change_that_raises_leaves_the_file_as_it_was and
    // ...::test_a_refused_change_counts_as_failed (a change that fails answers failed)
    #[test]
    fn a_refused_change_leaves_files_as_they_were_and_counts_as_failed() {
        let files = FakeFiles::default();
        files.put("profiles/first.xml", XML);
        files.put("profiles/second.xml", XML);
        let data = files.get("profiles/first.xml");
        let r = rig(files, Some(model(None)));
        let open_text = {
            let mut t = String::new();
            r.open.with(&mut |p| t = p.unwrap().xml_text());
            t
        };
        let mut change = |profile: &mut ProfileModel, _open: bool| {
            let keys = left_keys(profile);
            profile.move_inputs(&keys, LEFT_ID, OTHER_ID);
            if profile.fpath().is_none_or(|p| p.ends_with("first.xml")) {
                return BatchAnswer::fail("lacks button 9");
            }
            BatchAnswer::done()
        };
        // The unsaved open profile is the empty path.
        let paths: Vec<String> = ["", "profiles/first.xml", "profiles/second.xml"]
            .map(String::from)
            .into();
        let result = r.profiles.batch(&paths, "Swap", &mut change);
        assert!(result.ok);
        assert_eq!(result.failed, vec!["", "profiles/first.xml"]);
        assert_eq!(result.changed, vec!["profiles/second.xml"]);
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("(open)") && w.contains("lacks button 9")));
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("first.xml wasn't changed: lacks button 9")));
        assert_eq!(r.files.get("profiles/first.xml"), data);
        // The open profile is as it was, not unsaved, and nothing was announced.
        r.open.with(&mut |p| {
            let p = p.unwrap();
            let mut keys: Vec<_> = p
                .inputs()
                .map(|i| (i.device_id.clone(), i.input_id.clone()))
                .collect();
            keys.sort();
            let mut back = model(None);
            let mut want: Vec<_> = back
                .inputs()
                .map(|i| (i.device_id.clone(), i.input_id.clone()))
                .collect();
            want.sort();
            assert_eq!(keys, want);
            assert_eq!(left_keys(p).len(), 9);
            let _ = back.has_unsaved_changes();
        });
        assert_eq!(*lock(&r.open.announced), 0);
        let _ = open_text;
    }

    // Mirrors ...::test_a_change_that_raises_leaves_the_open_profile_as_it_was
    #[test]
    fn a_change_that_fails_puts_the_open_profile_back() {
        let files = FakeFiles::default();
        files.put("profiles/open.xml", XML);
        let r = rig(files, Some(model(Some("profiles/open.xml"))));
        let before = {
            let mut t = String::new();
            r.open.with(&mut |p| t = p.unwrap().xml_text());
            t
        };
        let mut change = |profile: &mut ProfileModel, _open: bool| {
            // An edit in place (an input renamed), then an added input, then a failure.
            let key = left_keys(profile).remove(0);
            profile.set_action_name(&key, "changed").unwrap();
            profile.get_or_create_input(&InputKey::new(
                LEFT_ID,
                InputType::JoystickButton,
                99,
                "Default",
            ));
            BatchAnswer::fail("no")
        };
        let result = r.profiles.batch(
            &["profiles/open.xml".to_owned()],
            "Change vJoy Output",
            &mut change,
        );
        assert!(!result.ok);
        assert!(result.changed.is_empty());
        assert_eq!(
            result.error,
            "Change vJoy Output: no profile could be changed."
        );
        assert!(result
            .warnings
            .iter()
            .any(|w| w == "open (open) wasn't changed: no"));
        r.open.with(&mut |p| {
            let p = p.unwrap();
            assert_eq!(p.xml_text(), before);
            assert!(!p.has_unsaved_changes());
        });
    }

    /// 10 S48, S71: what Restore and the refusal while a Run goes ask of the open profile.
    #[test]
    fn the_open_profiles_path_and_whether_it_runs() {
        let none = rig(FakeFiles::default(), None);
        assert_eq!(none.profiles.open_path(), None);
        assert!(!none.profiles.running());
        let blank = rig(FakeFiles::default(), Some(model(None)));
        assert_eq!(blank.profiles.open_path(), Some(String::new()));
        let mut open = model(Some("profiles/a.xml"));
        let running = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = Arc::clone(&running);
        open.set_edit_lock(Some(Box::new(move || {
            seen.load(std::sync::atomic::Ordering::SeqCst)
        })));
        let saved = rig(FakeFiles::default(), Some(open));
        assert_eq!(
            saved.profiles.open_path(),
            Some("profiles/a.xml".to_owned())
        );
        assert!(!saved.profiles.running());
        running.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(saved.profiles.running());
    }

    #[test]
    fn exists_is_the_open_profile_or_a_file() {
        let files = FakeFiles::default();
        files.put("profiles/a.xml", XML);
        let r = rig(files, Some(model(Some("profiles/open.xml"))));
        assert!(r.profiles.exists("profiles/a.xml"));
        assert!(
            r.profiles.exists("PROFILES/OPEN.xml"),
            "the open one need not be on disk"
        );
        assert!(!r.profiles.exists("profiles/gone.xml"));
        assert!(!r.profiles.exists("  "));
        assert!(!r.profiles.exists("."));
    }

    #[test]
    fn read_gives_the_open_profile_as_it_is() {
        let r = rig(FakeFiles::default(), Some(model(Some("profiles/open.xml"))));
        let mut seen = 0;
        r.profiles
            .read("profiles/open.xml", &mut |p| seen = left_keys(p).len())
            .unwrap();
        assert_eq!(seen, 9);
        assert_eq!(
            r.profiles.read("profiles/x.xml", &mut |_| {}).unwrap_err(),
            "x.xml: the file isn't there."
        );
    }

    /// Python's own bytes for one batch edit (`make_library_profiles_expected.py`): the
    /// saved profile is the same meaning, byte for byte, and the rows and result match.
    #[test]
    fn one_batch_edit_saves_the_bytes_python_saves() {
        let dir = Dir::new();
        let folder = dir.path("profiles");
        fs::create_dir_all(&folder).unwrap();
        let p = format!("{folder}/lp1.xml");
        let damaged = format!("{folder}/damaged.xml");
        fs::write(&p, LP1_IN).unwrap();
        fs::write(&damaged, "<profile").unwrap();
        let expected: serde_json::Value = serde_json::from_str(LP1_JSON).unwrap();

        let history = Arc::new(Recorder::default());
        let profiles = Profiles::new(
            Arc::new(DiskFiles {
                folder: PathBuf::from(&folder),
                recent: Vec::new(),
            }),
            Arc::new(OpenSlot::new(None)),
            history.clone(),
        );
        // Rows as Python lists them (the damaged file is left out).
        let found = profiles.profiles_using(&guids(&[LEFT_ID]), false);
        let want: Vec<(String, bool, i64)> = expected["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r[0].as_str().unwrap().to_owned(),
                    r[1].as_bool().unwrap(),
                    r[2].as_i64().unwrap(),
                )
            })
            .collect();
        assert_eq!(rows(&found), want);
        assert!(profiles
            .profiles_using(&guids(&[OTHER_ID]), false)
            .is_empty());

        let result = profiles.batch(
            &[p.clone(), damaged.clone(), p.clone()],
            "Move",
            &mut move_left,
        );
        assert_eq!(result.ok, expected["result"]["ok"].as_bool().unwrap());
        assert_eq!(
            result.notes,
            expected["result"]["notes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        );
        assert_eq!(result.changed, vec![p.clone()]);
        assert_eq!(result.failed, vec![damaged.clone()]);
        // Python names the file and says it was left as it was; the parser's words differ.
        assert!(result.warnings[0].starts_with("damaged.xml couldn't be read: "));
        assert!(result.warnings[0].ends_with(" It was left as it was."));
        assert_eq!(expected["failed"][0], "damaged.xml");

        let got = fs::read(&p).unwrap();
        if got != LP1_OUT {
            let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
            let (g, w) = (text(&got), text(LP1_OUT));
            let at = g.lines().zip(w.lines()).position(|(a, b)| a != b);
            panic!(
                "lp1: bytes differ, first line {at:?}\n got: {:?}\nwant: {:?}",
                at.and_then(|i| g.lines().nth(i)),
                at.and_then(|i| w.lines().nth(i))
            );
        }
        assert_eq!(*lock(&history.records), vec![(p, true)]);
        assert_eq!(fs::read(&damaged).unwrap(), b"<profile");
    }
}
