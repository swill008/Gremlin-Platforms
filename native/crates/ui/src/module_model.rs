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

// ---- ModuleListModel ---------------------------------------------------------------------------

/// Rust state behind `ModuleListModel`.
pub struct ModuleListModelRust {
    id: u64,
    home: Home,
    last_saved_path: String,
    reload_timer: Restart,
    refresh_timer: Restart,
    joy: Pending<(String, String, Option<i64>)>,
    gate: Gate<(usize, Notice)>,
    sizes_snap: Option<mw::Sizes>,
    view_snap: Option<mw::ViewSnap>,
    dest_timer: Option<TimerHandle>,
}

impl Default for ModuleListModelRust {
    fn default() -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
            home: Home::new(),
            last_saved_path: String::new(),
            reload_timer: Restart::default(),
            refresh_timer: Restart::default(),
            joy: Pending::default(),
            gate: Gate::default(),
            sizes_snap: None,
            view_snap: None,
            dest_timer: None,
        }
    }
}

impl Drop for ModuleListModelRust {
    fn drop(&mut self) {
        if let Some(timer) = self.dest_timer.take() {
            timer.cancel();
        }
        let id = self.id;
        qobject::modules_home_gone(id);
        HOME_HELD
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(of, _), _| *of != id);
    }
}

impl cxx_qt::Initialize for qobject::ModuleListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = self.id;
        qobject::register_home(&self, id);
        LIVE_HOME
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
        if let Some(be) = backend() {
            let profile = be.profile_id();
            self.as_mut()
                .rust_mut()
                .home
                .forget_steps_on_switch(profile);
            let _ = self.as_mut().rust_mut().home.take_effects();
        }
        self.as_mut().reload_now();
        if let Some(be) = backend() {
            let snap = mw::sizes(be.status());
            self.as_mut().rust_mut().sizes_snap = Some(snap);
        }
        // `_dest_timer`: every 50 ms while the model lives.
        let handle = self.qt_thread();
        let own: Arc<OnceLock<TimerHandle>> = Arc::new(OnceLock::new());
        let own2 = Arc::clone(&own);
        let life = epoch();
        let timer = clock::program().call_every(
            "Home output poll",
            DEST_POLL,
            Arc::new(move || {
                // The model is gone (its window closed), or quieted: the timer stops.
                if life != epoch() || handle.queue(|m| m.poll_dest_last()).is_err() {
                    if let Some(t) = own2.get() {
                        t.cancel();
                    }
                }
            }),
        );
        let _ = own.set(timer.clone());
        self.as_mut().rust_mut().dest_timer = Some(timer);
    }
}

impl qobject::ModuleListModel {
    // -- running rules and effects --

