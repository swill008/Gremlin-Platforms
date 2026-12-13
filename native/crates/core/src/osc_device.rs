// SPDX-License-Identifier: GPL-3.0-only

//! OSC's editable input rows with their file: the one owner of `OscDevice().rows` (Python
//! `gremlin/osc.py` `OscDevice`, `gremlin/osc_rows.py` `OscRows`) and of the load, save and
//! reload of OSC's module file that fill and write them (`gremlin/osc_device_file.py`
//! `load`, `save`, `save_if_dirty`; `gremlin/modules/store.py` `_reload_osc`). The rows' own
//! rules are [`crate::osc_rows`]; the model functions of the OSC page (`add_input`,
//! `import_text`, `update_settings`, ...) are in [`crate::osc_device_model`].
//!
//! The file is reached through [`OscFilesOwner`], the change notices go out through the
//! [`NoticeHub`]. One lock covers the rows, so an edit from one thread and a reload from
//! another each happen whole; a notice goes out after the lock is let go (a handler may call
//! back). Python's single main thread did the same one at a time.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::device_pack::normalize_layout;
use crate::error::Quiet;
use crate::event::InputType;
use crate::notices::{Notice, NoticeHub, Origin, Topic};
use crate::osc_files::{self, OscResult, RowsSource, SaveRows, KEY, SERVER_KEY};
use crate::osc_rows::{IdSource, OscRow, OscRows, RowError};
use crate::owners::{Doc, OscFilesOwner};
use crate::sync::lock;
use crate::trace::Tracer;

#[cfg(test)]
pub(crate) mod testkit;
#[cfg(test)]
mod tests;

/// What the rows owner asks of the rest of the program.
pub trait DevicePorts: Send + Sync {
    /// `ui.osc_device_model.has_actions`: the open profile has actions on this OSC input in
    /// any mode (its type can't change then). False with no profile open.
    fn has_actions(&self, input_type: InputType, input_id: i64) -> bool;
    /// `osc_traffic.recent()` as (direction, address) pairs, oldest first.
    fn traffic(&self) -> Vec<(String, String)>;
    /// `osc.local_ipv4_addresses()`: this PC's IPv4 addresses.
    fn pc_addresses(&self) -> Vec<String>;
}

struct Inner {
    rows: OscRows,
    /// `_EDIT`: the last edit made through the Add / Import / Listen windows.
    serial: i64,
    label: String,
    /// The revision the last save snapshot had.
    pending: Option<u64>,
}

/// The rows and the edit note, shared with OSC's file owner (`OscFiles::with_rows`).
pub struct DeviceState {
    inner: Mutex<Inner>,
}

impl DeviceState {
    pub fn new(ids: IdSource) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Inner {
                rows: OscRows::new(ids),
                serial: 0,
                label: String::new(),
                pending: None,
            }),
        })
    }

    fn snapshot(inner: &Inner) -> SaveRows {
        let rows = &inner.rows;
        SaveRows {
            to_dict: rows.to_dict(),
            unreadable: rows.unreadable.clone(),
            layout: normalize_layout(&Value::Object(rows.layout.clone())),
            names: rows.names.clone(),
            loaded: rows.names_loaded.clone(),
        }
    }
}

impl RowsSource for DeviceState {
    /// `save_if_dirty`'s check: the rows when they changed since the last save or load.
    fn dirty_rows(&self) -> Option<SaveRows> {
        let mut inner = lock(&self.inner);
        if !inner.rows.dirty() {
            return None;
        }
        inner.pending = Some(inner.rows.revision());
        Some(Self::snapshot(&inner))
    }

    /// `save`'s end: the file holds `names` and the rows are clean, unless an edit came in
    /// while the file was written (it stays to save).
    fn rows_saved(&self, names: &Doc) {
        let mut inner = lock(&self.inner);
        inner.rows.names_loaded = names.clone();
        match inner.pending.take() {
            Some(revision) => inner.rows.mark_saved_at(revision),
            None => inner.rows.mark_saved(),
        }
    }
}

