// SPDX-License-Identifier: GPL-3.0-only

//! A device's module file (`<Device Folder>/module.json`): read it to change it, and write
//! it safely. Where the file is belongs to the module store.
//!
//! A file that can't be read is never treated as empty: a save that would replace it with
//! a nearly empty file is refused ([`ModuleFileDamaged`]) and the user is told. Writes go
//! to a temporary file that then replaces the real one, so a crash or a full disk can't
//! leave half a file.
//!
//! The reasons shown to the user carry the old program's own words, byte for byte: the JSON
//! error (`json.JSONDecodeError`: `pyjson::json_error_text`, a port of the C scanner of the old
//! program's runtime), the UTF-8 error (`UnicodeDecodeError`: `pyjson::utf8_error_text`) and
//! the OS error (`OSError`: `os_errors::os_error_text`). The JSON is read and written by
//! `pyjson`, so the values are the ones the old program reads (NaN, Infinity, lone surrogates,
//! deep nesting).

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use serde_json::{Map, Value};
use sha1::{Digest, Sha1};

use crate::clock::Clock;
use crate::error::ErrorText;
use crate::os_errors::{os_error_text, os_error_text_paths, OsStyle};
use crate::py_repr::str_repr;
use crate::pyjson::{parse, utf8_error_text};
use crate::sync::lock;

/// The module file exists but can't be read; it is left untouched
/// (`module_file.ModuleFileDamaged`). Its text is the old program's `str` of the error: the
/// `repr` of `<path>: <reason>` (`GremlinError.__str__` quotes it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleFileDamaged {
    pub path: PathBuf,
    pub reason: String,
    /// `<path>: <reason>`, made by `ErrorText::made` (the old program's constructor logged it).
    text: ErrorText,
}

impl ModuleFileDamaged {
    /// The old program's constructor logs the error (`GremlinError`); making the text does.
    pub fn new(path: &Path, reason: &str) -> Self {
        ModuleFileDamaged {
            path: path.to_path_buf(),
            reason: reason.to_owned(),
            text: ErrorText::made(format!("{}: {}", py_path_text(path), reason)),
        }
    }

    /// `error.value`: `<path>: <reason>`.
    pub fn value(&self) -> String {
        self.text.as_str().to_owned()
    }
}

impl std::fmt::Display for ModuleFileDamaged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&str_repr(&self.value()))
    }
}

impl std::error::Error for ModuleFileDamaged {}

/// `str(Path(p))` as the old program writes it on Windows: `\` separators, no `.` parts, no doubled
/// or trailing separator.
pub fn py_path_text(path: &Path) -> String {
    use std::path::Component;
    let mut out = PathBuf::new();
    for part in path.components() {
        if part != Component::CurDir {
            out.push(part.as_os_str());
        }
    }
    out.to_string_lossy().into_owned()
}

/// What `Path.read_text(encoding="utf-8")` gives: line ends `\r\n` and `\r` read as `\n`.
pub(crate) fn universal_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Why a module file can't be read, and whether that is the disk's doing right now (the file
/// is locked or not allowed for the moment) rather than what the file holds. `busy` comes from
/// the I/O error itself (see [`disk_busy`]), never from the words in `reason`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DamageState {
    /// "" when the file reads (or is missing); else the words for the log.
    pub reason: String,
    /// The read failed in the operating system (locked, refused, drive not ready, network
    /// share gone, cloud file offline), not because of what the file holds.
    pub busy: bool,
}

/// A read that failed in the operating system (any Windows code: a lock, a refusal, a drive
/// that isn't ready, a dropped network share, an offline cloud file) is the disk's doing for
/// now, not a damaged file (G14), so it never offers Start Fresh. Not found (codes 2 and 3) is
/// a missing file, and an error with no Windows code is not the disk's.
pub fn disk_busy(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(code) if !is_missing(code))
}

/// Windows' "not found" codes (file 2, path 3): the file isn't there. Not
/// `ErrorKind::NotFound`, which also covers a missing drive (15) or network path (53, 67).
fn is_missing(code: i32) -> bool {
    matches!(code, 2 | 3)
}

