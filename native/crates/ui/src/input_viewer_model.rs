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

// The models' Rust side, one file per subject (the bridge above stays in this file).
mod claimed_inputs; // ModuleClaimedInputModel
mod device_live; // DeviceLiveState
mod pair_lists; // ModulePairDeviceModel, ModulePairAxisModel, ModulePairButtonModel
mod pair_live; // PairLiveThrottle
mod viewer_devices; // ViewerDeviceModel

pub use claimed_inputs::ModuleClaimedInputModelRust;
pub use device_live::DeviceLiveStateRust;
pub use pair_lists::{
    ModulePairAxisModelRust, ModulePairButtonModelRust, ModulePairDeviceModelRust,
};
pub use pair_live::PairLiveThrottleRust;
pub use viewer_devices::ViewerDeviceModelRust;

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
