// SPDX-License-Identifier: GPL-3.0-only

//! The Device Bindings page's held layout changes (PG-H; `add_pending_listener`,
//! `set_pending_layout`, `set_pending_name`, `pending_layout`, `layout_for`, `friendly_name_for`,
//! `has_pending`, `discard_pending`, `normalize_layout`, `read_layout`): a device's groups, order
//! and friendly names stay in memory, unsaved, until File > Save Profile writes them (05 S122, 05
//! S133).
//!
//! The module files are read through [`LayoutFiles`] (a device's module document by name and id)
//! and written through the module store's owner ([`ModuleStoreOwner`]): File > Save Profile writes
//! each device's layout and names in one write ([`HeldLayouts::save_pending`]), and a write by
//! anything else drops the change it replaced ([`HeldLayouts::held_parts_of`] and
//! [`HeldLayouts::drop_replaced`] are the module store's hooks). The listeners hear "changed",
//! "saved", "discarded" and "replaced".

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::error::Result;
use crate::history_modules::truthy;
use crate::module_store::HeldParts;
use crate::modules::guid_key;
use crate::notices::{hub, Notice, NoticeHub, Origin};
use crate::owners::ModuleStoreOwner;
use crate::py_repr::value_str;
use crate::pyjson::{dumps, Style};
use crate::pytext;

/// A device's Device Bindings layout (`{"groups", "order", "group_of"}`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    pub groups: Vec<String>,
    pub order: Vec<String>,
    /// Input key to its group's name, in the order the file or the page held them.
    pub group_of: Vec<(String, String)>,
}

impl Layout {
    /// Dict equality: the lists in order, `group_of` without regard to its order.
    fn same_as(&self, other: &Layout) -> bool {
        let sorted = |l: &Layout| {
            let mut v = l.group_of.clone();
            v.sort();
            v
        };
        self.groups == other.groups && self.order == other.order && sorted(self) == sorted(other)
    }
}

/// `str(value or "").strip()`.
fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(v) if truthy(Some(v)) => pytext::strip(&value_str(v)).to_owned(),
        _ => String::new(),
    }
}

/// `normalize_layout(raw)`: only what a layout may hold: group names unique and not blank,
/// input keys unique, each `group_of` naming a listed group. Anything but an object is empty.
pub fn normalize_layout(raw: &Value) -> Layout {
    let empty = Map::new();
    let raw = raw.as_object().unwrap_or(&empty);
    let mut groups: Vec<String> = Vec::new();
    if let Some(Value::Array(names)) = raw.get("groups").filter(|v| truthy(Some(v))) {
        for name in names {
            let text = text_of(Some(name));
            if !text.is_empty() && !groups.contains(&text) {
                groups.push(text);
            }
        }
    }
    let mut order: Vec<String> = Vec::new();
    if let Some(Value::Array(keys)) = raw.get("order").filter(|v| truthy(Some(v))) {
        for key in keys {
            let text = text_of(Some(key));
            if !text.is_empty() && !order.contains(&text) {
                order.push(text);
            }
        }
    }
    let mut group_of: Vec<(String, String)> = Vec::new();
    if let Some(Value::Object(found)) = raw.get("group_of") {
        for (key, name) in found {
            let text = text_of(Some(name));
            let key = pytext::strip(key).to_owned();
            if !key.is_empty() && groups.contains(&text) {
                match group_of.iter_mut().find(|(k, _)| *k == key) {
                    Some(e) => e.1 = text,
                    None => group_of.push((key, text)),
                }
            }
        }
    }
    Layout {
        groups,
        order,
        group_of,
    }
}

impl Layout {
    /// The layout as the document the page's `set_pending_layout` was given.
    pub fn to_value(&self) -> Value {
        let mut group_of = Map::new();
        for (k, v) in &self.group_of {
            group_of.insert(k.clone(), Value::from(v.clone()));
        }
        let mut doc = Map::new();
        doc.insert("groups".into(), Value::from(self.groups.clone()));
        doc.insert("order".into(), Value::from(self.order.clone()));
        doc.insert("group_of".into(), Value::Object(group_of));
        Value::Object(doc)
    }
}

/// What the held layouts read of the module files (the module store).
pub trait LayoutFiles: Send + Sync {
    /// `_layout_path(guid, device_name)`: the device's module file (it may not exist); by its
    /// name and id when named, else by the id alone (`None`: no folder holds the id).
    fn path(&self, guid: &str, device_name: &str) -> Option<PathBuf>;
    /// The module document of the device's file (`read_path(_layout_path(guid, device_name))`):
    /// `{}` for a missing or damaged file; `None` when the device has no path at all (a name
    /// with no folder and an id no folder holds).
    fn doc(&self, guid: &str, device_name: &str) -> Option<Map<String, Value>>;
    /// The file is there.
    fn file_exists(&self, guid: &str, device_name: &str) -> bool;
}

