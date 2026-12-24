// SPDX-License-Identifier: GPL-3.0-only

//! `HistoryModel`: the History window's list (08 S12, S12b), made by QML (`HistoryModel {}` in
//! `DialogHistory.qml`, `import Gremlin.Backend`). The rules are in [`crate::history_window`]. Every QML-facing name is kept. History writes
//! come in bursts: when the writer says an entry was written (`gremlin_ui.history_written`,
//! from any thread) every live model reads again once 300 ms pass without another write.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, new_count, READ, NOTIFY = new_count_changed)]
        #[qproperty(QString, filter_text, READ, NOTIFY = filter_changed)]
        #[qproperty(QList_QVariant, diff_rows, READ, NOTIFY = diff_changed)]
        #[qproperty(QList_QVariant, diff_blocks, READ, NOTIFY = diff_changed)]
        #[qproperty(QString, read_warning, READ, NOTIFY = read_warning_changed)]
        type HistoryModel = super::HistoryModelRust;

        #[qsignal]
        fn filter_changed(self: Pin<&mut HistoryModel>);

        /// The change `detail()` last read: its rows and blocks changed.
        #[qsignal]
        fn diff_changed(self: Pin<&mut HistoryModel>);

        #[qsignal]
        fn new_count_changed(self: Pin<&mut HistoryModel>);

        /// What the last read said of History's files changed (H2's shared sentence, or "").
        #[qsignal]
        fn read_warning_changed(self: Pin<&mut HistoryModel>);

        #[cxx_override]
        fn row_count(self: &HistoryModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &HistoryModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &HistoryModel) -> QHash_i32_QByteArray;

        /// Reads History and shows it all again (on open, after a filter or a clearing).
        #[qinvokable]
        fn reload(self: Pin<&mut HistoryModel>);

        /// Reads History again without changing the rows.
        #[qinvokable]
        fn refresh(self: Pin<&mut HistoryModel>);

        /// The changes waiting (`newCount`) join the top of the list.
        #[qinvokable]
        fn show_new(self: Pin<&mut HistoryModel>);

        #[qinvokable]
        fn toggle_group(self: Pin<&mut HistoryModel>, key: &QString);

        #[qinvokable]
        fn set_filter(self: Pin<&mut HistoryModel>, text: &QString);

        #[qinvokable]
        fn set_search(self: Pin<&mut HistoryModel>, text: &QString);

        #[qinvokable]
        fn detail(self: Pin<&mut HistoryModel>, entry_id: &QString) -> QString;

        #[qinvokable]
        fn restore(self: Pin<&mut HistoryModel>, entry_id: &QString, which: &QString) -> QString;

        #[qinvokable]
        fn restore_outside(
            self: Pin<&mut HistoryModel>,
            entry_id: &QString,
            which: &QString,
        ) -> QString;

        #[qinvokable]
        fn summary(self: &HistoryModel) -> QString;

        #[qinvokable]
        fn clear_all(self: Pin<&mut HistoryModel>) -> QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut HistoryModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut HistoryModel>);

        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut HistoryModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        fn end_insert_rows(self: Pin<&mut HistoryModel>);

        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut HistoryModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        fn end_remove_rows(self: Pin<&mut HistoryModel>);

        #[inherit]
        fn index(self: &HistoryModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut HistoryModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Threading for HistoryModel {}
    impl cxx_qt::Initialize for HistoryModel {}
}

use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};
use gremlin_core::clock::{Clock, SystemClock};
use serde_json::Value;

use crate::history_window::{self as win, Cell, HistoryWindow, Shown, Toggle};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// History writes come in bursts: read once they settle.
const SETTLE: Duration = Duration::from_millis(300);

/// Rust state behind `HistoryModel`.
pub struct HistoryModelRust {
    st: HistoryWindow,
    new_count: i32,
    filter_text: QString,
    diff_rows: QList<QVariant>,
    diff_blocks: QList<QVariant>,
    /// `readWarning`: what the last read said of History's files ([`HistoryWindow::read_warning`]).
    read_warning: QString,
    /// Counts the writes seen: a timer fires only for the latest (`QTimer.start` restarts).
    later: u64,
}

