// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device's rows with their file, live values and change notice: the one owner of
//! `LogicalDevice()` (`LogicalRows` / `LogicalDevice`,
//! `notify_rows`, `resolve_logical_reference`) and of the load, save and reload that fill
//! and write them (`load`, `save`, `save_if_dirty`;
//! the Logical Device reload). Implements the J0
//! contract's [`LogicalStoreOwner`].
//!
//! The rules are [`crate::logical_rows`]. Here: one lock over the rows, so an edit from the
//! page, a reload after Restore and the Run's reads each see the rows whole; the change
//! notice (`logicalDeviceModified` once per burst on the main thread, dropped when a page
//! or the reload said it by hand: `BurstNotice` with `sent_elsewhere`) and the edit note
//! (`edits.note_edit`, [`note_outside_edit`]) after the lock is let go, since a handler may
//! read the rows again. The live values the Run writes are one map shared with every
//! [`LogicalDevice`] made by [`LogicalDeviceRows::run_device`] (06 RB11).

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::burst::{Burst, Turns};
use crate::error::{GremlinError, Result};
use crate::event::{InputType, InputValue};
use crate::logical_rows::{kind_of, Ident, LogicalRow, LogicalRows, Ref, RowsError, RowsResult};
use crate::logical_store::{clean_layout, LogicalFile, WHO};
use crate::notices::{Delivery, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use crate::osc_files::OscResult;
use crate::osc_rows::IdSource;
use crate::owners::{Doc, FileOwner, LogicalStoreOwner};
use crate::profile_model::note_outside_edit;
use crate::sync::lock;
use crate::wiring::{LogicalDevice, LogicalValues};

#[cfg(test)]
mod tests;

/// What a Logical Device file that can't be read says: its load warning, and why a save that
/// would write over it is refused ([`LogicalDeviceRows::save`] gives false). The one sentence.
pub fn damaged_file_sentence(path: &Path) -> String {
    format!(
        "The Logical Device file is damaged and can't be read: {}. It was left as it is and won't be saved over.",
        path.display()
    )
}

/// The Logical Device shown by the program (one per program).
pub struct LogicalDeviceRows {
    rows: Mutex<LogicalRows>,
    file: Arc<LogicalFile>,
    notice: Arc<Burst>,
    listening: Arc<Mutex<Option<SubscriptionId>>>,
    hub: Arc<dyn NoticeHub>,
}

impl LogicalDeviceRows {
    /// The rows, empty until [`LogicalDeviceRows::load_file`]; `ids` makes new uids
    /// (`uuid.uuid4().hex`), `turns` is the main thread's event loop the notice waits for.
    pub fn new(
        ids: IdSource,
        file: Arc<LogicalFile>,
        hub: Arc<dyn NoticeHub>,
        turns: Arc<dyn Turns>,
    ) -> Arc<Self> {
        let listening: Arc<Mutex<Option<SubscriptionId>>> = Arc::default();
        let send_hub = Arc::clone(&hub);
        let listen_hub = Arc::clone(&hub);
        let held = Arc::clone(&listening);
        let notice = Burst::new(
            Arc::new(move || {
                send_hub.send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
            }),
            // A page that sends logicalDeviceModified by hand after its change
            // has said it, so the pending send is dropped.
            Some(Arc::new(move |burst: &Arc<Burst>| {
                let weak = Arc::downgrade(burst);
                let id = listen_hub.subscribe(
                    Topic::LogicalDeviceModified,
                    Delivery::Auto,
                    Arc::new(move |_| {
                        if let Some(burst) = weak.upgrade() {
                            burst.sent_elsewhere();
                        }
                    }),
                );
                *lock(&held) = Some(id);
                Ok(())
            })),
            turns,
        );
        Arc::new(Self {
            rows: Mutex::new(LogicalRows::new(ids, LogicalValues::default())),
            file,
            notice,
            listening,
            hub,
        })
    }

    /// Reads the rows (no change, no notice).
    pub fn read<R>(&self, f: impl FnOnce(&LogicalRows) -> R) -> R {
        f(&lock(&self.rows))
    }

    /// Runs one edit on the rows, whole; when it changed them (`_changed()`), the edit note
    /// and the burst notice follow once the lock is let go.
    pub fn edit<R>(&self, f: impl FnOnce(&mut LogicalRows) -> R) -> R {
        let (out, changed) = {
            let mut rows = lock(&self.rows);
            let before = rows.changes();
            let out = f(&mut rows);
            (out, rows.changes() != before)
        };
        if changed {
            self.said_changed();
        }
        out
    }

    /// `_RowData.changed()`'s outside part: `note_edit()` and `notify_rows()`.
    fn said_changed(&self) {
        note_outside_edit();
        if let Err(error) = self.notice.notify() {
            log::error!(target: "system", "A notice could not start: {error}");
        }
    }

    /// `notify_rows()`: the rows shown changed (any thread).
    pub fn notify_rows(&self) {
        if let Err(error) = self.notice.notify() {
            log::error!(target: "system", "A notice could not start: {error}");
        }
    }

    // -- lookups --------------------------------------------------------------------------

    pub fn to_dict(&self) -> Value {
        self.read(LogicalRows::to_dict)
    }

    /// `to_dict()["controls"]`: the controls in memory, unsaved ones too (OSC Feedback).
    pub fn controls(&self) -> Vec<Doc> {
        match self.to_dict().get("controls") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|c| c.as_object().cloned())
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn ordered(&self) -> Vec<LogicalRow> {
        self.read(|rows| rows.ordered().into_iter().cloned().collect())
    }

    pub fn group_names(&self) -> Vec<String> {
        self.read(LogicalRows::group_names)
    }

    pub fn by_uid(&self, uid: &str) -> Option<LogicalRow> {
        self.read(|rows| rows.by_uid(uid).cloned())
    }

    pub fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        self.read(|rows| rows.uid_of(kind, id))
    }

    pub fn identifier_of_uid(&self, uid: &str) -> Option<Ident> {
        self.read(|rows| rows.identifier_of_uid(uid))
    }

    /// `resolve_logical_reference(uid, type, id)`.
    pub fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: Option<InputType>,
        id: Option<i64>,
    ) -> (Option<Ident>, Option<String>) {
        self.read(|rows| rows.resolve_reference(uid, kind, id))
    }

    pub fn get(&self, what: Ref<'_>) -> RowsResult<LogicalRow> {
        self.read(|rows| rows.get(what).cloned())
    }

    pub fn exists(&self, what: Ref<'_>) -> bool {
        self.read(|rows| rows.exists(what))
    }

    pub fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalRow> {
        self.read(|rows| rows.inputs_of_type(types).into_iter().cloned().collect())
    }

    pub fn dirty(&self) -> bool {
        self.read(LogicalRows::dirty)
    }

    pub fn load_warnings(&self) -> Vec<String> {
        self.read(|rows| rows.load_warnings.clone())
    }

    pub fn unreadable(&self) -> Vec<(usize, Value)> {
        self.read(|rows| rows.unreadable.clone())
    }

    /// `memento()` as the rows give it.
    pub fn memento_doc(&self) -> Doc {
        self.read(LogicalRows::memento)
    }

    /// `restore(memo)`; it raised when a label was taken by another control
    /// (GremlinError) or the memento named a control it couldn't make.
    pub fn restore_checked(&self, memo: &Doc) -> RowsResult<()> {
        self.edit(|rows| rows.restore(memo))
    }

    // -- made in memory, not saved (an insert's Create; 16 S197, S198; 09 S200; D-Q10 a) --------

    /// A Logical Device input made in memory: the rows change, so `dirty()` is true (the title shows `*`) and the
    /// Logical page hears the rows' notice; the next File › Save Profile writes it (`save_if_dirty`). `uid` "" takes a
    /// fresh one; `number` is kept when free, else the lowest free. The Device Pack makes its inputs here too (and
    /// saves after, as it always has).
    pub fn add_unsaved(&self, kind: InputType, number: i64, uid: &str) -> RowsResult<LogicalRow> {
        let uid = (!uid.is_empty()).then_some(uid);
        self.edit(|rows| rows.create(kind, Some(number), None, "", "", uid))
    }

    /// An insert's Redo: the control again as `row` holds it (`LogicalRow::to_json()`), in memory, with its uid,
    /// number (when free), label, user label, group and hide-system. When another control took its label meanwhile,
    /// it comes back with the next free label (`Some(label)` answers it, so the caller can say so); else `None`.
    /// Ok(None) and nothing changes when a control with its uid is there already.
    pub fn put_back_unsaved(&self, row: &Value) -> RowsResult<Option<String>> {
        let text = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default();
        let Some(kind) = kind_of(text("type")) else {
            return Err(RowsError::Key("there is no such control".to_owned()));
        };
        let uid = text("uid");
        let number = row.get("id").and_then(Value::as_i64);
        let hide = row.get("hide-system").and_then(Value::as_bool) == Some(true);
        self.edit(|rows| {
            if !uid.is_empty() && rows.by_uid(uid).is_some() {
                return Ok(None);
            }
            let wanted = text("label");
            let taken = rows.label_lookup().iter().any(|(label, _)| label == wanted);
            let label = (!wanted.is_empty() && !taken).then_some(wanted);
            let made = rows.create(
                kind,
                number,
                label,
                text("user-label"),
                text("group"),
                (!uid.is_empty()).then_some(uid),
            )?;
            if hide {
                rows.set_hide_system(Ref::Ident(made.ident()), true)?;
            }
            Ok((taken && !wanted.is_empty()).then_some(made.label))
        })
    }

    /// A FlowEditor step's Undo or Redo of an in-place edit (a Logical Device input renamed from its box): the
    /// control with `row`'s uid (`LogicalRow::to_json()`) set to `row` where it is, in memory, its place in the list
    /// and the order kept. Ok(false), nothing changed, when no control has that uid (the caller puts it back).
    pub fn replace_unsaved(&self, row: &Value) -> RowsResult<bool> {
        let row = row_of(row)?;
        self.edit(|rows| rows.replace(&row))
    }

    /// An insert's Undo: the control with this uid taken out, in memory. False, and nothing changes, when it isn't
    /// there.
    pub fn take_out_unsaved(&self, uid: &str) -> bool {
        self.edit(|rows| {
            let Some(ident) = rows.by_uid(uid).map(LogicalRow::ident) else {
                return false;
            };
            rows.delete(Ref::Ident(ident)).is_ok()
        })
    }

    // -- live values ----------------------------------------------------------------------

    /// The Run's Logical Device now: the controls as the rows hold them, the values shared
    /// with these rows (made at each Run start; editing is locked while the profile runs).
    pub fn run_device(&self) -> LogicalDevice {
        self.read(|rows| {
            let (controls, labels, names) = rows.run_parts();
            LogicalDevice::from_parts(controls, labels, names, rows.values().clone())
        })
    }

    pub fn value(&self, what: Ref<'_>) -> RowsResult<InputValue> {
        self.read(|rows| rows.value(what))
    }

    pub fn update(&self, what: Ref<'_>, value: InputValue) -> RowsResult<()> {
        self.read(|rows| rows.update(what, value))
    }

    pub fn nudge(&self, what: Ref<'_>, delta: f64) -> RowsResult<f64> {
        self.read(|rows| rows.nudge(what, delta))
    }

    #[cfg(test)]
    pub fn to_neutral(&self, what: Ref<'_>) -> RowsResult<()> {
        self.read(|rows| rows.to_neutral(what))
    }

    /// `reset_values()`: at Stop (R1, 06 S85).
    pub fn reset_values(&self) {
        self.read(LogicalRows::reset_values);
    }

    // -- the file -------------------------------------------------------------------------

    /// `logical_device_file.load()`: the rows from the file (a missing file is an empty
    /// layout; a control that can't be read is skipped and kept for Save); counts as saved.
    /// The warnings, one per skipped control (also logged); a file that can't be read at all
    /// is one warning, the rows emptied, and the file left as it is.
    pub fn load_file(&self) -> OscResult<Vec<String>> {
        let read = self.file.read_layout_raw()?;
        let warnings = match read {
            Err(_) => {
                self.edit(|rows| {
                    rows.load_dict(&Value::Object(clean_layout(None, false)), false);
                });
                let path = self.file.path()?;
                vec![damaged_file_sentence(&path)]
            }
            Ok(layout) => self.edit(|rows| {
                rows.load_dict(&Value::Object(layout), false);
                rows.load_warnings.clone()
            }),
        };
        for warning in &warnings {
            log::warn!(target: "system", "{warning}");
        }
        Ok(warnings)
    }

    /// `logical_device_file.save(rows, who)`: the layout into the file, keeping its other keys
    /// and the controls the last load couldn't read. False when a damaged file was refused
    /// ([`damaged_file_sentence`] says why);
    /// an edit made while the file was written stays to save.
    pub fn save(&self, who: &str) -> OscResult<bool> {
        let (to_dict, unreadable, revision) =
            self.read(|rows| (rows.to_dict(), rows.unreadable.clone(), rows.changes()));
        if !self.file.save_rows(&to_dict, &unreadable, who)? {
            return Ok(false);
        }
        let mut rows = lock(&self.rows);
        if rows.changes() == revision {
            rows.mark_saved();
        }
        Ok(true)
    }

    /// `logical_device_file.path()`: where the Logical Device's module file is.
    pub fn file_path(&self) -> OscResult<std::path::PathBuf> {
        self.file.path()
    }

    /// `logical_device_file.save_if_dirty(who)`: true when written.
    pub fn save_if_dirty(&self, who: &str) -> OscResult<bool> {
        if !self.dirty() {
            return Ok(false);
        }
        self.save(who)
    }

    /// `store._reload_logical_device(path)`: the Logical Device's module file was replaced
    /// (Restore, Import, Undo, History Restore): the rows are read again, the controls that
    /// couldn't be read said, the Logical page told. A read that fails is logged. True when
    /// it was the Logical Device's file.
    pub fn file_replaced(&self, path: &Path) -> bool {
        let Ok(ours) = self.file.path() else {
            return false;
        };
        let resolve = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if resolve(&ours) != resolve(path) {
            return false;
        }
        match self.load_file() {
            Ok(warnings) => {
                self.file.reloaded(&warnings);
                true
            }
            Err(error) => {
                log::error!(
                    target: "system",
                    "{WHO}: reload after {} failed: {error}",
                    path.display()
                );
                false
            }
        }
    }

    /// Program end: the notice stops listening.
    pub fn close(&self) {
        let listening = lock(&self.listening).take();
        if let Some(id) = listening {
            self.hub.unsubscribe(id);
        }
    }
}