/// `read_layout(guid, device_name)`: the file's layout (empty with no file, a damaged one or
/// no layout yet).
pub fn read_layout(files: &dyn LayoutFiles, guid: &str, device_name: &str) -> Layout {
    match files.doc(guid, device_name) {
        Some(doc) => normalize_layout(doc.get("layout").unwrap_or(&Value::Null)),
        None => Layout::default(),
    }
}

/// The file's friendly names, each `str(v or "").strip()`.
fn file_names(files: &dyn LayoutFiles, guid: &str, device_name: &str) -> Vec<(String, String)> {
    let Some(doc) = files.doc(guid, device_name) else {
        return Vec::new();
    };
    match doc.get("claim").and_then(|c| c.get("friendly")) {
        Some(Value::Object(names)) => names
            .iter()
            .map(|(k, v)| (k.clone(), text_of(Some(v))))
            .collect(),
        _ => Vec::new(),
    }
}

/// `friendly_name(guid, key, device_name)`: the file's name of an input ("" when none).
fn file_name(files: &dyn LayoutFiles, guid: &str, device_name: &str, key: &str) -> String {
    let Some(doc) = files.doc(guid, device_name) else {
        return String::new();
    };
    match doc
        .get("claim")
        .and_then(|c| c.get("friendly"))
        .and_then(|f| f.get(key))
    {
        Some(v) => text_of(Some(v)),
        None => String::new(),
    }
}

#[derive(Debug, Clone)]
struct Entry {
    guid: String,
    device_name: String,
    layout: Option<Layout>,
    names: Vec<(String, String)>,
    /// The module file was there when the change was first held (05 S133): one that was not
    /// is made at Save, one that vanished since is said.
    had_file: bool,
}

/// What a device holds unsaved (`pending_layout`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub layout: Option<Layout>,
    pub names: Vec<(String, String)>,
}

/// `callback(what, guid)`.
pub type PendingListener = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// A listener's handle for [`HeldLayouts::remove_listener`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListenerId(u64);

#[derive(Default)]
struct State {
    /// `guid_key(guid)` to its entry, in the old dict order.
    pending: Vec<(String, Entry)>,
    listeners: Vec<(ListenerId, PendingListener)>,
    next: u64,
}

/// The held layouts (one per program).
pub struct HeldLayouts {
    files: Arc<dyn LayoutFiles>,
    store: Arc<dyn ModuleStoreOwner>,
    hub: Arc<dyn NoticeHub>,
    /// The module store's hooks hold nothing while a save writes.
    saving: AtomicBool,
    state: Mutex<State>,
}