impl Default for HistoryModelRust {
    fn default() -> Self {
        let st = HistoryWindow::new();
        Self {
            filter_text: QString::from(st.filter_text()),
            st,
            new_count: 0,
            diff_rows: QList::default(),
            diff_blocks: QList::default(),
            read_warning: QString::default(),
            later: 0,
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::HistoryModel>>> = Mutex::new(Vec::new());

/// The History writer wrote an entry (any thread): every live model reads again once the
/// writes settle.
pub fn written() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|model| model.later_start()).is_ok());
}

impl cxx_qt::Initialize for qobject::HistoryModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            None => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => QVariant::from(&QString::from(s.as_str())),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => {
            let mut out = VariantMap::default();
            for (key, value) in map {
                out.insert(QString::from(key.as_str()), variant_of(value));
            }
            QVariant::from(&out)
        }
    }
}

fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

/// A JSON array as a QML list (empty when it is not one).
fn list_of_json(text: &str) -> QList<QVariant> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(items)) => list_of(&items),
        _ => QList::default(),
    }
}

fn row_of(row: i32) -> Option<usize> {
    usize::try_from(row).ok()
}

impl qobject::HistoryModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.st.row_count() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(be)) = (row_of(index.row()), win::backend()) else {
            return QVariant::default();
        };
        match self.st.data(be.as_ref(), row, role) {
            Some(Cell::Text(t)) => QVariant::from(&QString::from(t.as_str())),
            Some(Cell::Bool(b)) => QVariant::from(&b),
            Some(Cell::Int(n)) => QVariant::from(&(n as i32)),
            None => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (i, name) in win::ROLES.iter().enumerate() {
            roles.insert(win::USER_ROLE + 1 + i as i32, QByteArray::from(*name));
        }
        roles
    }

    /// Copies the new-count to its property and tells QML when it moved.
    fn sync_new(mut self: Pin<&mut Self>, moved: bool) {
        if moved {
            let n = self.st.new_count();
            self.as_mut().rust_mut().new_count = n;
            self.new_count_changed();
        }
    }

    /// Copies what the last read said of History's files to its property and tells QML when it
    /// changed.
    fn sync_read_warning(mut self: Pin<&mut Self>) {
        let said = QString::from(self.st.read_warning());
        if said != self.read_warning {
            self.as_mut().rust_mut().read_warning = said;
            self.read_warning_changed();
        }
    }

    /// Resets the model to a list already worked out.
    fn reset_to(mut self: Pin<&mut Self>, pending: win::Pending) {
        self.as_mut().begin_reset_model();
        // `commit` also zeroes the new count, announced after the reset like the earlier model.
        let moved = self.as_mut().rust_mut().st.commit(pending);
        self.as_mut().end_reset_model();
        self.sync_new(moved);
    }

    fn reload(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let pending = gremlin_core::trace_response::timed("list.history", || {
            self.as_mut().rust_mut().st.reload(be.as_ref())
        });
        self.as_mut().reset_to(pending);
        self.sync_read_warning();
    }

    fn refresh(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let (changed, moved) = gremlin_core::trace_response::timed("list.history", || {
            self.as_mut().rust_mut().st.refresh(be.as_ref())
        });
        let role = win::role_id("tag").unwrap_or_default();
        for row in changed {
            let index = self.index(row as i32, 0, &QModelIndex::default());
            let mut roles = QList::<i32>::default();
            roles.append(role);
            self.as_mut().data_changed(&index, &index, &roles);
        }
        self.as_mut().sync_new(moved);
        self.sync_read_warning();
    }

    fn show_new(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let shown = self.st.show_new(be.as_ref());
        let moved = match shown {
            Shown::Nothing => self.as_mut().rust_mut().st.set_new(0),
            Shown::Insert { added, view } => {
                self.as_mut()
                    .begin_insert_rows(&QModelIndex::default(), 0, added as i32 - 1);
                let moved = self.as_mut().rust_mut().st.commit_shown(view);
                self.as_mut().end_insert_rows();
                moved
            }
            Shown::Reset { view } => {
                self.as_mut().begin_reset_model();
                let moved = self.as_mut().rust_mut().st.commit_shown(view);
                self.as_mut().end_reset_model();
                moved
            }
        };
        self.sync_new(moved);
    }

    fn toggle_group(mut self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        let Some(toggle) = self.st.toggle(&key) else {
            return;
        };
        let head = match &toggle {
            Toggle::Open { head, members } => {
                let first = *head as i32 + 1;
                self.as_mut().begin_insert_rows(
                    &QModelIndex::default(),
                    first,
                    first + members.len() as i32 - 1,
                );
                *head
            }
            Toggle::Close { head, count } => {
                let first = *head as i32 + 1;
                self.as_mut().begin_remove_rows(
                    &QModelIndex::default(),
                    first,
                    first + *count as i32 - 1,
                );
                *head
            }
        };
        let closing = matches!(toggle, Toggle::Close { .. });
        self.as_mut().rust_mut().st.commit_toggle(&key, toggle);
        if closing {
            self.as_mut().end_remove_rows();
        } else {
            self.as_mut().end_insert_rows();
        }
        let index = self.index(head as i32, 0, &QModelIndex::default());
        let mut roles = QList::<i32>::default();
        roles.append(win::role_id("groupOpen").unwrap_or_default());
        self.as_mut().data_changed(&index, &index, &roles);
    }

    fn set_filter(mut self: Pin<&mut Self>, text: &QString) {
        let Some(be) = win::backend() else { return };
        self.as_mut()
            .rust_mut()
            .st
            .set_filter(be.as_ref(), &text.to_string());
        self.as_mut().reapply();
        let shown = QString::from(self.st.filter_text());
        self.as_mut().rust_mut().filter_text = shown;
        self.filter_changed();
    }

    fn set_search(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().st.set_search(&text.to_string());
        self.reapply();
    }

    /// `apply`: the list again from what was read last.
    fn reapply(self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let pending = self.st.prepare(be.as_ref());
        self.reset_to(pending);
    }

    fn detail(mut self: Pin<&mut Self>, entry_id: &QString) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        let json = self
            .as_mut()
            .rust_mut()
            .st
            .detail(be.as_ref(), &entry_id.to_string());
        let (rows, blocks) = (
            list_of_json(self.st.diff_rows()),
            list_of_json(self.st.diff_blocks()),
        );
        {
            let mut state = self.as_mut().rust_mut();
            state.diff_rows = rows;
            state.diff_blocks = blocks;
        }
        self.as_mut().diff_changed();
        QString::from(json.as_str())
    }

    fn restore(self: Pin<&mut Self>, entry_id: &QString, which: &QString) -> QString {
        self.restoring(entry_id, which, false)
    }

    fn restore_outside(self: Pin<&mut Self>, entry_id: &QString, which: &QString) -> QString {
        self.restoring(entry_id, which, true)
    }

    /// Restore: the entry's tag changes in place; no row is added.
    fn restoring(
        mut self: Pin<&mut Self>,
        entry_id: &QString,
        which: &QString,
        outside: bool,
    ) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        let (json, ok) = be.restore(&entry_id.to_string(), &which.to_string(), outside);
        if ok {
            self.as_mut().refresh();
        }
        QString::from(json.as_str())
    }

    fn summary(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| QString::from(be.summary().as_str()))
    }

    fn clear_all(mut self: Pin<&mut Self>) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        let json = be.clear_all();
        self.as_mut().reload();
        QString::from(json.as_str())
    }

    /// A write was seen: read once 300 ms pass without another.
    fn later_start(mut self: Pin<&mut Self>) {
        let stamp = {
            let mut state = self.as_mut().rust_mut();
            state.later += 1;
            state.later
        };
        let handle = self.qt_thread();
        SystemClock.call_after(
            "History settle",
            SETTLE,
            Box::new(move || {
                // The window may have closed and the model gone: nothing then.
                let _ = handle.queue(move |model| {
                    if model.later == stamp {
                        model.refresh();
                    }
                });
            }),
        );
    }
}