    /// Runs `f` (the rules) with the notice gate held; then the notices that waited, then the
    /// effects the rules recorded, in order.
    fn rules<R>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut Home, &dyn ModulesBackend) -> R,
    ) -> Option<R> {
        let be = backend()?;
        self.as_mut().rust_mut().gate.hold();
        let out = {
            let mut st = self.as_mut().rust_mut();
            f(&mut st.home, be.as_ref())
        };
        let waiting = self.as_mut().rust_mut().gate.release();
        let effects = self.as_mut().rust_mut().home.take_effects();
        // Record and replay: each notice at the point among the effects where it came,
        // where Python's nested handler ran.
        for step in interleave(effects, waiting) {
            match step {
                Step::Effect(effect) => self.as_mut().run(vec![effect]),
                Step::Notice(note) => self.as_mut().handle_notice(note),
            }
        }
        Some(out)
    }

    fn run(mut self: Pin<&mut Self>, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Reload => self.as_mut().reload_now(),
                Effect::PanesChanged => self.as_mut().panes_changed(),
                Effect::ConfigChanged => {
                    if let Some(be) = backend() {
                        be.config_changed();
                    }
                }
                Effect::StepsChanged => self.as_mut().steps_changed(),
                Effect::SetCardPhoto(slug) => self.as_mut().set_card_photo(&slug),
                Effect::PersistLog(line) => {
                    if let Some(be) = backend() {
                        be.plog(&line);
                    }
                }
                Effect::DataChanged { first, last, roles } => {
                    let a = self.index(first as i32, 0, &QModelIndex::default());
                    let b = self.index(last as i32, 0, &QModelIndex::default());
                    self.as_mut().data_changed(&a, &b, &roles_list(&roles));
                }
                Effect::BeginReset => self.as_mut().begin_reset_model(),
                Effect::EndReset => self.as_mut().end_reset_model(),
                Effect::FocusChanged => self.as_mut().focus_changed(),
                Effect::TargetsChanged => self.as_mut().targets_changed(),
                Effect::NamesChanged => self.as_mut().names_changed(),
                Effect::CantSendChanged => self.as_mut().cant_send_changed(),
                Effect::ClaimsChanged => self.as_mut().claims_changed(),
                Effect::LastChanged => self.as_mut().last_changed(),
                Effect::ClearClaimCaches => {
                    if let Some(be) = backend() {
                        be.clear_claims(self.id);
                    }
                }
            }
        }
    }

    /// `_reload`.
    fn reload_now(mut self: Pin<&mut Self>) {
        // A reload reads the view settings, so it is the point later changes are measured from.
        if let Some(be) = backend() {
            self.as_mut().rust_mut().view_snap = Some(mw::ViewSnap::read(be.status()));
        }
        self.rules(|h, be| h.reload(be.status(), be.cards()));
    }

    /// `_refresh_inplace`.
    fn refresh_inplace(self: Pin<&mut Self>) {
        self.rules(|h, be| h.refresh_inplace(be.status(), be.cards()));
    }

    /// `_set_card_photo`.
    fn set_card_photo(mut self: Pin<&mut Self>, slug: &str) {
        let Some(be) = backend() else { return };
        let count = self.home.rows.len();
        for idx in 0..count {
            if self.home.rows[idx].slug != slug {
                continue;
            }
            let (name, guid) = {
                let row = &self.home.rows[idx];
                (row.raw().to_string(), row.guid.clone())
            };
            let photo = be.photo(&name, &guid);
            self.as_mut().rust_mut().home.rows[idx].photo = photo;
            let row = self.home.rows[idx].clone();
            let image = be.has_image(&row);
            self.as_mut().rust_mut().home.rows[idx].has_image = image;
            let ix = self.index(idx as i32, 0, &QModelIndex::default());
            self.as_mut()
                .data_changed(&ix, &ix, &roles_list(&[USER_ROLE + 11, USER_ROLE + 24]));
        }
    }

    // -- notices and timers --

    fn take_notice(mut self: Pin<&mut Self>, note: Notice) {
        let at = self.home.effect_count();
        if let Some((_, note)) = self.as_mut().rust_mut().gate.arrive((at, note)) {
            self.handle_notice(note);
        }
    }

    /// The window can be seen again (01 S207): the newest input of each device goes to its card.
    fn seen_again(mut self: Pin<&mut Self>) {
        let id = self.id;
        let held: Vec<Notice> = {
            let mut all = HOME_HELD.lock().unwrap_or_else(|e| e.into_inner());
            let keys: Vec<(u64, String)> =
                all.keys().filter(|(of, _)| *of == id).cloned().collect();
            keys.iter().filter_map(|key| all.remove(key)).collect()
        };
        for note in held {
            self.as_mut().take_notice(note);
        }
    }

    fn gremlin_notice(self: Pin<&mut Self>, kind: &QString, a: &QString, b: &QString, n: f64) {
        self.take_notice(Notice {
            kind: kind.to_string(),
            a: a.to_string(),
            b: b.to_string(),
            n,
        });
    }

    fn handle_notice(mut self: Pin<&mut Self>, note: Notice) {
        match note.kind.as_str() {
            // device_change_event
            "devices" => self.schedule_reload(),
            // profileChanged: _schedule_reload, then _forget_steps_on_switch
            "profile" => {
                self.as_mut().schedule_reload();
                let Some(be) = backend() else { return };
                let profile = be.profile_id();
                self.rules(|h, _| h.forget_steps_on_switch(profile));
            }
            // configChanged: _schedule_refresh, then _follow_card_sizes
            "config" => {
                self.as_mut().schedule_refresh();
                self.as_mut().follow_view_options();
                self.follow_card_sizes();
            }
            "bindings" => {
                self.rules(|h, be| {
                    h.refresh_targets(&be.wires(), &be.cant_send_bindings());
                    h.refresh_vjoy_states(be.cards());
                });
            }
            "names" => {
                self.rules(|h, be| h.follow_names(be.cards()));
            }
            "files" => self.refresh_inplace(),
            "logical" => self.set_card_photo("logical"),
            "cantsend" => {
                self.rules(|h, be| {
                    h.refresh_cant_send(&be.cant_send_bindings());
                    h.refresh_vjoy_states(be.cards());
                });
            }
            // InputModuleRuntime().event: the newest per device, once per loop turn.
            "joy" => {
                let hid = (!note.n.is_nan()).then_some(note.n as i64);
                let key = core_modules::guid_key(&note.a);
                let first = self
                    .as_mut()
                    .rust_mut()
                    .joy
                    .push(&key, (note.a.clone(), note.b.clone(), hid));
                if first {
                    let handle = self.qt_thread();
                    let _ = handle.queue(|m| m.drain_joy());
                }
            }
            "joy-inline" => {
                let hid = (!note.n.is_nan()).then_some(note.n as i64);
                self.apply_joy(&note.a, &note.b, hid);
            }
            _ => {}
        }
    }

    /// Compact view, Show disconnected and Show devices without a module follow a change made
    /// in Options at once (gripe 18, 01 S44).
    fn follow_view_options(mut self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let now = mw::ViewSnap::read(be.status());
        let step = mw::ViewSnap::follow(self.view_snap, now);
        if self.view_snap.is_none() {
            self.as_mut().rust_mut().view_snap = Some(now);
            return;
        }
        self.as_mut().rust_mut().view_snap = Some(now);
        if step.panes {
            self.as_mut().panes_changed();
        }
        if step.reload {
            self.as_mut().reload_now();
        }
    }

    fn follow_card_sizes(mut self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let sizes = mw::sizes(be.status());
        if self.sizes_snap.as_ref() == Some(&sizes) {
            return;
        }
        self.as_mut().rust_mut().sizes_snap = Some(sizes);
        self.panes_changed();
    }

    fn drain_joy(mut self: Pin<&mut Self>) {
        let items = self.as_mut().rust_mut().joy.drain();
        for (guid, kind, hid) in items {
            self.as_mut().apply_joy(&guid, &kind, hid);
        }
    }

    fn apply_joy(self: Pin<&mut Self>, guid: &str, kind: &str, hid: Option<i64>) {
        let id = self.id;
        self.rules(|h, be| {
            h.apply_joy(
                guid,
                kind,
                hid,
                &|direction| be.last_from_hid(direction),
                &|row: &Card, kind, hid| {
                    be.source_friendly(id, &row.slug, row.raw(), &row.guid, kind, hid)
                },
                &|g, k, i| be.osc_address(g, k, i),
            );
        });
    }

    fn schedule_reload(mut self: Pin<&mut Self>) {
        let n = self.as_mut().rust_mut().reload_timer.start();
        let handle = self.qt_thread();
        let life = epoch();
        clock::program().call_after(
            "Home reload",
            RELOAD_DELAY,
            Box::new(move || {
                if life != epoch() {
                    return;
                }
                let _ = handle.queue(move |mut m| {
                    if m.as_mut().rust_mut().reload_timer.fire(n) {
                        m.reload_now();
                    }
                });
            }),
        );
    }

    fn schedule_refresh(mut self: Pin<&mut Self>) {
        let n = self.as_mut().rust_mut().refresh_timer.start();
        let handle = self.qt_thread();
        let life = epoch();
        clock::program().call_after(
            "Home refresh",
            REFRESH_DELAY,
            Box::new(move || {
                if life != epoch() {
                    return;
                }
                let _ = handle.queue(move |mut m| {
                    if m.as_mut().rust_mut().refresh_timer.fire(n) {
                        m.refresh_inplace();
                    }
                });
            }),
        );
    }

    /// `_poll_dest_last`.
    fn poll_dest_last(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let rows: Vec<(String, String, String)> = self
            .home
            .rows
            .iter()
            .filter(|r| r.direction == "dest")
            .map(|r| (r.slug.clone(), r.raw().to_string(), r.guid.clone()))
            .collect();
        let changed = be.dest_poll(self.id, &rows);
        if changed.is_empty() {
            return;
        }
        self.rules(|h, be| {
            for (slug, kind, hid, friendly) in &changed {
                let Some(idx) = h.rows.iter().position(|r| &r.slug == slug) else {
                    continue;
                };
                let guid = h.rows[idx].guid.clone();
                h.set_last(idx, kind, *hid, friendly, &|| {
                    be.osc_address(&guid, kind, *hid)
                });
            }
        });
    }

    // -- the list --

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.home.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        // The roles: UserRole + 1 .. + 25 (hasPhoto is in the card maps only).
        if !(USER_ROLE + 1..=USER_ROLE + 25).contains(&role) {
            return QVariant::default();
        }
        let Some(card) = self.home.rows.get(row) else {
            return QVariant::default();
        };
        let name = CARD_ROLES[(role - USER_ROLE - 1) as usize];
        let map = self.home.row_map(card);
        map.get(name).map_or_else(QVariant::default, variant_of)
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        role_hash(&CARD_ROLES[..25])
    }

    // -- properties --

    fn get_focused_slug(&self) -> QString {
        qs(&self.home.focus)
    }

    fn get_can_undo(&self) -> bool {
        self.home.can_undo()
    }

    fn get_can_redo(&self) -> bool {
        self.home.can_redo()
    }

    fn get_compact_view(&self) -> bool {
        backend().is_some_and(|be| self.home.compact_view(be.status()))
    }

    fn get_show_disconnected(&self) -> bool {
        // On until the user turns it off, as the setting's default.
        backend().is_none_or(|be| self.home.show_disconnected(be.status()))
    }

    fn get_split_mode(&self) -> QString {
        backend().map_or_else(|| qs("none"), |be| qs(&self.home.split_mode(be.status())))
    }

    fn get_split_ratio(&self) -> f64 {
        backend().map_or(0.5, |be| self.home.split_ratio(be.status()))
    }

    // -- slots --

    fn reload(self: Pin<&mut Self>) {
        self.reload_now();
    }

    fn set_focus(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, _| h.set_focus(&slug));
    }

    fn axis_short(&self, number: i32) -> QString {
        backend().map_or_else(QString::default, |be| qs(&be.axis_short(i64::from(number))))
    }

    fn view_config_json(&self, device_name: &QString, guid: &QString) -> QString {
        let Some(be) = backend() else {
            return QString::default();
        };
        let name = device_name.to_string();
        let doc = if name.is_empty() {
            Map::new()
        } else {
            be.view_doc(&name, &guid.to_string())
        };
        qs(&mw::view_config_json(Some(&doc)))
    }

    fn save_view_config(
        mut self: Pin<&mut Self>,
        device_name: &QString,
        guid: &QString,
        json_text: &QString,
    ) -> bool {
        let Some(be) = backend() else { return false };
        let name = gremlin_core::pytext::strip(&device_name.to_string()).to_string();
        if name.is_empty() {
            return false;
        }
        let text = json_text.to_string();
        if mw::parse_view_incoming(&text).is_none() {
            return false;
        }
        let Some(path) = be.save_view(&name, &guid.to_string(), &text) else {
            return false;
        };
        self.as_mut().view_changed();
        plog(be.as_ref(), "save view ok", &[("path", str_repr(&path))]);
        self.as_mut().rust_mut().last_saved_path = path;
        true
    }

    fn last_saved_path(&self) -> QString {
        qs(&self.last_saved_path)
    }

    fn other_dest_views(&self, current_name: &QString) -> QString {
        qs(&self.home.other_dest_views(&current_name.to_string()))
    }

    fn ignore_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.ignore_slug(be.status(), &slug));
    }

    fn hide_selected(self: Pin<&mut Self>, slugs_csv: &QString) {
        let csv = slugs_csv.to_string();
        self.rules(|h, be| h.hide_selected(be.status(), &csv));
    }

    fn unignore_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.unignore_slug(be.status(), &slug));
    }

    fn unignore_all(self: Pin<&mut Self>) {
        self.rules(|h, be| h.unignore_all(be.status()));
    }

    fn hidden_list(&self) -> QList<QVariant> {
        backend().map_or_else(QList::default, |be| {
            strings_list(&self.home.hidden_list(be.status()))
        })
    }

    fn hidden_cards(&self) -> QList<QVariant> {
        let Some(be) = backend() else {
            return QList::default();
        };
        let items: Vec<Value> = self
            .home
            .hidden_cards(be.status())
            .into_iter()
            .map(|(slug, name)| json!({"slug": slug, "name": name}))
            .collect();
        list_of(&items)
    }

    /// `dropSlugBefore`: the unstack's reload runs before the move reads the cards.
    fn drop_slug_before(mut self: Pin<&mut Self>, slug: &QString, before_slug: &QString) {
        let (slug, before) = (slug.to_string(), before_slug.to_string());
        let Some(open) = self
            .as_mut()
            .rules(|h, be| h.open_step(be.status(), "Move Card", false, None))
        else {
            return;
        };
        self.as_mut()
            .rules(|h, be| h.unstack_slug(be.status(), &slug));
        self.as_mut()
            .rules(|h, be| h.move_slug_before(be.status(), &slug, &before));
        self.rules(|h, be| h.close_step(be.status(), open));
    }

    fn model_id(&self) -> f64 {
        self.id as f64
    }

    fn step_labels(&self) -> QVariant {
        let labels = json!({
            "undo": self.home.undo_labels(),
            "redo": self.home.redo_labels(),
        });
        variant_of(&labels)
    }

    fn visible_count(&self) -> i32 {
        self.home.visible_count() as i32
    }

    fn undo(self: Pin<&mut Self>) {
        self.rules(|h, be| h.undo(be.status()));
    }

    fn redo(self: Pin<&mut Self>) {
        self.rules(|h, be| h.redo(be.status()));
    }

    fn forget_steps(self: Pin<&mut Self>) {
        self.rules(|h, _| h.forget_steps());
    }

    fn begin_divider(self: Pin<&mut Self>) {
        self.rules(|h, be| h.begin_divider(be.status()));
    }

    fn end_divider(self: Pin<&mut Self>, ratio: f64) {
        self.rules(|h, be| h.end_divider(be.status(), ratio));
    }

    fn set_compact_view(self: Pin<&mut Self>, compact: bool) {
        self.rules(|h, be| h.set_compact_view(be.status(), compact));
    }

    fn set_show_disconnected(self: Pin<&mut Self>, on: bool) {
        self.rules(|h, be| h.set_show_disconnected(be.status(), on));
    }

    fn set_split_mode(self: Pin<&mut Self>, mode: &QString) {
        let mode = mode.to_string();
        self.rules(|h, be| h.set_split_mode(be.status(), &mode));
    }

    fn set_split_ratio(self: Pin<&mut Self>, ratio: f64) {
        self.rules(|h, be| h.set_split_ratio(be.status(), ratio));
    }

    fn pile_leaders(&self, direction: &QString) -> QList<QVariant> {
        backend().map_or_else(QList::default, |be| {
            strings_list(&self.home.pile_leaders(be.status(), &direction.to_string()))
        })
    }

    fn pile_members(&self, leader: &QString) -> QList<QVariant> {
        backend().map_or_else(QList::default, |be| {
            strings_list(&self.home.pile_members(be.status(), &leader.to_string()))
        })
    }

    fn card_width(&self, slug: &QString) -> i32 {
        self.card_side(&slug.to_string(), true)
    }

    fn card_height(&self, slug: &QString) -> i32 {
        self.card_side(&slug.to_string(), false)
    }

    /// `cardWidth` / `cardHeight`: `int(_sizes().get(slug, (0, 0))[i])` through a Qt `int`
    /// result. A saved size past 32 bits raised in PySide's conversion (OverflowError and its
    /// warning on stderr, an error in the QML call): the same here.
    fn card_side(&self, slug: &str, width: bool) -> i32 {
        let Some(be) = backend() else { return 0 };
        let Some((w, h)) = mw::sizes(be.status()).get(slug) else {
            return 0;
        };
        let side = if width { w } else { h };
        if let Some(n) = side.as_i64().and_then(|n| i32::try_from(n).ok()) {
            return n;
        }
        be.slot_overflow(&side.text(), side.as_i64().is_none());
        qobject::modules_throw(self);
        0
    }

    fn set_pile_size(self: Pin<&mut Self>, slug: &QString, width: i32, height: i32) {
        let slug = slug.to_string();
        self.rules(|h, be| {
            h.set_pile_size(be.status(), &slug, i64::from(width), i64::from(height))
        });
    }

    fn reset_card_size(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.reset_card_size(be.status(), &slug));
    }

    fn reset_selected_sizes(self: Pin<&mut Self>, slugs_csv: &QString) {
        let csv = slugs_csv.to_string();
        self.rules(|h, be| h.reset_selected_sizes(be.status(), &csv));
    }

    fn clear_card_settings(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.clear_card_settings(be.status(), &slug));
    }

    fn reset_all_card_sizes(self: Pin<&mut Self>) {
        self.rules(|h, be| h.reset_all_card_sizes(be.status()));
    }

    fn stack_selected(self: Pin<&mut Self>, leader: &QString, slugs_csv: &QString) {
        let (leader, csv) = (leader.to_string(), slugs_csv.to_string());
        self.rules(|h, be| h.stack_selected(be.status(), &leader, &csv));
    }

    fn unstack_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.unstack_slug(be.status(), &slug));
    }

    fn unstack_all(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.unstack_all(be.status(), &slug));
    }

    fn raise_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.raise_slug(be.status(), &slug));
    }

    fn card_map(&self, slug: &QString) -> QVariant {
        QVariant::from(&map_of(&self.home.card_map(&slug.to_string())))
    }

    /// The device's card, also while its card isn't on Home (03 S150); {} when it has none.
    fn card_for_guid(&self, guid: &QString) -> QVariant {
        let map = backend()
            .map(|be| self.home.card_for_guid(be.cards(), &guid.to_string()))
            .unwrap_or_default();
        QVariant::from(&map_of(&map))
    }

    /// `setCardImage`.
    fn set_card_image(mut self: Pin<&mut Self>, slug: &QString, file_url: &QString) -> bool {
        let Some(be) = backend() else { return false };
        let (slug, url) = (slug.to_string(), file_url.to_string());
        if slug != "logical" {
            let Some(row) = self.image_row(&slug) else {
                return false;
            };
            if !be.local_file(&url) {
                return false;
            }
            let name = row.raw().to_string();
            let label = if be.has_image(&row) {
                "Change Device Image"
            } else {
                "Add Device Image"
            };
            let done = self
                .as_mut()
                .rules(|h, be| {
                    h.step(
                        be.status(),
                        label,
                        false,
                        Some((&slug, &name, &row.guid)),
                        |_| be.set_device_image(&name, &row.guid, &url),
                    )
                })
                .unwrap_or(false);
            self.set_card_photo(&slug);
            return done;
        }
        if be.logical_damaged() {
            return false;
        }
        let label = if be.logical_has_photo() {
            "Change Device Image"
        } else {
            "Add Device Image"
        };
        let done = self
            .as_mut()
            .rules(|h, be| {
                h.step(be.status(), label, true, None, |_| {
                    be.set_logical_image(&url)
                })
            })
            .unwrap_or(false);
        if !done {
            return false;
        }
        self.set_card_photo(&slug);
        true
    }

    /// `removeCardImage`.
    fn remove_card_image(mut self: Pin<&mut Self>, slug: &QString) -> bool {
        let Some(be) = backend() else { return false };
        let slug = slug.to_string();
        if slug != "logical" {
            let Some(row) = self.image_row(&slug) else {
                return false;
            };
            let name = row.raw().to_string();
            let done = self
                .as_mut()
                .rules(|h, be| {
                    h.step(
                        be.status(),
                        "Remove Device Image",
                        false,
                        Some((&slug, &name, &row.guid)),
                        |_| be.remove_device_image(&name, &row.guid),
                    )
                })
                .unwrap_or(false);
            self.set_card_photo(&slug);
            return done;
        }
        if be.logical_damaged() {
            return false;
        }
        let done = self
            .as_mut()
            .rules(|h, be| {
                h.step(be.status(), "Remove Device Image", true, None, |_| {
                    be.remove_logical_image()
                })
            })
            .unwrap_or(false);
        if !done {
            return false;
        }
        self.set_card_photo(&slug);
        true
    }

    /// `_image_row`.
    fn image_row(&self, slug: &str) -> Option<Card> {
        self.home
            .rows
            .iter()
            .find(|r| r.slug == slug)
            .filter(|r| mw::takes_image(r))
            .cloned()
    }

    fn shown_name(&self, guid: &QString, raw_name: &QString) -> QString {
        qs(&self
            .home
            .shown_name(&guid.to_string(), &raw_name.to_string()))
    }

    fn bound_line(self: Pin<&mut Self>, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self
            .rules(|h, be| h.bound_line(be.cards(), &name))
            .unwrap_or_else(|| "Driven by: [nothing]".to_string()))
    }

    fn first_card_map(&self, direction: &QString) -> QVariant {
        QVariant::from(&map_of(&self.home.first_card_map(&direction.to_string())))
    }

    fn focused_card_map(&self) -> QVariant {
        QVariant::from(&map_of(&self.home.focused_card_map()))
    }

    fn notify_claims(self: Pin<&mut Self>) {
        self.refresh_inplace();
    }

    fn store(&self, name: &str, args: &[&str]) -> Value {
        backend().map_or(Value::Null, |be| be.store_call(name, args))
    }

    fn store_text(&self, name: &str, args: &[&str]) -> String {
        match self.store(name, args) {
            Value::String(s) => s,
            _ => String::new(),
        }
    }

    fn module_file_names(&self, guid: &QString, device_name: &QString) -> QList<QVariant> {
        let name = device_name.to_string();
        if name.is_empty() {
            return QList::default();
        }
        match self.store("module_file_names", &[&name, &guid.to_string()]) {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        }
    }

    fn module_file_for(&self, guid: &QString, device_name: &QString) -> QString {
        let name = device_name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        qs(&self.store_text("module_file_for", &[&name, &guid.to_string()]))
    }

    fn device_id_for(&self, guid: &QString, device_name: &QString) -> QString {
        let name = device_name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        qs(&self.store_text("id_key", &[&name, &guid.to_string()]))
    }

    fn maps_folder_url(&self) -> QString {
        qs(&self.store_text("maps_folder_url", &[]))
    }

    fn imported_folder_url(&self, guid: &QString, device_name: &QString) -> QString {
        qs(&self.store_text(
            "imported_folder_url",
            &[&device_name.to_string(), &guid.to_string()],
        ))
    }

    fn module_file_exists(&self, guid: &QString, device_name: &QString) -> bool {
        let name = device_name.to_string();
        if name.is_empty() {
            return false;
        }
        self.store("module_file_exists", &[&name, &guid.to_string()]) == Value::Bool(true)
    }

    /// After an import or its Undo: `signal.configChanged`, then the cards read again.
    fn after_store_change(mut self: Pin<&mut Self>) {
        self.as_mut().run(vec![Effect::ConfigChanged]);
        self.refresh_inplace();
    }

    fn import_module_file(
        self: Pin<&mut Self>,
        guid: &QString,
        device_name: &QString,
        file_name: &QString,
        direction: &QString,
    ) -> QString {
        let message = self.store_text(
            "import_module_file",
            &[
                &device_name.to_string(),
                &guid.to_string(),
                &file_name.to_string(),
                &direction.to_string(),
            ],
        );
        if message.starts_with("Imported ") {
            self.after_store_change();
        }
        qs(&message)
    }

    fn import_can_undo(&self, guid: &QString, device_name: &QString) -> bool {
        self.store(
            "import_can_undo",
            &[&device_name.to_string(), &guid.to_string()],
        ) == Value::Bool(true)
    }

    fn import_can_undo_any(&self) -> bool {
        self.import_can_undo(&QString::default(), &QString::default())
    }

    fn drop_import_undo_any(&self) {
        self.drop_import_undo(&QString::default(), &QString::default());
    }

    fn undo_last_import_any(self: Pin<&mut Self>) -> QString {
        self.undo_last_import(&QString::default(), &QString::default())
    }

    fn drop_import_undo(&self, guid: &QString, device_name: &QString) {
        self.store(
            "drop_import_undo",
            &[&device_name.to_string(), &guid.to_string()],
        );
    }

    fn undo_last_import(self: Pin<&mut Self>, guid: &QString, device_name: &QString) -> QString {
        let message = self.store_text(
            "undo_last_import",
            &[&device_name.to_string(), &guid.to_string()],
        );
        if message.starts_with("Undone") {
            self.after_store_change();
        }
        qs(&message)
    }

    fn delete_preview(&self, device_name: &QString, guid: &QString) -> QString {
        qs(&self.store_text(
            "delete_preview",
            &[&device_name.to_string(), &guid.to_string()],
        ))
    }

    /// `deleteDevice`: the card's layout goes (not a Home step), the list is read again, and a
    /// card that is gone leaves the card order.
    fn delete_device(mut self: Pin<&mut Self>, device_name: &QString, guid: &QString) -> QString {
        let name = device_name.to_string();
        let raw = self.store_text("delete_device", &[&name, &guid.to_string()]);
        let Ok(data) = gremlin_core::pyjson::parse(&raw) else {
            return qs(&raw);
        };
        if !data.get("ok").is_some_and(mw::truthy) {
            return qs(&raw);
        }
        let Some(be) = backend() else {
            return qs(&raw);
        };
        let slug = be.card_key(&name);
        if data.get("stub").is_some_and(mw::truthy) {
            mw::remember_stub(be.status(), &slug);
        }
        self.as_mut()
            .rules(|h, be| h.clear_card_settings_inner(be.status(), &slug));
        if self.home.focus == slug {
            self.as_mut().rust_mut().home.focus.clear();
        }
        self.as_mut().reload_now();
        if !self.home.rows.iter().any(|r| r.slug == slug) {
            let order = mw::order_slugs(be.status());
            if order.contains(&slug) {
                let left: Vec<String> = order.into_iter().filter(|s| *s != slug).collect();
                mw::set_order(be.status(), &left);
            }
        }
        qs(&raw)
    }

    fn start_fresh(mut self: Pin<&mut Self>, device_name: &QString, guid: &QString) -> QString {
        let copy = self.store_text(
            "start_fresh",
            &[&device_name.to_string(), &guid.to_string()],
        );
        if copy.is_empty() {
            return QString::default();
        }
        self.as_mut().run(vec![Effect::ConfigChanged]);
        self.reload_now();
        qs(&copy)
    }

    fn delete_module_file(self: Pin<&mut Self>, guid: &QString, device_name: &QString) -> QString {
        let message = self.store_text(
            "delete_module_file",
            &[&device_name.to_string(), &guid.to_string()],
        );
        if message.is_empty() {
            self.after_store_change();
        }
        qs(&message)
    }
}

