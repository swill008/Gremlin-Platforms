// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader's Trace tab and the tracing switch (D-01-TRACE): `TraceView` (`TraceView {}` in
//! `DialogLiveLog.qml`), its two list models `TraceTree` and `TraceLines` (made with the
//! view as their Qt parent, the `tree` and `lines` properties) and `TraceSwitch` (`Main.qml`).
//! `import Gremlin.Backend`. The rules are [`crate::trace_window`]; the trace owner and the
//! devices stay behind [`TraceEnv`].
//!
//! Each step's [`Event`]s are delivered in order: the list changes become the
//! models' begin/end and `dataChanged` calls (each list model keeps the rows Qt was last
//! told, so a view reading it between two calls sees what the rules' list showed), then `changed`
//! and `linesAdded`. `trace.on_change` reaches `TraceSwitch.changed` and
//! `TraceView._switched` through `GremlinUiNotifier` ([`crate::debug_mode_model`]): at once
//! on the Qt thread, queued from another thread.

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

        include!("gremlin_ui_live_log.h");
        #[cxx_name = "gremlin_ui_trace_tree"]
        fn trace_tree(view: &TraceView) -> *mut TraceTree;
        #[cxx_name = "gremlin_ui_trace_lines"]
        fn trace_lines(view: &TraceView) -> *mut TraceLines;
        #[cxx_name = "gremlin_ui_trace_tree_mut"]
        fn trace_tree_mut(view: Pin<&mut TraceView>) -> Pin<&mut TraceTree>;
        #[cxx_name = "gremlin_ui_trace_lines_mut"]
        fn trace_lines_mut(view: Pin<&mut TraceView>) -> Pin<&mut TraceLines>;
        #[cxx_name = "gremlin_ui_make_trace_children"]
        fn make_trace_children(view: Pin<&mut TraceView>);
        #[cxx_name = "gremlin_ui_follow_trace_view"]
        fn follow_trace_view(view: Pin<&mut TraceView>);
        #[cxx_name = "gremlin_ui_follow_trace_switch"]
        fn follow_trace_switch(model: Pin<&mut TraceSwitch>);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qml_uncreatable]
        type TraceTree = super::TraceTreeRust;

        #[cxx_override]
        fn row_count(self: &TraceTree, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &TraceTree, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &TraceTree) -> QHash_i32_QByteArray;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qml_uncreatable]
        type TraceLines = super::TraceLinesRust;

        #[cxx_override]
        fn row_count(self: &TraceLines, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &TraceLines, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &TraceLines) -> QHash_i32_QByteArray;

        #[qobject]
        #[qml_element]
        #[qproperty(bool, on, READ = get_on, WRITE = set_on, NOTIFY = changed)]
        type TraceSwitch = super::TraceSwitchRust;

        fn get_on(self: &TraceSwitch) -> bool;
        fn set_on(self: Pin<&mut TraceSwitch>, value: bool);

        #[qsignal]
        fn changed(self: Pin<&mut TraceSwitch>);

        #[qinvokable]
        fn toggle(self: Pin<&mut TraceSwitch>);

        #[qobject]
        #[qml_element]
        #[qproperty(bool, tracing, READ = get_tracing, WRITE = set_tracing, NOTIFY = changed)]
        #[qproperty(bool, keep_on, READ = get_keep_on, WRITE = set_keep_on, NOTIFY = changed)]
        #[qproperty(*mut TraceTree, tree, READ = get_tree, CONSTANT)]
        #[qproperty(*mut TraceLines, lines, READ = get_lines, CONSTANT)]
        #[qproperty(QString, since_text, READ = get_since_text, NOTIFY = changed)]
        #[qproperty(QString, notice, READ = get_notice, NOTIFY = changed)]
        #[qproperty(bool, hidhide, READ = get_hidhide, NOTIFY = changed)]
        #[qproperty(QString, selected_text, READ = get_selected_text, NOTIFY = changed)]
        #[qproperty(i32, line_count, READ = get_line_count, NOTIFY = changed)]
        #[qproperty(i32, shown_count, READ = get_shown_count, NOTIFY = changed)]
        #[qproperty(QString, file_text, READ = get_file_text, NOTIFY = changed)]
        #[qproperty(QString, file_detail, READ = get_file_detail, NOTIFY = changed)]
        #[qproperty(bool, qt_rules_outside, READ = get_qt_rules_outside, NOTIFY = changed)]
        #[qproperty(bool, can_clear, READ = get_can_clear, NOTIFY = changed)]
        #[qproperty(QString, clear_error, READ = get_clear_error, NOTIFY = changed)]
        #[qproperty(QList_QVariant, axis_rate_choices, READ = get_axis_rate_choices, CONSTANT)]
        #[qproperty(QString, axis_rate_text, READ = get_axis_rate_text, NOTIFY = changed)]
        #[qproperty(QString, axis_rate_error, READ = get_axis_rate_error, NOTIFY = changed)]
        #[qproperty(QList_QVariant, point_names, READ = get_point_names, CONSTANT)]
        #[qproperty(QList_QVariant, points, READ = get_points, NOTIFY = changed)]
        #[qproperty(QString, points_text, READ = get_points_text, NOTIFY = changed)]
        #[qproperty(QString, hidden_points_text, READ = get_hidden_points_text, NOTIFY = changed)]
        #[qproperty(QString, find, READ = get_find, WRITE = set_find, NOTIFY = changed)]
        #[qproperty(bool, warnings_only, READ = get_warnings_only, WRITE = set_warnings_only, NOTIFY = changed)]
        type TraceView = super::TraceViewRust;

        fn get_tracing(self: &TraceView) -> bool;
        fn set_tracing(self: Pin<&mut TraceView>, value: bool);
        fn get_keep_on(self: &TraceView) -> bool;
        fn set_keep_on(self: Pin<&mut TraceView>, value: bool);
        fn get_tree(self: &TraceView) -> *mut TraceTree;
        fn get_lines(self: &TraceView) -> *mut TraceLines;
        fn get_since_text(self: &TraceView) -> QString;
        fn get_notice(self: &TraceView) -> QString;
        fn get_hidhide(self: &TraceView) -> bool;
        fn get_selected_text(self: &TraceView) -> QString;
        fn get_line_count(self: &TraceView) -> i32;
        fn get_shown_count(self: &TraceView) -> i32;
        fn get_file_text(self: &TraceView) -> QString;
        fn get_file_detail(self: &TraceView) -> QString;
        fn get_qt_rules_outside(self: &TraceView) -> bool;
        fn get_can_clear(self: &TraceView) -> bool;
        fn get_clear_error(self: &TraceView) -> QString;
        fn get_axis_rate_choices(self: &TraceView) -> QList_QVariant;
        fn get_axis_rate_text(self: &TraceView) -> QString;
        fn get_axis_rate_error(self: &TraceView) -> QString;
        fn get_point_names(self: &TraceView) -> QList_QVariant;
        fn get_points(self: &TraceView) -> QList_QVariant;
        fn get_points_text(self: &TraceView) -> QString;
        fn get_hidden_points_text(self: &TraceView) -> QString;
        fn get_find(self: &TraceView) -> QString;
        fn set_find(self: Pin<&mut TraceView>, value: QString);
        fn get_warnings_only(self: &TraceView) -> bool;
        fn set_warnings_only(self: Pin<&mut TraceView>, value: bool);

        #[qsignal]
        fn changed(self: Pin<&mut TraceView>);

        #[qsignal]
        fn lines_added(self: Pin<&mut TraceView>);

        /// The trace owner told that tracing or a setting changed.
        #[qinvokable]
        #[cxx_name = "_switched"]
        fn switched(self: Pin<&mut TraceView>);

        #[qinvokable]
        fn refresh(self: Pin<&mut TraceView>);
        /// Devices plugged or the profile changed: the list again.
        #[qinvokable]
        fn reload_tree(self: Pin<&mut TraceView>);
        #[qinvokable]
        fn toggle_open(self: Pin<&mut TraceView>, device: &QString);
        /// Every row a click or an action can name: `[{key, name}]` (13 S124).
        #[qinvokable]
        fn tree_rows(self: &TraceView) -> QList_QVariant;
        /// Selects or clears the row with that key (a click and `liveLog.trace.tick`).
        #[qinvokable]
        fn tick_row(self: Pin<&mut TraceView>, key: &QString, on: bool);
        /// Opens or closes the device row with that key.
        #[qinvokable]
        fn toggle_row(self: Pin<&mut TraceView>, key: &QString);
        /// Opens or closes the State block the shown line stands for.
        #[qinvokable]
        fn toggle_fold(self: Pin<&mut TraceView>, line: i32);
        #[qinvokable]
        fn set_device(self: Pin<&mut TraceView>, device: &QString, on: bool);
        #[qinvokable]
        fn set_tick(
            self: Pin<&mut TraceView>,
            device: &QString,
            kind: &QString,
            index: i32,
            on: bool,
        );
        #[qinvokable]
        fn set_out_of_step(self: Pin<&mut TraceView>, device: &QString, on: bool);
        #[qinvokable]
        fn set_hidhide(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_screen_saver(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_window(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_timing(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_osc(self: Pin<&mut TraceView>, area: &QString, on: bool);
        #[qinvokable]
        fn set_osc_all(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_response(self: Pin<&mut TraceView>, part: &QString, on: bool);
        #[qinvokable]
        fn set_response_all(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_memory(self: Pin<&mut TraceView>, part: &QString, on: bool);
        #[qinvokable]
        fn set_memory_all(self: Pin<&mut TraceView>, on: bool);
        #[qinvokable]
        fn set_qt_category(self: Pin<&mut TraceView>, category: &QString, on: bool);
        #[qinvokable]
        fn set_qt_categories_all(self: Pin<&mut TraceView>, on: bool);
        /// One of the seven rows of 01 S225 (API to Files), by its key.
        #[qinvokable]
        fn set_row(self: Pin<&mut TraceView>, row: &QString, on: bool);
        #[qinvokable]
        fn set_point(self: Pin<&mut TraceView>, name: &QString, on: bool);
        /// The shown row of the latest warning (-1 when none is shown).
        #[qinvokable]
        fn notice_line(self: &TraceView) -> i32;
        #[qinvokable]
        fn dismiss_notice(self: Pin<&mut TraceView>);
        /// The view only; trace.log keeps every line.
        #[qinvokable]
        fn clear_view(self: Pin<&mut TraceView>);
        /// Clear Log: empties trace.log in place (trace.log.1 stays) and clears the view.
        #[qinvokable]
        fn clear_file(self: Pin<&mut TraceView>);
        #[qinvokable]
        fn dismiss_clear_error(self: Pin<&mut TraceView>);
        #[qinvokable]
        fn set_axis_rate(self: Pin<&mut TraceView>, text: &QString);
        #[qinvokable]
        fn copy_shown(self: &TraceView);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut TraceTree>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut TraceTree>);
        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut TraceTree>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_insert_rows(self: Pin<&mut TraceTree>);
        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut TraceTree>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_remove_rows(self: Pin<&mut TraceTree>);
        #[inherit]
        fn index(self: &TraceTree, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut TraceTree>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );

        #[inherit]
        fn begin_reset_model(self: Pin<&mut TraceLines>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut TraceLines>);
        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut TraceLines>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_insert_rows(self: Pin<&mut TraceLines>);
        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut TraceLines>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_remove_rows(self: Pin<&mut TraceLines>);
        #[inherit]
        fn index(self: &TraceLines, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut TraceLines>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Initialize for TraceView {}
    impl cxx_qt::Initialize for TraceSwitch {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};

use crate::trace_window::{self as rules, Event, ModelOp, Shown, TraceEnv, TreeRow};

const USER_ROLE: i32 = 0x0100;
const TREE_ROLES: [&str; 14] = [
    "rowKind",
    "rowText",
    "target",
    "check",
    "countText",
    "expanded",
    "device",
    "controlKind",
    "controlIndex",
    "rowKey",
    "rowName",
    "tip",
    "unplugged",
    "expandable",
];
const LINE_ROLES: [&str; 6] = ["time", "control", "point", "detail", "warning", "fold"];

static BACKEND: Mutex<Option<Arc<dyn TraceEnv>>> = Mutex::new(None);

/// Installs the trace owner's program side; replaces an earlier one.
pub fn set_backend(backend: Arc<dyn TraceEnv>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<dyn TraceEnv>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn text(s: &str) -> QVariant {
    QVariant::from(&QString::from(s))
}

fn string_list(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(text(item));
    }
    list
}

fn roles_of(names: &[&str]) -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (i, name) in names.iter().enumerate() {
        roles.insert(USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    roles
}

/// The row a valid index points at.
fn row_of(index: &QModelIndex, count: usize) -> Option<usize> {
    let row = usize::try_from(index.row()).ok()?;
    (index.is_valid() && row < count).then_some(row)
}

/// Applies a list change to the rows Qt was told (`shown`), taking new rows from `rows`
/// (the rules' rows after the step), the way the rules' own list changed.
fn apply_rows<T: Clone>(shown: &mut Vec<T>, op: &ModelOp, rows: &[T]) {
    match *op {
        ModelOp::Remove { first, last } => {
            shown.drain(first..=last.min(shown.len().saturating_sub(1)));
        }
        ModelOp::Insert { first, last } => {
            let added = rows.get(first..=last).unwrap_or_default();
            let at = first.min(shown.len());
            shown.splice(at..at, added.iter().cloned());
        }
        ModelOp::DataChanged { .. } | ModelOp::Reset => *shown = rows.to_vec(),
    }
}

// --- TraceTree ---------------------------------------------------------------------

/// Rust state behind `TraceTree`: the rows Qt was told.
#[derive(Default)]
pub struct TraceTreeRust {
    rows: Vec<TreeRow>,
}

impl qobject::TraceTree {
    fn row_count(&self, parent: &QModelIndex) -> i32 {
        if parent.is_valid() {
            0
        } else {
            self.rows.len() as i32
        }
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index, self.rows.len()).map(|r| &self.rows[r]) else {
            return QVariant::default();
        };
        match role - USER_ROLE - 1 {
            0 => text(&row.kind),
            1 => text(&row.text),
            2 => text(&row.target),
            3 => QVariant::from(&row.check),
            4 => text(&row.count),
            5 => QVariant::from(&row.expanded),
            6 => text(&row.device),
            7 => text(&row.control),
            8 => QVariant::from(&row.index),
            9 => text(&row.key),
            10 => text(&row.name),
            11 => text(&row.tip),
            12 => QVariant::from(&row.unplugged),
            13 => QVariant::from(&row.expandable),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&TREE_ROLES)
    }

    fn apply(mut self: Pin<&mut Self>, op: &ModelOp, rows: &[TreeRow]) {
        let root = QModelIndex::default();
        match *op {
            ModelOp::Remove { first, last } => {
                self.as_mut()
                    .begin_remove_rows(&root, first as i32, last as i32);
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                self.end_remove_rows();
            }
            ModelOp::Insert { first, last } => {
                self.as_mut()
                    .begin_insert_rows(&root, first as i32, last as i32);
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                self.end_insert_rows();
            }
            ModelOp::Reset => {
                self.as_mut().begin_reset_model();
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                self.end_reset_model();
            }
            ModelOp::DataChanged { first, last } => {
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                let top = self.index(first as i32, 0, &root);
                let bottom = self.index(last as i32, 0, &root);
                self.data_changed(&top, &bottom, &QList::default());
            }
        }
    }
}

// --- TraceLines --------------------------------------------------------------------

/// Rust state behind `TraceLines`: the lines Qt was told.
#[derive(Default)]
pub struct TraceLinesRust {
    rows: Vec<Shown>,
}

impl qobject::TraceLines {
    fn row_count(&self, parent: &QModelIndex) -> i32 {
        if parent.is_valid() {
            0
        } else {
            self.rows.len() as i32
        }
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index, self.rows.len()).map(|r| &self.rows[r]) else {
            return QVariant::default();
        };
        match role - USER_ROLE - 1 {
            0 => text(&row.0),
            1 => text(&row.1),
            2 => text(&row.2),
            3 => text(&row.3),
            4 => QVariant::from(&row.4),
            5 => QVariant::from(&row.5),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&LINE_ROLES)
    }

    fn apply(mut self: Pin<&mut Self>, op: &ModelOp, rows: &[Shown]) {
        let root = QModelIndex::default();
        match *op {
            ModelOp::Remove { first, last } => {
                self.as_mut()
                    .begin_remove_rows(&root, first as i32, last as i32);
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                self.end_remove_rows();
            }
            ModelOp::Insert { first, last } => {
                self.as_mut()
                    .begin_insert_rows(&root, first as i32, last as i32);
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                self.end_insert_rows();
            }
            ModelOp::Reset => {
                self.as_mut().begin_reset_model();
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                self.end_reset_model();
            }
            ModelOp::DataChanged { first, last } => {
                apply_rows(&mut self.as_mut().rust_mut().rows, op, rows);
                let top = self.index(first as i32, 0, &root);
                let bottom = self.index(last as i32, 0, &root);
                self.data_changed(&top, &bottom, &QList::default());
            }
        }
    }
}

// --- TraceSwitch -------------------------------------------------------------------

/// Rust state behind `TraceSwitch` (none: `on` is the trace owner's).
#[derive(Default)]
pub struct TraceSwitchRust {}

impl cxx_qt::Initialize for qobject::TraceSwitch {
    fn initialize(self: Pin<&mut Self>) {
        qobject::follow_trace_switch(self);
    }
}

impl qobject::TraceSwitch {
    fn get_on(&self) -> bool {
        backend().is_some_and(|env| rules::TraceSwitch::new(env).on())
    }

    fn set_on(self: Pin<&mut Self>, on: bool) {
        if let Some(env) = backend() {
            rules::TraceSwitch::new(env).set_on(on);
        }
    }

    fn toggle(self: Pin<&mut Self>) {
        if let Some(env) = backend() {
            rules::TraceSwitch::new(env).toggle();
        }
    }
}

// --- TraceView ---------------------------------------------------------------------

/// Rust state behind `TraceView`: the tab's rules (none without a backend).
#[derive(Default)]
pub struct TraceViewRust {
    st: Option<rules::TraceView>,
}

impl cxx_qt::Initialize for qobject::TraceView {
    fn initialize(mut self: Pin<&mut Self>) {
        qobject::make_trace_children(self.as_mut());
        if let Some(env) = backend() {
            self.as_mut().rust_mut().st = Some(rules::TraceView::new(env));
        }
        qobject::follow_trace_view(self.as_mut());
        self.deliver();
    }
}

impl qobject::TraceView {
    fn st(&self) -> Option<&rules::TraceView> {
        self.st.as_ref()
    }

    fn qtext(&self, f: impl FnOnce(&rules::TraceView) -> String) -> QString {
        QString::from(self.st().map(f).unwrap_or_default().as_str())
    }

    /// Runs a rules step, then delivers what it did.
    fn step(mut self: Pin<&mut Self>, f: impl FnOnce(&mut rules::TraceView)) {
        {
            let mut rust = self.as_mut().rust_mut();
            let Some(st) = rust.st.as_mut() else {
                return;
            };
            f(st);
        }
        self.deliver();
    }

    /// Emits the step's events in the rules' order. The events and the rows they refer to are
    /// taken first, so a QML handler that calls back in starts a step of its own.
    fn deliver(mut self: Pin<&mut Self>) {
        let (events, tree_rows, line_rows) = {
            let mut rust = self.as_mut().rust_mut();
            let Some(st) = rust.st.as_mut() else {
                return;
            };
            let events = st.take_events();
            let tree = events
                .iter()
                .any(|e| matches!(e, Event::Tree(_)))
                .then(|| st.tree().rows().to_vec());
            let lines = events
                .iter()
                .any(|e| matches!(e, Event::Lines(_)))
                .then(|| st.lines().rows.clone());
            (events, tree.unwrap_or_default(), lines.unwrap_or_default())
        };
        for event in events {
            match event {
                Event::Changed => self.as_mut().changed(),
                Event::LinesAdded => self.as_mut().lines_added(),
                Event::Tree(op) => qobject::trace_tree_mut(self.as_mut()).apply(&op, &tree_rows),
                Event::Lines(op) => qobject::trace_lines_mut(self.as_mut()).apply(&op, &line_rows),
            }
        }
    }

    // --- the properties --------------------------------------------------------

    fn get_tracing(&self) -> bool {
        self.st().is_some_and(|st| st.tracing())
    }
    fn set_tracing(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_tracing(on));
    }
    fn get_keep_on(&self) -> bool {
        self.st().is_some_and(|st| st.keep_on())
    }
    fn set_keep_on(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_keep_on(on));
    }
    fn get_tree(&self) -> *mut qobject::TraceTree {
        qobject::trace_tree(self)
    }
    fn get_lines(&self) -> *mut qobject::TraceLines {
        qobject::trace_lines(self)
    }
    fn get_since_text(&self) -> QString {
        self.qtext(|st| st.since_text().to_string())
    }
    fn get_notice(&self) -> QString {
        self.qtext(|st| st.notice().to_string())
    }
    fn get_hidhide(&self) -> bool {
        self.st().is_some_and(|st| st.hidhide())
    }
    fn get_selected_text(&self) -> QString {
        self.qtext(|st| st.selected_text())
    }
    fn get_line_count(&self) -> i32 {
        self.st().map_or(0, |st| st.line_count())
    }
    fn get_shown_count(&self) -> i32 {
        self.st().map_or(0, |st| st.shown_count())
    }
    fn get_file_text(&self) -> QString {
        self.qtext(|st| st.file_text().to_string())
    }
    fn get_file_detail(&self) -> QString {
        self.qtext(|st| st.file_detail().to_string())
    }
    fn get_qt_rules_outside(&self) -> bool {
        self.st().is_some_and(|st| st.qt_rules_outside())
    }
    fn get_can_clear(&self) -> bool {
        self.st().is_some_and(|st| st.can_clear())
    }
    fn get_clear_error(&self) -> QString {
        self.qtext(|st| st.clear_error().to_string())
    }
    fn get_axis_rate_choices(&self) -> QList<QVariant> {
        string_list(
            &self
                .st()
                .map(|st| st.axis_rate_choices())
                .unwrap_or_default(),
        )
    }
    fn get_axis_rate_text(&self) -> QString {
        self.qtext(|st| st.axis_rate_text())
    }
    fn get_axis_rate_error(&self) -> QString {
        self.qtext(|st| st.axis_rate_error().to_string())
    }
    fn get_point_names(&self) -> QList<QVariant> {
        string_list(&self.st().map(|st| st.point_names()).unwrap_or_default())
    }
    fn get_points(&self) -> QList<QVariant> {
        string_list(&self.st().map(|st| st.points()).unwrap_or_default())
    }
    fn get_points_text(&self) -> QString {
        self.qtext(|st| st.points_text())
    }
    fn get_hidden_points_text(&self) -> QString {
        self.qtext(|st| st.hidden_points_text())
    }
    fn get_find(&self) -> QString {
        self.qtext(|st| st.find().to_string())
    }
    fn set_find(self: Pin<&mut Self>, value: QString) {
        let value = value.to_string();
        self.step(|st| st.set_find(&value));
    }
    fn get_warnings_only(&self) -> bool {
        self.st().is_some_and(|st| st.warnings_only())
    }
    fn set_warnings_only(self: Pin<&mut Self>, value: bool) {
        self.step(|st| st.set_warnings_only(value));
    }

    // --- the slots -------------------------------------------------------------

    fn switched(self: Pin<&mut Self>) {
        self.step(|st| st.switched());
    }
    fn refresh(self: Pin<&mut Self>) {
        self.step(|st| st.refresh());
    }
    fn reload_tree(self: Pin<&mut Self>) {
        self.step(|st| st.reload_tree());
    }
    fn toggle_open(self: Pin<&mut Self>, device: &QString) {
        let device = device.to_string();
        self.step(|st| st.toggle_open(&device));
    }
    fn tree_rows(&self) -> QList<QVariant> {
        let mut list = QList::<QVariant>::default();
        for (key, name) in self.st().map(|st| st.tree_rows()).unwrap_or_default() {
            let mut row = QMap::<QMapPair_QString_QVariant>::default();
            row.insert(QString::from("key"), text(&key));
            row.insert(QString::from("name"), text(&name));
            list.append(QVariant::from(&row));
        }
        list
    }
    fn tick_row(self: Pin<&mut Self>, key: &QString, on: bool) {
        let key = key.to_string();
        self.step(|st| st.tick_row(&key, on));
    }
    fn toggle_row(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step(|st| st.toggle_row(&key));
    }
    fn toggle_fold(self: Pin<&mut Self>, line: i32) {
        self.step(|st| st.toggle_fold(line));
    }
    fn set_device(self: Pin<&mut Self>, device: &QString, on: bool) {
        let device = device.to_string();
        self.step(|st| st.set_device(&device, on));
    }
    fn set_tick(self: Pin<&mut Self>, device: &QString, kind: &QString, index: i32, on: bool) {
        let (device, kind) = (device.to_string(), kind.to_string());
        self.step(|st| st.set_tick(&device, &kind, index, on));
    }
    fn set_out_of_step(self: Pin<&mut Self>, device: &QString, on: bool) {
        let device = device.to_string();
        self.step(|st| st.set_out_of_step(&device, on));
    }
    fn set_hidhide(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_hidhide(on));
    }
    fn set_screen_saver(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_screen_saver(on));
    }
    fn set_window(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_window(on));
    }
    fn set_timing(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_timing(on));
    }
    fn set_osc(self: Pin<&mut Self>, area: &QString, on: bool) {
        let area = area.to_string();
        self.step(|st| st.set_osc(&area, on));
    }
    fn set_osc_all(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_osc_all(on));
    }
    fn set_response(self: Pin<&mut Self>, part: &QString, on: bool) {
        let part = part.to_string();
        self.step(|st| st.set_response(&part, on));
    }
    fn set_response_all(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_response_all(on));
    }
    fn set_memory(self: Pin<&mut Self>, part: &QString, on: bool) {
        let part = part.to_string();
        self.step(|st| st.set_memory(&part, on));
    }
    fn set_memory_all(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_memory_all(on));
    }
    fn set_qt_category(self: Pin<&mut Self>, category: &QString, on: bool) {
        let category = category.to_string();
        self.step(|st| st.set_qt_category(&category, on));
    }
    fn set_qt_categories_all(self: Pin<&mut Self>, on: bool) {
        self.step(|st| st.set_qt_categories_all(on));
    }
    fn set_row(self: Pin<&mut Self>, row: &QString, on: bool) {
        let row = row.to_string();
        self.step(|st| st.set_row(&row, on));
    }
    fn set_point(self: Pin<&mut Self>, name: &QString, on: bool) {
        let name = name.to_string();
        self.step(|st| st.set_point(&name, on));
    }
    fn notice_line(&self) -> i32 {
        self.st().map_or(-1, |st| st.notice_line())
    }
    fn dismiss_notice(self: Pin<&mut Self>) {
        self.step(|st| st.dismiss_notice());
    }
    fn clear_view(self: Pin<&mut Self>) {
        self.step(|st| st.clear_view());
    }
    fn clear_file(self: Pin<&mut Self>) {
        self.step(|st| st.clear_file());
    }
    fn dismiss_clear_error(self: Pin<&mut Self>) {
        self.step(|st| st.dismiss_clear_error());
    }
    fn set_axis_rate(self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        self.step(|st| st.set_axis_rate_text(&text));
    }
    fn copy_shown(&self) {
        if let Some(st) = self.st() {
            crate::live_debug_model::set_clipboard(&st.shown_text());
        }
    }
}
