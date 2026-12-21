// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer's four QML types (02 S122), made by QML (`import Gremlin.Backend`):
//! `ModulePairDeviceModel`, `ModulePairAxisModel`, `ModulePairButtonModel` and
//! `PairLiveThrottle`. Moved from `gremlin/ui/module_pairing.py` and `gremlin/ui/pair_live.py`
//! under the same QML names; the rules are in [`crate::input_viewer_window`] and the program's side
//! is its `ViewerBackend` (`_ViewerBackend` in `gremlin/ui/rust_install.py`).
//!
//! Python tells the models when something changed: `gremlin_ui.viewer_notice(kind)` for the
//! signal hub's notices and the device change, and `gremlin_ui.viewer_event(...)` for each
//! input module event. They reach the models as Python's bound-slot connections did: a direct
//! call on the models' thread, queued from another thread (`input_viewer.cpp`). Timers are
//! program-clock timers (the 50 ms axis repaint step and vJoy poll) that queue onto the
//! model's thread; no Rust lock is held while Python is called.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]
#![allow(clippy::too_many_arguments)]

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
        include!("gremlin_ui_input_viewer.h");
        include!("gremlin_ui_seen.h");

        /// Tests: "" when live values stop and come back with a window (`seen.cpp`).
        #[cxx_name = "gremlin_ui_sight_check"]
        fn sight_check() -> QString;

        #[cxx_name = "gremlin_ui_viewer_register_editor_devices"]
        fn viewer_register_editor_devices(model: &ViewerDeviceModel);
        #[cxx_name = "gremlin_ui_viewer_register_claimed"]
        fn viewer_register_claimed(model: &ModuleClaimedInputModel);
        #[cxx_name = "gremlin_ui_viewer_register_state"]
        fn viewer_register_state(model: &DeviceLiveState);
        /// An input module event to every `DeviceLiveState`.
        #[cxx_name = "gremlin_ui_viewer_live_event"]
        fn viewer_live_event(
            device_key: &QString,
            device_uuid: &QString,
            kind: &QString,
            identifier: &QString,
            number_kind: &QString,
            number: f64,
            number_error: &QString,
            value: f64,
            has_value: bool,
            pressed: bool,
            hat_x: i32,
            hat_y: i32,
            queued: bool,
        );
        /// A Run started or stopped.
        #[cxx_name = "gremlin_ui_viewer_run"]
        fn viewer_run(queued: bool);

        /// Lists a model for notices and events (`input_viewer.cpp`).
        #[cxx_name = "gremlin_ui_viewer_register_devices"]
        fn viewer_register_devices(model: &ModulePairDeviceModel);
        #[cxx_name = "gremlin_ui_viewer_register_axes"]
        fn viewer_register_axes(model: &ModulePairAxisModel);
        #[cxx_name = "gremlin_ui_viewer_register_buttons"]
        fn viewer_register_buttons(model: &ModulePairButtonModel);
        #[cxx_name = "gremlin_ui_viewer_live_seen"]
        fn viewer_live_seen(model: &PairLiveThrottle) -> bool;
        #[cxx_name = "gremlin_ui_viewer_state_seen"]
        fn viewer_state_seen(model: &DeviceLiveState) -> bool;
        #[cxx_name = "gremlin_ui_viewer_register_live"]
        fn viewer_register_live(model: &PairLiveThrottle);
        /// A notice to the models' slots, as Python's connections took it.
        #[cxx_name = "gremlin_ui_viewer_notice"]
        fn viewer_notice(notice: i32);
        /// An input module event to every `PairLiveThrottle`.
        #[cxx_name = "gremlin_ui_viewer_event"]
        fn viewer_event(
            device_key: &QString,
            kind: &QString,
            identifier: &QString,
            value: f64,
            has_value: bool,
            pressed: i32,
            hat: &QString,
            hat_a: f64,
            hat_b: f64,
            queued: bool,
        );
    }

    // The list of source modules with vJoy wires.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        type ModulePairDeviceModel = super::ModulePairDeviceModelRust;

        #[qsignal]
        fn count_changed(self: Pin<&mut ModulePairDeviceModel>);

        #[cxx_override]
        fn row_count(self: &ModulePairDeviceModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ModulePairDeviceModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ModulePairDeviceModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn reload(self: Pin<&mut ModulePairDeviceModel>);
    }

    // One card's mapped axes.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(QString, device_name, READ, WRITE = set_device_name, NOTIFY = device_name_changed)]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        type ModulePairAxisModel = super::ModulePairAxisModelRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut ModulePairAxisModel>);

        #[qsignal]
        fn device_name_changed(self: Pin<&mut ModulePairAxisModel>);

        #[qsignal]
        fn count_changed(self: Pin<&mut ModulePairAxisModel>);

        #[cxx_override]
        fn row_count(self: &ModulePairAxisModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ModulePairAxisModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ModulePairAxisModel) -> QHash_i32_QByteArray;

        fn set_guid(self: Pin<&mut ModulePairAxisModel>, guid: &QString);

        fn set_device_name(self: Pin<&mut ModulePairAxisModel>, name: &QString);

        /// Python's `_reload` slot.
        #[qinvokable]
        #[cxx_name = "_reload"]
        fn reload(self: Pin<&mut ModulePairAxisModel>);

        /// Python's `_reload_soon` slot: one read for a burst of notices.
        #[qinvokable]
        #[cxx_name = "_reloadSoon"]
        fn reload_soon(self: Pin<&mut ModulePairAxisModel>);
    }

    // One card's mapped buttons.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(QString, device_name, READ, WRITE = set_device_name, NOTIFY = device_name_changed)]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        type ModulePairButtonModel = super::ModulePairButtonModelRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut ModulePairButtonModel>);

        #[qsignal]
        fn device_name_changed(self: Pin<&mut ModulePairButtonModel>);

        #[qsignal]
        fn count_changed(self: Pin<&mut ModulePairButtonModel>);

        #[cxx_override]
        fn row_count(self: &ModulePairButtonModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ModulePairButtonModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ModulePairButtonModel) -> QHash_i32_QByteArray;

        fn set_guid(self: Pin<&mut ModulePairButtonModel>, guid: &QString);

        fn set_device_name(self: Pin<&mut ModulePairButtonModel>, name: &QString);

        /// Python's `_reload` slot.
        #[qinvokable]
        #[cxx_name = "_reload"]
        fn reload(self: Pin<&mut ModulePairButtonModel>);

        /// Python's `_reload_soon` slot: one read for a burst of notices.
        #[qinvokable]
        #[cxx_name = "_reloadSoon"]
        fn reload_soon(self: Pin<&mut ModulePairButtonModel>);
    }

    // The live values of one card.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid)]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        #[qproperty(i32, axis_stamp, READ = get_axis_stamp, NOTIFY = axis_stamp_changed)]
        #[qproperty(i32, button_stamp, READ = get_button_stamp, NOTIFY = button_stamp_changed)]
        #[qproperty(i32, hat_stamp, READ = get_hat_stamp, NOTIFY = hat_stamp_changed)]
        type PairLiveThrottle = super::PairLiveThrottleRust;

        #[qsignal]
        fn stamp_changed(self: Pin<&mut PairLiveThrottle>);

        #[qsignal]
        fn axis_stamp_changed(self: Pin<&mut PairLiveThrottle>);

        #[qsignal]
        fn button_stamp_changed(self: Pin<&mut PairLiveThrottle>);

        #[qsignal]
        fn hat_stamp_changed(self: Pin<&mut PairLiveThrottle>);

        fn get_guid(self: &PairLiveThrottle) -> QString;
        fn get_stamp(self: &PairLiveThrottle) -> i32;
        fn get_axis_stamp(self: &PairLiveThrottle) -> i32;
        fn get_button_stamp(self: &PairLiveThrottle) -> i32;
        fn get_hat_stamp(self: &PairLiveThrottle) -> i32;

        fn set_guid(self: Pin<&mut PairLiveThrottle>, guid: &QString);

        #[qinvokable]
        fn axis_value(self: &PairLiveThrottle, identifier: i32) -> f64;

        #[qinvokable]
        fn button_value(self: &PairLiveThrottle, identifier: i32) -> f64;

        #[qinvokable]
        fn hat_value(self: &PairLiveThrottle, identifier: i32) -> f64;

        #[qinvokable]
        fn vjoy_axis_value(self: &PairLiveThrottle, vjoy_guid: &QString, identifier: i32) -> f64;

        #[qinvokable]
        fn vjoy_button_value(self: &PairLiveThrottle, vjoy_guid: &QString, identifier: i32) -> f64;

        /// A stick hat's direction for the hats row (03 S156; `hat_code`: 0 centre).
        #[qinvokable]
        fn hat_direction(self: &PairLiveThrottle, identifier: i32) -> f64;

        /// A vJoy hat's direction for the hats row (03 S156; `hat_code`: 0 centre).
        #[qinvokable]
        fn vjoy_hat_direction(self: &PairLiveThrottle, vjoy_guid: &QString, identifier: i32)
            -> f64;

        /// Python's `_refresh_vjoy_ids` slot: the vJoy devices the wires send to, again.
        #[qinvokable]
        #[cxx_name = "_refreshVjoyIds"]
        fn refresh_vjoy_ids(self: Pin<&mut PairLiveThrottle>);

        /// The window can be seen again: a poll that rested goes on (01 S207).
        #[qinvokable]
        #[cxx_name = "_seenAgain"]
        fn seen_again(self: Pin<&mut PairLiveThrottle>);

        /// Python's `_poll_vjoy` slot: reads what the output module sends now.
        #[qinvokable]
        #[cxx_name = "_pollVjoy"]
        fn poll_vjoy(self: Pin<&mut PairLiveThrottle>);

        /// Python's `_flush` slot: the axis repaint step ran.
        #[qinvokable]
        #[cxx_name = "_flush"]
        fn flush_step(self: Pin<&mut PairLiveThrottle>);

        /// Python's `_on_event` slot: one input module event (`identifier` is the number as
        /// text, "" when it has none; `pressed` -1 when unreadable; `hat` "pair", "pair_bad",
        /// "neutral" or "other").
        #[qinvokable]
        #[cxx_name = "_onEvent"]
        fn on_event(
            self: Pin<&mut PairLiveThrottle>,
            device_key: &QString,
            kind: &QString,
            identifier: &QString,
            value: f64,
            has_value: bool,
            pressed: i32,
            hat: &QString,
            hat_a: f64,
            hat_b: f64,
        );
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ModulePairDeviceModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ModulePairDeviceModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ModulePairAxisModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ModulePairAxisModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ModulePairButtonModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ModulePairButtonModel>);
    }

    // The Device Mapping Editor's device list.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type ViewerDeviceModel = super::ViewerDeviceModelRust;

        #[cxx_override]
        fn row_count(self: &ViewerDeviceModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ViewerDeviceModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ViewerDeviceModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn reload(self: Pin<&mut ViewerDeviceModel>);

        #[qinvokable]
        fn list_rows(self: &ViewerDeviceModel) -> QList_QVariant;

        #[qinvokable]
        fn available(self: &ViewerDeviceModel, guid: &QString, name: &QString) -> bool;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ViewerDeviceModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ViewerDeviceModel>);
    }

    // The controls an input module passes.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(QString, device_name, READ = get_device_name, WRITE = set_device_name, NOTIFY = device_name_changed)]
        #[qproperty(i32, count, READ = get_count, NOTIFY = count_changed)]
        #[qproperty(i32, not_claimed_count, READ = get_not_claimed_count, NOTIFY = count_changed)]
        #[qproperty(QString, not_claimed_title, READ = get_not_claimed_title, NOTIFY = count_changed)]
        type ModuleClaimedInputModel = super::ModuleClaimedInputModelRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut ModuleClaimedInputModel>);

        #[qsignal]
        fn device_name_changed(self: Pin<&mut ModuleClaimedInputModel>);

        #[qsignal]
        fn count_changed(self: Pin<&mut ModuleClaimedInputModel>);

        fn get_guid(self: &ModuleClaimedInputModel) -> QString;
        fn get_device_name(self: &ModuleClaimedInputModel) -> QString;
        fn get_count(self: &ModuleClaimedInputModel) -> i32;
        fn get_not_claimed_count(self: &ModuleClaimedInputModel) -> i32;
        fn get_not_claimed_title(self: &ModuleClaimedInputModel) -> QString;

        #[cxx_override]
        fn row_count(self: &ModuleClaimedInputModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ModuleClaimedInputModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ModuleClaimedInputModel) -> QHash_i32_QByteArray;

        fn set_guid(self: Pin<&mut ModuleClaimedInputModel>, guid: &QString);

        fn set_device_name(self: Pin<&mut ModuleClaimedInputModel>, name: &QString);

        #[qinvokable]
        fn set_mode(self: Pin<&mut ModuleClaimedInputModel>, mode: &QString);

        #[qinvokable]
        fn reload(self: Pin<&mut ModuleClaimedInputModel>);

        /// Python's `_refresh_one` slot.
        #[qinvokable]
        #[cxx_name = "_refreshOne"]
        fn refresh_one(self: Pin<&mut ModuleClaimedInputModel>, index: i32);

        /// Python's `_device_list_changed` slot.
        #[qinvokable]
        #[cxx_name = "_deviceListChanged"]
        fn device_list_changed(self: Pin<&mut ModuleClaimedInputModel>);

        /// A test hook: whether the device was read (Python's `_device is not None`).
        #[qinvokable]
        #[cxx_name = "_hasDevice"]
        fn has_device(self: &ModuleClaimedInputModel) -> bool;

        #[qinvokable]
        fn device_index_at(self: &ModuleClaimedInputModel, row: i32) -> i32;

        #[qinvokable]
        fn kind_at(self: &ModuleClaimedInputModel, row: i32) -> QString;

        #[qinvokable]
        fn hw_id_at(self: &ModuleClaimedInputModel, row: i32) -> i32;

        #[qinvokable]
        fn name_at(self: &ModuleClaimedInputModel, row: i32) -> QString;

        /// 03 S158: the greyed "Bound but not claimed" rows.
        #[qinvokable]
        fn not_claimed_label_at(self: &ModuleClaimedInputModel, row: i32) -> QString;

        #[qinvokable]
        fn not_claimed_tip_at(self: &ModuleClaimedInputModel, row: i32) -> QString;

        /// **Claim**: the vJoy's output module claims them all (made first when there is none).
        #[qinvokable]
        fn claim_not_claimed(self: Pin<&mut ModuleClaimedInputModel>) -> bool;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ModuleClaimedInputModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ModuleClaimedInputModel>);

        #[inherit]
        fn index(
            self: &ModuleClaimedInputModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut ModuleClaimedInputModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    // The live values of one device.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(bool, locked, READ = get_locked, WRITE = set_locked, NOTIFY = locked_changed)]
        #[qproperty(bool, live_while_active, READ = get_live_while_active, WRITE = set_live_while_active, NOTIFY = live_while_active_changed)]
        #[qproperty(QString, device_name, READ = get_device_name, WRITE = set_device_name, NOTIFY = device_name_changed)]
        #[qproperty(bool, driven, READ = get_driven, NOTIFY = driven_changed)]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type DeviceLiveState = super::DeviceLiveStateRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut DeviceLiveState>);

        #[qsignal]
        fn locked_changed(self: Pin<&mut DeviceLiveState>);

        #[qsignal]
        fn live_while_active_changed(self: Pin<&mut DeviceLiveState>);

        #[qsignal]
        fn device_name_changed(self: Pin<&mut DeviceLiveState>);

        #[qsignal]
        fn driven_changed(self: Pin<&mut DeviceLiveState>);

        #[qsignal]
        fn stamp_changed(self: Pin<&mut DeviceLiveState>);

        fn get_guid(self: &DeviceLiveState) -> QString;
        fn get_locked(self: &DeviceLiveState) -> bool;
        fn get_live_while_active(self: &DeviceLiveState) -> bool;
        fn get_device_name(self: &DeviceLiveState) -> QString;
        fn get_driven(self: &DeviceLiveState) -> bool;
        fn get_stamp(self: &DeviceLiveState) -> i32;

        fn set_guid(self: Pin<&mut DeviceLiveState>, guid: &QString);
        fn set_locked(self: Pin<&mut DeviceLiveState>, value: bool);
        fn set_live_while_active(self: Pin<&mut DeviceLiveState>, value: bool);
        fn set_device_name(self: Pin<&mut DeviceLiveState>, name: &QString);

        #[qinvokable]
        fn kind_at(self: &DeviceLiveState, index: i32) -> QString;

        #[qinvokable]
        fn value_at(self: &DeviceLiveState, index: i32) -> f64;

        #[qinvokable]
        fn hat_x_at(self: &DeviceLiveState, index: i32) -> i32;

        #[qinvokable]
        fn hat_y_at(self: &DeviceLiveState, index: i32) -> i32;

        /// Python's `_device_list_changed` slot.
        #[qinvokable]
        #[cxx_name = "_deviceListChanged"]
        fn device_list_changed(self: Pin<&mut DeviceLiveState>);

        /// Python's `_poll_output` slot.
        #[qinvokable]
        #[cxx_name = "_pollOutput"]
        fn poll_output(self: Pin<&mut DeviceLiveState>);

        /// Python's `_flush_axes` slot.
        #[qinvokable]
        #[cxx_name = "_flushAxes"]
        fn flush_axes(self: Pin<&mut DeviceLiveState>);

        /// Python's `_notify_locked`: a Run started or stopped.
        #[qinvokable]
        #[cxx_name = "_notifyLocked"]
        fn notify_locked(self: Pin<&mut DeviceLiveState>);

        /// The window can be seen again: a poll that rested goes on (01 S207).
        #[qinvokable]
        #[cxx_name = "_seenAgain"]
        fn seen_again(self: Pin<&mut DeviceLiveState>);

        /// Python's `_on_event` slot: one input module event.
        #[qinvokable]
        #[cxx_name = "_onEvent"]
        fn on_event(
            self: Pin<&mut DeviceLiveState>,
            device_key: &QString,
            device_uuid: &QString,
            kind: &QString,
            identifier: &QString,
            number_kind: &QString,
            number: f64,
            number_error: &QString,
            value: f64,
            has_value: bool,
            pressed: bool,
            hat_x: i32,
            hat_y: i32,
        );
    }

    impl cxx_qt::Threading for ViewerDeviceModel {}
    impl cxx_qt::Initialize for ViewerDeviceModel {}
    impl cxx_qt::Threading for ModuleClaimedInputModel {}
    impl cxx_qt::Initialize for ModuleClaimedInputModel {}
    impl cxx_qt::Threading for DeviceLiveState {}
    impl cxx_qt::Initialize for DeviceLiveState {}

    impl cxx_qt::Threading for ModulePairDeviceModel {}
    impl cxx_qt::Initialize for ModulePairDeviceModel {}
    impl cxx_qt::Threading for ModulePairAxisModel {}
    impl cxx_qt::Initialize for ModulePairAxisModel {}
    impl cxx_qt::Threading for ModulePairButtonModel {}
    impl cxx_qt::Initialize for ModulePairButtonModel {}
    impl cxx_qt::Threading for PairLiveThrottle {}
    impl cxx_qt::Initialize for PairLiveThrottle {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};