// ---- CardSizes ---------------------------------------------------------------------------------

/// Rust state behind `CardSizes` (none).
#[derive(Default)]
pub struct CardSizesRust;

impl qobject::CardSizes {
    /// `reset_all_card_sizes`.
    fn reset_all(&self) {
        let Some(be) = backend() else { return };
        for effect in mw::reset_all_card_sizes(be.status()) {
            if effect == Effect::ConfigChanged {
                be.config_changed();
            }
        }
    }
}

// ---- ModuleFileWatch ---------------------------------------------------------------------------

/// Rust state behind `ModuleFileWatch`: path -> ((mtime_ns, size), parts).
#[derive(Default)]
pub struct ModuleFileWatchRust {
    id: u64,
    seen: BTreeMap<String, ((i64, i64), String)>,
}

impl cxx_qt::Initialize for qobject::ModuleFileWatch {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        self.as_mut().rust_mut().id = id;
        qobject::register_watch(&self, id);
        LIVE_WATCH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
    }
}

impl qobject::ModuleFileWatch {
    fn take_notice(self: Pin<&mut Self>, note: Notice) {
        if note.kind == "files" {
            self.changed();
        }
    }

    fn gremlin_notice(self: Pin<&mut Self>, kind: &QString, a: &QString, b: &QString, n: f64) {
        self.take_notice(Notice {
            kind: kind.to_string(),
            a: a.to_string(),
            b: b.to_string(),
            n,
        });
    }

