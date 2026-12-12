// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-48): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1-F2: `gremlin.history` over `core::history::History::shared` (D-RUST-J-HANDOVER,
//! claude/plans/rust-port-j0-contract.md section 4). One owner per process: its writer
//! thread writes every entry, runs every queued job (a module file's or a profile's save
//! compared, pictures kept) and the session's clean-up, with no Python and no GIL (rule 5).
//! A job is data: what was saved, the pictures each side names, when and by whom.
//!
//! What Python still knows and passes in on each call: the folder (`history.folder()`,
//! which tests point elsewhere), the time (`clock.now()`), who made the change
//! (`made_by`), the quit flag (`_closing`), the session's clean-up limits (Options), whether
//! a profile runs (Clear History), the pictures a module file names (the store's device
//! kinds). The functions that wait (reads, flush, close, Clear History) let the GIL go.
//!
//! At J3 the app holds the owner (`app/src/history_host.rs`) with its own host.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_core::history::{
    self, at_time, made_by, Entry, FolderFiles, History, HistoryFiles, HistoryHost, KeptFiles,
    Limit, Unwritable,
};
use gremlin_core::history_modules::{DeleteBefore, ModuleHistory, ModuleHistoryEnv, SideRefs};
use gremlin_core::history_profile;
use gremlin_core::pyjson::{self, Style};
use pyo3::exceptions::{PyOSError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyFloat;
use serde_json::Value;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The History folder shared by the owner and the facade (which points it at
/// `history.folder()` before each call).
struct Folder(Arc<FolderFiles>);

impl HistoryFiles for Folder {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        self.0.read_area(area)
    }
    fn area_stat(&self, area: &str) -> Option<(u128, u64)> {
        self.0.area_stat(area)
    }
    fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
        self.0.read_area_from(area, offset)
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.0.ends_cut(area)
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.0.append_area(area, text)
    }
    fn write_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.0.write_area(area, text)
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.0.remove_area(area)
    }
    fn area_size(&self, area: &str) -> u64 {
        self.0.area_size(area)
    }
    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.kept_read(name)
    }
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.0.kept_write(name, data)
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        self.0.kept_list()
    }
    fn kept_remove(&self, name: &str) -> io::Result<()> {
        self.0.kept_remove(name)
    }
    fn area_file(&self, area: &str) -> String {
        self.0.area_file(area)
    }
    fn make_files_folder(&self) {
        self.0.make_files_folder();
    }
    fn area_identity(&self, area: &str) -> Option<(u128, u64)> {
        self.0.area_identity(area)
    }
}