use gremlin_core::clock;

use crate::input_viewer_window::{
    self as win, backend, claimed, live_state, Cell, DeviceList, EventKind, HatValue, Kind,
    LiveEvent, MappedList, PairLive, ViewerList,
};

/// The 50 ms of the axis repaint step and of the vJoy poll.
fn step() -> Duration {
    Duration::from_millis(win::STEP_MS)
}

fn row_of(row: i32) -> Option<usize> {
    usize::try_from(row).ok()
}

fn variant(cell: Option<Cell>) -> QVariant {
    match cell {
        Some(Cell::Text(t)) => QVariant::from(&QString::from(t.as_str())),
        Some(Cell::Bool(b)) => QVariant::from(&b),
        Some(Cell::Int(n)) => QVariant::from(&(n as i32)),
        None => QVariant::default(),
    }
}

fn roles_of(names: &[&str]) -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (i, name) in names.iter().enumerate() {
        roles.insert(win::USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    roles
}

// ---- ModulePairDeviceModel ----

/// Rust state behind `ModulePairDeviceModel`.
#[derive(Default)]
pub struct ModulePairDeviceModelRust {
    list: DeviceList,
    count: i32,
}

impl cxx_qt::Initialize for qobject::ModulePairDeviceModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_devices(&self);
        // Python read once when the model was made.
        self.reload();
    }
}