/// The file's text as the old program reads it, or the words for why it can't (and whether it
/// is busy).
/// A file that vanished since the `is_file` check (a Library Move or Delete; codes 2 and 3)
/// reads as missing: the default state, not damaged and not busy.
fn read_text(path: &Path) -> Result<String, DamageState> {
    let bytes = fs::read(path).map_err(|e| {
        if e.raw_os_error().is_some_and(is_missing) {
            return DamageState::default();
        }
        DamageState {
            reason: format!(
                "it can't be read ({})",
                os_error_text(&e, &path_arg(path), OsStyle::Errno)
            ),
            busy: disk_busy(&e),
        }
    })?;
    if let Some(text) = utf8_error_text(&bytes) {
        return Err(DamageState {
            reason: format!("it can't be read ({text})"),
            busy: false,
        });
    }
    // The bytes were just checked.
    Ok(universal_newlines(&String::from_utf8_lossy(&bytes)))
}

/// A path as the old program's error texts show it (`repr` of `str(path)`, without the quotes).
fn path_arg(path: &Path) -> String {
    py_path_text(path)
}

/// Why the module file can't be read, or "" (missing or fine) (`damage_reason`).
pub fn damage_reason(path: &Path) -> String {
    damage_state(path).reason
}

/// [`damage_reason`] with whether the read failed because the file is busy.
pub fn damage_state(path: &Path) -> DamageState {
    let state = damage_and_doc(path).1;
    log_damage(path, &state.reason);
    state
}

/// The messages say only that the file is damaged (D-GG6-WORDS); the technical reason goes to
/// the system log, once per file until it reads again or fails for another reason.
fn log_damage(path: &Path, reason: &str) {
    static LOGGED: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());
    {
        let mut logged = lock(&LOGGED);
        if reason.is_empty() {
            logged.remove(path);
            return;
        }
        if logged.get(path).is_some_and(|last| last == reason) {
            return;
        }
        logged.insert(path.to_path_buf(), reason.to_owned());
    }
    log::warn!(target: "system", "{}: {reason}", py_path_text(path));
}

/// (the parsed file, why it can't be read).
fn damage_and_doc(path: &Path) -> (Option<Map<String, Value>>, DamageState) {
    let damaged = |reason: String| DamageState {
        reason,
        busy: false,
    };
    if !path.is_file() {
        return (None, DamageState::default());
    }
    let text = match read_text(path) {
        Ok(text) => text,
        Err(state) => return (None, state),
    };
    match parse(&text) {
        Ok(Value::Object(doc)) => (Some(doc), DamageState::default()),
        Ok(_) => (None, damaged("it is not a module file".to_owned())),
        Err(why) => (None, damaged(format!("it is not valid JSON ({why})"))),
    }
}

/// The module file's content to change and write back: `{}` when there is no file yet;
/// `Err` when it exists but can't be read (`load_for_update`).
pub fn load_for_update(path: &Path) -> Result<Map<String, Value>, ModuleFileDamaged> {
    crate::trace_response::timed("file.module_load", || load_for_update_steps(path))
}

fn load_for_update_steps(path: &Path) -> Result<Map<String, Value>, ModuleFileDamaged> {
    if !path.is_file() {
        return Ok(Map::new());
    }
    match damage_and_doc(path) {
        (Some(doc), _) => Ok(doc),
        // Vanished since the check above: no file yet.
        (None, state) if state.reason.is_empty() => Ok(Map::new()),
        (None, state) => Err(ModuleFileDamaged::new(path, &state.reason)),
    }
}

// ---- Writing --------------------------------------------------------------------------

