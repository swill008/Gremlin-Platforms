// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's History entries (`device_library._action`, `_note_list`,
//! `_note_file`, `_finish`; spec 10 S51, 08 S12a): one user action is one History entry
//! (area "modules", kind "library") holding the list's text and each pack the action wrote or
//! removed, as they were before and after, so History's Restore (and the window's Undo and
//! Redo) put them back.
//!
//! The Library's one write path is [`RecordingFs`]: every write or removal of a file in the
//! Library's folder goes through it and is noted into the action open on that thread (the
//! list's text, or a kept copy of the pack from History) before it happens. An action is
//! opened around each change ([`RecordingFs::action`]); actions nest (an inner one is part of
//! the outer, its title offered to it) and run one at a time across threads, as Python's
//! `_LOCK` (an `RLock`) held them. A quiet action (when sticks were seen, Undo's last change,
//! a configuration's own log) writes no entry. Nothing changed: no entry.

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, ThreadId};
use std::time::Duration;

use serde_json::{json, Map, Value};

use super::{LibraryFs, LIST_NAME};
use crate::history::History;
use crate::py_repr::value_str;
use crate::sync::lock;

/// Where the Library's History entries go (`gremlin.history` as `device_library` uses it).
pub trait LibraryRecorder: Send + Sync {
    /// `history.keep_file(path)`: a kept copy of a file's bytes; its name, "" when it can't
    /// be written.
    fn keep_file(&self, content: &[u8], file_name: &str) -> String;
    /// `history.record("modules", title, subject, before, after, kind="library")`.
    fn record(&self, title: &str, subject: Value, before: Value, after: Value);
    /// `history.restore_title(entry, which)`: "Restored: <title>" or "Reapplied: <title>".
    fn restore_title(&self, entry: &Map<String, Value>, which: &str) -> String;
}

/// The program's History as the Library's recorder (weak: History's host holds the
/// Library).
pub struct HistoryRecorder(pub Weak<History>);

impl LibraryRecorder for HistoryRecorder {
    fn keep_file(&self, content: &[u8], file_name: &str) -> String {
        self.0
            .upgrade()
            .map(|h| h.keep_file(content, file_name))
            .unwrap_or_default()
    }

    fn record(&self, title: &str, subject: Value, before: Value, after: Value) {
        if let Some(h) = self.0.upgrade() {
            h.record("modules", title, subject, before, after, KIND);
        }
    }

    fn restore_title(&self, entry: &Map<String, Value>, which: &str) -> String {
        self.0
            .upgrade()
            .map(|h| h.restore_title(entry, which))
            .unwrap_or_default()
    }
}

/// `HISTORY_KIND`.
pub const KIND: &str = "library";

/// How long one look at a busy action waits before looking again.
const SLICE: Duration = Duration::from_millis(100);
/// After this long waiting for another thread's change, the wait is logged (once).
const SLOW: Duration = Duration::from_secs(10);

/// A pack as an action saw it (`_kept`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    exists: bool,
    kept_file: String,
}

/// The action being recorded (`_current`).
#[derive(Default)]
struct Act {
    title: String,
    titles: Vec<String>,
    /// The list's text before the first write (`act["list"]`): `None` not noted,
    /// `Some(None)` no list then.
    list: Option<Option<String>>,
    files: BTreeMap<String, Kept>,
    /// A device's name the action changed (a rename, S67a): its id and its name before and
    /// after, so Undo and Redo put the name back too.
    name: Option<NameChange>,
    quiet: bool,
    /// An action that can be taken back whole ([`RecordingFs::undoable`]): the bytes of the
    /// list and of every file as they were before this action first touched them.
    back: Option<Back>,
}

/// What an action that can be taken back keeps: `None` for a file that was not there.
#[derive(Default)]
struct Back {
    list: Option<Option<Vec<u8>>>,
    files: BTreeMap<String, Option<Vec<u8>>>,
}

/// A device's name as a rename (or its restore) found it and left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameChange {
    pub guid: String,
    /// The user's name (`devices/display/aliases`) before; "" for none.
    pub alias_before: String,
    /// The name the device showed before (its folder and `device.json` name go back to it).
    pub name_before: String,
    pub alias_after: String,
    pub name_after: String,
}