impl qobject::ModulePairDeviceModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.row_count() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        variant(row_of(index.row()).and_then(|row| self.list.data(row, role)))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&win::DEVICE_ROLES)
    }

    fn reload(mut self: Pin<&mut Self>) {
        // Python cleared the rows at the start of the reset and read the sources after.
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().list.set(Vec::new());
        let rows = backend().map(|be| DeviceList::read(be.as_ref()));
        self.as_mut().rust_mut().list.set(rows.unwrap_or_default());
        self.as_mut().end_reset_model();
        let count = self.list.row_count() as i32;
        self.as_mut().rust_mut().count = count;
        self.count_changed();
    }
}

// ---- ModulePairAxisModel and ModulePairButtonModel ----

/// The two mapped models are the same code over one kind.
macro_rules! mapped_model {
    ($qt:ident, $rust:ident, $kind:expr) => {
        /// Rust state behind the mapped model.
        pub struct $rust {
            list: MappedList,
            guid: QString,
            device_name: QString,
            count: i32,
            /// A read is queued for the burst of notices.
            soon: bool,
        }

        impl Default for $rust {
            fn default() -> Self {
                Self {
                    list: MappedList::new($kind),
                    guid: QString::default(),
                    device_name: QString::default(),
                    count: 0,
                    soon: false,
                }
            }
        }

        impl qobject::$qt {
            fn row_count(&self, _parent: &QModelIndex) -> i32 {
                self.list.row_count() as i32
            }

            fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
                variant(row_of(index.row()).and_then(|row| self.list.data(row, role)))
            }

            fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
                roles_of(&win::MAPPED_ROLES)
            }

            fn reload(mut self: Pin<&mut Self>) {
                self.as_mut().begin_reset_model();
                let rows = backend().map(|be| self.list.read(be.as_ref()));
                self.as_mut().rust_mut().list.set(rows.unwrap_or_default());
                self.as_mut().end_reset_model();
                let count = self.list.row_count() as i32;
                self.as_mut().rust_mut().count = count;
                self.count_changed();
            }

            /// A notice came: read once for the burst (Python's zero-length single-shot timer).
            fn reload_soon(mut self: Pin<&mut Self>) {
                if self.soon {
                    return;
                }
                self.as_mut().rust_mut().soon = true;
                let handle = self.qt_thread();
                let _ = handle.queue(|mut model| {
                    model.as_mut().rust_mut().soon = false;
                    model.reload();
                });
            }

            fn set_guid(mut self: Pin<&mut Self>, guid: &QString) {
                if !self.as_mut().rust_mut().list.set_guid(&guid.to_string()) {
                    return;
                }
                self.as_mut().rust_mut().guid = guid.clone();
                self.as_mut().reload();
                self.guid_changed();
            }

            fn set_device_name(mut self: Pin<&mut Self>, name: &QString) {
                if !self
                    .as_mut()
                    .rust_mut()
                    .list
                    .set_device_name(&name.to_string())
                {
                    return;
                }
                self.as_mut().rust_mut().device_name = name.clone();
                self.as_mut().reload();
                self.device_name_changed();
            }
        }
    };
}