/// The label a contract call names, as a [`Ref`].
fn by_label(label: &str) -> Ref<'_> {
    Ref::Label(label)
}

fn to_core(error: RowsError) -> GremlinError {
    error.into()
}

impl FileOwner for LogicalDeviceRows {
    fn owner_name(&self) -> &'static str {
        "logical_store"
    }

    fn owned_paths(&self) -> Vec<std::path::PathBuf> {
        self.file.owned_paths()
    }

    /// Every save is made when it is asked for (the profile's Save writes the rows).
    fn flush(&self) {}
}

impl LogicalStoreOwner for LogicalDeviceRows {
    fn memento(&self) -> Doc {
        self.memento_doc()
    }

    fn restore(&self, memo: &Doc) {
        // The GremlinError logged itself when it was made.
        let _ = self.restore_checked(memo);
    }

    fn create_many(&self, kind: &str, count: u32, group: &str, user_label: &str) -> Vec<String> {
        let Some(kind) = kind_of(kind) else {
            return Vec::new();
        };
        self.edit(|rows| {
            rows.create_many(kind, i64::from(count), group, user_label)
                .map(|made| made.into_iter().map(|r| r.label).collect())
                .unwrap_or_default()
        })
    }

    fn set_user_label(&self, label: &str, text: &str) -> Result<()> {
        self.edit(|rows| rows.set_user_label(by_label(label), text))
            .map_err(to_core)
    }