impl NameChange {
    /// One side of the entry's `"name"`: `{"guid", "alias", "name"}`.
    fn side(&self, before: bool) -> Value {
        let (alias, name) = if before {
            (&self.alias_before, &self.name_before)
        } else {
            (&self.alias_after, &self.name_after)
        };
        json!({"guid": self.guid, "alias": alias, "name": name})
    }
}

#[derive(Default)]
struct Held {
    owner: Option<ThreadId>,
    /// Nested entries of the owner (gate and actions).
    gates: usize,
    /// Nested actions of the owner; the act is open while > 0.
    acts: usize,
    act: Option<Act>,
}

/// The Library's folder with every write noted into the open action.
pub struct RecordingFs {
    /// Shared so a step on a program thread can write it ([`RecordingFs::for_step`]).
    inner: Arc<dyn LibraryFs>,
    recorder: Mutex<Option<Arc<dyn LibraryRecorder>>>,
    held: Mutex<Held>,
    free: Condvar,
}

/// The way in, held by one thread (`_LOCK`); left on drop.
pub struct Gate<'a>(&'a RecordingFs);

/// An open action; on drop the outermost one writes its History entry (`_finish`).
pub struct Action<'a> {
    fs: &'a RecordingFs,
    _gate: Gate<'a>,
}

impl RecordingFs {
    pub fn new(inner: Box<dyn LibraryFs>) -> Self {
        Self {
            inner: Arc::from(inner),
            recorder: Mutex::new(None),
            held: Mutex::new(Held::default()),
            free: Condvar::new(),
        }
    }

    /// Where the entries go; none: nothing is recorded.
    pub fn set_recorder(&self, recorder: Option<Arc<dyn LibraryRecorder>>) {
        *lock(&self.recorder) = recorder;
    }

    fn recorder(&self) -> Option<Arc<dyn LibraryRecorder>> {
        lock(&self.recorder).clone()
    }

    /// `history.restore_title(entry, which)`, "" with no recorder.
    pub fn restore_title(&self, entry: &Map<String, Value>, which: &str) -> String {
        self.recorder()
            .map(|r| r.restore_title(entry, which))
            .unwrap_or_default()
    }

