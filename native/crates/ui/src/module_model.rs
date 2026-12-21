// SPDX-License-Identifier: GPL-3.0-only

//! Home's status cards and Configure Module's input list (03), made by QML with
//! `import Gremlin.Backend`: `ModuleListModel {}` (Main.qml), `DriverInputModel {}`
//! (DialogConfigureModule.qml), `ModuleFileWatch {}` (DialogDeviceMappingEditor.qml) and
//! `CardSizes {}` (OptionStatusCards.qml). Moved from `gremlin/ui/module_model.py`; the rules
//! are in [`crate::module_window`] and [`crate::driver_input_window`]. Every QML-facing name
//! is kept.
//!
//! What stays behind the backend ([`ModulesBackend`], Python's `_ModulesBackend` in
//! `gremlin/ui/rust_install.py`): the options and the Home divider, the module store (reads,
//! Save, Delete Device, Start Fresh, imports, pictures), hardware and vJoy reads, the
//! keyboard tables, OSC's rows, the text box focus check, the claim caches of the last-input
//! line and the `_plog` lines (formatted here with Python's repr).
//!
//! Order: a slot runs its rules, then their effects in order. Where Python read the list in
//! the middle of a slot after a reload (`dropSlugBefore`, `deleteDevice`) the effects run
//! there too. the program's notices (`signal.configChanged` and the rest) reach every model at once
//! through the C++ registry (`module_model_live.cpp`); one that comes while a model's rules
//! hold it waits for them to let go ([`Gate`]). Timers (reload 200 ms, refresh 50 ms, output
//! poll 50 ms) run on the program clock and queue to the model's thread.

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

        include!("gremlin_ui_modules.h");
        #[cxx_name = "gremlin_ui_modules_register_home"]
        fn register_home(model: &ModuleListModel, id: u64);
        #[cxx_name = "gremlin_ui_modules_home_seen"]
        fn modules_home_seen(id: u64) -> bool;
        #[cxx_name = "gremlin_ui_modules_home_gone"]
        fn modules_home_gone(id: u64);
        #[cxx_name = "gremlin_ui_modules_register_input"]
        fn register_input(model: &DriverInputModel, id: u64);
        #[cxx_name = "gremlin_ui_modules_register_watch"]
        fn register_watch(model: &ModuleFileWatch, id: u64);
        #[cxx_name = "gremlin_ui_modules_clear"]
        fn modules_clear();
        /// Throws a JavaScript error into the QML call running this model's slot (Python's
        /// slot raised there).
        #[cxx_name = "gremlin_ui_modules_throw"]
        fn modules_throw(model: &ModuleListModel);
        /// A text box of this program has the keyboard focus (`_typing_in_a_text_box`).
        #[cxx_name = "gremlin_ui_modules_typing"]
        fn modules_typing() -> bool;
        #[cxx_name = "gremlin_ui_modules_deliver"]
        fn modules_deliver(cls: i32, kind: &QString, a: &QString, b: &QString, n: f64) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, focused_slug, READ = get_focused_slug, NOTIFY = focus_changed)]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = steps_changed)]
        #[qproperty(bool, can_redo, READ = get_can_redo, NOTIFY = steps_changed)]
        #[qproperty(bool, compact_view, READ = get_compact_view, NOTIFY = panes_changed)]
        #[qproperty(bool, show_disconnected, READ = get_show_disconnected, NOTIFY = panes_changed)]
        #[qproperty(QString, split_mode, READ = get_split_mode, NOTIFY = panes_changed)]
        #[qproperty(f64, split_ratio, READ = get_split_ratio, NOTIFY = panes_changed)]
        type ModuleListModel = super::ModuleListModelRust;

        #[qsignal]
        fn last_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn focus_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn panes_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn claims_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn targets_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn cant_send_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn names_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn steps_changed(self: Pin<&mut ModuleListModel>);
        #[qsignal]
        fn view_changed(self: Pin<&mut ModuleListModel>);

        fn get_focused_slug(self: &ModuleListModel) -> QString;
        fn get_can_undo(self: &ModuleListModel) -> bool;
        fn get_can_redo(self: &ModuleListModel) -> bool;
        fn get_compact_view(self: &ModuleListModel) -> bool;
        fn get_show_disconnected(self: &ModuleListModel) -> bool;
        fn get_split_mode(self: &ModuleListModel) -> QString;
        fn get_split_ratio(self: &ModuleListModel) -> f64;

        #[cxx_override]
        fn row_count(self: &ModuleListModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &ModuleListModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &ModuleListModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn reload(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn set_focus(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn axis_short(self: &ModuleListModel, number: i32) -> QString;
        #[qinvokable]
        fn view_config_json(
            self: &ModuleListModel,
            device_name: &QString,
            guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn save_view_config(
            self: Pin<&mut ModuleListModel>,
            device_name: &QString,
            guid: &QString,
            json_text: &QString,
        ) -> bool;
        #[qinvokable]
        fn last_saved_path(self: &ModuleListModel) -> QString;
        #[qinvokable]
        fn other_dest_views(self: &ModuleListModel, current_name: &QString) -> QString;
        #[qinvokable]
        fn ignore_slug(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn hide_selected(self: Pin<&mut ModuleListModel>, slugs_csv: &QString);
        #[qinvokable]
        fn unignore_slug(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn unignore_all(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn hidden_list(self: &ModuleListModel) -> QList_QVariant;
        #[qinvokable]
        fn hidden_cards(self: &ModuleListModel) -> QList_QVariant;
        #[qinvokable]
        fn drop_slug_before(self: Pin<&mut ModuleListModel>, slug: &QString, before_slug: &QString);
        #[qinvokable]
        fn visible_count(self: &ModuleListModel) -> i32;
        #[qinvokable]
        fn undo(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn redo(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn forget_steps(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn begin_divider(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn end_divider(self: Pin<&mut ModuleListModel>, ratio: f64);
        #[qinvokable]
        fn set_compact_view(self: Pin<&mut ModuleListModel>, compact: bool);
        #[qinvokable]
        fn set_show_disconnected(self: Pin<&mut ModuleListModel>, on: bool);
        #[qinvokable]
        fn set_split_mode(self: Pin<&mut ModuleListModel>, mode: &QString);
        #[qinvokable]
        fn set_split_ratio(self: Pin<&mut ModuleListModel>, ratio: f64);
        #[qinvokable]
        fn pile_leaders(self: &ModuleListModel, direction: &QString) -> QList_QVariant;
        #[qinvokable]
        fn pile_members(self: &ModuleListModel, leader: &QString) -> QList_QVariant;
        #[qinvokable]
        fn card_width(self: &ModuleListModel, slug: &QString) -> i32;
        #[qinvokable]
        fn card_height(self: &ModuleListModel, slug: &QString) -> i32;
        #[qinvokable]
        fn set_pile_size(self: Pin<&mut ModuleListModel>, slug: &QString, width: i32, height: i32);
        #[qinvokable]
        fn reset_card_size(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn reset_selected_sizes(self: Pin<&mut ModuleListModel>, slugs_csv: &QString);
        #[qinvokable]
        fn clear_card_settings(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn reset_all_card_sizes(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn stack_selected(self: Pin<&mut ModuleListModel>, leader: &QString, slugs_csv: &QString);
        #[qinvokable]
        fn unstack_slug(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn unstack_all(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn raise_slug(self: Pin<&mut ModuleListModel>, slug: &QString);
        #[qinvokable]
        fn card_map(self: &ModuleListModel, slug: &QString) -> QVariant;
        #[qinvokable]
        fn card_for_guid(self: &ModuleListModel, guid: &QString) -> QVariant;
        #[qinvokable]
        fn set_card_image(
            self: Pin<&mut ModuleListModel>,
            slug: &QString,
            file_url: &QString,
        ) -> bool;
        #[qinvokable]
        fn remove_card_image(self: Pin<&mut ModuleListModel>, slug: &QString) -> bool;
        #[qinvokable]
        fn shown_name(self: &ModuleListModel, guid: &QString, raw_name: &QString) -> QString;
        #[qinvokable]
        fn bound_line(self: Pin<&mut ModuleListModel>, device_name: &QString) -> QString;
        #[qinvokable]
        fn first_card_map(self: &ModuleListModel, direction: &QString) -> QVariant;
        #[qinvokable]
        fn focused_card_map(self: &ModuleListModel) -> QVariant;
        #[qinvokable]
        fn notify_claims(self: Pin<&mut ModuleListModel>);
        #[qinvokable]
        fn module_file_names(
            self: &ModuleListModel,
            guid: &QString,
            device_name: &QString,
        ) -> QList_QVariant;
        #[qinvokable]
        fn module_file_for(
            self: &ModuleListModel,
            guid: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn device_id_for(self: &ModuleListModel, guid: &QString, device_name: &QString) -> QString;
        #[qinvokable]
        fn maps_folder_url(self: &ModuleListModel) -> QString;
        #[qinvokable]
        fn imported_folder_url(
            self: &ModuleListModel,
            guid: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn module_file_exists(
            self: &ModuleListModel,
            guid: &QString,
            device_name: &QString,
        ) -> bool;
        #[qinvokable]
        fn import_module_file(
            self: Pin<&mut ModuleListModel>,
            guid: &QString,
            device_name: &QString,
            file_name: &QString,
            direction: &QString,
        ) -> QString;
        #[qinvokable]
        fn import_can_undo(self: &ModuleListModel, guid: &QString, device_name: &QString) -> bool;
        /// `importCanUndo()`: any device (Python's no-argument form).
        #[qinvokable]
        #[cxx_name = "importCanUndo"]
        fn import_can_undo_any(self: &ModuleListModel) -> bool;
        #[qinvokable]
        fn drop_import_undo(self: &ModuleListModel, guid: &QString, device_name: &QString);
        /// `dropImportUndo()`.
        #[qinvokable]
        #[cxx_name = "dropImportUndo"]
        fn drop_import_undo_any(self: &ModuleListModel);
        #[qinvokable]
        fn undo_last_import(
            self: Pin<&mut ModuleListModel>,
            guid: &QString,
            device_name: &QString,
        ) -> QString;
        /// `undoLastImport()`.
        #[qinvokable]
        #[cxx_name = "undoLastImport"]
        fn undo_last_import_any(self: Pin<&mut ModuleListModel>) -> QString;
        /// The Undo after its question was answered (08 Q5 for "Import from", question 37 a).
        #[qinvokable]
        fn undo_last_import_anyway(
            self: Pin<&mut ModuleListModel>,
            guid: &QString,
            device_name: &QString,
        ) -> QString;
        /// What Undo asks first (files saved since the import), "" when nothing.
        #[qinvokable]
        fn import_undo_question(
            self: &ModuleListModel,
            guid: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn delete_preview(self: &ModuleListModel, device_name: &QString, guid: &QString)
            -> QString;
        #[qinvokable]
        fn delete_device(
            self: Pin<&mut ModuleListModel>,
            device_name: &QString,
            guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn start_fresh(
            self: Pin<&mut ModuleListModel>,
            device_name: &QString,
            guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn delete_module_file(
            self: Pin<&mut ModuleListModel>,
            guid: &QString,
            device_name: &QString,
        ) -> QString;
        /// Test seam (not for QML): the Undo and Redo steps' labels, oldest first, as
        /// `{undo: [...], redo: [...]}` (Python's `_undo_steps` / `_redo_steps`).
        #[qinvokable]
        #[cxx_name = "_stepLabels"]
        fn step_labels(self: &ModuleListModel) -> QVariant;
        /// Test seam (not for QML): this list's number in the backend's claim caches.
        #[qinvokable]
        #[cxx_name = "_modelId"]
        fn model_id(self: &ModuleListModel) -> f64;

        /// The window can be seen again: a poll that rested goes on (01 S207).
        #[qinvokable]
        #[cxx_name = "_seenAgain"]
        fn seen_again(self: Pin<&mut ModuleListModel>);
        /// A program notice (`module_model_live.cpp`, the queue): not for QML.
        #[qinvokable]
        #[cxx_name = "_gremlinNotice"]
        fn gremlin_notice(
            self: Pin<&mut ModuleListModel>,
            kind: &QString,
            a: &QString,
            b: &QString,
            n: f64,
        );
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ModuleListModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut ModuleListModel>);
        #[inherit]
        fn index(
            self: &ModuleListModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;
        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut ModuleListModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = undo_changed)]
        #[qproperty(bool, can_redo, READ = get_can_redo, NOTIFY = undo_changed)]
        #[qproperty(bool, is_osc, READ = get_is_osc, NOTIFY = changed)]
        #[qproperty(bool, not_connected, READ = get_not_connected, NOTIFY = changed)]
        #[qproperty(bool, list_complete, READ = get_list_complete, NOTIFY = changed)]
        type DriverInputModel = super::DriverInputModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut DriverInputModel>);
        #[qsignal]
        fn row_activated(self: Pin<&mut DriverInputModel>, row: i32);
        #[qsignal]
        fn user_edited(self: Pin<&mut DriverInputModel>);
        #[qsignal]
        fn undo_changed(self: Pin<&mut DriverInputModel>);

        fn get_can_undo(self: &DriverInputModel) -> bool;
        fn get_can_redo(self: &DriverInputModel) -> bool;
        fn get_is_osc(self: &DriverInputModel) -> bool;
        fn get_not_connected(self: &DriverInputModel) -> bool;
        fn get_list_complete(self: &DriverInputModel) -> bool;

        #[cxx_override]
        fn row_count(self: &DriverInputModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &DriverInputModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &DriverInputModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn load_device(self: Pin<&mut DriverInputModel>, guid: &QString, device_name: &QString);
        #[qinvokable]
        fn undo(self: Pin<&mut DriverInputModel>);
        #[qinvokable]
        fn redo(self: Pin<&mut DriverInputModel>);
        #[qinvokable]
        fn set_claimed(self: Pin<&mut DriverInputModel>, index: i32, claimed: bool);
        #[qinvokable]
        fn set_all_claimed(self: Pin<&mut DriverInputModel>, claimed: bool);
        #[qinvokable]
        fn set_friendly(self: Pin<&mut DriverInputModel>, index: i32, name: &QString);
        #[qinvokable]
        fn mark_pressed(self: Pin<&mut DriverInputModel>, kind: &QString, hw_id: i32);
        #[qinvokable]
        fn save_blocked_reason(self: &DriverInputModel) -> QString;
        #[qinvokable]
        fn save_claim(
            self: Pin<&mut DriverInputModel>,
            device_name: &QString,
            direction: &QString,
            image: &QString,
            remove_image: bool,
        ) -> bool;
        /// `saveClaim(name, direction, image)`.
        #[qinvokable]
        #[cxx_name = "saveClaim"]
        fn save_claim_image(
            self: Pin<&mut DriverInputModel>,
            device_name: &QString,
            direction: &QString,
            image: &QString,
        ) -> bool;
        /// `saveClaim(name, direction)`.
        #[qinvokable]
        #[cxx_name = "saveClaim"]
        fn save_claim_plain(
            self: Pin<&mut DriverInputModel>,
            device_name: &QString,
            direction: &QString,
        ) -> bool;
        #[qinvokable]
        fn last_saved_path(self: &DriverInputModel) -> QString;
        /// A program notice (`module_model_live.cpp`, the queue): not for QML.
        #[qinvokable]
        #[cxx_name = "_gremlinNotice"]
        fn gremlin_notice(
            self: Pin<&mut DriverInputModel>,
            kind: &QString,
            a: &QString,
            b: &QString,
            n: f64,
        );
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut DriverInputModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut DriverInputModel>);
        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut DriverInputModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_insert_rows(self: Pin<&mut DriverInputModel>);
        #[inherit]
        fn index(
            self: &DriverInputModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;
        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut DriverInputModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ModuleFileWatch = super::ModuleFileWatchRust;

        #[qsignal]
        fn changed(self: Pin<&mut ModuleFileWatch>);

        #[qinvokable]
        fn map_parts(
            self: Pin<&mut ModuleFileWatch>,
            device_name: &QString,
            guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn device_id_for(self: &ModuleFileWatch, device_name: &QString, guid: &QString) -> QString;
        /// A program notice (`module_model_live.cpp`): not for QML.
        #[qinvokable]
        #[cxx_name = "_gremlinNotice"]
        fn gremlin_notice(
            self: Pin<&mut ModuleFileWatch>,
            kind: &QString,
            a: &QString,
            b: &QString,
            n: f64,
        );
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type CardSizes = super::CardSizesRust;

        #[qinvokable]
        fn reset_all(self: &CardSizes);
    }

    impl cxx_qt::Threading for ModuleListModel {}
    impl cxx_qt::Initialize for ModuleListModel {}
    impl cxx_qt::Threading for DriverInputModel {}
    impl cxx_qt::Initialize for DriverInputModel {}
    impl cxx_qt::Threading for ModuleFileWatch {}
    impl cxx_qt::Initialize for ModuleFileWatch {}
}

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};
use gremlin_core::clock;
use gremlin_core::modules::{self as core_modules, Claim};
use gremlin_core::py_repr::{str_repr, value_repr};
use gremlin_core::threads::TimerHandle;
use serde_json::{json, Map, Value};

use crate::driver_input_window::{
    self as din, DeviceListAction, Input, JoyEvent, JoyType, JoyValue,
};
use crate::module_window::live::{
    interleave, Gate, Pending, Restart, Step, DEST_POLL, REFRESH_DELAY, RELOAD_DELAY,
};
use crate::module_window::{self as mw, Card, Effect, Home, CARD_ROLES, USER_ROLE};

type VariantMap = QMap<QMapPair_QString_QVariant>;

pub use crate::modules_backend::{backend, set_backend, ModulesBackend};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Which "life" the models belong to: [`quiet`] starts a new one, and timers and notices of
/// models from an earlier one do nothing (the tests: a model one test made never runs in the
/// next).
static EPOCH: AtomicU64 = AtomicU64::new(0);

fn epoch() -> u64 {
    EPOCH.load(Ordering::SeqCst)
}

/// Every model made so far gets no more notices and its timers stop (tests, between tests).
pub fn quiet() {
    EPOCH.fetch_add(1, Ordering::SeqCst);
    qobject::modules_clear();
    LIVE_HOME.lock().unwrap_or_else(|e| e.into_inner()).clear();
    LIVE_INPUT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    LIVE_WATCH.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

type Live<T> = Mutex<Vec<(u64, cxx_qt::CxxQtThread<T>)>>;
static LIVE_HOME: Live<qobject::ModuleListModel> = Mutex::new(Vec::new());
static LIVE_INPUT: Live<qobject::DriverInputModel> = Mutex::new(Vec::new());
static LIVE_WATCH: Live<qobject::ModuleFileWatch> = Mutex::new(Vec::new());

/// A notice from Python: (kind, a, b, n).
#[derive(Debug, Clone)]
pub struct Notice {
    kind: String,
    a: String,
    b: String,
    n: f64,
}

/// `module_model._typing_in_a_text_box()`: a text box of this program has the keyboard focus
/// (those keys are text, not presses for Keyboard Module Setup, 03 Q16). Main thread.
pub fn typing_in_a_text_box() -> bool {
    qobject::modules_typing()
}

/// Delivers a Python notice to every live model of `cls` (0 Home, 1 Configure Module list,
/// 2 module file watch): at once on the models' thread unless `queued`, else queued to it.
pub fn notice(cls: i32, kind: &str, a: &str, b: &str, n: f64, queued: bool) {
    let (qk, qa, qb) = (QString::from(kind), QString::from(a), QString::from(b));
    if !queued && qobject::modules_deliver(cls, &qk, &qa, &qb, n) {
        return;
    }
    let note = Notice {
        kind: kind.to_string(),
        a: a.to_string(),
        b: b.to_string(),
        n,
    };
    macro_rules! queue_all {
        ($live:expr) => {{
            let mut live = $live.lock().unwrap_or_else(|e| e.into_inner());
            live.retain(|(_, handle)| {
                let note = note.clone();
                handle.queue(move |model| model.take_notice(note)).is_ok()
            });
        }};
    }
    match cls {
        // A press or a moved axis (01 S207): a Home that can't be seen gets it later.
        0 if kind == "joy" => home_joy(&note),
        0 => queue_all!(LIVE_HOME),
        1 => queue_all!(LIVE_INPUT),
        _ => queue_all!(LIVE_WATCH),
    }
}

/// The newest input per device of a Home page whose window can't be seen (01 S207).
static HOME_HELD: Mutex<BTreeMap<(u64, String), Notice>> = Mutex::new(BTreeMap::new());

/// A live input to every Home model: queued, or held while its window can't be seen.
fn home_joy(note: &Notice) {
    let mut live = LIVE_HOME.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|(id, handle)| {
        if !qobject::modules_home_seen(*id) {
            let device = core_modules::guid_key(&note.a);
            HOME_HELD
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert((*id, device), note.clone());
            // Shown in between: what was just held goes out now.
            if qobject::modules_home_seen(*id) {
                return handle.queue(|model| model.seen_again()).is_ok();
            }
            return true;
        }
        let note = note.clone();
        handle.queue(move |model| model.take_notice(note)).is_ok()
    });
}

// ---- values to QML ---------------------------------------------------------------------------

fn qs(text: &str) -> QString {
    QString::from(text)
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
        Value::String(s) => QVariant::from(&qs(s)),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, value) in map {
        out.insert(qs(key), variant_of(value));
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

fn strings_list(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(&qs(item)));
    }
    list
}

fn role_hash(names: &[&str]) -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (i, name) in names.iter().enumerate() {
        roles.insert(USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    roles
}

fn roles_list(roles: &[i32]) -> QList<i32> {
    let mut list = QList::<i32>::default();
    for r in roles {
        list.append(*r);
    }
    list
}

/// `_plog(action, **parts)`: parts are already Python reprs.
fn plog(be: &dyn ModulesBackend, action: &str, parts: &[(&str, String)]) {
    let detail: Vec<String> = parts.iter().map(|(k, v)| format!("{k}={v}")).collect();
    be.plog(&format!("Persist {action} {}", detail.join(" ")));
}

fn ints_repr(ids: &[i64]) -> String {
    value_repr(&json!(ids))
}

include!("module_model/list_model.rs");

include!("module_model/file_watch.rs");

include!("module_model/driver_input.rs");

/// What a Save writes, as `gremlin_ui.module_apply_claim` reads it back.
pub fn save_input_json(input: &din::SaveInput) -> Value {
    json!({
        "buttons": input.buttons,
        "axes": input.axes,
        "hats": input.hats,
        "keys": input.keys,
        "edited": input.edited.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "claimed_keys": input.claimed_keys.iter().collect::<Vec<_>>(),
    })
}

pub use crate::driver_input_window::save_input_of;

/// `saveClaim`'s `change(doc)` for Python's store write: the document after the Save and
/// whether an output's photo must still be set (`store.set_device_photo`, Python's).
pub fn apply_claim_json(doc: &Value, input: &Value, params: &Value) -> (Value, bool) {
    let mut doc = doc.as_object().cloned().unwrap_or_default();
    let p = din::SaveParams {
        name: params["name"].as_str().unwrap_or("").to_string(),
        direction: params["direction"].as_str().unwrap_or("").to_string(),
        guid: params["guid"].as_str().unwrap_or("").to_string(),
        connected: params["connected"].as_bool().unwrap_or(false),
        keyboard: params["keyboard"].as_bool().unwrap_or(false),
        photo: params["photo"].as_str().unwrap_or("").to_string(),
        remove_image: params["remove_image"].as_bool().unwrap_or(false),
    };
    let normal = params["normal_photo"].as_str().unwrap_or("").to_string();
    let mut needs_photo = false;
    din::apply_claim(
        &mut doc,
        &save_input_of(input),
        &p,
        &mut |_, _| needs_photo = true,
        &|_| normal.clone(),
    );
    (Value::Object(doc), needs_photo)
}

/// `saveViewConfig`'s `change(doc)`.
pub fn apply_view_json(doc: &Value, incoming: &Value, name: &str) -> Value {
    let mut doc = doc.as_object().cloned().unwrap_or_default();
    let incoming = incoming.as_object().cloned().unwrap_or_default();
    mw::apply_view(&mut doc, &incoming, name);
    Value::Object(doc)
}