mapped_model!(ModulePairAxisModel, ModulePairAxisModelRust, Kind::Axis);
mapped_model!(
    ModulePairButtonModel,
    ModulePairButtonModelRust,
    Kind::Button
);

impl cxx_qt::Initialize for qobject::ModulePairAxisModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_axes(&self);
    }
}

impl cxx_qt::Initialize for qobject::ModulePairButtonModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_buttons(&self);
    }
}

// ---- PairLiveThrottle ----

/// Rust state behind `PairLiveThrottle`.
#[derive(Default)]
pub struct PairLiveThrottleRust {
    live: Arc<Mutex<PairLive>>,
    /// Which start of the vJoy poll a queued tick belongs to.
    poll_gen: u64,
    /// The poll that rests while the window can't be seen (01 S207).
    resting: Option<u64>,
    /// Which start of the axis repaint step a queued flush belongs to.
    flush_gen: u64,
}

impl cxx_qt::Initialize for qobject::PairLiveThrottle {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_live(&self);
    }
}

fn pair<R>(live: &Mutex<PairLive>, f: impl FnOnce(&PairLive) -> R) -> R {
    f(&live.lock().unwrap_or_else(|e| e.into_inner()))
}

impl qobject::PairLiveThrottle {
    fn get_guid(&self) -> QString {
        pair(&self.live, |s| QString::from(s.guid()))
    }

