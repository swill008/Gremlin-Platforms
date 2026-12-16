// SPDX-License-Identifier: GPL-3.0-only

//! `MappedAxisModel`, `MappedButtonModel`, `MappedHatModel`: what each control of a device
//! drives, for the Device Map card (`DeviceMapCard.qml`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/input_pairing.py`; the rows are [`chips::mapped_rows`] over the open profile,
//! read through [`Pairing`] (the Python backend, `_DeviceMapBackend` in
//! `gremlin/ui/rust_install.py`). Every QML-facing name is kept: the roles `identifier`,
//! `label`, `vjoyId`, `vjoyInput`, `vjoyLabel`, `vjoyGuid` (UserRole + 1 ... + 6), the
//! properties `guid` and `stamp`, the signals `guidChanged` and `stampChanged`, the slots
//! `_reload` and `destLabel`.
//!
//! Python's `signal.bindingsChanged` (forwarded by `gremlin_ui.mapped_bindings_changed()`)
//! reaches every live model at once, in the order they were made, as the Python models'
//! connected slots ran (`device_map_live.cpp`). A model in the middle of its own reload gets
//! it one event-loop turn later (its state can't be entered twice); from another thread it is
//! queued, as a Qt queued connection did.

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
        include!("gremlin_ui_device_map.h");

        /// Lists a model (an id above 0) for direct delivery (`device_map_live.cpp`).
        #[cxx_name = "gremlin_ui_mapped_register_axis"]
        fn register_axis(model: &MappedAxisModel, id: u64);
        #[cxx_name = "gremlin_ui_mapped_register_button"]
        fn register_button(model: &MappedButtonModel, id: u64);
        #[cxx_name = "gremlin_ui_mapped_register_hat"]
        fn register_hat(model: &MappedHatModel, id: u64);
        /// Calls `_reload` on every listed model but `skip`, now; false when this is not the
        /// models' thread.
        #[cxx_name = "gremlin_ui_mapped_deliver"]
        fn mapped_deliver(skip: u64) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type MappedAxisModel = super::MappedAxisRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut MappedAxisModel>);
        #[qsignal]
        fn stamp_changed(self: Pin<&mut MappedAxisModel>);
        fn get_guid(self: &MappedAxisModel) -> QString;
        fn set_guid(self: Pin<&mut MappedAxisModel>, guid: QString);
        fn get_stamp(self: &MappedAxisModel) -> i32;
        #[cxx_override]
        fn row_count(self: &MappedAxisModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &MappedAxisModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &MappedAxisModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_reload"]
        fn reload(self: Pin<&mut MappedAxisModel>);
        #[qinvokable]
        fn dest_label(self: &MappedAxisModel, identifier: i32) -> QString;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type MappedButtonModel = super::MappedButtonRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut MappedButtonModel>);
        #[qsignal]
        fn stamp_changed(self: Pin<&mut MappedButtonModel>);
        fn get_guid(self: &MappedButtonModel) -> QString;
        fn set_guid(self: Pin<&mut MappedButtonModel>, guid: QString);
        fn get_stamp(self: &MappedButtonModel) -> i32;
        #[cxx_override]
        fn row_count(self: &MappedButtonModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &MappedButtonModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &MappedButtonModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_reload"]
        fn reload(self: Pin<&mut MappedButtonModel>);
        #[qinvokable]
        fn dest_label(self: &MappedButtonModel, identifier: i32) -> QString;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = guid_changed)]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type MappedHatModel = super::MappedHatRust;

        #[qsignal]
        fn guid_changed(self: Pin<&mut MappedHatModel>);
        #[qsignal]
        fn stamp_changed(self: Pin<&mut MappedHatModel>);
        fn get_guid(self: &MappedHatModel) -> QString;
        fn set_guid(self: Pin<&mut MappedHatModel>, guid: QString);
        fn get_stamp(self: &MappedHatModel) -> i32;
        #[cxx_override]
        fn row_count(self: &MappedHatModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &MappedHatModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &MappedHatModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_reload"]
        fn reload(self: Pin<&mut MappedHatModel>);
        #[qinvokable]
        fn dest_label(self: &MappedHatModel, identifier: i32) -> QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut MappedAxisModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut MappedAxisModel>);
        #[inherit]
        fn begin_reset_model(self: Pin<&mut MappedButtonModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut MappedButtonModel>);
        #[inherit]
        fn begin_reset_model(self: Pin<&mut MappedHatModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut MappedHatModel>);
    }

    impl cxx_qt::Threading for MappedAxisModel {}
    impl cxx_qt::Initialize for MappedAxisModel {}
    impl cxx_qt::Threading for MappedButtonModel {}
    impl cxx_qt::Initialize for MappedButtonModel {}
    impl cxx_qt::Threading for MappedHatModel {}
    impl cxx_qt::Initialize for MappedHatModel {}
}

