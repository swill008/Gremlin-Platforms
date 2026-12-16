// SPDX-License-Identifier: GPL-3.0-only

//! `SearchModel`: the Search window's query in, grouped results out (01 S157-S170, S195), made
//! by QML (`SearchModel {}` in `DialogSearch.qml`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/search_model.py`; the rules are in [`crate::search_window`]. Every QML-facing
//! name is kept. The three timers of the Python model (typing waits 120 ms, a search kept
//! 1.5 s goes into Recent, notices wait 300 ms before the index reads the open profile again)
//! are `SystemClock.call_after` jobs queued back to the model's thread; a newer start
//! replaces an older one (`QTimer.start` restarts).
//!
//! The program reaches the model through four entry points (`gremlin_ui.search_*`, any
//! thread): the index changed, a profile/binding/action/mode notice, a Listen result from the
//! input listener and an OSC message.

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
        #[qproperty(QString, text, READ, WRITE = set_text_to, NOTIFY = text_changed)]
        #[qproperty(bool, match_case, READ, WRITE = set_match_case_to, NOTIFY = toggles_changed)]
        #[qproperty(bool, whole_word, READ, WRITE = set_whole_word_to, NOTIFY = toggles_changed)]
        #[qproperty(bool, regex, READ, WRITE = set_regex_to, NOTIFY = toggles_changed)]
        #[qproperty(bool, suggestions_on, READ, WRITE = set_suggestions_on_to, NOTIFY = toggles_changed)]
        #[qproperty(QString, look_in, READ, WRITE = set_look_in_to, NOTIFY = look_in_changed)]
        #[qproperty(bool, detail_open, READ, WRITE = set_detail_open_to, NOTIFY = detail_open_changed)]
        #[qproperty(QList_QVariant, filters, READ, NOTIFY = results_changed)]
        #[qproperty(i32, result_count, READ, NOTIFY = results_changed)]
        #[qproperty(i32, profile_count, READ, NOTIFY = results_changed)]
        #[qproperty(QString, did_you_mean, READ, NOTIFY = results_changed)]
        #[qproperty(QList_QVariant, nothing_found_hints, READ, NOTIFY = results_changed)]
        #[qproperty(QString, nothing_found_text, READ, NOTIFY = results_changed)]
        #[qproperty(QString, query_error, READ, NOTIFY = results_changed)]
        #[qproperty(QString, status_text, READ, NOTIFY = status_changed)]
        #[qproperty(QList_QVariant, unreadable, READ, NOTIFY = status_changed)]
        #[qproperty(QList_QVariant, recent, READ, NOTIFY = recent_changed)]
        #[qproperty(QList_QVariant, suggestions, READ, NOTIFY = suggestions_changed)]
        #[qproperty(QList_QVariant, prefixes, READ, CONSTANT)]
        #[qproperty(bool, listening, READ, NOTIFY = listen_changed)]
        #[qproperty(QString, heard_text, READ, NOTIFY = listen_changed)]
        #[qproperty(QString, listen_error, READ, NOTIFY = listen_changed)]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = undo_changed)]
        type SearchModel = super::SearchModelRust;

        #[qsignal]
        fn text_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn toggles_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn look_in_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn results_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn status_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn recent_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn suggestions_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn listen_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn detail_open_changed(self: Pin<&mut SearchModel>);
        #[qsignal]
        fn undo_changed(self: Pin<&mut SearchModel>);

        /// An edit or undo was refused: (title, why) for the window's box.
        #[qsignal]
        fn edit_refused(self: Pin<&mut SearchModel>, title: QString, why: QString);

        #[cxx_override]
        fn row_count(self: &SearchModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &SearchModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &SearchModel) -> QHash_i32_QByteArray;

        fn set_text_to(self: Pin<&mut SearchModel>, value: QString);
        fn set_match_case_to(self: Pin<&mut SearchModel>, value: bool);
        fn set_whole_word_to(self: Pin<&mut SearchModel>, value: bool);
        fn set_regex_to(self: Pin<&mut SearchModel>, value: bool);
        fn set_suggestions_on_to(self: Pin<&mut SearchModel>, value: bool);
        fn set_look_in_to(self: Pin<&mut SearchModel>, value: QString);
        fn set_detail_open_to(self: Pin<&mut SearchModel>, value: bool);
        fn get_can_undo(self: &SearchModel) -> bool;

        /// Search now (no debounce).
        #[qinvokable]
        fn search(self: Pin<&mut SearchModel>);

        #[qinvokable]
        fn apply_hint(self: Pin<&mut SearchModel>, action: &QString);

        #[qinvokable]
        fn set_filter(self: Pin<&mut SearchModel>, name: &QString, on: bool);

        #[qinvokable]
        fn clear_filters(self: Pin<&mut SearchModel>);

        #[qinvokable]
        fn set_sort(self: Pin<&mut SearchModel>, column: &QString, order: &QVariant);

        #[qinvokable]
        fn toggle_fold(self: Pin<&mut SearchModel>, row: i32);

        #[qinvokable]
        fn fold_all(self: Pin<&mut SearchModel>, folded: bool);

        /// One row's roles as a map (to go to it).
        #[qinvokable]
        fn get(self: &SearchModel, row: i32) -> QVariant;

        #[qinvokable]
        fn detail(self: &SearchModel, row: i32) -> QVariant;

        #[qinvokable]
        fn copy_text(self: &SearchModel, row: i32) -> QString;

        #[qinvokable]
        fn search_for_target(self: Pin<&mut SearchModel>, row: i32);

        #[qinvokable]
        fn fixes(self: &SearchModel, row: i32) -> QVariant;

        #[qinvokable]
        fn remove_question(self: &SearchModel, row: i32) -> QString;

        #[qinvokable]
        fn remove_binding(self: Pin<&mut SearchModel>, row: i32) -> bool;

        #[qinvokable]
        fn change_target_of(self: &SearchModel, row: i32) -> QVariant;

        #[qinvokable]
        fn change_target(
            self: Pin<&mut SearchModel>,
            row: i32,
            vjoy_id: i32,
            kind: &QString,
            control: i32,
        ) -> bool;

        /// Put back the last Search edit (Ctrl+Z).
        #[qinvokable]
        fn undo(self: Pin<&mut SearchModel>) -> bool;

        #[qinvokable]
        fn open_message(self: &SearchModel, row: i32) -> QString;

        #[qinvokable]
        fn search_for(self: Pin<&mut SearchModel>, text: &QString);

        #[qinvokable]
        fn clear_recent(self: Pin<&mut SearchModel>);

        /// The window became active again: profiles copied in meanwhile are found.
        #[qinvokable]
        fn look_again(self: &SearchModel);

        #[qinvokable]
        fn listen(self: Pin<&mut SearchModel>);

        #[qinvokable]
        fn stop_listen(self: Pin<&mut SearchModel>);

        /// Stop listening to notices, the index and Listen (window closed, tests).
        #[qinvokable]
        fn close(self: Pin<&mut SearchModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut SearchModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut SearchModel>);
    }

    impl cxx_qt::Threading for SearchModel {}
    impl cxx_qt::Initialize for SearchModel {}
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
use serde_json::{json, Map, Value};