/// A write that failed: the OS error and the old program's text for it (`OSError`'s `str`).
#[derive(Debug)]
pub struct WriteError {
    pub error: io::Error,
    pub text: String,
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for WriteError {}

/// Waits between swap attempts (`_SWAP_WAITS`): about 0.75 s in all.
pub const SWAP_WAITS: [Duration; 4] = [
    Duration::from_millis(50),
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
];

/// `_long`: the path in Windows' extended-length form (`\\?\C:\...`) when it nears the
/// 260-character limit: the temporary file's suffix can push a file that fits past it. Other
/// paths are left as they are.
pub fn long_path(path: &Path) -> PathBuf {
    if !cfg!(windows) {
        return path.to_path_buf();
    }
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = absolute.to_string_lossy().into_owned();
    if text.chars().count() < 240 || text.starts_with("\\\\") {
        return path.to_path_buf();
    }
    PathBuf::from(format!("\\\\?\\{text}"))
}

/// Eight hex digits of its own (`uuid.uuid4().hex[:8]`).
fn unique_suffix(clock: &dyn Clock) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hash = Sha1::new();
    hash.update(std::process::id().to_le_bytes());
    hash.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    let nanos = clock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    hash.update(nanos.to_le_bytes());
    hex::encode(hash.finalize())[..8].to_owned()
}

/// `Path.mkdir(parents=..., exist_ok=...)` as pathlib does it (so the error names the path
/// pathlib names): a missing parent is made first, and a folder that is there already is
/// fine when `exist_ok`.
fn py_mkdir(path: &Path, parents: bool, exist_ok: bool) -> Result<(), WriteError> {
    let failed = |error: io::Error| WriteError {
        text: os_error_text(&error, &path_arg(path), OsStyle::WinError),
        error,
    };
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let parent = match path.parent() {
                Some(p) if !p.as_os_str().is_empty() => p,
                Some(_) => Path::new("."),
                None => return Err(failed(e)),
            };
            if !parents || parent == path {
                return Err(failed(e));
            }
            py_mkdir(parent, true, true)?;
            py_mkdir(path, false, exist_ok)
        }
        Err(e) => {
            if !exist_ok || !path.is_dir() {
                return Err(failed(e));
            }
            Ok(())
        }
    }
}

/// Keeps this program's own reads of a module file out of the instant a save swaps it in.
/// Readers already retried "not found" and "access denied" a bounded number of turns, yet
/// CI (2026-12-20) still saw 133 empty reads in one save-while-reading stress that never
/// fails on a desktop; which error the runner gave isn't known. With the gate no reader of
/// this program can open the file, or still hold it, while it is renamed, whatever the file
/// system does during the replace. A swap holds it only for one rename call, never while it
/// waits between attempts; a reader only for its one read.
static SWAP_GATE: RwLock<()> = RwLock::new(());

/// `run` (one read of a module file) never overlaps a swap in this program (`SWAP_GATE`).
pub fn read_beside_swaps<R>(run: impl FnOnce() -> R) -> R {
    let _reading = SWAP_GATE
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    run()
}

/// One rename, with this program's readers held out (`SWAP_GATE`).
fn rename_gated(temporary: &Path, path: &Path) -> io::Result<()> {
    let _swapping = SWAP_GATE
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    fs::rename(temporary, path)
}

/// `_swap`: Windows refuses the swap while another program (antivirus, an indexer) has the
/// file open for a moment (access denied 5, sharing 32 or lock 33 violation): a failed rename,
/// whatever its error, is tried again after each of [`SWAP_WAITS`], then the last error is
/// returned and `from` is left as it is. Each rename holds this program's readers out
/// ([`read_beside_swaps`]). The shared save's swap, and the converter's renames (16 S291; 01
/// S242).
pub fn rename_guarded(from: &Path, to: &Path, clock: &dyn Clock) -> io::Result<()> {
    for wait in SWAP_WAITS {
        if rename_gated(from, to).is_ok() {
            return Ok(());
        }
        clock.sleep(wait);
    }
    rename_gated(from, to)
}

/// A file the caller names written whole and flushed to the disk before it returns (16 S291):
/// the converter's part files, which it then reads back, checks and renames into place with
/// [`rename_guarded`]. An open Windows refuses for a moment is tried again after each of
/// [`SWAP_WAITS`]. One FILE line names the caller (01 S242, [`crate::file_trace`]). A failed
/// write may leave a short file at `path`: the caller's own name, never the real file's.
#[track_caller]
pub fn write_part(path: &Path, data: &[u8], clock: &dyn Clock) -> io::Result<()> {
    let at = Location::caller();
    let result = write_part_steps(path, data, clock);
    crate::file_trace::written(at, path, data.len(), result.as_ref().err());
    result
}