    fn get_stamp(&self) -> i32 {
        pair(&self.live, PairLive::stamp)
    }

    fn get_axis_stamp(&self) -> i32 {
        pair(&self.live, PairLive::axis_stamp)
    }

    fn get_button_stamp(&self) -> i32 {
        pair(&self.live, PairLive::button_stamp)
    }

    fn get_hat_stamp(&self) -> i32 {
        pair(&self.live, PairLive::hat_stamp)
    }

    fn axis_value(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.axis_value(i64::from(identifier)))
        })
    }

    fn button_value(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.button_value(i64::from(identifier)))
        })
    }

    fn hat_value(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.hat_value(i64::from(identifier)))
        })
    }

    fn vjoy_axis_value(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| {
                s.vjoy_axis_value(&vjoy_guid.to_string(), i64::from(identifier))
            })
        })
    }

    fn vjoy_button_value(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| {
                s.vjoy_button_value(&vjoy_guid.to_string(), i64::from(identifier))
            })
        })
    }

    fn hat_direction(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.hat_direction(i64::from(identifier)))
        })
    }

    fn vjoy_hat_direction(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| {
                s.vjoy_hat_direction(&vjoy_guid.to_string(), i64::from(identifier))
            })
        })
    }

    /// One thing happened in a step: the timer or signal, at the point Python did it.
    fn note(mut self: Pin<&mut Self>, note: win::Note) {
        use win::Note;
        match note {
            Note::PollStart => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.poll_gen += 1;
                    state.poll_gen
                };
                self.as_mut().schedule_poll(generation);
            }
            Note::PollStop => self.as_mut().rust_mut().poll_gen += 1,
            Note::StartFlush => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.flush_gen += 1;
                    state.flush_gen
                };
                let handle = self.qt_thread();
                clock::program().call_after(
                    "Viewer axis repaint",
                    step(),
                    Box::new(move || {
                        // The card may have closed and the model gone: nothing then.
                        let _ = handle.queue(move |model| model.flush_for(generation));
                    }),
                );
            }
            Note::Stamp => self.as_mut().stamp_changed(),
            Note::Axis => self.as_mut().axis_stamp_changed(),
            Note::Button => self.as_mut().button_stamp_changed(),
            Note::Hat => self.as_mut().hat_stamp_changed(),
        }
    }

    fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        gremlin_core::trace_response::timed("dev.pair_guid", || {
            win::pair_set_guid(&live, be.as_ref(), &guid.to_string(), &mut |n| {
                me.as_mut().note(n)
            });
        });
    }

    fn refresh_vjoy_ids(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        win::pair_refresh_vjoy_ids(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        clock::program().call_after(
            "Viewer vJoy poll",
            step(),
            Box::new(move || {
                // The card may have closed and the model gone: the timer ends then.
                let _ = handle.queue(move |model| model.tick(generation));
            }),
        );
    }

    /// The window can be seen again (01 S207): the held values are on their way; the poll
    /// that rested goes on.
    fn seen_again(mut self: Pin<&mut Self>) {
        if let Some(generation) = self.as_mut().rust_mut().resting.take() {
            self.tick(generation);
        }
    }

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if self.poll_gen != generation {
            return;
        }
        if !qobject::viewer_live_seen(&self) {
            self.as_mut().rust_mut().resting = Some(generation);
            return;
        }
        self.as_mut().poll_vjoy();
        // The poll may have been stopped by what it did (nothing does today): look again.
        if self.poll_gen == generation {
            self.schedule_poll(generation);
        }
    }

    fn poll_vjoy(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        gremlin_core::trace_response::timed("dev.vjoy_poll", || {
            win::pair_poll_vjoy(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
        });
    }

    fn flush_for(self: Pin<&mut Self>, generation: u64) {
        if self.flush_gen != generation {
            return;
        }
        self.flush_step();
    }

    fn flush_step(self: Pin<&mut Self>) {
        let live = self.live.clone();
        let mut me = self;
        win::pair_flush(&live, &mut |n| me.as_mut().note(n));
    }

    fn on_event(
        self: Pin<&mut Self>,
        device_key: &QString,
        kind: &QString,
        identifier: &QString,
        value: f64,
        has_value: bool,
        pressed: i32,
        hat: &QString,
        hat_a: f64,
        hat_b: f64,
    ) {
        // Python's slot started with `threads.assert_main`; a raise ends the slot.
        let Some(be) = backend() else { return };
        if let Some(error) = be.assert_main("PairLiveThrottle._on_event") {
            log::error!("_onEvent raised: {error}");
            return;
        }
        let kind = match kind.to_string().as_str() {
            "axis" => EventKind::Axis,
            "button" => EventKind::Button,
            "hat" => EventKind::Hat,
            _ => EventKind::Other,
        };
        let hat = (kind == EventKind::Hat).then(|| match hat.to_string().as_str() {
            "pair" => HatValue::Pair(Some((hat_a, hat_b))),
            "pair_bad" => HatValue::Pair(None),
            "neutral" => HatValue::Single { neutral: true },
            _ => HatValue::Single { neutral: false },
        });
        let ev = LiveEvent {
            device_key: device_key.to_string(),
            kind,
            identifier: identifier.to_string().parse().ok(),
            value: has_value.then_some(value),
            pressed: (pressed >= 0).then_some(pressed != 0),
            hat,
        };
        let live = self.live.clone();
        let mut me = self;
        win::pair_on_event(&live, &ev, &mut |n| me.as_mut().note(n));
    }
}

