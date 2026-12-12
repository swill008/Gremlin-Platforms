// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer's four QML types (02 S122), made by QML (`import Gremlin.Backend`):
//! `ModulePairDeviceModel`, `ModulePairAxisModel`, `ModulePairButtonModel` and
//! `PairLiveThrottle`. Moved from `gremlin/ui/module_pairing.py` and `gremlin/ui/pair_live.py`
//! under the same QML names; the rules are in [`crate::input_viewer_window`] and Python's side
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
        include!("gremlin_ui_input_viewer.h");

        /// Lists a model for notices and events (`input_viewer.cpp`).
        #[cxx_name = "gremlin_ui_viewer_register_devices"]
        fn viewer_register_devices(model: &ModulePairDeviceModel);
        #[cxx_name = "gremlin_ui_viewer_register_axes"]
        fn viewer_register_axes(model: &ModulePairAxisModel);
        #[cxx_name = "gremlin_ui_viewer_register_buttons"]
        fn viewer_register_buttons(model: &ModulePairButtonModel);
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
        #[qproperty(QString, guid, READ, WRITE = set_guid)]
        #[qproperty(i32, stamp, READ, NOTIFY = stamp_changed)]
        #[qproperty(i32, axis_stamp, READ, NOTIFY = axis_stamp_changed)]
        #[qproperty(i32, button_stamp, READ, NOTIFY = button_stamp_changed)]
        #[qproperty(i32, hat_stamp, READ, NOTIFY = hat_stamp_changed)]
        type PairLiveThrottle = super::PairLiveThrottleRust;

        #[qsignal]
        fn stamp_changed(self: Pin<&mut PairLiveThrottle>);

        #[qsignal]
        fn axis_stamp_changed(self: Pin<&mut PairLiveThrottle>);

        #[qsignal]
        fn button_stamp_changed(self: Pin<&mut PairLiveThrottle>);

        #[qsignal]
        fn hat_stamp_changed(self: Pin<&mut PairLiveThrottle>);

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

        /// Python's `_refresh_vjoy_ids` slot: the vJoy devices the wires send to, again.
        #[qinvokable]
        #[cxx_name = "_refreshVjoyIds"]
        fn refresh_vjoy_ids(self: Pin<&mut PairLiveThrottle>);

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
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};
use gremlin_core::clock;

use crate::input_viewer_window::{
    self as win, backend, Cell, DeviceList, Effects, EventKind, HatValue, Kind, LiveEvent,
    MappedList, PairLive, Poll,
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
        let rows = backend().map(|be| DeviceList::read(be.as_ref()));
        self.as_mut().begin_reset_model();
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
                let rows = backend().map(|be| self.list.read(be.as_ref()));
                self.as_mut().begin_reset_model();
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
    live: PairLive,
    guid: QString,
    stamp: i32,
    axis_stamp: i32,
    button_stamp: i32,
    hat_stamp: i32,
    /// Which start of the vJoy poll a queued tick belongs to.
    poll_gen: u64,
    /// Which start of the axis repaint step a queued flush belongs to.
    flush_gen: u64,
}

impl cxx_qt::Initialize for qobject::PairLiveThrottle {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_live(&self);
    }
}

impl qobject::PairLiveThrottle {
    fn axis_value(&self, identifier: i32) -> f64 {
        self.live.axis_value(i64::from(identifier))
    }

    fn button_value(&self, identifier: i32) -> f64 {
        self.live.button_value(i64::from(identifier))
    }

    fn hat_value(&self, identifier: i32) -> f64 {
        self.live.hat_value(i64::from(identifier))
    }

    fn vjoy_axis_value(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        self.live
            .vjoy_axis_value(&vjoy_guid.to_string(), i64::from(identifier))
    }

    fn vjoy_button_value(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        self.live
            .vjoy_button_value(&vjoy_guid.to_string(), i64::from(identifier))
    }

    /// Copies the stamps to the properties, starts or stops the timers and sends the signals
    /// `fx` says, in Python's order (stamp, axis, button, hat).
    fn apply(mut self: Pin<&mut Self>, fx: Effects) {
        match fx.poll {
            Poll::Start => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.poll_gen += 1;
                    state.poll_gen
                };
                self.as_mut().schedule_poll(generation);
            }
            Poll::Stop => self.as_mut().rust_mut().poll_gen += 1,
            Poll::Keep => {}
        }
        if fx.start_flush {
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
        {
            let mut state = self.as_mut().rust_mut();
            state.stamp = state.live.stamp();
            state.axis_stamp = state.live.axis_stamp();
            state.button_stamp = state.live.button_stamp();
            state.hat_stamp = state.live.hat_stamp();
        }
        if fx.stamp {
            self.as_mut().stamp_changed();
        }
        if fx.axis {
            self.as_mut().axis_stamp_changed();
        }
        if fx.button {
            self.as_mut().button_stamp_changed();
        }
        if fx.hat {
            self.as_mut().hat_stamp_changed();
        }
    }

    fn set_guid(mut self: Pin<&mut Self>, guid: &QString) {
        self.as_mut().rust_mut().guid = guid.clone();
        let Some(be) = backend() else { return };
        let fx = self
            .as_mut()
            .rust_mut()
            .live
            .set_guid(be.as_ref(), &guid.to_string());
        self.apply(fx);
    }

    fn refresh_vjoy_ids(mut self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let fx = self.as_mut().rust_mut().live.refresh_vjoy_ids(be.as_ref());
        self.apply(fx);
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

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if self.poll_gen != generation {
            return;
        }
        self.as_mut().poll_vjoy();
        // The poll may have been stopped by what it did (nothing does today): look again.
        if self.poll_gen == generation {
            self.schedule_poll(generation);
        }
    }

    fn poll_vjoy(mut self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let fx = self.as_mut().rust_mut().live.poll_vjoy(be.as_ref());
        self.apply(fx);
    }

    fn flush_for(self: Pin<&mut Self>, generation: u64) {
        if self.flush_gen != generation {
            return;
        }
        self.flush_step();
    }

    fn flush_step(mut self: Pin<&mut Self>) {
        let fx = self.as_mut().rust_mut().live.flush();
        self.apply(fx);
    }

    fn on_event(
        mut self: Pin<&mut Self>,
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
        let fx = self.as_mut().rust_mut().live.on_event(&ev);
        self.apply(fx);
    }
}

// ---- What Python calls ----

/// Python told the models something changed (0 bindings, 1 config, 2 device names, 3 a device
/// change, 4 the Logical Device): each model's slot is called now on the models' thread, queued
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