fn write_part_steps(path: &Path, data: &[u8], clock: &dyn Clock) -> io::Result<()> {
    let path = long_path(path);
    let open = || fs::File::create(&path);
    let mut opened = open();
    for wait in SWAP_WAITS {
        if !opened.as_ref().is_err_and(refused_for_now) {
            break;
        }
        clock.sleep(wait);
        opened = open();
    }
    let mut file = opened?;
    file.write_all(data)?;
    file.sync_all()
}

/// Flushes a written file to the disk (`File::sync_all`, FlushFileBuffers on Windows, which
/// needs the file open for writing): it writes nothing (16 S291; box review E-2).
pub fn flush_to_disk(path: &Path) -> io::Result<()> {
    fs::OpenOptions::new().write(true).open(path)?.sync_all()
}

/// `write_bytes`: writes the whole file safely: a temporary file, flushed to the disk, then a
/// swap (01 S242). A crash mid-write, or a power cut right after the save, leaves the old file
/// or the new one whole; a swap refused every time is an error with the old
/// file untouched (never written in place). No History here: module files are written
/// through the module store, the one place History is hooked.
///
/// The one shared save for every program data file (01 S242): the part that saved is the
/// caller's file, for the Files row's FILE line ([`crate::file_trace`]).
#[track_caller]
pub fn write_bytes(path: &Path, data: &[u8], clock: &dyn Clock) -> Result<(), WriteError> {
    let at = Location::caller();
    let result = write_bytes_traced(path, data, clock, &unique_suffix(clock), at);
    note_write(path, &result);
    result
}

/// [`write_bytes`] with the temporary file's suffix given (`<name>.<suffix>.tmp`).
#[track_caller]
pub fn write_bytes_named(
    path: &Path,
    data: &[u8],
    clock: &dyn Clock,
    suffix: &str,
) -> Result<(), WriteError> {
    let result = write_bytes_traced(path, data, clock, suffix, Location::caller());
    note_write(path, &result);
    result
}

/// [`write_bytes`] for a writer that is not the user's save (History putting pictures back):
/// its failure is not kept as "the last write failure", so it can't replace the file a
/// save's notice names (gripe 93).
#[track_caller]
pub fn write_bytes_unnoted(path: &Path, data: &[u8], clock: &dyn Clock) -> Result<(), WriteError> {
    let at = Location::caller();
    write_bytes_traced(path, data, clock, &unique_suffix(clock), at)
}

/// The write, timed, then its FILE line naming the caller `at` (one check while the row is off).
fn write_bytes_traced(
    path: &Path,
    data: &[u8],
    clock: &dyn Clock,
    suffix: &str,
    at: &Location<'_>,
) -> Result<(), WriteError> {
    let result = crate::trace_response::timed("file.module_write", || {
        write_bytes_steps(path, data, clock, suffix)
    });
    crate::file_trace::written(
        at,
        path,
        data.len(),
        result.as_ref().err().map(|e| &e.error),
    );
    result
}

/// History's append-only files (page 08): the folder made, then the whole of `data` added at
/// the end in one write, through this owner like every other data file (01 S242). Guarded
/// like a swap: an open Windows refuses for a moment (antivirus, an indexer) is tried again
/// after each of [`SWAP_WAITS`], then the last refusal is returned. Its failure is not kept as
/// the last write failure: History is not the user's save (gripe 93). There is no temporary
/// file and no swap (01 S242): the lines are added in place, the earlier ones are never
/// rewritten, and the file is flushed to the disk after the write, so a power cut right after
/// can't lose the lines just added ("for every data file", the user's answer).
#[track_caller]
pub fn append_guarded(path: &Path, data: &[u8], clock: &dyn Clock) -> Result<(), WriteError> {
    let at = Location::caller();
    let result = append_steps(&Disk, path, data, clock);
    crate::file_trace::written(
        at,
        path,
        data.len(),
        result.as_ref().err().map(|e| &e.error),
    );
    result
}