// ---- ViewerDeviceModel ----

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `ViewerDeviceModel`.
#[derive(Default)]
pub struct ViewerDeviceModelRust {
    list: ViewerList,
}

impl cxx_qt::Initialize for qobject::ViewerDeviceModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_editor_devices(&self);
        // Python read once when the model was made.
        self.reload();
    }
}

impl qobject::ViewerDeviceModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.row_count() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        variant(row_of(index.row()).and_then(|row| self.list.data(row, role)))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&win::VIEWER_ROLES)
    }

    fn reload(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().list.set(Vec::new());
        let rows = gremlin_core::trace_response::timed("dev.list", || {
            backend().map(|be| ViewerList::read(be.as_ref()))
        });
        self.as_mut().rust_mut().list.set(rows.unwrap_or_default());
        self.end_reset_model();
    }

    fn list_rows(&self) -> QList<QVariant> {
        gremlin_core::trace_response::timed("dev.list_rows", || self.list_rows_now())
    }

    fn list_rows_now(&self) -> QList<QVariant> {
        let mut out = QList::<QVariant>::default();
        for row in self.list.rows() {
            let mut map = VariantMap::default();
            map.insert(
                QString::from("guid"),
                QVariant::from(&QString::from(row.guid.as_str())),
            );
            map.insert(
                QString::from("name"),
                QVariant::from(&QString::from(row.name.as_str())),
            );
            map.insert(
                QString::from("pairLabel"),
                QVariant::from(&QString::from(row.pair_label.as_str())),
            );
            map.insert(QString::from("mapped"), QVariant::from(&row.mapped));
            map.insert(QString::from("connected"), QVariant::from(&row.connected));
            map.insert(
                QString::from("label"),
                QVariant::from(&QString::from(row.label().as_str())),
            );
            out.append(QVariant::from(&map));
        }
        out
    }

    fn available(&self, guid: &QString, name: &QString) -> bool {
        gremlin_core::trace_response::timed("dev.plugged_in", || {
            backend().is_some_and(|be| be.plugged_in(&guid.to_string(), &name.to_string()))
        })
    }
}

// ---- ModuleClaimedInputModel ----

/// Names a claimed model to the program, which keeps the device it read for each.
static OWNERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Rust state behind `ModuleClaimedInputModel`.
pub struct ModuleClaimedInputModelRust {
    list: Arc<Mutex<claimed::ClaimedList>>,
}

impl Default for ModuleClaimedInputModelRust {
    fn default() -> Self {
        let owner = OWNERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            list: Arc::new(Mutex::new(claimed::ClaimedList::new(owner))),
        }
    }
}

impl Drop for ModuleClaimedInputModelRust {
    fn drop(&mut self) {
        // No Python call here: the owner goes on a list the next backend call works off.
        let owner = self.list.lock().unwrap_or_else(|e| e.into_inner()).owner();
        win::owner_dropped(owner);
    }
}

impl cxx_qt::Initialize for qobject::ModuleClaimedInputModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_claimed(&self);
    }
}

fn claimed_with<R>(
    list: &Mutex<claimed::ClaimedList>,
    f: impl FnOnce(&claimed::ClaimedList) -> R,
) -> R {
    f(&list.lock().unwrap_or_else(|e| e.into_inner()))
}

impl qobject::ModuleClaimedInputModel {
    fn get_guid(&self) -> QString {
        claimed_with(&self.list, |l| QString::from(l.guid()))
    }

    fn get_device_name(&self) -> QString {
        claimed_with(&self.list, |l| QString::from(l.device_name()))
    }

    fn get_count(&self) -> i32 {
        claimed_with(&self.list, |l| l.count() as i32)
    }

    fn get_not_claimed_count(&self) -> i32 {
        claimed_with(&self.list, |l| l.not_claimed().len() as i32)
    }

    fn get_not_claimed_title(&self) -> QString {
        claimed_with(&self.list, |l| {
            QString::from(l.not_claimed_title().as_str())
        })
    }

