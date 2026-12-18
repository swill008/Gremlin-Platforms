// SPDX-License-Identifier: GPL-3.0-only

//! `HealthModel`: the Health window's lines (01 S197, D-01-HEALTH), made by QML
//! (`HealthModel {}` in `DialogHealth.qml`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/health_model.py`; the rules are in [`crate::health_window`]. Every QML-facing
//! name is kept. The model's one timer (open-profile notices wait 300 ms before the index
//! reads the open profile again; a newer start replaces an older one, as `QTimer.start`) is a
//! `SystemClock.call_after` job queued back to the model's thread.
//!
//! The program reaches the model through two entry points (`gremlin_ui.health_*`, any
//! thread): Health's results changed, and a profile/binding/action/mode notice.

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
        #[qproperty(QString, look_in, READ, WRITE = set_look_in_to, NOTIFY = look_in_changed)]
        #[qproperty(QList_QVariant, scopes, READ, CONSTANT)]
        #[qproperty(QList_QVariant, checks, READ, NOTIFY = checks_changed)]
        #[qproperty(i32, problem_count, READ, NOTIFY = results_changed)]
        #[qproperty(i32, profile_count, READ, NOTIFY = results_changed)]
        #[qproperty(QString, status_text, READ, NOTIFY = results_changed)]
        #[qproperty(QList_QVariant, selected_rows, READ, NOTIFY = selection_changed)]
        #[qproperty(i32, selected_count, READ, NOTIFY = selection_changed)]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = undo_changed)]
        type HealthModel = super::HealthModelRust;

        #[qsignal]
        fn look_in_changed(self: Pin<&mut HealthModel>);
        #[qsignal]
        fn checks_changed(self: Pin<&mut HealthModel>);
        #[qsignal]
        fn results_changed(self: Pin<&mut HealthModel>);
        #[qsignal]
        fn selection_changed(self: Pin<&mut HealthModel>);
        #[qsignal]
        fn undo_changed(self: Pin<&mut HealthModel>);

        /// An edit or undo was refused: (title, why) for the window's box.
        #[qsignal]
        fn edit_refused(self: Pin<&mut HealthModel>, title: QString, why: QString);

        #[cxx_override]
        fn row_count(self: &HealthModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &HealthModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &HealthModel) -> QHash_i32_QByteArray;

        fn set_look_in_to(self: Pin<&mut HealthModel>, value: QString);
        fn get_can_undo(self: &HealthModel) -> bool;

        #[qinvokable]
        fn set_check(self: Pin<&mut HealthModel>, name: &QString, on: bool);

        #[qinvokable]
        fn toggle_fold(self: Pin<&mut HealthModel>, row: i32);

        /// One row's roles as a map (to go to it).
        #[qinvokable]
        fn get(self: &HealthModel, row: i32) -> QVariant;

        /// The Why panel: {title, findings: [{check, label, why, fix, fixHtml}]}.
        #[qinvokable]
        fn why(self: &HealthModel, row: i32) -> QVariant;

        /// Click: only this line; Ctrl: add or take it away; Shift: from the last clicked.
        #[qinvokable]
        fn select(self: Pin<&mut HealthModel>, row: i32, ctrl: bool, shift: bool);

        #[qinvokable]
        fn clear_selection(self: Pin<&mut HealthModel>);

        /// The picked lines as text (one per line), also on the clipboard.
        #[qinvokable]
        fn copy_text(self: &HealthModel) -> QString;

        /// Why Open can't go to the row's page ("" when it can).
        #[qinvokable]
        fn open_message(self: &HealthModel, row: i32) -> QString;

        #[qinvokable]
        fn fixes(self: &HealthModel) -> QVariant;

        #[qinvokable]
        fn remove_question(self: &HealthModel) -> QString;

        #[qinvokable]
        fn remove_selected(self: Pin<&mut HealthModel>) -> bool;

        #[qinvokable]
        fn change_target_start(self: &HealthModel) -> QVariant;

        #[qinvokable]
        fn change_target(
            self: Pin<&mut HealthModel>,
            vjoy_id: i32,
            kind: &QString,
            control: i32,
        ) -> bool;

        /// Link… on a "Not linked" line: its program or profile becomes the file at `path` (a
        /// local path, as `FilePicker.localPath` gives it).
        #[qinvokable]
        fn link_file(self: Pin<&mut HealthModel>, row: i32, path: &QString) -> bool;

        /// Takes back the last change, all its lines (Ctrl+Z).
        #[qinvokable]
        fn undo(self: Pin<&mut HealthModel>) -> bool;

        /// Stop following notices and Health (window closed, tests).
        #[qinvokable]
        fn close(self: Pin<&mut HealthModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut HealthModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut HealthModel>);

        #[inherit]
        fn index(self: &HealthModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut HealthModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Threading for HealthModel {}
    impl cxx_qt::Initialize for HealthModel {}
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
use serde_json::{Map, Value};

use crate::health_window::{self as win, Changes, HealthWindow, Sig, REBUILD_MS};
use crate::search_window::Arm;

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `HealthModel`.
pub struct HealthModelRust {
    st: HealthWindow,
    /// Counts the starts of the rebuild timer: a job fires only for the latest start.
    stamp: u64,
    look_in: QString,
    scopes: QList<QVariant>,
    checks: QList<QVariant>,
    problem_count: i32,
    profile_count: i32,
    status_text: QString,
    selected_rows: QList<QVariant>,
    selected_count: i32,
}

impl Default for HealthModelRust {
    fn default() -> Self {
        Self {
            st: HealthWindow::default(),
            stamp: 0,
            look_in: QString::from(win::DEFAULT_LOOK_IN),
            scopes: match HealthWindow::scopes() {
                Value::Array(items) => list_of(&items),
                _ => QList::default(),
            },
            checks: QList::default(),
            problem_count: 0,
            profile_count: 0,
            status_text: QString::default(),
            selected_rows: QList::default(),
            selected_count: 0,
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::HealthModel>>> = Mutex::new(Vec::new());

/// Runs `job` on every live model's thread (a deleted model drops out).
fn each(job: impl Fn(Pin<&mut qobject::HealthModel>) + Clone + Send + 'static) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        let job = job.clone();
        handle.queue(job).is_ok()
    });
}

/// Health's results changed (any thread): every open window shows them again.
pub fn health_changed() {
    each(|model| model.on_health_changed());
}

/// A profile, binding, action or mode notice (any thread): the open profile is read again
/// once 300 ms pass without another.
pub fn notice() {
    each(|model| model.start_rebuild_timer());
}

impl cxx_qt::Initialize for qobject::HealthModel {
    fn initialize(mut self: Pin<&mut Self>) {
        {
            let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
            live.push(self.qt_thread());
        }
        let Some(be) = win::backend() else { return };
        // `__init__`: follow the program, then show the results.
        let changes = self.as_mut().rust_mut().st.start(be.as_ref());
        self.as_mut().apply(changes);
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
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, value) in map {
        out.insert(QString::from(key.as_str()), variant_of(value));
    }
    out
}

fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

fn text_of(text: &str) -> QString {
    QString::from(text)
}

impl qobject::HealthModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.st.row_count() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        self.st
            .data(row, role)
            .map_or_else(QVariant::default, |v| variant_of(&v))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (i, name) in win::roles().iter().enumerate() {
            roles.insert(
                crate::search_window::USER_ROLE + 1 + i as i32,
                QByteArray::from(*name),
            );
        }
        roles
    }

    fn get_can_undo(&self) -> bool {
        win::backend().is_some_and(|be| be.can_undo())
    }

    /// Starts the rebuild timer; a start replaces an earlier one.
    fn start_rebuild_timer(mut self: Pin<&mut Self>) {
        if self.st.closed {
            return;
        }
        let stamp = {
            let mut state = self.as_mut().rust_mut();
            state.stamp += 1;
            state.stamp
        };
        let handle = self.qt_thread();
        SystemClock.call_after(
            "Health open-profile wait",
            Duration::from_millis(REBUILD_MS as u64),
            Box::new(move || {
                // The window may have closed and the model gone: nothing then.
                let _ = handle.queue(move |model| model.rebuild_fired(stamp));
            }),
        );
    }

    fn stop_rebuild_timer(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stamp += 1;
    }

    /// The timer ran out (only the latest start counts): index the open profile again. The
    /// results follow when Health's change notice comes.
    fn rebuild_fired(self: Pin<&mut Self>, stamp: u64) {
        if self.st.closed || self.stamp != stamp {
            return;
        }
        if let Some(be) = win::backend() {
            gremlin_core::trace_response::timed("list.health", || be.rebuild_open());
        }
    }

    /// The model's side of a change: the timer, the list and the signals, in the order the
    /// rules named them.
    fn apply(mut self: Pin<&mut Self>, c: Changes) {
        match c.rebuild_timer {
            Some(Arm::Stop) => self.as_mut().stop_rebuild_timer(),
            Some(Arm::Start) => self.as_mut().start_rebuild_timer(),
            _ => {}
        }
        let mut synced = false;
        for sig in c.signals {
            if sig == Sig::Reset {
                self.as_mut().begin_reset_model();
                self.as_mut().rust_mut().st.commit();
                self.as_mut().sync_fields();
                self.as_mut().end_reset_model();
                synced = true;
                continue;
            }
            if !synced {
                self.as_mut().sync_fields();
                synced = true;
            }
            match sig {
                Sig::LookIn => self.as_mut().look_in_changed(),
                Sig::Checks => self.as_mut().checks_changed(),
                Sig::Results => self.as_mut().results_changed(),
                Sig::Selection => self.as_mut().selection_changed(),
                Sig::Undo => self.as_mut().undo_changed(),
                Sig::SelectedData => {
                    let count = self.st.row_count() as i32;
                    if count > 0 {
                        let first = self.index(0, 0, &QModelIndex::default());
                        let last = self.index(count - 1, 0, &QModelIndex::default());
                        let mut roles = QList::<i32>::default();
                        if let Some(role) = role_id("selected") {
                            roles.append(role);
                        }
                        self.as_mut().data_changed(&first, &last, &roles);
                    }
                }
                Sig::Refused(r) => self
                    .as_mut()
                    .edit_refused(text_of(r.title), text_of(&r.text)),
                Sig::Reset => {}
            }
        }
        if !synced {
            self.sync_fields();
        }
    }

    /// Copies the rules' values to the property fields.
    fn sync_fields(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let w = &state.st;
        let look_in = text_of(&w.look_in);
        let checks = match w.checks() {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        };
        let (problems, profiles) = (w.problem_count() as i32, w.profile_count() as i32);
        let status = text_of(&w.status_text());
        let mut picked = QList::<QVariant>::default();
        for row in w.selected_row_numbers() {
            picked.append(QVariant::from(&(row as i32)));
        }
        let count = w.selected_count() as i32;
        state.look_in = look_in;
        state.checks = checks;
        state.problem_count = problems;
        state.profile_count = profiles;
        state.status_text = status;
        state.selected_rows = picked;
        state.selected_count = count;
    }

    fn set_look_in_to(mut self: Pin<&mut Self>, value: QString) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_look_in(be.as_ref(), &value.to_string());
        self.apply(changes);
    }

    fn set_check(mut self: Pin<&mut Self>, name: &QString, on: bool) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_check(be.as_ref(), &name.to_string(), on);
        self.apply(changes);
    }

    fn toggle_fold(mut self: Pin<&mut Self>, row: i32) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .toggle_fold(be.as_ref(), i64::from(row));
        self.apply(changes);
    }

    fn get(&self, row: i32) -> QVariant {
        QVariant::from(&map_of(&self.st.plain(i64::from(row))))
    }

    fn why(&self, row: i32) -> QVariant {
        match self.st.why(i64::from(row)) {
            Value::Object(map) => QVariant::from(&map_of(&map)),
            _ => QVariant::from(&VariantMap::default()),
        }
    }

    fn select(mut self: Pin<&mut Self>, row: i32, ctrl: bool, shift: bool) {
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .select(i64::from(row), ctrl, shift);
        self.apply(changes);
    }

    fn clear_selection(mut self: Pin<&mut Self>) {
        let changes = self.as_mut().rust_mut().st.clear_selection();
        self.apply(changes);
    }

    fn copy_text(&self) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        text_of(&self.st.copy_text(be.as_ref()))
    }

    fn open_message(&self, row: i32) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        text_of(&self.st.open_message(be.as_ref(), i64::from(row)))
    }

    fn fixes(&self) -> QVariant {
        variant_of(&self.st.fixes())
    }

    fn remove_question(&self) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        text_of(&self.st.remove_question(be.as_ref()))
    }

    fn remove_selected(mut self: Pin<&mut Self>) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes) = self.as_mut().rust_mut().st.remove_selected(be.as_ref());
        self.apply(changes);
        done
    }

    fn change_target_start(&self) -> QVariant {
        variant_of(&self.st.change_target_start())
    }

    fn change_target(mut self: Pin<&mut Self>, vjoy_id: i32, kind: &QString, control: i32) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes) = self.as_mut().rust_mut().st.change_target(
            be.as_ref(),
            i64::from(vjoy_id),
            &kind.to_string(),
            i64::from(control),
        );
        self.apply(changes);
        done
    }

    fn link_file(mut self: Pin<&mut Self>, row: i32, path: &QString) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes) =
            self.as_mut()
                .rust_mut()
                .st
                .link_file(be.as_ref(), i64::from(row), &path.to_string());
        self.apply(changes);
        done
    }

    fn undo(mut self: Pin<&mut Self>) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes) = self.as_mut().rust_mut().st.undo(be.as_ref());
        self.apply(changes);
        done
    }

    /// Health's results changed (queued to this thread).
    fn on_health_changed(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let changes = self.as_mut().rust_mut().st.on_health_changed(be.as_ref());
        self.apply(changes);
    }

    fn close(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let changes = self.as_mut().rust_mut().st.close(be.as_ref());
        self.apply(changes);
    }
}

/// The role id of a role name.
fn role_id(name: &str) -> Option<i32> {
    win::roles()
        .iter()
        .position(|r| *r == name)
        .map(|i| crate::search_window::USER_ROLE + 1 + i as i32)
}