use crate::search_window::{
    self as win, Arm, Changes, Heard, Refused, SearchWindow, DEBOUNCE_MS, REBUILD_MS, RECENT_MS,
};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// The model's three timers.
#[derive(Clone, Copy)]
enum Timer {
    Debounce = 0,
    Recent = 1,
    Rebuild = 2,
}

/// Rust state behind `SearchModel`.
pub struct SearchModelRust {
    st: SearchWindow,
    closed: bool,
    /// Counts the starts of each timer: a job fires only for the latest start.
    stamps: [u64; 3],
    text: QString,
    match_case: bool,
    whole_word: bool,
    regex: bool,
    suggestions_on: bool,
    look_in: QString,
    detail_open: bool,
    filters: QList<QVariant>,
    result_count: i32,
    profile_count: i32,
    did_you_mean: QString,
    nothing_found_hints: QList<QVariant>,
    nothing_found_text: QString,
    query_error: QString,
    status_text: QString,
    unreadable: QList<QVariant>,
    recent: QList<QVariant>,
    suggestions: QList<QVariant>,
    prefixes: QList<QVariant>,
    listening: bool,
    heard_text: QString,
    listen_error: QString,
}

impl Default for SearchModelRust {
    fn default() -> Self {
        Self {
            st: SearchWindow::default(),
            closed: false,
            stamps: [0; 3],
            text: QString::default(),
            match_case: false,
            whole_word: false,
            regex: false,
            suggestions_on: false,
            look_in: QString::from("all"),
            detail_open: true,
            filters: QList::default(),
            result_count: 0,
            profile_count: 0,
            did_you_mean: QString::default(),
            nothing_found_hints: QList::default(),
            nothing_found_text: QString::default(),
            query_error: QString::default(),
            status_text: QString::default(),
            unreadable: QList::default(),
            recent: QList::default(),
            suggestions: QList::default(),
            prefixes: list_of(match &SearchWindow::prefixes() {
                Value::Array(items) => items,
                _ => &[],
            }),
            listening: false,
            heard_text: QString::default(),
            listen_error: QString::default(),
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::SearchModel>>> = Mutex::new(Vec::new());

/// Runs `job` on every live model's thread (a deleted model drops out).
fn each(job: impl Fn(Pin<&mut qobject::SearchModel>) + Clone + Send + 'static) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        let job = job.clone();
        handle.queue(job).is_ok()
    });
}

/// The index changed (any thread): every live window searches again.
pub fn index_changed() {
    each(|model| model.on_index_changed());
}

/// A profile, binding, action or mode notice (any thread): the open profile is read again
/// once 300 ms pass without another.
pub fn notice() {
    each(|model| model.timer(Timer::Rebuild, Arm::Start));
}

/// Listen caught a stick control or a key.
pub fn listened(inputs: Vec<Heard>) {
    each(move |model| model.on_listened(&inputs));
}

/// Listen caught an OSC message.
pub fn osc(address: String) {
    each(move |model| model.on_osc(&address));
}

impl cxx_qt::Initialize for qobject::SearchModel {
    fn initialize(mut self: Pin<&mut Self>) {
        {
            let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
            live.push(self.qt_thread());
        }
        let Some(be) = win::backend() else { return };
        // `__init__`: the remembered state, then follow the index and search.
        let st = SearchWindow::new(be.as_ref());
        self.as_mut().rust_mut().st = st;
        be.follow();
        let changes = self.as_mut().rust_mut().st.run(be.as_ref());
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

fn strings_of(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(&QString::from(item.as_str())));
    }
    list
}

fn row_of(row: i32) -> i64 {
    i64::from(row)
}

fn text_of(text: &str) -> QString {
    QString::from(text)
}

impl qobject::SearchModel {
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
        for (i, name) in win::ROLES.iter().enumerate() {
            roles.insert(win::USER_ROLE + 1 + i as i32, QByteArray::from(*name));
        }
        roles
    }