/// OSC's rows and their file.
pub struct OscDevice {
    pub(crate) state: Arc<DeviceState>,
    pub(crate) files: Arc<dyn OscFilesOwner>,
    pub(crate) hub: Arc<dyn NoticeHub>,
    pub(crate) tracer: Tracer,
    pub(crate) ports: Arc<dyn DevicePorts>,
}

impl OscDevice {
    pub fn new(
        state: Arc<DeviceState>,
        files: Arc<dyn OscFilesOwner>,
        hub: Arc<dyn NoticeHub>,
        tracer: Tracer,
        ports: Arc<dyn DevicePorts>,
    ) -> Self {
        Self {
            state,
            files,
            hub,
            tracer,
            ports,
        }
    }

    /// Runs `f` on the rows, whole (no other edit or reload between its steps).
    pub fn with_rows<R>(&self, f: impl FnOnce(&mut OscRows) -> R) -> R {
        f(&mut lock(&self.state.inner).rows)
    }

    pub(crate) fn say(&self, topic: Topic) {
        self.hub.send(Notice::Plain(topic), Origin::Rust);
    }

    // -- lookups (`OscDevice().rows`) ----------------------------------------------------

    pub fn rows(&self) -> Vec<OscRow> {
        self.with_rows(|r| r.rows())
    }