impl HeldLayouts {
    pub fn new(
        files: Arc<dyn LayoutFiles>,
        store: Arc<dyn ModuleStoreOwner>,
        hub: Arc<dyn NoticeHub>,
    ) -> Self {
        Self {
            files,
            store,
            hub,
            saving: AtomicBool::new(false),
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `add_pending_listener`: heard after each change ("changed", "saved", "discarded" with
    /// guid "" for every device, "replaced").
    pub fn add_listener(&self, callback: PendingListener) -> ListenerId {
        let mut state = self.lock();
        state.next += 1;
        let id = ListenerId(state.next);
        state.listeners.push((id, callback));
        id
    }

    pub fn remove_listener(&self, id: ListenerId) {
        self.lock().listeners.retain(|(i, _)| *i != id);
    }

    /// Every listener, outside the lock (a listener reads the layouts back);
    /// while this thread has the open profile lent, right after the lend (a listener reads the
    /// profile too).
    pub fn tell(&self, what: &str, guid: &str) {
        let listeners: Vec<PendingListener> = self
            .lock()
            .listeners
            .iter()
            .map(|(_, l)| Arc::clone(l))
            .collect();
        let (what, guid) = (what.to_owned(), guid.to_owned());
        hub::tell_when_free(move || {
            for listener in listeners {
                listener(&what, &guid);
            }
        });
    }

    /// `set_pending_layout`: holds the device's layout (`None`: as it is) and friendly-name
    /// changes (`""` removes) as unsaved; names add to the ones already held. Back to what
    /// the file has: nothing is held.
    pub fn set_pending_layout(
        &self,
        guid: &str,
        layout: Option<&Value>,
        names: &[(String, String)],
        device_name: &str,
    ) {
        let key = guid_key(guid);
        // The file is read outside the lock: the store's own lock is never held under ours.
        let held = self.lock().pending.iter().find(|(k, _)| *k == key).cloned();
        let mut entry = match held {
            Some((_, e)) => e,
            None => Entry {
                guid: guid.to_owned(),
                device_name: device_name.to_owned(),
                layout: None,
                names: Vec::new(),
                had_file: self.files.file_exists(guid, device_name),
            },
        };
        if !device_name.is_empty() {
            entry.device_name = device_name.to_owned();
        }
        if let Some(layout) = layout {
            entry.layout = Some(normalize_layout(layout));
        }
        for (name_key, name) in names {
            let text = pytext::strip(name).to_owned();
            match entry.names.iter_mut().find(|(k, _)| k == name_key) {
                Some(e) => e.1 = text,
                None => entry.names.push((name_key.clone(), text)),
            }
        }
        let saved_layout = read_layout(&*self.files, guid, &entry.device_name);
        let saved_names = file_names(&*self.files, guid, &entry.device_name);
        let same_layout = entry
            .layout
            .as_ref()
            .is_none_or(|l| l.same_as(&saved_layout));
        let same_names = entry.names.iter().all(|(k, v)| {
            let saved = saved_names
                .iter()
                .rev()
                .find(|(sk, _)| sk == k)
                .map_or("", |(_, s)| s.as_str());
            saved == v
        });
        {
            let mut state = self.lock();
            let at = state.pending.iter().position(|(k, _)| *k == key);
            if same_layout && same_names {
                if let Some(at) = at {
                    state.pending.remove(at);
                }
            } else {
                match at {
                    Some(at) => state.pending[at].1 = entry,
                    None => state.pending.push((key, entry)),
                }
            }
        }
        self.tell("changed", guid);
    }

    /// `set_pending_name`: Rename on the page, held until Save.
    pub fn set_pending_name(&self, guid: &str, key: &str, name: &str, device_name: &str) {
        self.set_pending_layout(
            guid,
            None,
            &[(key.to_owned(), name.to_owned())],
            device_name,
        );
    }

    /// `pending_layout(guid)`: the device's unsaved change, `None` when it has none.
    pub fn pending_layout(&self, guid: &str) -> Option<Pending> {
        let key = guid_key(guid);
        self.lock()
            .pending
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, e)| Pending {
                layout: e.layout.clone(),
                names: e.names.clone(),
            })
    }

    /// `layout_for`: the unsaved layout, else the file's.
    pub fn layout_for(&self, guid: &str, device_name: &str) -> Layout {
        let key = guid_key(guid);
        let held = self
            .lock()
            .pending
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, e)| e.layout.clone());
        match held {
            Some(layout) => normalize_layout(&layout.to_value()),
            None => read_layout(&*self.files, guid, device_name),
        }
    }

    /// `friendly_name_for`: the unsaved name, else the file's.
    pub fn friendly_name_for(&self, guid: &str, key: &str, device_name: &str) -> String {
        let held = {
            let state = self.lock();
            let k = guid_key(guid);
            state
                .pending
                .iter()
                .find(|(pk, _)| *pk == k)
                .and_then(|(_, e)| {
                    e.names
                        .iter()
                        .find(|(n, _)| n == key)
                        .map(|(_, v)| v.clone())
                })
        };
        held.unwrap_or_else(|| file_name(&*self.files, guid, device_name, key))
    }

    /// The device's waiting names, key by key (`""`: the name is waiting to be removed). Module
    /// Setup shows these over its file's, and its Save writes them with its own settings.
    pub fn waiting_names(&self, guid: &str) -> Vec<(String, String)> {
        self.pending_layout(guid)
            .map(|p| p.names)
            .unwrap_or_default()
    }

    /// The device's module file is there (a name waits only for a file that is).
    pub fn has_file(&self, guid: &str, device_name: &str) -> bool {
        self.files.file_exists(guid, device_name)
    }

    /// A Module Setup save wrote the device's waiting names into its module file: they wait no
    /// more. An unsaved layout of the device stays held.
    pub fn names_written(&self, guid: &str) {
        let key = guid_key(guid);
        {
            let mut state = self.lock();
            let Some(at) = state.pending.iter().position(|(k, _)| *k == key) else {
                return;
            };
            state.pending[at].1.names.clear();
            if state.pending[at].1.layout.is_none() {
                state.pending.remove(at);
            }
        }
        self.tell("changed", guid);
    }

    /// `friendly_name`: the file's name of an input (`""` when none), what the unsaved names
    /// are measured against.
    pub fn friendly_name(&self, guid: &str, key: &str, device_name: &str) -> String {
        file_name(&*self.files, guid, device_name, key)
    }

    /// `has_pending`: any device has unsaved layout changes (the title's "*").
    pub fn has_pending(&self) -> bool {
        !self.lock().pending.is_empty()
    }

    /// `discard_pending`: drops one device's unsaved layout, or every one (guid "").
    pub fn discard_pending(&self, guid: &str) {
        {
            let mut state = self.lock();
            if guid.is_empty() {
                state.pending.clear();
            } else {
                let key = guid_key(guid);
                state.pending.retain(|(k, _)| *k != key);
            }
        }
        self.tell("discarded", guid);
    }

    /// `save_pending`: File > Save Profile writes each device's unsaved layout and names in
    /// one write (one History entry each). Returns how many files were written. A device with
    /// no file yet gets one (05 S133); a device whose file is gone (it had one when the change
    /// was held) is dropped and said; a failed write stays held and its error is returned after
    /// the others were tried.
    pub fn save_pending(&self, who: &str) -> Result<usize> {
        let mut written = 0;
        let mut failed: Option<crate::error::GremlinError> = None;
        let snapshot: Vec<(String, Entry)> = self.lock().pending.clone();
        for (key, entry) in snapshot {
            let path = self.files.path(&entry.guid, &entry.device_name);
            let never_made =
                !entry.had_file && !entry.device_name.is_empty() && entry.layout.is_some();
            let there = path.is_some() && self.files.file_exists(&entry.guid, &entry.device_name);
            if !never_made && !there {
                self.lock().pending.retain(|(k, _)| *k != key);
                self.hub.send(
                    Notice::ShowError {
                        message: format!(
                            "The layout of {} couldn't be saved, because its module file is gone.",
                            device_label(&entry)
                        ),
                        details: path
                            .as_deref()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    },
                    Origin::Rust,
                );
                continue;
            }
            self.saving.store(true, Ordering::SeqCst);
            let result = self.write_layout(&entry, who, never_made);
            self.saving.store(false, Ordering::SeqCst);
            match result {
                Ok(true) => written += 1,
                Ok(false) => {}
                Err(error) => {
                    failed = failed.or(Some(error));
                    continue;
                }
            }
            self.lock().pending.retain(|(k, _)| *k != key);
        }
        self.tell("saved", "");
        match failed {
            Some(error) => Err(error),
            None => Ok(written),
        }
    }

    /// `write_layout(guid, layout, device_name, who, names=, create=)` of one held change.
    fn write_layout(&self, entry: &Entry, who: &str, create: bool) -> Result<bool> {
        let path = self.files.path(&entry.guid, &entry.device_name);
        let exists = path.is_some() && self.files.file_exists(&entry.guid, &entry.device_name);
        let make = create && !entry.device_name.is_empty() && !exists;
        let path = match (make, exists, path) {
            (false, false, _) => return Ok(false),
            (true, _, _) => {
                // The device's folder is made on the first write (`update`'s `made`).
                self.store
                    .ensure_device_dir(&entry.device_name, &entry.guid)?
                    .join(crate::modules::MODULE_FILE)
            }
            (_, _, Some(path)) => path,
            (_, _, None) => return Ok(false),
        };
        let clean = entry.layout.clone();
        let names = entry.names.clone();
        let mut change = move |doc: &mut Map<String, Value>| {
            let before = canonical(&Value::Object(doc.clone()));
            if let Some(layout) = &clean {
                if *layout == Layout::default() {
                    doc.shift_remove("layout");
                } else {
                    doc.insert("layout".into(), layout.to_value());
                }
            }
            if !names.is_empty() {
                set_names(doc, &names);
            }
            canonical(&Value::Object(doc.clone())) != before
        };
        self.store.update_path(&path, &mut change, who, true)
    }

    /// `_held_parts_of(path)`: for each held change of the device using `path`, its key and
    /// the file's layout and claim now (none while a save writes).
    pub fn held_parts_of(&self, path: &Path) -> HeldParts {
        if self.saving.load(Ordering::SeqCst) {
            return HeldParts::default();
        }
        let entries: Vec<(String, Entry)> = self.lock().pending.clone();
        if entries.is_empty() {
            return HeldParts::default();
        }
        let target = resolved(path);
        let mut held: Vec<(String, (String, String))> = Vec::new();
        let mut parts: Option<(String, String)> = None;
        for (key, entry) in entries {
            let Some(own) = self.files.path(&entry.guid, &entry.device_name) else {
                continue;
            };
            if resolved(&own) != target {
                continue;
            }
            let parts = parts
                .get_or_insert_with(|| parts_of(&Value::Object(self.store.read_path(&target))));
            held.push((key, parts.clone()));
        }
        HeldParts(held)
    }

    /// `_drop_replaced(held, parts_of_text(text))`: drops each held change whose file changed
    /// under it (`text` `None`: the file is gone or unreadable), tells the pages "replaced"
    /// and says so.
    pub fn drop_replaced(&self, held: &HeldParts, text: Option<&str>) {
        let after = text.and_then(parts_of_text);
        for (key, before) in &held.0 {
            if after.as_ref() == Some(before) {
                continue;
            }
            // The waiting names are the one owner's (a Module Setup save, or any write of a file
            // that is still there, never drops them); only an unsaved layout is dropped.
            let (entry, names_kept) = {
                let mut state = self.lock();
                let Some(at) = state.pending.iter().position(|(k, _)| k == key) else {
                    continue;
                };
                if after.is_some() && !state.pending[at].1.names.is_empty() {
                    let held = &mut state.pending[at].1;
                    let before = held.clone();
                    held.layout = None;
                    (before, true)
                } else {
                    (state.pending.remove(at).1, false)
                }
            };
            if names_kept && entry.layout.is_none() {
                continue;
            }
            self.tell("replaced", &entry.guid);
            let what = if names_kept {
                "your unsaved layout changes"
            } else {
                "your unsaved changes"
            };
            self.hub.send(
                Notice::ShowNotification {
                    title: "Unsaved layout".to_owned(),
                    text: format!(
                        "The layout changed elsewhere; {what} for {} were dropped.",
                        device_label(&entry)
                    ),
                },
                Origin::Rust,
            );
        }
    }
}