    /// Enters the Library's lock (`with _LOCK:`): one thread at a time, the same thread again
    /// at once. A thread that waits looks again every slice and logs once when it waited long.
    pub fn gate(&self) -> Gate<'_> {
        let me = thread::current().id();
        let mut held = lock(&self.held);
        let mut waited = Duration::ZERO;
        let mut told = false;
        loop {
            match held.owner {
                None => {
                    held.owner = Some(me);
                    held.gates = 1;
                    break;
                }
                Some(owner) if owner == me => {
                    held.gates += 1;
                    break;
                }
                Some(_) => {
                    held = self
                        .free
                        .wait_timeout(held, SLICE)
                        .map_or_else(|e| e.into_inner().0, |(guard, _)| guard);
                    waited += SLICE;
                    if waited >= SLOW && !told {
                        told = true;
                        log::warn!(
                            target: "system",
                            "Device Library: a change waits for another one to end"
                        );
                    }
                }
            }
        }
        Gate(self)
    }

    /// `with _action(title, quiet):` one History entry for what the block changes. Nested:
    /// part of the outer one (its title offered to it, `_name_action`).
    pub fn action(&self, title: &str, quiet: bool) -> Action<'_> {
        let gate = self.gate();
        let mut held = lock(&self.held);
        held.acts += 1;
        match held.act.as_mut() {
            Some(act) => {
                if !title.is_empty() {
                    act.titles.push(title.to_owned());
                }
            }
            None => {
                held.act = Some(Act {
                    title: title.to_owned(),
                    quiet,
                    ..Act::default()
                });
            }
        }
        Action {
            fs: self,
            _gate: gate,
        }
    }

    /// `_name_action`: what the action open on this thread did.
    pub fn name(&self, titles: &[String]) {
        let me = thread::current().id();
        let mut held = lock(&self.held);
        if held.owner != Some(me) {
            return;
        }
        if let Some(act) = held.act.as_mut() {
            act.titles
                .extend(titles.iter().filter(|t| !t.is_empty()).cloned());
        }
    }

    /// Whether this thread has an action open and there is a recorder (else nothing is
    /// noted). Only the owner changes its action, so what it notes is read without the lock.
    fn noting(&self) -> bool {
        if lock(&self.recorder).is_none() {
            return false;
        }
        let held = lock(&self.held);
        held.owner == Some(thread::current().id()) && held.act.is_some()
    }

    fn with_act<R>(&self, f: impl FnOnce(&mut Act) -> R) -> Option<R> {
        let mut held = lock(&self.held);
        if held.owner != Some(thread::current().id()) {
            return None;
        }
        held.act.as_mut().map(f)
    }

    /// `_list_text`: the list's text, `None` when it can't be read (newlines as Python's
    /// `read_text` gives them).
    fn list_text(&self) -> Option<String> {
        let bytes = self.inner.read(LIST_NAME).ok().flatten()?;
        let text = String::from_utf8(bytes).ok()?;
        Some(text.replace("\r\n", "\n").replace('\r', "\n"))
    }

    /// `_kept`: a pack now; a kept copy in History when it is there.
    fn kept(&self, rel: &str) -> Kept {
        if rel == "." {
            // The library folder is not a file (`Path.is_file()`).
            return Kept {
                exists: false,
                kept_file: String::new(),
            };
        }
        match self.inner.read(rel) {
            Ok(Some(bytes)) => {
                let leaf = rel.rsplit(['/', '\\']).next().unwrap_or(rel);
                Kept {
                    exists: true,
                    kept_file: self
                        .recorder()
                        .map(|r| r.keep_file(&bytes, leaf))
                        .unwrap_or_default(),
                }
            }
            Ok(None) => Kept {
                exists: false,
                kept_file: String::new(),
            },
            // There but not readable: Python's `keep_file` answered "".
            Err(_) => Kept {
                exists: self.inner.exists(rel),
                kept_file: String::new(),
            },
        }
    }

    /// `_note_list`: the list as it is before the action's first write of it.
    pub fn note_list(&self) {
        if !self.noting() || self.with_act(|act| act.list.is_some()) != Some(false) {
            return;
        }
        let text = self.list_text();
        let bytes = self.inner.read(LIST_NAME).ok().flatten();
        self.with_act(|act| {
            act.list.get_or_insert(text);
            if let Some(back) = act.back.as_mut() {
                back.list.get_or_insert(bytes);
            }
        });
    }

    /// `_note_file`: a pack about to be written or removed, kept as it is now.
    pub fn note_file(&self, rel: &str) {
        // A setup whose `file` is empty is the folder itself: Python's `_rel` gave "." and
        // `_kept` (not a file) gave "not there", so "." is noted and nothing is kept.
        let rel = if rel.is_empty() {
            ".".to_owned()
        } else {
            rel.replace('\\', "/")
        };
        let rel = rel.trim_start_matches('/');
        if rel.is_empty() || rel == LIST_NAME {
            return;
        }
        if !self.noting() || self.with_act(|act| act.files.contains_key(rel)) != Some(false) {
            return;
        }
        let was = self.kept(rel);
        let bytes = self.inner.read(rel).ok().flatten();
        self.with_act(|act| {
            act.files.entry(rel.to_owned()).or_insert(was);
            if let Some(back) = act.back.as_mut() {
                back.files.entry(rel.to_owned()).or_insert(bytes);
            }
        });
    }

    /// The action open on this thread keeps what it needs to be taken back by
    /// [`RecordingFs::take_back`].
    pub fn undoable(&self) {
        self.with_act(|act| {
            act.back.get_or_insert_with(Back::default);
        });
    }

    /// Puts the list and every file the open action touched back as they were, and the action
    /// leaves no History entry (it changed nothing).
    pub fn take_back(&self) {
        let Some(Some(back)) = self.with_act(|act| {
            act.list = None;
            act.files.clear();
            act.name = None;
            act.back.take()
        }) else {
            return;
        };
        for (rel, bytes) in back.files.iter().filter(|(rel, _)| *rel != ".") {
            let done = match bytes {
                Some(bytes) => self.inner.write(rel, bytes),
                None => self.inner.remove_file(rel),
            };
            if let Err(error) = done {
                log::warn!(
                    target: "system",
                    "Device Library: {rel} could not be put back: {error}"
                );
            }
            if bytes.is_none() {
                if let Some((dir, _)) = rel.rsplit_once('/') {
                    self.inner.remove_dir_if_empty(dir);
                }
            }
        }
        match back.list {
            Some(Some(bytes)) => {
                let _ = self.inner.write(LIST_NAME, &bytes);
            }
            Some(None) => {
                let _ = self.inner.remove_file(LIST_NAME);
            }
            None => {}
        }
    }

    /// `name` (S67a): the device name this action changes, kept in its History entry
    /// (`before.name`, `after.name`) so Undo and Redo put the name back with the list.
    /// The first one noted stays.
    pub fn note_name(&self, change: NameChange) {
        if !self.noting() {
            return;
        }
        self.with_act(|act| {
            act.name.get_or_insert(change);
        });
    }

    /// The folder itself for a step that runs on a program thread (`_bg(..., _write_pack,
    /// dest, ...)`, 10 section 6): `rel` is noted into the action open on this thread first,
    /// so the step's own write (or removal) of it is in this action's History entry although
    /// it is made on another thread. The step touches only `rel`.
    pub fn for_step(&self, rel: &str) -> Arc<dyn LibraryFs> {
        self.note(rel);
        Arc::clone(&self.inner)
    }

    fn note(&self, rel: &str) {
        if rel == LIST_NAME {
            self.note_list();
        } else {
            self.note_file(rel);
        }
    }

    /// `_finish`: the entry, when anything changed.
    fn finish(&self, act: Act) {
        if act.quiet {
            return;
        }
        let Some(recorder) = self.recorder() else {
            return;
        };
        let mut before = Map::new();
        let mut after = Map::new();
        let mut before_files = Vec::new();
        let mut after_files = Vec::new();
        let mut changed = false;
        let mut texts: (Option<String>, Option<String>) = (None, None);
        let has_list = act.list.is_some();
        if let Some(was) = act.list {
            let now = self.list_text();
            changed = was != now;
            texts = (was, now);
        }
        let mut names = Vec::new();
        for (rel, was) in &act.files {
            let now = self.kept(rel);
            let item = |k: &Kept| json!({"file": rel, "exists": k.exists, "keptFile": k.kept_file});
            before_files.push(item(was));
            after_files.push(item(&now));
            changed = changed || &now != was;
            names.push(rel.clone());
        }
        if let Some(name) = &act.name {
            changed = changed
                || name.alias_before != name.alias_after
                || name.name_before != name.name_after;
        }
        if !changed {
            return;
        }
        before.insert("files".into(), Value::Array(before_files));
        after.insert("files".into(), Value::Array(after_files));
        if let Some(name) = &act.name {
            before.insert("name".into(), name.side(true));
            after.insert("name".into(), name.side(false));
        }
        if has_list {
            before.insert("text".into(), json!(texts.0));
            after.insert("text".into(), json!(texts.1));
        }
        let mut titles: Vec<&String> = Vec::new();
        for t in &act.titles {
            if !titles.contains(&t) {
                titles.push(t);
            }
        }
        let title = if !act.title.is_empty() {
            act.title.clone()
        } else if titles.len() == 1 {
            titles[0].clone()
        } else if !titles.is_empty() {
            format!("Changed {} things in the Device Library", titles.len())
        } else {
            "Changed the Device Library".to_owned()
        };
        let subject = json!({
            "library": self.inner.display(""),
            "files": names,
            "devices": devices_changed(texts.0.as_deref(), texts.1.as_deref(), &names),
        });
        recorder.record(&title, subject, Value::Object(before), Value::Object(after));
    }
}