    pub fn len(&self) -> usize {
        self.with_rows(|r| r.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn by_uid(&self, uid: &str) -> Option<OscRow> {
        self.with_rows(|r| r.by_uid(uid).cloned())
    }

    pub fn by_number(&self, input_type: InputType, input_id: i64) -> Option<OscRow> {
        self.with_rows(|r| r.by_number(input_type, input_id).cloned())
    }

    pub fn uid_of(&self, input_type: InputType, input_id: i64) -> Option<String> {
        self.with_rows(|r| r.uid_of(input_type, input_id))
    }

    pub fn identifier_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        self.with_rows(|r| r.identifier_of_uid(uid))
    }

    pub fn dirty(&self) -> bool {
        self.with_rows(|r| r.dirty())
    }

    pub fn load_warnings(&self) -> Vec<String> {
        self.with_rows(|r| r.load_warnings.clone())
    }

    pub fn unreadable(&self) -> Vec<(usize, Value)> {
        self.with_rows(|r| r.unreadable.clone())
    }

    pub fn layout(&self) -> Map<String, Value> {
        self.with_rows(|r| r.layout.clone())
    }

    pub fn names(&self) -> Map<String, Value> {
        self.with_rows(|r| r.names.clone())
    }

    pub fn to_dict(&self) -> Value {
        self.with_rows(|r| r.to_dict())
    }

    // -- edits (the rows' own; no notice) ------------------------------------------------

    pub fn set_layout(&self, layout: Map<String, Value>, names: Map<String, Value>) {
        self.with_rows(|r| r.set_layout(layout, names));
    }

    pub fn mark_dirty(&self) {
        self.with_rows(OscRows::mark_dirty);
    }

    pub fn mark_saved(&self) {
        self.with_rows(OscRows::mark_saved);
    }

    pub fn reset(&self) {
        self.with_rows(OscRows::reset);
    }

    pub fn delete(&self, uid: &str) -> Result<(), RowError> {
        self.with_rows(|r| r.delete(uid))
    }

    /// `load_dict(data, keep_unreadable=...)`.
    pub fn load_dict(&self, data: &Value, keep_unreadable: bool) {
        self.with_rows(|r| r.load_dict(data, keep_unreadable));
    }

    // -- the file ------------------------------------------------------------------------

    /// `osc_device_file.load()`: fills the rows from the file (an input that can't be read is
    /// skipped, said in the log and the Setup trace, and kept for Save), then the layout, the
    /// names and the server settings; counts as saved. Gives the server settings.
    pub fn load_file(&self) -> OscResult<Doc> {
        let doc = self.files.load_doc()?;
        let mut data = Map::new();
        data.insert(
            KEY.into(),
            Value::Array(osc_files::raw_inputs(doc.get(KEY))),
        );
        {
            let mut inner = lock(&self.state.inner);
            let rows = &mut inner.rows;
            // Each unreadable row is said once, below.
            let quiet = Quiet::enter();
            rows.load_dict(&Value::Object(data), false);
            drop(quiet);
            let places: Vec<usize> = rows.unreadable.iter().map(|(i, _)| *i).collect();
            self.files.loaded(&doc, &places, &rows.load_warnings)?;
            rows.layout = match normalize_layout(doc.get("layout").unwrap_or(&Value::Null)) {
                Value::Object(m) => m,
                _ => Map::new(),
            };
            rows.names = osc_files::read_names(&doc);
            // What the file held: a save writes only the names the page changed, so names
            // written another way (Module Setup, Device Pack) are kept.
            rows.names_loaded = rows.names.clone();
            rows.mark_saved();
        }
        osc_files::clean_server(doc.get(SERVER_KEY))
    }

    /// `osc_device_file.save(rows, who)`: the rows into the file, keeping its other keys and
    /// the entries the last load couldn't read. False when a damaged file was refused.
    pub fn save(&self, who: &str) -> OscResult<bool> {
        let (rows, revision) = {
            let inner = lock(&self.state.inner);
            (DeviceState::snapshot(&inner), inner.rows.revision())
        };
        if !self.files.save_rows(&rows, who)? {
            return Ok(false);
        }
        let mut inner = lock(&self.state.inner);
        inner.rows.names_loaded = rows.names;
        inner.rows.mark_saved_at(revision);
        Ok(true)
    }

    /// `osc_device_file.path()`: where OSC's own module file is.
    pub fn file_path(&self) -> Option<std::path::PathBuf> {
        self.files.owned_paths().into_iter().next()
    }

    /// `osc_device_file.save_if_dirty(who)`: saves the rows when they changed; true when
    /// written.
    pub fn save_if_dirty(&self, who: &str) -> OscResult<bool> {
        self.files.save_if_dirty(who)
    }

    /// `store._reload_osc(path)`: OSC's module file was replaced (Restore, Import, Undo,
    /// History Restore): when it is OSC's, the rows and server settings are read again, the
    /// inputs that couldn't be read said, the screens told and the engine. A read that fails
    /// is logged and the program goes on. True when OSC's file was read again.
    pub fn file_replaced(&self, path: &Path) -> bool {
        let ours = self.files.owned_paths();
        let same = |held: &Path| {
            let resolve = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            resolve(held) == resolve(path)
        };
        if !ours.first().is_some_and(|p| same(p)) {
            return false;
        }
        if let Err(error) = self.load_file() {
            log::error!(target: "system", "OSC: reload after {} failed: {error}", path.display());
            return false;
        }
        self.files.reloaded(&self.load_warnings());
        true
    }

    // -- the OSC page's edit note --------------------------------------------------------

    /// `note_edit(label)`: names the edit the next `oscDeviceModified` announces.
    pub fn note_edit(&self, label: &str) {
        let mut inner = lock(&self.state.inner);
        inner.serial += 1;
        inner.label = label.to_owned();
    }

    /// `last_edit()`: the serial and the label of the last edit.
    pub fn last_edit(&self) -> (i64, String) {
        let inner = lock(&self.state.inner);
        (inner.serial, inner.label.clone())
    }

    /// `_emit_modified()`: says `oscDeviceModified` with no edit note (the OSC page's own
    /// edits are page Undo steps already).
    pub fn emit_modified(&self) {
        self.say(Topic::OscDeviceModified);
    }

    /// `has_actions(row)`: the open profile has actions on this OSC input in any mode.
    pub fn has_actions(&self, input_type: InputType, input_id: i64) -> bool {
        self.ports.has_actions(input_type, input_id)
    }

    /// The model's `_changed(select_uid, label)` without the screen's own reset: names the
    /// edit, then says `oscDeviceModified`. The caller selects `select_uid` when it has one.
    pub fn announce(&self, label: &str) {
        self.note_edit(label);
        self.say(Topic::OscDeviceModified);
    }
}