    fn map_parts(mut self: Pin<&mut Self>, device_name: &QString, guid: &QString) -> QString {
        let (name, guid) = (device_name.to_string(), guid.to_string());
        if name.is_empty() {
            return QString::default();
        }
        let Some(be) = backend() else {
            return QString::default();
        };
        let (path, stamp) = be.module_stamp(&name, &guid);
        let Some(stamp) = stamp else {
            self.as_mut().rust_mut().seen.remove(&path);
            return QString::default();
        };
        if let Some((seen, parts)) = self.seen.get(&path) {
            if *seen == stamp {
                return qs(parts);
            }
        }
        let doc = be.read_doc(&name, &guid);
        let parts = mw::map_parts(doc.as_ref());
        self.as_mut()
            .rust_mut()
            .seen
            .insert(path, (stamp, parts.clone()));
        qs(&parts)
    }

    fn device_id_for(&self, device_name: &QString, guid: &QString) -> QString {
        let name = device_name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        backend().map_or_else(QString::default, |be| {
            match be.store_call("id_key", &[&name, &guid.to_string()]) {
                Value::String(s) => qs(&s),
                _ => QString::default(),
            }
        })
    }
}

// ---- DriverInputModel --------------------------------------------------------------------------

/// Rust state behind `DriverInputModel`.
pub struct DriverInputModelRust {
    id: u64,
    input: Input,
    gate: Gate<(usize, Notice)>,
}