    fn delete(&self, label: &str) -> Result<()> {
        self.edit(|rows| rows.delete(by_label(label)))
            .map_err(to_core)
    }

    fn delete_group(&self, name: &str) {
        self.edit(|rows| rows.delete_group(name));
    }

    fn place(&self, label: &str, group: &str, before: Option<&str>) -> Result<()> {
        self.edit(|rows| {
            let before = before.and_then(|b| {
                rows.label_lookup()
                    .iter()
                    .find(|(l, _)| l == b)
                    .map(|(_, ident)| *ident)
            });
            rows.place(by_label(label), group, before)
        })
        .map_err(to_core)
    }

    fn sort_within(&self, key_name: &str) {
        self.edit(|rows| rows.sort_within(key_name));
    }

    fn sort_groups(&self) {
        self.edit(LogicalRows::sort_groups);
    }
}

/// A control as `LogicalRow::to_json()` writes it.
fn row_of(row: &Value) -> RowsResult<LogicalRow> {
    let text = |key: &str| {
        row.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let kind = kind_of(&text("type"))
        .ok_or_else(|| RowsError::Key("there is no such control".to_owned()))?;
    Ok(LogicalRow {
        kind,
        id: row.get("id").and_then(Value::as_i64).unwrap_or_default(),
        label: text("label"),
        uid: text("uid"),
        user_label: text("user-label"),
        group: text("group"),
        hide_system: row.get("hide-system").and_then(Value::as_bool) == Some(true),
    })
}