    fn not_claimed_label_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            let at = usize::try_from(row)
                .ok()
                .and_then(|i| l.not_claimed().get(i));
            QString::from(at.map_or("", |n| n.label.as_str()))
        })
    }

    fn not_claimed_tip_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            let at = usize::try_from(row)
                .ok()
                .and_then(|i| l.not_claimed().get(i));
            QString::from(at.map_or("", |n| n.tip.as_str()))
        })
    }

    fn claim_not_claimed(self: Pin<&mut Self>) -> bool {
        let Some(be) = backend() else { return false };
        let list = self.list.clone();
        let mut me = self;
        claimed::claim_not_claimed(&list, be.as_ref(), &mut |n| me.as_mut().note(n))
    }

    fn has_device(&self) -> bool {
        claimed_with(&self.list, claimed::ClaimedList::has_device)
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        claimed_with(&self.list, |l| l.count() as i32)
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(be) = backend() else {
            return QVariant::default();
        };
        // No lock is held while Python describes the row.
        let Some(row) = row_of(index.row()) else {
            return QVariant::default();
        };
        match claimed_with(&self.list, |l| l.plan(row, role)) {
            claimed::Plan::None => QVariant::default(),
            claimed::Plan::Cell(cell) => variant(Some(cell)),
            claimed::Plan::Describe {
                owner,
                guid,
                kind,
                hw_id,
                mode,
            } => variant(Some(Cell::Text(
                be.description(owner, &guid, &kind, hw_id, &mode),
            ))),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(claimed::ROLE_NAME, QByteArray::from("name"));
        roles.insert(claimed::ROLE_DESCRIPTION, QByteArray::from("description"));
        roles.insert(claimed::ROLE_KIND, QByteArray::from("kind"));
        roles.insert(claimed::ROLE_HW_ID, QByteArray::from("hwId"));
        roles
    }

    /// One thing happened in a step, at the point Python did it.
    fn note(mut self: Pin<&mut Self>, note: claimed::Note) {
        match note {
            claimed::Note::BeginReset => self.as_mut().begin_reset_model(),
            claimed::Note::EndReset => self.as_mut().end_reset_model(),
            claimed::Note::Count => self.as_mut().count_changed(),
            claimed::Note::Guid => self.as_mut().guid_changed(),
            claimed::Note::DeviceName => self.as_mut().device_name_changed(),
            claimed::Note::Data => {
                let count = self.get_count();
                let first = self.index(0, 0, &QModelIndex::default());
                let last = self.index(count - 1, 0, &QModelIndex::default());
                self.as_mut()
                    .data_changed(&first, &last, &QList::<i32>::default());
            }
        }
    }

    fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::set_guid(&list, be.as_ref(), &guid.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    fn set_device_name(self: Pin<&mut Self>, name: &QString) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::set_device_name(&list, be.as_ref(), &name.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    fn set_mode(self: Pin<&mut Self>, mode: &QString) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::set_mode(&list, be.as_ref(), &mode.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    fn reload(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::reload(&list, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn refresh_one(self: Pin<&mut Self>, _index: i32) {
        let list = self.list.clone();
        let mut me = self;
        claimed::refresh_one(&list, &mut |n| me.as_mut().note(n));
    }

    fn device_list_changed(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::device_list_changed(&list, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn device_index_at(&self, row: i32) -> i32 {
        claimed_with(&self.list, |l| l.device_index_at(i64::from(row)) as i32)
    }

    fn kind_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            QString::from(l.kind_at(i64::from(row)).as_str())
        })
    }

    fn hw_id_at(&self, row: i32) -> i32 {
        claimed_with(&self.list, |l| l.hw_id_at(i64::from(row)) as i32)
    }

    fn name_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            QString::from(l.name_at(i64::from(row)).as_str())
        })
    }
}

// ---- DeviceLiveState ----

/// Rust state behind `DeviceLiveState`.
#[derive(Default)]
pub struct DeviceLiveStateRust {
    live: Arc<Mutex<live_state::LiveState>>,
    /// Which start of the output poll a queued tick belongs to.
    poll_gen: u64,
    /// The poll that rests while the window can't be seen (01 S207).
    resting: Option<u64>,
    /// Which start of the axis repaint step a queued flush belongs to.
    flush_gen: u64,
}

/// The 33 ms of the axis repaint step and of the output poll.
fn live_step() -> Duration {
    Duration::from_millis(33)
}

impl cxx_qt::Initialize for qobject::DeviceLiveState {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_state(&self);
        if let Some(be) = backend() {
            live_state::start(&self.live, be.as_ref());
        }
    }
}

fn live_with<R>(
    live: &Mutex<live_state::LiveState>,
    f: impl FnOnce(&live_state::LiveState) -> R,
) -> R {
    f(&live.lock().unwrap_or_else(|e| e.into_inner()))
}

impl qobject::DeviceLiveState {
    fn get_guid(&self) -> QString {
        live_with(&self.live, |s| QString::from(s.guid()))
    }

    fn get_locked(&self) -> bool {
        backend().is_some_and(|be| live_state::locked(&self.live, be.as_ref()))
    }

    fn get_live_while_active(&self) -> bool {
        live_with(&self.live, live_state::LiveState::live_while_active)
    }

    fn get_device_name(&self) -> QString {
        live_with(&self.live, |s| QString::from(s.device_name()))
    }

    fn get_driven(&self) -> bool {
        live_with(&self.live, live_state::LiveState::driven)
    }

    fn get_stamp(&self) -> i32 {
        live_with(&self.live, live_state::LiveState::stamp)
    }

    fn kind_at(&self, index: i32) -> QString {
        live_with(&self.live, |s| QString::from(s.kind_at(i64::from(index))))
    }

    fn value_at(&self, index: i32) -> f64 {
        live_with(&self.live, |s| s.value_at(i64::from(index)))
    }

    fn hat_x_at(&self, index: i32) -> i32 {
        live_with(&self.live, |s| s.hat_x_at(i64::from(index)) as i32)
    }

    fn hat_y_at(&self, index: i32) -> i32 {
        live_with(&self.live, |s| s.hat_y_at(i64::from(index)) as i32)
    }