use std::cell::Cell;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};

use crate::device_map::chips::{self, ItemKind, MappedRow, Pairing};

/// The roles, UserRole + 1 ... + 6, as Python named them.
const ROLES: [&str; 6] = [
    "identifier",
    "label",
    "vjoyId",
    "vjoyInput",
    "vjoyLabel",
    "vjoyGuid",
];

const USER_ROLE: i32 = 0x100;

/// The rows, the device and the stamp of one model.
pub struct Mapped {
    kind: ItemKind,
    guid: String,
    rows: Vec<MappedRow>,
    stamp: i32,
    /// This model's number (above 0) in [`LIVE`] and in the direct delivery.
    id: u64,
}

impl Mapped {
    fn new(kind: ItemKind) -> Self {
        Self {
            kind,
            guid: String::new(),
            rows: Vec::new(),
            stamp: 0,
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if !index.is_valid() {
            return QVariant::default();
        }
        let Some(row) = usize::try_from(index.row())
            .ok()
            .and_then(|r| self.rows.get(r))
        else {
            return QVariant::default();
        };
        let int = |n: i64| QVariant::from(&i32::try_from(n).unwrap_or(i32::MAX));
        let text = |s: &str| QVariant::from(&QString::from(s));
        match role - USER_ROLE {
            1 => int(row.identifier),
            2 => text(&row.label),
            3 => int(row.vjoy_id),
            4 => int(row.vjoy_input),
            5 => text(&row.vjoy_label),
            6 => text(&row.vjoy_guid),
            _ => QVariant::default(),
        }
    }

    /// `_mapped_rows(guid, type)` when a device is set; None when Python raised (the rows
    /// stay as they were).
    fn read_rows(&self) -> Option<Vec<MappedRow>> {
        if self.guid.is_empty() {
            return Some(Vec::new());
        }
        let Some(p) = pairing() else {
            return Some(Vec::new());
        };
        let read = gremlin_core::trace_response::timed("map.mapped_reload", || {
            chips::mapped_rows(p.as_ref(), &self.guid, self.kind)
        });
        match read {
            Ok(rows) => Some(rows),
            Err(_) => {
                log::error!(
                    "{}: _reload raised ValueError (a Map to vJoy target's input type is no \
                     InputType)",
                    self.name()
                );
                None
            }
        }
    }

    fn name(&self) -> &'static str {
        match self.kind {
            ItemKind::Axis => "MappedAxisModel",
            ItemKind::Hat => "MappedHatModel",
            _ => "MappedButtonModel",
        }
    }
}

fn role_names() -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (i, name) in ROLES.iter().enumerate() {
        roles.insert(USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    roles
}

/// The Python object that reads the open profile ([`Pairing`]); None before it is set.
static PAIRING: Mutex<Option<Arc<dyn Pairing + Send + Sync>>> = Mutex::new(None);

/// Sets what the models read the open profile through (`gremlin_ui.set_device_map_backend`).
pub fn set_pairing(p: Arc<dyn Pairing + Send + Sync>) {
    *PAIRING.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
}

/// The backend, cloned out so no lock is held across a Python call.
pub fn pairing() -> Option<Arc<dyn Pairing + Send + Sync>> {
    PAIRING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What the models ask Python when they are made (`pairing.watch_bindings()`).
static WATCH: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);

/// Sets the call that starts Python's bindings notice.
pub fn set_watch(watch: Arc<dyn Fn() + Send + Sync>) {
    *WATCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(watch);
}

/// Whether the program has installed the watch (the call that starts the bindings notice).
pub fn watch_is_installed() -> bool {
    WATCH.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

fn watch_bindings() {
    let watch = WATCH.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(watch) = watch {
        watch();
    }
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

thread_local! {
    /// The model whose reload is running on this thread (0: none).
    static BUSY: Cell<u64> = const { Cell::new(0) };
}

/// A handle to one live model, of any of the three types.
enum Handle {
    Axis(cxx_qt::CxxQtThread<qobject::MappedAxisModel>),
    Button(cxx_qt::CxxQtThread<qobject::MappedButtonModel>),
    Hat(cxx_qt::CxxQtThread<qobject::MappedHatModel>),
}

impl Handle {
    /// Queues a reload to the model; false once the model is deleted.
    fn queue_reload(&self) -> bool {
        match self {
            Self::Axis(h) => h.queue(|m| m.reload()).is_ok(),
            Self::Button(h) => h.queue(|m| m.reload()).is_ok(),
            Self::Hat(h) => h.queue(|m| m.reload()).is_ok(),
        }
    }
}

/// Handles to the models that exist, by id (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<(u64, Handle)>> = Mutex::new(Vec::new());

/// Python's `signal.bindingsChanged`: every live model reads its rows again, at once on the
/// Qt thread (the one in the middle of its own reload one turn later), queued from another.
pub fn bindings_changed() {
    let busy = BUSY.with(Cell::get);
    if !qobject::mapped_deliver(busy) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.retain(|(_, handle)| handle.queue_reload());
        return;
    }
    if busy != 0 {
        let live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, handle)) = live.iter().find(|(id, _)| *id == busy) {
            handle.queue_reload();
        }
    }
}