impl Drop for Gate<'_> {
    fn drop(&mut self) {
        let mut held = lock(&self.0.held);
        held.gates = held.gates.saturating_sub(1);
        if held.gates == 0 {
            held.owner = None;
            self.0.free.notify_one();
        }
    }
}

impl Drop for Action<'_> {
    fn drop(&mut self) {
        let done = {
            let mut held = lock(&self.fs.held);
            held.acts = held.acts.saturating_sub(1);
            if held.acts == 0 {
                held.act.take()
            } else {
                None
            }
        };
        // Still inside the gate: entries are recorded in the order the changes were made.
        if let Some(act) = done {
            self.fs.finish(act);
        }
    }
}

impl LibraryFs for RecordingFs {
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
        self.inner.read(rel)
    }

    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
        self.note(rel);
        self.inner.write(rel, data)
    }

    fn remove_file(&self, rel: &str) -> io::Result<()> {
        self.note(rel);
        self.inner.remove_file(rel)
    }

    fn exists(&self, rel: &str) -> bool {
        self.inner.exists(rel)
    }

    fn size(&self, rel: &str) -> u64 {
        self.inner.size(rel)
    }

    fn dirs(&self) -> Vec<String> {
        self.inner.dirs()
    }

    fn files_below(&self, dir: &str) -> Vec<String> {
        self.inner.files_below(dir)
    }

    fn remove_dir_if_empty(&self, dir: &str) {
        self.inner.remove_dir_if_empty(dir);
    }

    fn display(&self, rel: &str) -> String {
        self.inner.display(rel)
    }
}