    /// One thing happened in a step: the timer or signal, at the point Python did it.
    fn note(mut self: Pin<&mut Self>, note: live_state::Note) {
        use live_state::Note;
        match note {
            Note::StartFlush => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.flush_gen += 1;
                    state.flush_gen
                };
                let handle = self.qt_thread();
                clock::program().call_after(
                    "Live state repaint",
                    live_step(),
                    Box::new(move || {
                        // The page may have closed and the model gone: nothing then.
                        let _ = handle.queue(move |model| model.flush_for(generation));
                    }),
                );
            }
            Note::PollStart => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.poll_gen += 1;
                    state.poll_gen
                };
                self.as_mut().schedule_poll(generation);
            }
            Note::PollStop => self.as_mut().rust_mut().poll_gen += 1,
            Note::Guid => self.as_mut().guid_changed(),
            Note::DeviceName => self.as_mut().device_name_changed(),
            Note::LiveWhileActive => self.as_mut().live_while_active_changed(),
            Note::Stamp => self.as_mut().stamp_changed(),
            Note::Locked => self.as_mut().locked_changed(),
            Note::Driven => self.as_mut().driven_changed(),
        }
    }

    fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_guid(&live, be.as_ref(), &guid.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    fn set_locked(self: Pin<&mut Self>, value: bool) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_locked(&live, be.as_ref(), value, &mut |n| me.as_mut().note(n));
    }

    fn set_live_while_active(self: Pin<&mut Self>, value: bool) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_live_while_active(&live, be.as_ref(), value, &mut |n| me.as_mut().note(n));
    }

    fn set_device_name(self: Pin<&mut Self>, name: &QString) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_device_name(&live, be.as_ref(), &name.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    fn device_list_changed(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::device_list_changed(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn notify_locked(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::notify_locked(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn poll_output(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::poll_output(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        clock::program().call_after(
            "Live state poll",
            live_step(),
            Box::new(move || {
                // The page may have closed and the model gone: the timer ends then.
                let _ = handle.queue(move |model| model.tick(generation));
            }),
        );
    }

    /// The window can be seen again (01 S207): the held values are on their way; the poll
    /// that rested goes on.
    fn seen_again(mut self: Pin<&mut Self>) {
        if let Some(generation) = self.as_mut().rust_mut().resting.take() {
            self.tick(generation);
        }
    }

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if self.poll_gen != generation {
            return;
        }
        if !qobject::viewer_state_seen(&self) {
            self.as_mut().rust_mut().resting = Some(generation);
            return;
        }
        self.as_mut().poll_output();
        if self.poll_gen == generation {
            self.schedule_poll(generation);
        }
    }

    fn flush_for(self: Pin<&mut Self>, generation: u64) {
        if self.flush_gen != generation {
            return;
        }
        self.flush_axes();
    }

    fn flush_axes(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::flush_axes(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    #[allow(clippy::too_many_arguments)]
    fn on_event(
        self: Pin<&mut Self>,
        device_key: &QString,
        device_uuid: &QString,
        kind: &QString,
        identifier: &QString,
        number_kind: &QString,
        number: f64,
        number_error: &QString,
        value: f64,
        has_value: bool,
        pressed: bool,
        hat_x: i32,
        hat_y: i32,
    ) {
        let Some(be) = backend() else { return };
        // Python's slot started with `threads.assert_main`; a raise ends the slot.
        if let Some(error) = be.assert_main("LiveInput._on_event") {
            log::error!("_onEvent raised: {error}");
            return;
        }
        let kind = match kind.to_string().as_str() {
            "axis" => live_state::Kind::Axis,
            "button" => live_state::Kind::Button,
            "hat" => live_state::Kind::Hat,
            _ => live_state::Kind::Other,
        };
        let identifier = identifier.to_string().parse().ok();
        let number = match number_kind.to_string().as_str() {
            "float" => live_state::Number::Float(number),
            "error" => live_state::Number::Error(number_error.to_string()),
            _ => live_state::Number::Int(identifier.unwrap_or(0)),
        };
        let ev = live_state::LiveEvent {
            device_key: device_key.to_string(),
            device_uuid: device_uuid.to_string(),
            kind,
            identifier,
            number,
            value: has_value.then_some(value),
            pressed,
            hat: (i64::from(hat_x), i64::from(hat_y)),
        };
        let live = self.live.clone();
        let mut me = self;
        // What the Python slot raised: PySide printed it and the program went on.
        if let Err(error) =
            live_state::on_event(&live, be.as_ref(), &ev, &mut |n| me.as_mut().note(n))
        {
            log::error!("_onEvent raised: {error}");
        }
    }
}

// ---- What the program calls ----

/// An input module event for the live device states.
#[allow(clippy::too_many_arguments)]
pub fn live_event(
    device_key: &str,
    device_uuid: &str,
    kind: &str,
    identifier: Option<i64>,
    number: (&str, f64, &str),
    value: Option<f64>,
    pressed: bool,
    hat: (i64, i64),
    queued: bool,
) {
    let id = identifier.map(|i| i.to_string()).unwrap_or_default();
    qobject::viewer_live_event(
        &QString::from(device_key),
        &QString::from(device_uuid),
        &QString::from(kind),
        &QString::from(id.as_str()),
        &QString::from(number.0),
        number.1,
        &QString::from(number.2),
        value.unwrap_or(0.0),
        value.is_some(),
        pressed,
        hat.0 as i32,
        hat.1 as i32,
        queued,
    );
}

/// A Run started or stopped: every live device state asks whether it is locked.
pub fn run_changed(queued: bool) {
    qobject::viewer_run(queued);
}

/// Python told the models something changed (0 bindings, 1 config, 2 device names, 3 a device
/// change; 5 profile, 6 input item; 4 is unused): each model's slot is called now on the models' thread, queued
/// from another thread (Python's bound-slot connections).
pub fn notice(kind: i32) {
    qobject::viewer_notice(kind);
}

/// An input module event: every live `PairLiveThrottle` takes it as the Python connection did.
/// `queued` is Python's queued connection (the program's mode); otherwise a direct call on the
/// models' thread and queued from another thread.
pub fn event(
    device_key: &str,
    kind: &str,
    identifier: Option<i64>,
    value: Option<f64>,
    pressed: Option<bool>,
    hat: &str,
    hat_a: f64,
    hat_b: f64,
    queued: bool,
) {
    let id = identifier.map(|i| i.to_string()).unwrap_or_default();
    qobject::viewer_event(
        &QString::from(device_key),
        &QString::from(kind),
        &QString::from(id.as_str()),
        value.unwrap_or(0.0),
        value.is_some(),
        pressed.map_or(-1, i32::from),
        &QString::from(hat),
        hat_a,
        hat_b,
        queued,
    );
}

/// Tests: [`qobject::sight_check`] on the off-screen application.
#[cfg(test)]
pub fn sight_check() -> String {
    qobject::sight_check().to_string()
}