    fn get_can_undo(&self) -> bool {
        win::backend().is_some_and(|be| be.can_undo())
    }

    /// Starts or stops one timer; a start replaces an earlier one.
    fn timer(mut self: Pin<&mut Self>, which: Timer, arm: Arm) {
        let index = which as usize;
        match arm {
            Arm::Keep => {}
            Arm::Stop => self.as_mut().rust_mut().stamps[index] += 1,
            Arm::Start => {
                let stamp = {
                    let mut state = self.as_mut().rust_mut();
                    state.stamps[index] += 1;
                    state.stamps[index]
                };
                let (ms, name) = match which {
                    Timer::Debounce => (DEBOUNCE_MS, "Search typing wait"),
                    Timer::Recent => (RECENT_MS, "Search recent wait"),
                    Timer::Rebuild => (REBUILD_MS, "Search open-profile wait"),
                };
                let handle = self.qt_thread();
                SystemClock.call_after(
                    name,
                    Duration::from_millis(ms as u64),
                    Box::new(move || {
                        // The window may have closed and the model gone: nothing then.
                        let _ = handle.queue(move |model| model.fire(which, stamp));
                    }),
                );
            }
        }
    }

    /// A timer ran out (only the latest start counts; a closed window does nothing).
    fn fire(mut self: Pin<&mut Self>, which: Timer, stamp: u64) {
        if self.closed || self.stamps[which as usize] != stamp {
            return;
        }
        let Some(be) = win::backend() else { return };
        match which {
            Timer::Debounce => {
                let changes = self.as_mut().rust_mut().st.run(be.as_ref());
                self.apply(changes);
            }
            Timer::Recent => {
                let changes = self.as_mut().rust_mut().st.add_recent(be.as_ref());
                self.apply(changes);
            }
            Timer::Rebuild => be.rebuild_open(),
        }
    }