/// Marks a model busy for the length of a step (restored after, nested steps included).
struct BusyGuard(u64);

impl BusyGuard {
    fn enter(id: u64) -> Self {
        Self(BUSY.with(|b| b.replace(id)))
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.with(|b| b.set(self.0));
    }
}

macro_rules! mapped_model {
    ($rust:ident, $qt:ident, $kind:expr, $register:ident, $handle:ident) => {
        /// Rust state behind the model of the same name.
        pub struct $rust(Mapped);

        impl Default for $rust {
            fn default() -> Self {
                Self(Mapped::new($kind))
            }
        }

        impl cxx_qt::Initialize for qobject::$qt {
            fn initialize(self: Pin<&mut Self>) {
                let id = self.0.id;
                qobject::$register(&self, id);
                LIVE.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((id, Handle::$handle(self.qt_thread())));
                watch_bindings();
            }
        }

        impl qobject::$qt {
            fn get_guid(&self) -> QString {
                QString::from(self.0.guid.as_str())
            }

            fn set_guid(mut self: Pin<&mut Self>, guid: QString) {
                let text = guid.to_string();
                if text == self.0.guid {
                    return;
                }
                self.as_mut().rust_mut().get_mut().0.guid = text;
                self.as_mut().reload();
                self.guid_changed();
            }

            fn get_stamp(&self) -> i32 {
                self.0.stamp
            }

            fn row_count(&self, _parent: &QModelIndex) -> i32 {
                i32::try_from(self.0.rows.len()).unwrap_or(i32::MAX)
            }

            fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
                self.0.data(index, role)
            }

            fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
                role_names()
            }

            fn reload(mut self: Pin<&mut Self>) {
                let _busy = BusyGuard::enter(self.0.id);
                self.as_mut().begin_reset_model();
                let fresh = self.0.read_rows();
                let Some(rows) = fresh else {
                    // Python raised out of the slot after beginResetModel, before
                    // endResetModel: the same here (the rows and the stamp stay). Not
                    // reachable from a loaded profile: a Map to vJoy's input type is read
                    // as an InputType (map_to_vjoy, PropertyType.InputType), so `_maps_of`'s
                    // InputType(...) never raises.
                    return;
                };
                self.as_mut().rust_mut().get_mut().0.rows = rows;
                self.as_mut().end_reset_model();
                {
                    let state = &mut self.as_mut().rust_mut().get_mut().0;
                    state.stamp = state.stamp.wrapping_add(1);
                }
                self.stamp_changed();
            }

            fn dest_label(&self, identifier: i32) -> QString {
                QString::from(chips::dest_label(&self.0.rows, i64::from(identifier)).as_str())
            }
        }
    };
}

mapped_model!(
    MappedAxisRust,
    MappedAxisModel,
    ItemKind::Axis,
    register_axis,
    Axis
);
mapped_model!(
    MappedButtonRust,
    MappedButtonModel,
    ItemKind::Button,
    register_button,
    Button
);
mapped_model!(
    MappedHatRust,
    MappedHatModel,
    ItemKind::Hat,
    register_hat,
    Hat
);