thread_local! {
    /// Activity lines this thread added (a write on the caller's thread: Python then asks
    /// for the log's write as its own `trace` did).
    static TRACED_HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `os.path.normcase(os.path.abspath(path))` (Windows: full path, `/` as `\`, lower case).
fn shown_path(path: &str) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path));
    full.display().to_string().replace('/', "\\").to_lowercase()
}

/// What the owner tells the rest of the program. The window's texts and Restore stay in
/// `gremlin/history_restore.py` while the hybrid lives, so those host calls are never made
/// here; each answers as an empty host would.
#[derive(Default)]
struct Host;

impl HistoryHost for Host {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Value) -> String {
        gremlin_core::py_repr::value_str(value)
    }
    fn settings_history_title(&self, _keys: &[String]) -> String {
        String::new()
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        String::new()
    }
    fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_input(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_module(&self, _e: &Entry, _s: &Entry, _k: &dyn KeptFiles) -> (bool, String) {
        (false, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        false
    }
    fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
        Ok(())
    }
    /// `trace("SAVE", "History", "record", path, ...)` into the one activity log, on the
    /// thread that wrote (the writer's lines wait for the log's next write, as Python's did).
    fn traced(&self, path: &str, ok: bool) {
        let result = if ok { "ok" } else { "error" };
        crate::facade::activity_log::shared().push(gremlin_core::activity_log::line(
            "SAVE",
            "History",
            "record",
            &shown_path(path),
            result,
        ));
        TRACED_HERE.with(|n| n.set(n.get() + 1));
    }
}

/// The module history's env: the facade passes the pictures each side names, so the
/// store's rules are not asked here.
struct ModuleEnv;

impl ModuleHistoryEnv for ModuleEnv {
    fn modules_folder(&self) -> PathBuf {
        PathBuf::new()
    }
    fn named_refs(&self, _doc: &Value) -> std::collections::BTreeSet<String> {
        std::collections::BTreeSet::new()
    }
}

struct Owner {
    history: Arc<History>,
    folder: Arc<FolderFiles>,
    modules: ModuleHistory,
    internal: Mutex<HashMap<String, String>>,
}

static OWNER: OnceLock<Owner> = OnceLock::new();

fn owner() -> &'static Owner {
    OWNER.get_or_init(|| {
        let folder = Arc::new(
            FolderFiles::new(PathBuf::new())
                .with_identity(gremlin_os_win::file_identity::file_identity),
        );
        let history = History::shared(
            Box::new(Folder(Arc::clone(&folder))),
            Arc::new(Host) as Arc<dyn HistoryHost>,
            Arc::new(SystemClock),
        );
        // No clean-up until Python hands the Options limits over (`_pruned`).
        history.set_session_cleanup(None);
        // The History window reads again after each write (Rust to Rust, any thread).
        history.add_written_listener(crate::history_model::written);
        Owner {
            history,
            folder,
            modules: ModuleHistory::new(Arc::new(ModuleEnv)),
            internal: Mutex::new(HashMap::new()),
        }
    })
}

/// Runs `f`; a panic is a `RuntimeError`, never an unwind into Python.
fn guarded<T>(name: &str, f: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
        Err(PyRuntimeError::new_err(format!(
            "gremlin_ui.{name} failed inside the Rust owner"
        )))
    })
}

/// The caller's context: when and by whom (`clock.now()`, `made_by`).
fn as_caller<T>(now: f64, who: Option<&str>, f: impl FnOnce() -> T) -> T {
    at_time(now, || match who {
        Some(who) if !who.is_empty() => made_by(who, f),
        _ => f(),
    })
}

fn json_of(text: &str) -> PyResult<Value> {
    pyjson::parse(text).map_err(PyValueError::new_err)
}

fn object_of(text: &str) -> PyResult<Entry> {
    match json_of(text)? {
        Value::Object(m) => Ok(m),
        _ => Err(PyValueError::new_err("an entry is a JSON object")),
    }
}

fn dumps(value: &Value) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

fn entries_text(entries: Vec<Entry>) -> String {
    dumps(&Value::Array(
        entries.into_iter().map(Value::Object).collect(),
    ))
}

fn strings_of(text: &str) -> PyResult<Vec<String>> {
    match json_of(text)? {
        Value::Array(items) => Ok(items
            .into_iter()
            .map(|v| match v {
                Value::String(s) => s,
                other => gremlin_core::py_repr::value_str(&other),
            })
            .collect()),
        _ => Err(PyValueError::new_err("a list of names")),
    }
}

/// `megabytes * 1024 * 1024` as Python worked it out: an int, or a float.
fn limit_of(limit: &Bound<'_, PyAny>) -> PyResult<Limit> {
    if limit.is_instance_of::<PyFloat>() {
        return Ok(Limit::Float(limit.extract::<f64>()?));
    }
    Ok(Limit::Int(limit.extract::<i128>()?))
}

/// (line, start, end, units): what `history.py` raises `UnicodeEncodeError` from.
type Fail = (String, usize, usize, Vec<u32>);

fn fail_of(e: Unwritable) -> Fail {
    (e.line, e.start, e.end, e.units)
}

/// Points the owner at `history.folder()` (read by Python on every call).
#[pyfunction]
fn history_use_folder(folder: &str) {
    owner().folder.set_folder(folder);
}

/// `history.folder()` raised: what is written fails with `error` (Python's `str(exc)`), at
/// write time, as Python's writer did.
#[pyfunction]
fn history_folder_failed(error: &str) {
    owner().folder.set_folder_error(error);
}

/// The built-in input devices' names (`device_class.INTERNAL_INPUTS`, lower-case id to
/// name) for the profile comparison.
#[pyfunction]
fn history_set_internal_inputs(names: HashMap<String, String>) {
    *lock(&owner().internal) = names;
}

/// Before each queued request: the quit flag and, once per session, the clean-up limits.
#[pyfunction]
#[pyo3(signature = (closing, cleanup=None))]
fn history_session(closing: bool, cleanup: Option<(f64, Bound<'_, PyAny>)>) -> PyResult<()> {
    let h = &owner().history;
    h.set_closing(closing);
    if let Some((oldest, limit)) = cleanup {
        h.set_session_cleanup(Some((oldest, limit_of(&limit)?)));
    }
    Ok(())
}

/// `record(...)`: queues one entry (written at once at quit); its id.
#[pyfunction]
#[allow(clippy::too_many_arguments, reason = "history.record's arguments")]
fn history_record(
    py: Python<'_>,
    area: &str,
    title: &str,
    subject: &str,
    before: &str,
    after: &str,
    kind: &str,
    now: f64,
    who: Option<&str>,
) -> PyResult<String> {
    let (subject, before, after) = (json_of(subject)?, json_of(before)?, json_of(after)?);
    py.detach(|| {
        guarded("history_record", || {
            Ok(as_caller(now, who, || {
                owner()
                    .history
                    .record(area, title, subject, before, after, kind)
            }))
        })
    })
}

/// `write_now(...)`: one entry written at once (or held by a group being written).
#[pyfunction]
#[allow(clippy::too_many_arguments, reason = "history.write_now's arguments")]
fn history_write_now(
    py: Python<'_>,
    area: &str,
    title: &str,
    subject: &str,
    before: &str,
    after: &str,
    kind: &str,
    now: f64,
    who: Option<&str>,
) -> PyResult<String> {
    let (subject, before, after) = (json_of(subject)?, json_of(before)?, json_of(after)?);
    py.detach(|| {
        guarded("history_write_now", || {
            Ok(as_caller(now, who, || {
                owner()
                    .history
                    .write_now(area, title, subject, before, after, kind)
            }))
        })
    })
}

/// `_make(...)`: the entry `record` would queue, not queued.
#[pyfunction]
#[allow(clippy::too_many_arguments, reason = "history._make's arguments")]
fn history_make(
    area: &str,
    title: &str,
    subject: &str,
    before: &str,
    after: &str,
    kind: &str,
    now: f64,
    who: Option<&str>,
) -> PyResult<String> {
    let (subject, before, after) = (json_of(subject)?, json_of(before)?, json_of(after)?);
    guarded("history_make", || {
        let entry = as_caller(now, who, || {
            owner()
                .history
                .make_entry(area, title, subject, before, after, kind)
        });
        Ok(dumps(&Value::Object(entry)))
    })
}

/// `_append(entry)`: one whole entry written now.
#[pyfunction]
fn history_append(py: Python<'_>, entry: &str) -> PyResult<()> {
    let entry = object_of(entry)?;
    py.detach(|| {
        guarded("history_append", || {
            owner().history.append(&entry);
            Ok(())
        })
    })
}

/// `group_entry(area, title, parts)`.
#[pyfunction]
fn history_group_entry(
    area: &str,
    title: &str,
    parts: &str,
    now: f64,
    who: Option<&str>,
) -> PyResult<String> {
    let parts: Vec<Entry> = match json_of(parts)? {
        Value::Array(items) => items
            .into_iter()
            .map(|v| match v {
                Value::Object(m) => Ok(m),
                _ => Err(PyValueError::new_err("a part is a JSON object")),
            })
            .collect::<PyResult<_>>()?,
        _ => return Err(PyValueError::new_err("parts are a JSON list")),
    };
    guarded("history_group_entry", || {
        let entry = as_caller(now, who, || {
            owner().history.group_entry(area, title, &parts)
        });
        Ok(dumps(&Value::Object(entry)))
    })
}

/// `begin_group(title, area, extra)`: its token ("" when one is open).
#[pyfunction]
#[pyo3(signature = (title, area, extra=None))]
fn history_begin_group(title: &str, area: &str, extra: Option<&str>) -> PyResult<String> {
    let extra = extra.map(object_of).transpose()?;
    guarded("history_begin_group", || {
        Ok(owner().history.begin_group(title, area, extra))
    })
}

/// True when the open group is `token` and was opened on this thread.
#[pyfunction]
fn history_group_mine(token: &str) -> bool {
    owner().history.group_is_mine(token)
}

/// `end_group(token)`: what it held is queued as one entry.
#[pyfunction]
fn history_end_group(py: Python<'_>, token: &str, now: f64, who: Option<&str>) -> PyResult<()> {
    py.detach(|| {
        guarded("history_end_group", || {
            as_caller(now, who, || owner().history.end_group(token));
            Ok(())
        })
    })
}

/// `drop_link(token)`.
#[pyfunction]
fn history_drop_link(token: &str) {
    owner().history.drop_link(token);
}

/// `flush()`: everything queued written now, on this thread (bounded).
#[pyfunction]
fn history_flush(py: Python<'_>) -> PyResult<()> {
    py.detach(|| {
        guarded("history_flush", || {
            owner().history.flush();
            Ok(())
        })
    })
}

/// `close()`: at quit; what is queued is written and anything recorded later at once.
#[pyfunction]
fn history_close(py: Python<'_>) -> PyResult<()> {
    py.detach(|| {
        guarded("history_close", || {
            owner().history.close();
            Ok(())
        })
    })
}

/// `entries(area)`, newest first, as a JSON list.
#[pyfunction]
#[pyo3(signature = (area=None))]
fn history_entries(py: Python<'_>, area: Option<&str>) -> PyResult<String> {
    py.detach(|| {
        guarded("history_entries", || {
            Ok(entries_text(owner().history.entries(area)))
        })
    })
}

/// `_lines(area)`: the file's entries, oldest first, from the read cache (no settle).
#[pyfunction]
fn history_lines(py: Python<'_>, area: &str) -> PyResult<String> {
    py.detach(|| {
        guarded("history_lines", || {
            Ok(entries_text(owner().history.area_lines(area)))
        })
    })
}

/// `_settle()`: what is queued gets written (the writer waited for, bounded).
#[pyfunction]
fn history_settle(py: Python<'_>) -> PyResult<()> {
    py.detach(|| {
        guarded("history_settle", || {
            owner().history.settle_now();
            Ok(())
        })
    })
}

/// `summary()`: (entries, bytes).
#[pyfunction]
fn history_summary(py: Python<'_>) -> PyResult<(u64, u64)> {
    py.detach(|| guarded("history_summary", || Ok(owner().history.summary())))
}

/// `clear_all()` with whether a profile runs known: (ok, error, entries, bytes, failure).
#[pyfunction]
fn history_clear_all(
    py: Python<'_>,
    running: bool,
    now: f64,
) -> PyResult<(bool, String, u64, u64, Option<Fail>)> {
    py.detach(|| {
        guarded("history_clear_all", || {
            Ok(
                match at_time(now, || owner().history.clear_all_now(running)) {
                    Ok((ok, error, entries, bytes)) => (ok, error, entries, bytes, None),
                    Err(e) => (false, String::new(), 0, 0, Some(fail_of(e))),
                },
            )
        })
    })
}

/// `prune()` with `oldest` and `limit` worked out by Python: `OSError` or the failure.
#[pyfunction]
fn history_prune(py: Python<'_>, oldest: f64, limit: &Bound<'_, PyAny>) -> PyResult<Option<Fail>> {
    let limit = limit_of(limit)?;
    let result = py.detach(|| {
        guarded("history_prune", || {
            Ok(owner().history.prune_with(oldest, limit))
        })
    })?;
    match result {
        Ok(()) => Ok(None),
        Err(history::PruneError::Os(e)) => Err(PyOSError::new_err(e.to_string())),
        Err(history::PruneError::Unwritable(e)) => Ok(Some(fail_of(e))),
    }
}

/// `keep_file`'s copy: the name it is kept under, "" when it can't be written.
#[pyfunction]
fn history_keep_file(py: Python<'_>, content: &[u8], file_name: &str) -> PyResult<String> {
    let content = content.to_vec();
    py.detach(|| {
        guarded("history_keep_file", || {
            Ok(owner().history.keep_file(&content, file_name))
        })
    })
}

/// True while the writer thread runs.
#[pyfunction]
fn history_writer_running() -> bool {
    owner().history.writer_running()
}

/// Ends the writer now, waiting up to `timeout` seconds; false when it did not end.
#[pyfunction]
fn history_stop_writer(py: Python<'_>, timeout: f64) -> bool {
    py.detach(|| {
        owner()
            .history
            .stop_writer(Duration::from_secs_f64(timeout.max(0.0)))
    })
}

/// Bytes of area files the read cache parsed so far.
#[pyfunction]
fn history_parsed_bytes() -> u64 {
    owner().history.parsed_bytes()
}

/// How many activity lines this thread added since the last call (then none).
#[pyfunction]
fn history_traced_here() -> u64 {
    TRACED_HERE.with(|n| n.replace(0))
}

// ---- module files (history_modules) ---------------------------------------------------

fn path_of(text: &str) -> PathBuf {
    PathBuf::from(text)
}

/// `before_change(path)` with the checks done: `refs` are the pictures the file names now.
#[pyfunction]
fn history_module_before_change(py: Python<'_>, path: &str, refs: &str) -> PyResult<()> {
    let refs = strings_of(refs)?;
    py.detach(|| {
        guarded("history_module_before_change", || {
            let o = owner();
            o.modules
                .before_change_with(&o.history, &path_of(path), &refs);
            Ok(())
        })
    })
}

/// True when the pictures of the file's last save are known.
#[pyfunction]
fn history_module_knows(path: &str) -> bool {
    owner().modules.knows_pictures(&path_of(path))
}

/// `_keep_pictures(path, doc)` with the pictures named: `[{"ref", "keptFile"}]` as JSON.
#[pyfunction]
fn history_module_keep(py: Python<'_>, path: &str, refs: &str) -> PyResult<String> {
    let refs = strings_of(refs)?;
    py.detach(|| {
        guarded("history_module_keep", || {
            let o = owner();
            Ok(dumps(&Value::Array(o.modules.keep_refs(
                &o.history,
                &path_of(path),
                &refs,
            ))))
        })
    })
}

/// `note_write(path, text, old)` with the checks done: the comparison is queued.
#[pyfunction]
#[allow(clippy::too_many_arguments, reason = "the save's facts")]
fn history_module_note_write(
    py: Python<'_>,
    path: &str,
    text: &str,
    old: Option<&str>,
    device_id: &str,
    old_refs: &str,
    new_refs: &str,
    now: f64,
    who: Option<&str>,
) -> PyResult<()> {
    let refs = SideRefs {
        old: Some(strings_of(old_refs)?),
        new: Some(strings_of(new_refs)?),
    };
    py.detach(|| {
        guarded("history_module_note_write", || {
            let o = owner();
            as_caller(now, who, || {
                o.modules
                    .note_write_with(&o.history, &path_of(path), text, old, device_id, refs);
            });
            Ok(())
        })
    })
}

/// `note_delete(path, before, moved_to)` with `before` worked out: the entry is queued.
#[pyfunction]
#[allow(clippy::too_many_arguments, reason = "the delete's facts")]
#[pyo3(signature = (path, text, pictures, device_id, old_refs, moved_to, now, who))]
fn history_module_note_delete(
    py: Python<'_>,
    path: &str,
    text: Option<String>,
    pictures: &str,
    device_id: &str,
    old_refs: &str,
    moved_to: Option<&str>,
    now: f64,
    who: Option<&str>,
) -> PyResult<()> {
    let pictures = match json_of(pictures)? {
        Value::Array(items) => items,
        _ => return Err(PyValueError::new_err("pictures are a JSON list")),
    };
    let refs = SideRefs {
        old: Some(strings_of(old_refs)?),
        new: Some(Vec::new()),
    };
    let before = DeleteBefore {
        text,
        pictures,
        device_id: device_id.to_owned(),
    };
    py.detach(|| {
        guarded("history_module_note_delete", || {
            let o = owner();
            let moved = moved_to.map(path_of);
            as_caller(now, who, || {
                o.modules.note_delete_with(
                    &o.history,
                    &path_of(path),
                    before,
                    moved.as_deref(),
                    refs,
                );
            });
            Ok(())
        })
    })
}

// ---- profiles (history_profile) ----------------------------------------------------------

/// `record_save(path, before, after)`: the comparison is queued on the writer.
#[pyfunction]
#[allow(clippy::too_many_arguments, reason = "the save's facts")]
fn history_profile_record_save(
    py: Python<'_>,
    path: &str,
    file_name: &str,
    before: Option<String>,
    after: String,
    now: f64,
    who: Option<&str>,
) -> PyResult<()> {
    py.detach(|| {
        guarded("history_profile_record_save", || {
            let o = owner();
            let internal = lock(&o.internal).clone();
            let (path, file_name) = (path.to_owned(), file_name.to_owned());
            as_caller(now, who, || {
                o.history.later(move |h| {
                    history_profile::record_save(
                        h,
                        &path,
                        &file_name,
                        before.as_deref(),
                        &after,
                        &internal,
                    );
                });
            });
            Ok(())
        })
    })
}

// ---- rules without the owner ---------------------------------------------------------------

/// `_parse(text)`: the entries of a History file's text, oldest first, as a JSON list.
#[pyfunction]
fn history_parse(text: &str) -> PyResult<String> {
    guarded("history_parse", || {
        Ok(entries_text(gremlin_core::stores::history_parse(text)))
    })
}

/// The name is a content hash (`_HASH_NAME`): only such a copy is checked by `_whole`.
#[pyfunction]
fn history_named_by_content(name: &str) -> PyResult<bool> {
    guarded("history_named_by_content", || {
        Ok(history::named_by_content(name))
    })
}

/// `_whole` for a kept copy's name and bytes.
#[pyfunction]
fn history_whole(name: &str, data: &[u8]) -> PyResult<bool> {
    guarded("history_whole", || Ok(history::kept_copy_whole(name, data)))
}

/// `_KEPT_NAME.match(name)`: one of History's own kept copies.
#[pyfunction]
fn history_kept_name(name: &str) -> PyResult<bool> {
    guarded("history_kept_name", || Ok(history::is_kept_copy_name(name)))
}

/// `original_title(entry)`; `entry` is `{"title", "by"}` as JSON.
#[pyfunction]
fn history_original_title(entry: &str) -> PyResult<String> {
    let entry = object_of(entry)?;
    guarded("history_original_title", || {
        Ok(History::original_title(&entry))
    })
}

/// `restore_word(which)`.
#[pyfunction]
fn history_restore_word(which: &str) -> PyResult<&'static str> {
    guarded("history_restore_word", || Ok(History::restore_word(which)))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(history_use_folder, m)?)?;
    m.add_function(wrap_pyfunction!(history_set_internal_inputs, m)?)?;
    m.add_function(wrap_pyfunction!(history_session, m)?)?;
    m.add_function(wrap_pyfunction!(history_record, m)?)?;
    m.add_function(wrap_pyfunction!(history_write_now, m)?)?;
    m.add_function(wrap_pyfunction!(history_make, m)?)?;
    m.add_function(wrap_pyfunction!(history_append, m)?)?;
    m.add_function(wrap_pyfunction!(history_group_entry, m)?)?;
    m.add_function(wrap_pyfunction!(history_begin_group, m)?)?;
    m.add_function(wrap_pyfunction!(history_group_mine, m)?)?;
    m.add_function(wrap_pyfunction!(history_end_group, m)?)?;
    m.add_function(wrap_pyfunction!(history_drop_link, m)?)?;
    m.add_function(wrap_pyfunction!(history_flush, m)?)?;
    m.add_function(wrap_pyfunction!(history_close, m)?)?;
    m.add_function(wrap_pyfunction!(history_entries, m)?)?;
    m.add_function(wrap_pyfunction!(history_lines, m)?)?;
    m.add_function(wrap_pyfunction!(history_settle, m)?)?;
    m.add_function(wrap_pyfunction!(history_summary, m)?)?;
    m.add_function(wrap_pyfunction!(history_clear_all, m)?)?;
    m.add_function(wrap_pyfunction!(history_prune, m)?)?;
    m.add_function(wrap_pyfunction!(history_keep_file, m)?)?;
    m.add_function(wrap_pyfunction!(history_writer_running, m)?)?;
    m.add_function(wrap_pyfunction!(history_stop_writer, m)?)?;
    m.add_function(wrap_pyfunction!(history_parsed_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(history_traced_here, m)?)?;
    m.add_function(wrap_pyfunction!(history_folder_failed, m)?)?;
    m.add_function(wrap_pyfunction!(history_module_before_change, m)?)?;
    m.add_function(wrap_pyfunction!(history_module_knows, m)?)?;
    m.add_function(wrap_pyfunction!(history_module_keep, m)?)?;
    m.add_function(wrap_pyfunction!(history_module_note_write, m)?)?;
    m.add_function(wrap_pyfunction!(history_module_note_delete, m)?)?;
    m.add_function(wrap_pyfunction!(history_profile_record_save, m)?)?;
    m.add_function(wrap_pyfunction!(history_parse, m)?)?;
    m.add_function(wrap_pyfunction!(history_named_by_content, m)?)?;
    m.add_function(wrap_pyfunction!(history_whole, m)?)?;
    m.add_function(wrap_pyfunction!(history_kept_name, m)?)?;
    m.add_function(wrap_pyfunction!(history_original_title, m)?)?;
    m.add_function(wrap_pyfunction!(history_restore_word, m)?)?;
    Ok(())
}