/// `json.dumps(value, sort_keys=True)`.
fn canonical(value: &Value) -> String {
    dumps(value, &Style::DEFAULT.sorted())
}

/// `_parts(doc)`: the keys a held change sits on, the layout and the claim.
fn parts_of(doc: &Value) -> (String, String) {
    match doc.as_object() {
        Some(doc) => (
            canonical(doc.get("layout").unwrap_or(&Value::Null)),
            canonical(doc.get("claim").unwrap_or(&Value::Null)),
        ),
        None => (String::new(), String::new()),
    }
}

/// `_parts_of_text(text)`: `None` when the text is not JSON.
fn parts_of_text(text: &str) -> Option<(String, String)> {
    crate::pyjson::parse(text).ok().map(|doc| parts_of(&doc))
}

/// `Path(path).resolve()`, as far as the file system knows it.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `_device_label(entry)`.
fn device_label(entry: &Entry) -> String {
    if !entry.device_name.is_empty() {
        entry.device_name.clone()
    } else if !entry.guid.is_empty() {
        entry.guid.clone()
    } else {
        "the device".to_owned()
    }
}

/// `_is_claimed(claim, key)`: the claim holds a button, axis or hat key ("button:5"); other keys
/// (a keyboard's "key:<id>") have no claim list and always count.
fn is_claimed(claim: &Map<String, Value>, key: &str) -> bool {
    let (kind, number) = key.split_once(':').unwrap_or((key, ""));
    let bucket = match kind {
        "button" => "buttons",
        "axis" => "axes",
        "hat" => "hats",
        _ => return true,
    };
    match claim.get(bucket) {
        Some(Value::Array(values)) => values.iter().any(|v| value_str(v) == number),
        _ => false,
    }
}

/// `_set_names(doc, names)`: a name only for a claimed control (03 S42); blank removes it.
fn set_names(doc: &mut Map<String, Value>, names: &[(String, String)]) {
    if !matches!(doc.get("claim"), Some(Value::Object(_))) {
        doc.insert("claim".into(), Value::Object(Map::new()));
    }
    let Some(Value::Object(claim)) = doc.get_mut("claim") else {
        return;
    };
    if !matches!(claim.get("friendly"), Some(Value::Object(_))) {
        claim.insert("friendly".into(), Value::Object(Map::new()));
    }
    let claimed: Map<String, Value> = claim.clone();
    let Some(Value::Object(friendly)) = claim.get_mut("friendly") else {
        return;
    };
    for (key, name) in names {
        let text = pytext::strip(name);
        if !text.is_empty() && !is_claimed(&claimed, key) {
            continue;
        }
        if text.is_empty() {
            friendly.shift_remove(key);
        } else {
            friendly.insert(key.clone(), Value::from(text));
        }
    }
}

#[cfg(test)]
mod tests;