/// The append's steps on the disk, apart so a test can see their order.
trait AppendDisk {
    /// The file, open for adding at its end (made when it is not there).
    type File: Write;
    /// Opens it ([`fs::OpenOptions`] create and append).
    fn open_append(&self, path: &Path) -> io::Result<Self::File>;
    /// Flushes the written file to the disk (`File::sync_all`, FlushFileBuffers on Windows).
    fn flush_appended(&self, file: &Self::File) -> io::Result<()>;
}

impl AppendDisk for Disk {
    type File = fs::File;
    fn open_append(&self, path: &Path) -> io::Result<fs::File> {
        fs::OpenOptions::new().create(true).append(true).open(path)
    }
    fn flush_appended(&self, file: &fs::File) -> io::Result<()> {
        file.sync_all()
    }
}

fn append_steps<D: AppendDisk>(
    disk: &D,
    path: &Path,
    data: &[u8],
    clock: &dyn Clock,
) -> Result<(), WriteError> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    py_mkdir(parent, true, true)?;
    let failed = |error: io::Error| WriteError {
        text: os_error_text(&error, &path_arg(path), OsStyle::Errno),
        error,
    };
    let open = || disk.open_append(path);
    let mut opened = open();
    for wait in SWAP_WAITS {
        if !opened.as_ref().is_err_and(refused_for_now) {
            break;
        }
        clock.sleep(wait);
        opened = open();
    }
    let mut file = opened.map_err(failed)?;
    file.write_all(data).map_err(failed)?;
    disk.flush_appended(&file).map_err(failed)
}

/// Windows refused the file for the moment: access denied (5), sharing (32) or lock (33)
/// violation, as another program holding it open gives.
fn refused_for_now(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

/// A save starts: the last write failure of this thread is forgotten, so a save that fails
/// without writing never shows an older save's file (gripe 93).
pub fn begin_save() {
    LAST_FAILURE.with(|last| *last.borrow_mut() = None);
}

/// The last file this thread failed to write (gripe 93): the path, the old program's error
/// class and its text. The windows that say "<file> wasn't saved: <reason>." read it through
/// [`crate::stores::last_write_failure_notice`] after a save returned false.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteFailure {
    pub path: String,
    pub class: &'static str,
    pub text: String,
}

thread_local! {
    static LAST_FAILURE: std::cell::RefCell<Option<WriteFailure>> =
        const { std::cell::RefCell::new(None) };
}

/// The old program's error class for an I/O error, as
/// [`plain_save_failure`](crate::stores::plain_save_failure) reads it.
pub fn error_class(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "PermissionError",
        io::ErrorKind::NotFound => "FileNotFoundError",
        _ => "OSError",
    }
}

/// Keeps a failed write as the last failure, and forgets it after a write that worked.
fn note_write(path: &Path, result: &Result<(), WriteError>) {
    let failure = result.as_ref().err().map(|e| WriteFailure {
        path: path.to_string_lossy().into_owned(),
        class: error_class(&e.error),
        text: e.text.clone(),
    });
    LAST_FAILURE.with(|last| *last.borrow_mut() = failure);
}

/// A file written some other way than [`write_bytes`] (the settings file) failed: kept as
/// the last failure, so the window that asks gets this file's name and reason.
pub fn note_io_failure(path: &Path, error: &io::Error) {
    let failure = WriteFailure {
        path: path.to_string_lossy().into_owned(),
        class: error_class(error),
        text: error.to_string(),
    };
    LAST_FAILURE.with(|last| *last.borrow_mut() = Some(failure));
}

/// The last write this thread made, when it failed (`None` after one that worked).
pub fn last_write_failure() -> Option<WriteFailure> {
    LAST_FAILURE.with(|last| last.borrow().clone())
}

/// The shared save's steps on the disk (01 S242), apart so a test can see their order.
trait SaveDisk {
    /// The temporary file, open for writing.
    type File: Write;
    /// Makes the temporary file (or empties one already there).
    fn create(&self, path: &Path) -> io::Result<Self::File>;
    /// Flushes the written file to the disk (`File::sync_all`, FlushFileBuffers on Windows).
    fn flush(&self, file: &Self::File) -> io::Result<()>;
    /// The swap: the temporary file replaces the real one ([`rename_guarded`]).
    fn swap(&self, from: &Path, to: &Path, clock: &dyn Clock) -> io::Result<()>;
}