    /// The model's side of a change: timers, the properties' values, the new list and the
    /// signals the rules named.
    fn apply(mut self: Pin<&mut Self>, c: Changes) {
        self.as_mut().timer(Timer::Debounce, c.debounce);
        self.as_mut().timer(Timer::Recent, c.recent_timer);
        self.as_mut().timer(Timer::Rebuild, c.rebuild_timer);
        self.as_mut().sync_fields();
        if c.text {
            self.as_mut().text_changed();
        }
        if c.toggles {
            self.as_mut().toggles_changed();
        }
        if c.look_in {
            self.as_mut().look_in_changed();
        }
        if c.status {
            self.as_mut().status_changed();
        }
        if c.reset {
            self.as_mut().begin_reset_model();
            self.as_mut().rust_mut().st.commit();
            self.as_mut().end_reset_model();
        }
        if c.results {
            self.as_mut().results_changed();
        }
        if c.detail_open {
            self.as_mut().detail_open_changed();
        }
        if c.recent {
            self.as_mut().recent_changed();
        }
        if c.suggestions {
            self.as_mut().suggestions_changed();
        }
        if c.listen {
            self.as_mut().listen_changed();
        }
        if c.undo {
            self.as_mut().undo_changed();
        }
    }

    /// Copies the rules' values to the property fields.
    fn sync_fields(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let w = &state.st;
        let (text, look_in) = (text_of(&w.text), text_of(&w.look_in));
        let (case, word, regex) = (w.case, w.word, w.regex);
        let (suggestions_on, detail_open) = (w.suggestions_on, w.detail_open);
        let filters = match w.filters() {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        };
        let (results, profiles) = (w.result_count() as i32, w.profile_count() as i32);
        let did_you_mean = text_of(w.did_you_mean());
        let mut hints = QList::<QVariant>::default();
        for h in w.nothing_found_hints() {
            let mut map = Map::new();
            map.insert("text".into(), json!(h.text));
            map.insert("action".into(), json!(h.action));
            hints.append(QVariant::from(&map_of(&map)));
        }
        let nothing = text_of(w.nothing_found_text());
        let error = text_of(w.query_error());
        let status = text_of(w.status_text());
        let mut bad = QList::<QVariant>::default();
        for (path, reason) in w.unreadable() {
            let mut map = Map::new();
            map.insert("path".into(), json!(path));
            map.insert("reason".into(), json!(reason));
            bad.append(QVariant::from(&map_of(&map)));
        }
        let recent = strings_of(&w.recent);
        let suggestions = strings_of(w.suggestions());
        let (listening, heard, listen_error) = (
            w.listening(),
            text_of(w.heard_text()),
            text_of(w.listen_error()),
        );
        state.text = text;
        state.look_in = look_in;
        state.match_case = case;
        state.whole_word = word;
        state.regex = regex;
        state.suggestions_on = suggestions_on;
        state.detail_open = detail_open;
        state.filters = filters;
        state.result_count = results;
        state.profile_count = profiles;
        state.did_you_mean = did_you_mean;
        state.nothing_found_hints = hints;
        state.nothing_found_text = nothing;
        state.query_error = error;
        state.status_text = status;
        state.unreadable = bad;
        state.recent = recent;
        state.suggestions = suggestions;
        state.listening = listening;
        state.heard_text = heard;
        state.listen_error = listen_error;
    }

