// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceLibraryModel`: Tools > Device Library's model (10), the context property
//! `deviceLibrary` (`WindowDeviceLibrary.qml` and its dialogs). Moved from
//! `gremlin/ui/device_library_model.py`; every QML-facing property, slot and signal keeps its
//! name, arguments and value. The list rules are in [`crate::device_library_window`], the
//! changes, plans and Undo steps in [`crate::device_library_ops`]; this file is the Qt shell:
//! it hands QML's values to the state, performs the state's effects (signals, queued work,
//! timers) and converts JSON to and from `QVariant`.
//!
//! Python start-up code makes it with `gremlin_ui.new_device_library_model(backend, watch)`
//! (`gremlin.ui.rust_install.new_device_library_model`); the backend is that model's own
//! (`_DeviceLibraryBackend`, one Python call per method). `deviceNamesChanged` reaches every
//! model, a device change only the ones made with `watch` (`device_library_names_changed`,
//! `device_library_devices_changed`); History's Clear empties every model's Undo steps
//! (`device_library_history_cleared`). Those arrive queued on the Qt thread.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("gremlin_ui_device_library.h");

        /// A new `DeviceLibraryModel` with no parent, made in C++; the caller owns it.
        #[cxx_name = "gremlin_ui_new_device_library_model"]
        fn new_device_library_model() -> *mut DeviceLibraryModel;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QList_QVariant, rows, READ = get_rows, NOTIFY = changed)]
        #[qproperty(QString, selected, READ = get_selected, NOTIFY = changed)]
        #[qproperty(QMap_QString_QVariant, details, READ = get_details, NOTIFY = changed)]
        #[qproperty(QMap_QString_QVariant, filters, READ = get_filters, NOTIFY = changed)]
        #[qproperty(QString, search_text, READ = get_search_text, NOTIFY = changed)]
        #[qproperty(QString, status_text, READ = get_status_text, NOTIFY = status_changed)]
        #[qproperty(i32, revision, READ = get_revision, NOTIFY = revision_changed)]
        #[qproperty(QString, folder_text, READ = get_folder_text, NOTIFY = changed)]
        #[qproperty(bool, busy, READ = get_busy, NOTIFY = busy_changed)]
        #[qproperty(QList_QVariant, selected_keys, READ = get_selected_keys, NOTIFY = changed)]
        #[qproperty(QList_QVariant, busy_keys, READ = get_busy_keys, NOTIFY = busy_changed)]
        #[qproperty(QString, undo_text, READ = get_undo_text, NOTIFY = steps_changed)]
        #[qproperty(QString, redo_text, READ = get_redo_text, NOTIFY = steps_changed)]
        #[qproperty(QList_QVariant, part_list, READ = get_part_list, CONSTANT)]
        #[qproperty(bool, planning, READ = get_planning, NOTIFY = planning_changed)]
        #[qproperty(f64, split_ratio, READ = get_split_ratio, CONSTANT)]
        type DeviceLibraryModel = super::DeviceLibraryModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut DeviceLibraryModel>);
        #[qsignal]
        fn result(self: Pin<&mut DeviceLibraryModel>, value: &QMap_QString_QVariant);
        /// The list's data was read again (not for selection, search, filter or folds).
        #[qsignal]
        fn revision_changed(self: Pin<&mut DeviceLibraryModel>);
        #[qsignal]
        fn status_changed(self: Pin<&mut DeviceLibraryModel>);
        #[qsignal]
        fn busy_changed(self: Pin<&mut DeviceLibraryModel>);
        /// Undo or Redo changed (undoText, redoText).
        #[qsignal]
        fn steps_changed(self: Pin<&mut DeviceLibraryModel>);
        #[qsignal]
        fn planning_changed(self: Pin<&mut DeviceLibraryModel>);

        fn get_rows(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_selected(self: &DeviceLibraryModel) -> QString;
        fn get_details(self: &DeviceLibraryModel) -> QMap_QString_QVariant;
        fn get_filters(self: &DeviceLibraryModel) -> QMap_QString_QVariant;
        fn get_search_text(self: &DeviceLibraryModel) -> QString;
        fn get_status_text(self: &DeviceLibraryModel) -> QString;
        fn get_revision(self: &DeviceLibraryModel) -> i32;
        fn get_folder_text(self: &DeviceLibraryModel) -> QString;
        fn get_busy(self: &DeviceLibraryModel) -> bool;
        fn get_selected_keys(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_busy_keys(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_undo_text(self: &DeviceLibraryModel) -> QString;
        fn get_redo_text(self: &DeviceLibraryModel) -> QString;
        fn get_part_list(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_planning(self: &DeviceLibraryModel) -> bool;
        fn get_split_ratio(self: &DeviceLibraryModel) -> f64;

        #[qinvokable]
        fn refresh(self: Pin<&mut DeviceLibraryModel>);
        #[qinvokable]
        fn toggle_open(self: Pin<&mut DeviceLibraryModel>, key: &QString);
        #[qinvokable]
        fn set_all_open(self: Pin<&mut DeviceLibraryModel>, on: bool);
        #[qinvokable]
        fn select(self: Pin<&mut DeviceLibraryModel>, key: &QString);
        #[qinvokable]
        fn pick(self: Pin<&mut DeviceLibraryModel>, key: &QString, how: &QString);
        #[qinvokable]
        fn device_target(self: &DeviceLibraryModel, key: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn removal_plan(self: &DeviceLibraryModel, key: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn find_device(self: &DeviceLibraryModel, name: &QString, guid: &QString) -> QString;
        #[qinvokable]
        fn newest_setup(self: &DeviceLibraryModel, device_key: &QString) -> QString;
        #[qinvokable]
        fn set_filter(self: Pin<&mut DeviceLibraryModel>, name: &QString, on: bool);
        #[qinvokable]
        fn set_search(self: Pin<&mut DeviceLibraryModel>, text: &QString);
        #[qinvokable]
        fn rename(self: Pin<&mut DeviceLibraryModel>, key: &QString, name: &QString) -> bool;
        #[qinvokable]
        fn reset_name(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> bool;
        #[qinvokable]
        fn describe(self: Pin<&mut DeviceLibraryModel>, key: &QString, text: &QString) -> bool;
        /// Save Configuration to Library (S75): a device's settings, or on an autosaved
        /// configuration keep it. `profile_path`: "" no bindings, "." the open never-saved profile.
        #[qinvokable]
        fn save_configuration(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            profile_path: &QString,
            name: &QString,
            description: &QString,
        ) -> i32;
        #[qinvokable]
        fn plan_copy(
            self: Pin<&mut DeviceLibraryModel>,
            source_key: &QString,
            target_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
            modes: &QList_QVariant,
            choices: &QMap_QString_QVariant,
        ) -> i32;
        #[qinvokable]
        fn copy(
            self: Pin<&mut DeviceLibraryModel>,
            source_key: &QString,
            target_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
            modes: &QList_QVariant,
            choices: &QMap_QString_QVariant,
        ) -> i32;
        #[qinvokable]
        fn plan_swap(
            self: Pin<&mut DeviceLibraryModel>,
            first_key: &QString,
            second_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn swap(
            self: Pin<&mut DeviceLibraryModel>,
            first_key: &QString,
            second_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn plan_output(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            moves: &QMap_QString_QVariant,
            swap_other: bool,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn change_output(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            moves: &QMap_QString_QVariant,
            swap_other: bool,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn undo(self: Pin<&mut DeviceLibraryModel>) -> i32;
        /// Undo after a yes to its question: files saved again since the change (10 S41).
        #[qinvokable]
        fn undo_anyway(self: Pin<&mut DeviceLibraryModel>) -> i32;
        #[qinvokable]
        fn redo(self: Pin<&mut DeviceLibraryModel>) -> i32;
        #[qinvokable]
        fn export_setup(self: Pin<&mut DeviceLibraryModel>, key: &QString, url: &QString) -> i32;
        /// Import Device (S76): the file's configuration, added to a stick (`stick_key`) or, with
        /// no key, a separate device.
        #[qinvokable]
        fn import_configuration(
            self: Pin<&mut DeviceLibraryModel>,
            url: &QString,
            stick_key: &QString,
            name: &QString,
            made_by: &QString,
            description: &QString,
        ) -> i32;
        /// What a file holds, for the Import page: answers `result` with op "lookAtFile".
        #[qinvokable]
        fn look_at_file(self: Pin<&mut DeviceLibraryModel>, url: &QString) -> i32;
        /// What a configuration (or a device's settings now) holds: op "contents".
        #[qinvokable]
        fn contents(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        /// The Device Map of a configuration for a mode: op "mapDoc".
        #[qinvokable]
        fn map_doc(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            mode: &QString,
            show: &QString,
        ) -> i32;
        /// Every difference between two configurations (`now:<device key>` is a stick's
        /// settings now): op "compare".
        #[qinvokable]
        fn compare(self: Pin<&mut DeviceLibraryModel>, left: &QString, right: &QString) -> i32;
        #[qinvokable]
        fn delete_item(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        #[qinvokable]
        fn begin_remove(self: Pin<&mut DeviceLibraryModel>, keys: &QList_QVariant);
        #[qinvokable]
        fn begin_clear_setup(self: Pin<&mut DeviceLibraryModel>, key: &QString);
        #[qinvokable]
        fn end_remove(self: Pin<&mut DeviceLibraryModel>);
        #[qinvokable]
        fn remove_device(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        #[qinvokable]
        fn delete_saved_setups(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        #[qinvokable]
        fn delete_many(self: Pin<&mut DeviceLibraryModel>, keys: &QList_QVariant) -> i32;
        /// What Make Active would do (S81): op "planActive".
        #[qinvokable]
        fn plan_active(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            choices: &QMap_QString_QVariant,
        ) -> i32;
        /// Make Active (S81). `edits`: "new", "replace" or "drop" what was edited since.
        #[qinvokable]
        fn make_active(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            choices: &QMap_QString_QVariant,
            edits: &QString,
        ) -> i32;
        #[qinvokable]
        fn export_current(self: Pin<&mut DeviceLibraryModel>, key: &QString, url: &QString) -> i32;
        #[qinvokable]
        fn tidy_preview(self: &DeviceLibraryModel, months: i32) -> QList_QVariant;
        #[qinvokable]
        fn tidy(self: Pin<&mut DeviceLibraryModel>, keys: &QList_QVariant) -> i32;
        #[qinvokable]
        fn settings(self: &DeviceLibraryModel) -> QMap_QString_QVariant;
        #[qinvokable]
        fn set_settings(self: Pin<&mut DeviceLibraryModel>, values: &QMap_QString_QVariant) -> i32;
        #[qinvokable]
        fn connected_sticks(self: &DeviceLibraryModel) -> QList_QVariant;
        #[qinvokable]
        fn copy_targets(self: &DeviceLibraryModel) -> QList_QVariant;
        /// A device's configurations, `[{key, title, active, autosave}]`.
        #[qinvokable]
        fn configurations_of(self: &DeviceLibraryModel, device_key: &QString) -> QList_QVariant;
        /// The user's sticks an import can be added to, `[{key, label}]`.
        #[qinvokable]
        fn own_sticks(self: &DeviceLibraryModel) -> QList_QVariant;
        #[qinvokable]
        fn profiles_using(
            self: Pin<&mut DeviceLibraryModel>,
            guids: &QList_QVariant,
            always_open: bool,
        ) -> i32;
        /// `profilesUsing(guids)`: Python's second slot, `alwaysOpen` false.
        #[qinvokable]
        #[cxx_name = "profilesUsing"]
        fn profiles_using_saved(self: Pin<&mut DeviceLibraryModel>, guids: &QList_QVariant) -> i32;
        #[qinvokable]
        fn also_move_text(self: &DeviceLibraryModel, others: &QList_QVariant) -> QString;
        #[qinvokable]
        fn vjoy_numbers(self: &DeviceLibraryModel) -> QList_QVariant;
        #[qinvokable]
        fn set_split_ratio(self: &DeviceLibraryModel, ratio: f64);
        #[qinvokable]
        fn file_url(self: &DeviceLibraryModel, path: &QString) -> QString;
    }

    impl cxx_qt::Threading for DeviceLibraryModel {}
    impl cxx_qt::Initialize for DeviceLibraryModel {}
}

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use cxx_qt::Threading;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::threads::TimerHandle;
use serde_json::{json, Map, Value};

use crate::device_library_ops::{
    self as ops, call, raised, Backend, Effect, Failure, Host, Ops, Work, GROUP_LIMIT_MS,
};
use crate::device_library_window::{self as win, py_str, truthy};

pub(crate) type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `DeviceLibraryModel`.
pub struct DeviceLibraryModelRust {
    ops: RefCell<Ops>,
    backend: Option<Arc<dyn Backend>>,
    /// Each plan op's settle timer (a new ask cancels the last).
    timers: RefCell<Vec<(String, TimerHandle)>>,
    /// A refresh asked for while the state was borrowed (`device_library_ops::refresh`).
    refresh_later: Cell<bool>,
}

impl Default for DeviceLibraryModelRust {
    fn default() -> Self {
        Self {
            ops: RefCell::new(Ops::new()),
            backend: NEXT.with(|next| next.borrow_mut().take()),
            timers: RefCell::new(Vec::new()),
            refresh_later: Cell::new(false),
        }
    }
}

thread_local! {
    /// The backend of the model [`new_address`] is making.
    static NEXT: RefCell<Option<Arc<dyn Backend>>> = const { RefCell::new(None) };
}

/// A new `DeviceLibraryModel` over `backend` as a `QObject*` address, for
/// `shiboken6.wrapInstance(ptr, QObject)`.
pub fn new_address(backend: Arc<dyn Backend>) -> usize {
    NEXT.with(|next| *next.borrow_mut() = Some(backend));
    qobject::new_device_library_model() as usize
}

// The model's Rust side, one file per subject (the bridge above stays in this file).
mod changes; // changes, one at a time
mod convert; // JSON and QVariant
mod host; // the state's effects
mod list; // the list, names and descriptions
mod properties; // QML properties
mod row_menus; // the row menus' changes

pub(crate) use convert::{json_map, json_of, map_value};
use host::QtHost;

impl qobject::DeviceLibraryModel {
    /// Runs `step` on the state and performs its effects; `default` without a backend.
    fn step<T>(
        self: Pin<&mut Self>,
        default: T,
        step: impl FnOnce(&mut Ops, &dyn Backend) -> T,
    ) -> T {
        let Some(mut host) = QtHost::new(self) else {
            return default;
        };
        ops::with(&mut host, step).unwrap_or(default)
    }

    /// Reads the state (and the backend) without effects; `default` when it is busy.
    fn read<T>(&self, default: T, read: impl FnOnce(&mut Ops, &dyn Backend) -> T) -> T {
        let Some(backend) = self.backend.clone() else {
            return default;
        };
        let Ok(mut state) = self.ops.try_borrow_mut() else {
            return default;
        };
        let out = read(&mut state, backend.as_ref());
        // A read never asks for anything; drop what it might have.
        state.take_effects();
        out
    }

    fn start(
        self: Pin<&mut Self>,
        op: &'static str,
        work: impl FnOnce(&Ops, &dyn Backend) -> Work,
        keys: Vec<String>,
        title: impl FnOnce(&Ops) -> String,
    ) -> i32 {
        self.step(0, |st, be| {
            let work = work(st, be);
            let title = title(st);
            started(
                slot_of(op),
                st.start(be, op, work, true, true, &keys, &title),
            )
        })
    }
}

/// A ticket for QML (an int).
fn ticket(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// A change's ticket, or 0 after logging how Python's slot raised.
fn started(slot: &str, value: Result<i64, Failure>) -> i32 {
    match value {
        Ok(t) => ticket(t),
        Err(f) => {
            raised(slot, &f);
            0
        }
    }
}

/// The QML slot that starts change `op`.
fn slot_of(op: &str) -> &str {
    match op {
        "save" => "saveConfiguration",
        "output" => "changeOutput",
        "export" => "exportSetup",
        "import" => "importConfiguration",
        "delete" => "deleteItem",
        "deleteSetups" => "deleteSavedSetups",
        "settings" => "setSettings",
        other => other,
    }
}

/// `_export_dest(url)`; `None` after logging how Python's slot raised.
fn export_dest(slot: &str, url: &QString) -> Option<String> {
    ops::export_dest(&url.to_string())
        .map_err(|f| raised(slot, &f))
        .ok()
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: std::sync::Mutex<Vec<cxx_qt::CxxQtThread<qobject::DeviceLibraryModel>>> =
    std::sync::Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::DeviceLibraryModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

/// Runs `job` on every live model's thread; models that are gone are forgotten.
fn for_each_live(job: impl Fn(Pin<&mut qobject::DeviceLibraryModel>) + Clone + Send + 'static) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(job.clone()).is_ok());
}

/// Every model's Undo steps empty and each says so (History's Clear, any thread: Python's
/// `_library_history_cleared` and each relay's `steps_cleared`).
pub fn history_cleared() {
    ops::history_cleared();
    for_each_live(|mut model| model.as_mut().steps_changed());
}

/// Every model reads the Library again (a device's shown name changed, or a device came or
/// went: Python's `_LibraryRelay.refresh`). Any thread.
pub fn refresh_all() {
    for_each_live(|model| model.refresh());
}