impl Default for DriverInputModelRust {
    fn default() -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
            input: Input::new(),
            gate: Gate::default(),
        }
    }
}

impl cxx_qt::Initialize for qobject::DriverInputModel {
    fn initialize(self: Pin<&mut Self>) {
        let id = self.id;
        qobject::register_input(&self, id);
        LIVE_INPUT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
    }
}

/// A joystick event as Python sends it (JSON): see `rust_install._joy_event`.
fn joy_of(spec: &Value) -> JoyEvent {
    JoyEvent {
        synthetic: spec["synthetic"].as_bool().unwrap_or(false),
        event_type: match spec["type"].as_str().unwrap_or("") {
            "axis" => JoyType::Axis,
            "hat" => JoyType::Hat,
            "button" => JoyType::Button,
            _ => JoyType::Other,
        },
        value: match &spec["value"] {
            Value::Null => JoyValue::None,
            Value::Number(n) => JoyValue::Num(n.as_f64().unwrap_or(0.0)),
            Value::Array(a) if a.len() == 2 => {
                JoyValue::Pair(a[0].as_i64().unwrap_or(1), a[1].as_i64().unwrap_or(1))
            }
            Value::String(t) => JoyValue::Text(t.clone()),
            // Something float() and the hat check can't read: not at rest, not a number.
            _ => JoyValue::Text("?".into()),
        },
        is_pressed: spec["is_pressed"].as_bool(),
        identifier: spec["identifier"].as_i64(),
    }
}