/// The real disk.
struct Disk;

impl SaveDisk for Disk {
    type File = fs::File;
    fn create(&self, path: &Path) -> io::Result<fs::File> {
        fs::File::create(path)
    }
    fn flush(&self, file: &fs::File) -> io::Result<()> {
        file.sync_all()
    }
    fn swap(&self, from: &Path, to: &Path, clock: &dyn Clock) -> io::Result<()> {
        rename_guarded(from, to, clock)
    }
}

fn write_bytes_steps(
    path: &Path,
    data: &[u8],
    clock: &dyn Clock,
    suffix: &str,
) -> Result<(), WriteError> {
    save_steps(&Disk, path, data, clock, suffix)
}

/// The temporary file written whole and flushed to the disk, then swapped in (01 S242), so a
/// power cut right after a save can't leave an empty or damaged file. The file is closed
/// before the swap.
fn save_steps<D: SaveDisk>(
    disk: &D,
    path: &Path,
    data: &[u8],
    clock: &dyn Clock,
    suffix: &str,
) -> Result<(), WriteError> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    py_mkdir(parent, true, true)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = long_path(&path.with_file_name(format!("{name}.{suffix}.tmp")));
    let written = || -> io::Result<()> {
        let mut file = disk.create(&temporary)?;
        file.write_all(data)?;
        disk.flush(&file)
    };
    let result = written()
        .map_err(|error| WriteError {
            text: os_error_text(&error, &path_arg(&temporary), OsStyle::Errno),
            error,
        })
        .and_then(|()| {
            disk.swap(&temporary, path, clock)
                .map_err(|error| WriteError {
                    text: os_error_text_paths(
                        &error,
                        &[&path_arg(&temporary), &path_arg(path)],
                        OsStyle::WinError,
                    ),
                    error,
                })
        });
    if result.is_err() {
        // The new data couldn't be written or flushed (a full disk) or the swap was refused
        // every time: the file stays as it was. Writing it directly would only risk cutting it
        // short.
        let _ = fs::remove_file(&temporary);
    }
    result
}

// ---- Text -----------------------------------------------------------------------------

/// The encodings module files, profiles and settings are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    /// `utf-8-sig`: a byte-order mark first.
    Utf8Sig,
}

/// `encode`'s `newline`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Newline<'a> {
    /// `None`: line ends turned into the system's.
    System,
    /// `""`: line ends as they are.
    Keep,
    /// Any other text.
    Custom(&'a str),
}

/// `encode`: the text as a text file is written.
pub fn encode(text: &str, encoding: Encoding, newline: Newline<'_>) -> Vec<u8> {
    let text = match newline {
        Newline::System => {
            let sep = if cfg!(windows) { "\r\n" } else { "\n" };
            text.replace("\r\n", "\n").replace('\n', sep)
        }
        Newline::Keep => text.to_owned(),
        Newline::Custom(sep) => text.replace("\r\n", "\n").replace('\n', sep),
    };
    let mut out = Vec::with_capacity(text.len() + 3);
    if encoding == Encoding::Utf8Sig {
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    out.extend_from_slice(text.as_bytes());
    out
}

// ---- What the user is told -------------------------------------------------------------

/// A module file as the user is told it: `<device folder>\module.json` (`_shown_path`).
fn shown_path(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(Path::file_name) {
        Some(parent) => format!("{}\\{name}", parent.to_string_lossy()),
        None => name,
    }
}

/// What the user is told when a save into a damaged file is refused (`refused_message`).
pub fn refused_message(error: &ModuleFileDamaged) -> String {
    format!(
        "Nothing was saved. The module file {} is damaged and can't be read, so the inputs of its \
         device are blocked until it's fixed. Restore the file, fix it, or choose Start Fresh on \
         the device's card. The program keeps the damaged file.",
        shown_path(&error.path)
    )
}

/// What `report_refused` shows in the program's error dialog: (the message, the detail,
/// `str(error.path)`), for `signal.display_error(message, detail)`.
pub fn refused_report(error: &ModuleFileDamaged) -> (String, String) {
    (refused_message(error), py_path_text(&error.path))
}

#[cfg(test)]
mod tests;