/// Python truthiness of a JSON value.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `str(rec.get(key) or "")`.
fn text_of(rec: &Map<String, Value>, key: &str) -> String {
    let v = rec.get(key);
    if truthy(v) {
        v.map(value_str).unwrap_or_default()
    } else {
        String::new()
    }
}

/// `_records`: the list's device records.
fn records(text: Option<&str>) -> Vec<Map<String, Value>> {
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return Vec::new();
    };
    let Ok(Value::Object(doc)) = crate::pyjson::parse(text) else {
        return Vec::new();
    };
    match doc.get("devices") {
        Some(Value::Array(found)) => found
            .iter()
            .filter_map(|r| r.as_object().cloned())
            .collect(),
        _ => Vec::new(),
    }
}

/// `_devices_changed` (S56: Show in History): each record the list changed, and each whose
/// configurations are the packs touched, as `{"guid", "name"}` (its own name).
pub fn devices_changed(before: Option<&str>, after: Option<&str>, files: &[String]) -> Vec<Value> {
    let keyed = |text| {
        let mut out: Map<String, Value> = Map::new();
        for rec in records(text) {
            out.insert(text_of(&rec, "key"), Value::Object(rec));
        }
        out
    };
    let was = keyed(before);
    let now = keyed(after);
    let touched: HashSet<&str> = files.iter().map(String::as_str).collect();
    let mut found: Vec<Value> = Vec::new();
    let keys: Vec<&String> = was
        .keys()
        .chain(now.keys().filter(|k| !was.contains_key(*k)))
        .collect();
    for key in keys {
        let old = was.get(key).and_then(Value::as_object);
        let new = now.get(key).and_then(Value::as_object);
        let empty = Map::new();
        let rec = new
            .filter(|r| !r.is_empty())
            .or(old.filter(|r| !r.is_empty()))
            .unwrap_or(&empty);
        let packs: HashSet<String> = [old, new]
            .into_iter()
            .flatten()
            .filter_map(|r| r.get("setups").and_then(Value::as_array))
            .flatten()
            .filter_map(Value::as_object)
            .map(|s| text_of(s, "file"))
            .collect();
        if old == new && !packs.iter().any(|p| touched.contains(p.as_str())) {
            continue;
        }
        let name = {
            let own = text_of(rec, "ownName");
            if own.is_empty() {
                text_of(rec, "name")
            } else {
                own
            }
        };
        let dev = json!({"guid": text_of(rec, "guid"), "name": name});
        if !found.contains(&dev) {
            found.push(dev);
        }
    }
    found
}

#[cfg(test)]
mod tests;