impl qobject::DriverInputModel {
    fn rules<R>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut Input, &dyn ModulesBackend) -> R,
    ) -> Option<R> {
        let be = backend()?;
        self.as_mut().rust_mut().gate.hold();
        let out = {
            let mut st = self.as_mut().rust_mut();
            f(&mut st.input, be.as_ref())
        };
        let waiting = self.as_mut().rust_mut().gate.release();
        let effects = self.as_mut().rust_mut().input.take_effects();
        // Record and replay: each notice at the point among the effects where it came,
        // where Python's nested handler ran.
        for step in interleave(effects, waiting) {
            match step {
                Step::Effect(effect) => self.as_mut().run(vec![effect]),
                Step::Notice(note) => self.as_mut().handle_notice(note),
            }
        }
        Some(out)
    }

    fn run(mut self: Pin<&mut Self>, effects: Vec<din::Effect>) {
        for effect in effects {
            match effect {
                din::Effect::BeginReset => self.as_mut().begin_reset_model(),
                din::Effect::EndReset => self.as_mut().end_reset_model(),
                din::Effect::Changed => self.as_mut().changed(),
                din::Effect::UserEdited => self.as_mut().user_edited(),
                din::Effect::UndoChanged => self.as_mut().undo_changed(),
                din::Effect::RowActivated(row) => self.as_mut().row_activated(row as i32),
                din::Effect::DataChanged { first, last, roles } => {
                    let a = self.index(first as i32, 0, &QModelIndex::default());
                    let b = self.index(last as i32, 0, &QModelIndex::default());
                    self.as_mut().data_changed(&a, &b, &roles_list(&roles));
                }
                din::Effect::RowInserted(at) => {
                    // The row is in already: Qt hears of it as one insert at the end.
                    self.as_mut()
                        .begin_insert_rows(&QModelIndex::default(), at as i32, at as i32);
                    self.as_mut().end_insert_rows();
                }
            }
        }
    }

    fn take_notice(mut self: Pin<&mut Self>, note: Notice) {
        let at = self.input.effect_count();
        if let Some((_, note)) = self.as_mut().rust_mut().gate.arrive((at, note)) {
            self.handle_notice(note);
        }
    }

    fn gremlin_notice(self: Pin<&mut Self>, kind: &QString, a: &QString, b: &QString, n: f64) {
        self.take_notice(Notice {
            kind: kind.to_string(),
            a: a.to_string(),
            b: b.to_string(),
            n,
        });
    }

    fn handle_notice(self: Pin<&mut Self>, note: Notice) {
        match note.kind.as_str() {
            "devices" => self.device_list_changed(),
            "joy" => {
                if let Ok(spec) = serde_json::from_str::<Value>(&note.a) {
                    self.on_joy(&spec);
                }
            }
            "key" => {
                if let Ok(spec) = serde_json::from_str::<Value>(&note.a) {
                    self.on_key(&spec);
                }
            }
            _ => {}
        }
    }

    /// `_device_list_changed`.
    fn device_list_changed(mut self: Pin<&mut Self>) {
        let action = self.as_mut().rules(|m, be| {
            let name = m.device_name.clone();
            m.device_list_changed(&|g| be.device_connected(g, &name))
        });
        if let Some(DeviceListAction::Merge { guid, device_name }) = action {
            // Plugged in while the setup is open: the live list joins the work on screen.
            self.rules(|m, be| {
                let claim = Claim::read(&be.open_module(&device_name, &guid));
                if let Some(info) = be.device_info(&guid, &device_name) {
                    m.merge_live(&info, &claim);
                }
            });
        }
    }

    /// `_on_joy`.
    fn on_joy(mut self: Pin<&mut Self>, spec: &Value) {
        if self.input.rows.is_empty() {
            return;
        }
        let event = joy_of(spec);
        if event.synthetic {
            return;
        }
        let Some(be) = backend() else { return };
        let event_guid = spec["device_guid"].as_str().unwrap_or("").to_string();
        let (guid, name) = (self.input.guid.clone(), self.input.device_name.clone());
        let Some(now) = be.same_device(&event_guid, &guid, &name) else {
            return;
        };
        self.as_mut().rust_mut().input.guid = now;
        if let Some((kind, hid)) = din::joy_press(&event) {
            self.rules(|m, _| m.mark_pressed(kind, hid));
        }
    }

    /// `_on_key`.
    fn on_key(self: Pin<&mut Self>, spec: &Value) {
        if !self.input.is_keyboard() {
            return;
        }
        if spec["synthetic"].as_bool().unwrap_or(false) {
            return;
        }
        if spec["is_pressed"].as_bool() == Some(false) {
            return;
        }
        let Some(be) = backend() else { return };
        if be.typing_in_a_text_box() {
            return;
        }
        let ident = match spec["identifier"].as_array() {
            Some(pair) if pair.len() >= 2 => {
                match (
                    pair[0].as_i64(),
                    pair[1].as_bool().or(pair[1].as_i64().map(|v| v != 0)),
                ) {
                    (Some(scan), Some(ext)) => Some((scan, ext)),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some((scan, ext)) = ident else { return };
        let label = be
            .key_from_code(scan, ext)
            .map_or_else(|| format!("Key {scan}"), |k| k.name);
        self.rules(|m, _| m.key_pressed(scan, ext, &label));
    }

    /// `loadDevice`.
    fn load(self: Pin<&mut Self>, guid: &str, device_name: &str) {
        self.rules(|m, be| {
            m.begin_load(guid, device_name);
            let doc = if device_name.is_empty() {
                None
            } else {
                Some(be.open_module(device_name, guid))
            };
            let claim = doc.as_ref().map(Claim::read).unwrap_or_default();
            if doc.is_none() {
                plog(
                    be,
                    "open module",
                    &[
                        ("name", str_repr(device_name)),
                        ("guid", str_repr(guid)),
                        ("buttons", "[]".into()),
                        ("axes", "[]".into()),
                        ("hats", "[]".into()),
                        ("friendly", "[]".into()),
                    ],
                );
            }
            let info = if guid.is_empty() {
                None
            } else {
                be.device_info(guid, device_name)
            };
            if m.is_keyboard() {
                let listed = be.keyboard_listed();
                let saved: Vec<i64> = claim.keys.iter().map(|k| i64::from(*k)).collect();
                let order = be.set_order(&saved);
                let rows =
                    din::keyboard_rows(&claim, &listed, &order, &|s, e| be.key_from_code(s, e));
                m.set_rows(rows);
                return;
            }
            if m.is_osc() {
                let rows = din::osc_rows(&be.osc_items(), &claim);
                m.set_rows(rows);
                return;
            }
            m.load_device(info.as_ref(), &claim, &|g, n| be.device_connected(g, n));
        });
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.input.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        let Some(r) = self.input.rows.get(row) else {
            return QVariant::default();
        };
        let Some(name) = usize::try_from(role - USER_ROLE - 1)
            .ok()
            .and_then(|i| din::ROLES.get(i))
        else {
            return QVariant::default();
        };
        variant_of(&r.value(name))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        role_hash(&din::ROLES)
    }

    fn get_can_undo(&self) -> bool {
        self.input.can_undo()
    }

    fn get_can_redo(&self) -> bool {
        self.input.can_redo()
    }

    fn get_not_connected(&self) -> bool {
        self.input.shows_not_connected()
    }

    fn get_list_complete(&self) -> bool {
        self.input.list_complete
    }

    fn get_is_osc(&self) -> bool {
        self.input.is_osc()
    }

    fn load_device(self: Pin<&mut Self>, guid: &QString, device_name: &QString) {
        self.load(&guid.to_string(), &device_name.to_string());
    }

    fn undo(self: Pin<&mut Self>) {
        self.rules(|m, _| m.undo());
    }

    fn redo(self: Pin<&mut Self>) {
        self.rules(|m, _| m.redo());
    }

    fn set_claimed(self: Pin<&mut Self>, index: i32, claimed: bool) {
        self.rules(|m, _| m.set_claimed(i64::from(index), claimed));
    }

    fn set_all_claimed(self: Pin<&mut Self>, claimed: bool) {
        self.rules(|m, _| m.set_all_claimed(claimed));
    }

    fn set_friendly(self: Pin<&mut Self>, index: i32, name: &QString) {
        let name = name.to_string();
        self.rules(|m, _| m.set_friendly(i64::from(index), &name));
    }

    fn mark_pressed(self: Pin<&mut Self>, kind: &QString, hw_id: i32) {
        let kind = kind.to_string();
        self.rules(|m, _| m.mark_pressed(&kind, i64::from(hw_id)));
    }

    fn save_blocked_reason(&self) -> QString {
        qs(self.input.save_blocked_reason())
    }

    fn last_saved_path(&self) -> QString {
        qs(&self.input.last_saved_path)
    }

    fn save_claim_image(
        self: Pin<&mut Self>,
        device_name: &QString,
        direction: &QString,
        image: &QString,
    ) -> bool {
        self.save_claim(device_name, direction, image, false)
    }

    fn save_claim_plain(self: Pin<&mut Self>, device_name: &QString, direction: &QString) -> bool {
        self.save_claim(device_name, direction, &QString::default(), false)
    }

    /// `saveClaim`.
    fn save_claim(
        mut self: Pin<&mut Self>,
        device_name: &QString,
        direction: &QString,
        image: &QString,
        remove_image: bool,
    ) -> bool {
        let Some(be) = backend() else { return false };
        let be = be.as_ref();
        let (device_name, direction) = (device_name.to_string(), direction.to_string());
        if !self.input.save_blocked_reason().is_empty() {
            plog(
                be,
                "save claim refused",
                &[
                    ("name", str_repr(&device_name)),
                    ("reason", str_repr(self.input.save_blocked_reason())),
                ],
            );
            return false;
        }
        let name = if device_name.is_empty() {
            self.input.device_name.clone()
        } else {
            device_name.clone()
        };
        let guid = self.input.guid.clone();
        let path = match be.claim_path(&name, &guid) {
            Ok(path) => path,
            Err(error) => {
                plog(
                    be,
                    "save claim failed",
                    &[("name", str_repr(&name)), ("error", error)],
                );
                return false;
            }
        };
        let photo = gremlin_core::pytext::strip(&image.to_string()).to_string();
        let input = self.input.save_input();
        let edited: Vec<Value> = input.edited.iter().map(|(k, _)| json!(k)).collect();
        plog(
            be,
            "save claim",
            &[
                ("name", str_repr(&name)),
                ("guid", str_repr(&guid)),
                ("direction", str_repr(&direction)),
                ("path", str_repr(&path)),
                ("buttons", ints_repr(&input.buttons)),
                ("axes", ints_repr(&input.axes)),
                ("hats", ints_repr(&input.hats)),
                ("names_edited", value_repr(&Value::Array(edited))),
            ],
        );
        let args = json!({
            "name": name,
            "guid": guid,
            "direction": direction,
            "path": path,
            "photo": photo,
            "remove_image": remove_image,
            "keyboard": self.input.is_keyboard(),
            "input": save_input_json(&input),
        });
        let Some((written, size)) = be.write_claim(&args) else {
            return false;
        };
        if let Some(field) = din::claim_mismatch(&written, &input) {
            let wrote = match field {
                "buttons" => &input.buttons,
                "axes" => &input.axes,
                _ => &input.hats,
            };
            let read = written
                .get("claim")
                .filter(|c| c.is_object())
                .and_then(|c| c.get(field))
                .cloned()
                .unwrap_or(Value::Null);
            plog(
                be,
                "save claim mismatch",
                &[
                    ("path", str_repr(&path)),
                    ("field", str_repr(field)),
                    ("wrote", ints_repr(wrote)),
                    ("read", value_repr(&read)),
                ],
            );
            return false;
        }
        be.config_changed();
        plog(
            be,
            "save claim ok",
            &[("path", str_repr(&path)), ("bytes", size.to_string())],
        );
        self.as_mut().rust_mut().input.last_saved_path = path;
        true
    }
}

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