    /// The refused-edit box.
    fn refused(mut self: Pin<&mut Self>, refused: Option<Refused>) {
        if let Some(r) = refused {
            self.as_mut()
                .edit_refused(text_of(r.title), text_of(&r.text));
        }
    }

    fn set_text_to(mut self: Pin<&mut Self>, value: QString) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_text(be.as_ref(), &value.to_string());
        self.apply(changes);
    }

    fn set_toggle(mut self: Pin<&mut Self>, which: usize, value: bool) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_toggle(be.as_ref(), which, value);
        self.apply(changes);
    }

    fn set_match_case_to(self: Pin<&mut Self>, value: bool) {
        self.set_toggle(0, value);
    }

    fn set_whole_word_to(self: Pin<&mut Self>, value: bool) {
        self.set_toggle(1, value);
    }

    fn set_regex_to(self: Pin<&mut Self>, value: bool) {
        self.set_toggle(2, value);
    }

    fn set_suggestions_on_to(mut self: Pin<&mut Self>, value: bool) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_suggestions_on(be.as_ref(), value);
        self.apply(changes);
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

    fn set_detail_open_to(mut self: Pin<&mut Self>, value: bool) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_detail_open(be.as_ref(), value);
        self.apply(changes);
    }

    fn search(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let changes = self.as_mut().rust_mut().st.search(be.as_ref());
        self.apply(changes);
    }

    fn apply_hint(mut self: Pin<&mut Self>, action: &QString) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .apply_hint(be.as_ref(), &action.to_string());
        self.apply(changes);
    }

    fn set_filter(mut self: Pin<&mut Self>, name: &QString, on: bool) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_filter(be.as_ref(), &name.to_string(), on);
        self.apply(changes);
    }

    fn clear_filters(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let changes = self.as_mut().rust_mut().st.clear_filters(be.as_ref());
        self.apply(changes);
    }

    fn set_sort(mut self: Pin<&mut Self>, column: &QString, order: &QVariant) {
        // Qt.SortOrder arrives as a number; "desc" / "descending" as text. (A QVariant
        // converts a number to text, so the text is read back as what it was.)
        let text = order
            .value::<QString>()
            .map(|t| t.to_string())
            .unwrap_or_default();
        let order = match text.trim().parse::<f64>() {
            Ok(number) => json!(number),
            Err(_) if text == "true" => json!(true),
            Err(_) => json!(text),
        };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .set_sort(&column.to_string(), win::is_descending(&order));
        self.apply(changes);
    }

    fn toggle_fold(mut self: Pin<&mut Self>, row: i32) {
        let changes = self.as_mut().rust_mut().st.toggle_fold(row_of(row));
        self.apply(changes);
    }

    fn fold_all(mut self: Pin<&mut Self>, folded: bool) {
        let changes = self.as_mut().rust_mut().st.fold_all(folded);
        self.apply(changes);
    }

    fn get(&self, row: i32) -> QVariant {
        QVariant::from(&map_of(&self.st.plain(row_of(row))))
    }

    fn detail(&self, row: i32) -> QVariant {
        let Some(be) = win::backend() else {
            return QVariant::from(&VariantMap::default());
        };
        QVariant::from(&map_of(&self.st.detail(be.as_ref(), row_of(row))))
    }

    fn copy_text(&self, row: i32) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        text_of(&self.st.copy_text(be.as_ref(), row_of(row)))
    }

    fn search_for_target(mut self: Pin<&mut Self>, row: i32) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .search_for_target(be.as_ref(), row_of(row));
        self.apply(changes);
    }

    fn fixes(&self, row: i32) -> QVariant {
        variant_of(&self.st.fixes(row_of(row)))
    }

    fn remove_question(&self, row: i32) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        text_of(&self.st.remove_question(be.as_ref(), row_of(row)))
    }

    fn remove_binding(mut self: Pin<&mut Self>, row: i32) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes, refused) = self
            .as_mut()
            .rust_mut()
            .st
            .remove_binding(be.as_ref(), row_of(row));
        self.as_mut().apply(changes);
        self.refused(refused);
        done
    }

    fn change_target_of(&self, row: i32) -> QVariant {
        variant_of(&self.st.change_target_of(row_of(row)))
    }

    fn change_target(
        mut self: Pin<&mut Self>,
        row: i32,
        vjoy_id: i32,
        kind: &QString,
        control: i32,
    ) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes, refused) = self.as_mut().rust_mut().st.change_target(
            be.as_ref(),
            row_of(row),
            i64::from(vjoy_id),
            &kind.to_string(),
            i64::from(control),
        );
        self.as_mut().apply(changes);
        self.refused(refused);
        done
    }

    fn undo(mut self: Pin<&mut Self>) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let (done, changes, refused) = self.as_mut().rust_mut().st.undo(be.as_ref());
        self.as_mut().apply(changes);
        self.refused(refused);
        done
    }

    fn open_message(&self, row: i32) -> QString {
        let Some(be) = win::backend() else {
            return QString::default();
        };
        text_of(&self.st.open_message(be.as_ref(), row_of(row)))
    }

    fn search_for(mut self: Pin<&mut Self>, text: &QString) {
        let Some(be) = win::backend() else { return };
        let changes = self
            .as_mut()
            .rust_mut()
            .st
            .search_for(be.as_ref(), &text.to_string());
        self.apply(changes);
    }

    fn clear_recent(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        let changes = self.as_mut().rust_mut().st.clear_recent(be.as_ref());
        self.apply(changes);
    }

    fn look_again(&self) {
        if let Some(be) = win::backend() {
            be.look_again();
        }
    }

    fn on_index_changed(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        if self.closed {
            return;
        }
        let changes = self.as_mut().rust_mut().st.on_index_changed(be.as_ref());
        self.apply(changes);
    }

    fn listen(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else { return };
        if self.st.listening() {
            return;
        }
        let osc_listening = be.listen_start();
        let (_, changes) = self.as_mut().rust_mut().st.listen(osc_listening);
        self.apply(changes);
    }

    /// After a call that may have ended Listen: let the listeners go.
    fn listen_ended(&self, was_listening: bool, unhook_osc: bool) {
        if was_listening && !self.st.listening() {
            if let Some(be) = win::backend() {
                be.listen_stop(unhook_osc);
            }
        }
    }

    fn stop_listen(mut self: Pin<&mut Self>) {
        let was = self.st.listening();
        let (unhook, changes) = self.as_mut().rust_mut().st.stop_listen();
        self.as_ref().listen_ended(was, unhook);
        self.apply(changes);
    }

    fn on_listened(mut self: Pin<&mut Self>, inputs: &[Heard]) {
        let Some(be) = win::backend() else { return };
        let was = self.st.listening();
        let (unhook, changes) = self.as_mut().rust_mut().st.on_listened(be.as_ref(), inputs);
        self.as_ref().listen_ended(was, unhook);
        self.apply(changes);
    }

    fn on_osc(mut self: Pin<&mut Self>, address: &str) {
        let Some(be) = win::backend() else { return };
        let was = self.st.listening();
        let (unhook, changes) = self.as_mut().rust_mut().st.on_osc(be.as_ref(), address);
        self.as_ref().listen_ended(was, unhook);
        self.apply(changes);
    }

    fn close(mut self: Pin<&mut Self>) {
        if self.closed {
            return;
        }
        self.as_mut().rust_mut().closed = true;
        self.as_mut().stop_listen();
        for which in [Timer::Debounce, Timer::Recent, Timer::Rebuild] {
            self.as_mut().timer(which, Arm::Stop);
        }
    }
}
