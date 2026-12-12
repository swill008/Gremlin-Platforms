// SPDX-License-Identifier: GPL-3.0-only

//! `AxisCalibration`: the Calibration window's axes of one stick (03), made by QML
//! (`AxisCalibration {}` in `DialogCalibration.qml`, `import Gremlin.Backend`). Moved from
//! `AxisCalibration` in `gremlin/ui/device.py`; the rules are in [`crate::calibration`].
//! Live axis values reach every live model through `gremlin_ui.calibration_axis_event`
//! (Python's `joystick_event`), and the stick list through `calibration_devices_changed`.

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
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, module_slug, READ, WRITE = set_slug, NOTIFY = device_changed)]
        #[qproperty(bool, can_undo, READ, NOTIFY = undo_changed)]
        #[qproperty(bool, can_redo, READ, NOTIFY = undo_changed)]
        type AxisCalibration = super::AxisCalibrationRust;

        #[qsignal]
        fn device_changed(self: Pin<&mut AxisCalibration>);

        #[qsignal]
        fn undo_changed(self: Pin<&mut AxisCalibration>);

        /// Undo or Redo stopped the capture on this axis (its buttons go up).
        #[qsignal]
        fn capture_stopped(self: Pin<&mut AxisCalibration>, row: i32);

        #[cxx_override]
        fn row_count(self: &AxisCalibration, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &AxisCalibration, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn set_data(
            self: Pin<&mut AxisCalibration>,
            index: &QModelIndex,
            value: &QVariant,
            role: i32,
        ) -> bool;

        #[cxx_override]
        fn role_names(self: &AxisCalibration) -> QHash_i32_QByteArray;

        /// The property's setter: shows the module picked by key.
        fn set_slug(self: Pin<&mut AxisCalibration>, slug: QString);

        /// Resets the calibration data of the axis.
        #[qinvokable]
        fn reset(self: Pin<&mut AxisCalibration>, row: i32);

        #[qinvokable]
        fn undo(self: Pin<&mut AxisCalibration>);

        #[qinvokable]
        fn redo(self: Pin<&mut AxisCalibration>);

        #[qinvokable]
        fn calibrate_center(self: Pin<&mut AxisCalibration>, row: i32, is_active: bool);

        #[qinvokable]
        fn calibrate_extrema(self: Pin<&mut AxisCalibration>, row: i32, is_active: bool);

        /// Saves the axis's limits to the module file.
        #[qinvokable]
        fn save(self: Pin<&mut AxisCalibration>, row: i32) -> bool;

        #[qinvokable]
        fn save_refused_reason(self: &AxisCalibration, row: i32) -> QString;

        #[qinvokable]
        fn save_all_refused_reason(self: &AxisCalibration) -> QString;

        #[qinvokable]
        fn module_file_path(self: &AxisCalibration) -> QString;

        #[qinvokable]
        fn has_unsaved(self: &AxisCalibration) -> bool;

        /// Every unsaved axis, written to the module file in one save.
        #[qinvokable]
        fn save_all(self: Pin<&mut AxisCalibration>) -> bool;

        /// The saved values again.
        #[qinvokable]
        fn discard(self: Pin<&mut AxisCalibration>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut AxisCalibration>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut AxisCalibration>);

        #[inherit]
        fn index(
            self: &AxisCalibration,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut AxisCalibration>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Threading for AxisCalibration {}
    impl cxx_qt::Initialize for AxisCalibration {}
}

use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QVariant,
};

use crate::calibration::{self, AxisList, Notice, Role, Value};

/// Rust state behind `AxisCalibration`.
pub struct AxisCalibrationRust {
    list: AxisList,
    module_slug: QString,
    can_undo: bool,
    can_redo: bool,
}

impl Default for AxisCalibrationRust {
    fn default() -> Self {
        Self {
            list: AxisList::new(calibration::backend()),
            module_slug: QString::default(),
            can_undo: false,
            can_redo: false,
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::AxisCalibration>>> = Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::AxisCalibration {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Int(n) => match i32::try_from(*n) {
            Ok(small) => QVariant::from(&small),
            Err(_) => QVariant::from(n),
        },
        Value::Bool(b) => QVariant::from(b),
        Value::Text(t) => QVariant::from(&QString::from(t.as_str())),
    }
}

fn row_of(row: i32) -> Option<usize> {
    usize::try_from(row).ok()
}

impl qobject::AxisCalibration {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.row_count() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index.row()), Role::from_id(role)) else {
            return QVariant::default();
        };
        self.list
            .value(row, role)
            .map_or_else(QVariant::default, |v| variant_of(&v))
    }

    fn set_data(
        mut self: Pin<&mut Self>,
        index: &QModelIndex,
        value: &QVariant,
        role: i32,
    ) -> bool {
        let (Some(row), Some(role)) = (row_of(index.row()), Role::from_id(role)) else {
            return false;
        };
        let value = match role {
            Role::Identifier => {
                Value::Text(value.value::<QString>().unwrap_or_default().to_string())
            }
            Role::WithCenter | Role::UnsavedChanges | Role::Claimed => {
                Value::Bool(value.value::<bool>().unwrap_or(false))
            }
            _ => {
                let number = value
                    .value::<i64>()
                    .or_else(|| value.value::<f64>().map(|f| f as i64))
                    .unwrap_or(0);
                Value::Int(number)
            }
        };
        let (done, notices) = self.as_mut().rust_mut().list.set_value(row, role, &value);
        self.announce(&notices);
        done
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in Role::ALL {
            roles.insert(role.id(), QByteArray::from(name));
        }
        roles
    }

    /// Emits what the rules say changed.
    fn announce(mut self: Pin<&mut Self>, notices: &[Notice]) {
        for notice in notices {
            match *notice {
                Notice::Row(row) => self.as_mut().row_changed(row),
                Notice::Undo => self.as_mut().undo_moved(),
                Notice::Device => self.as_mut().device_changed(),
                Notice::CaptureStopped(row) => self.as_mut().capture_stopped(row as i32),
            }
        }
    }

    fn row_changed(mut self: Pin<&mut Self>, row: usize) {
        let index = self.index(row as i32, 0, &QModelIndex::default());
        let roles = QList::<i32>::default();
        self.as_mut().data_changed(&index, &index, &roles);
    }

    fn undo_moved(mut self: Pin<&mut Self>) {
        let (can_undo, can_redo) = (self.list.can_undo(), self.list.can_redo());
        let mut state = self.as_mut().rust_mut();
        state.can_undo = can_undo;
        state.can_redo = can_redo;
        self.undo_changed();
    }

    /// Shows the module picked by `slug` (the property's setter, and the stick coming back).
    fn set_slug(mut self: Pin<&mut Self>, slug: QString) {
        let Some(opened) = self.as_mut().rust_mut().list.lookup(&slug.to_string()) else {
            return;
        };
        self.as_mut().begin_reset_model();
        let notices = self.as_mut().rust_mut().list.adopt(opened);
        let shown = QString::from(self.list.module_slug());
        self.as_mut().rust_mut().module_slug = shown;
        self.as_mut().announce(&notices);
        self.as_mut().end_reset_model();
    }

    fn reset(mut self: Pin<&mut Self>, row: i32) {
        let Some(row) = row_of(row) else { return };
        let notices = self.as_mut().rust_mut().list.reset(row);
        self.announce(&notices);
    }

    fn undo(mut self: Pin<&mut Self>) {
        let notices = self.as_mut().rust_mut().list.undo();
        self.announce(&notices);
    }

    fn redo(mut self: Pin<&mut Self>) {
        let notices = self.as_mut().rust_mut().list.redo();
        self.announce(&notices);
    }

    fn calibrate_center(mut self: Pin<&mut Self>, row: i32, is_active: bool) {
        let Some(row) = row_of(row) else { return };
        let notices = self
            .as_mut()
            .rust_mut()
            .list
            .calibrate_center(row, is_active);
        self.announce(&notices);
    }

    fn calibrate_extrema(mut self: Pin<&mut Self>, row: i32, is_active: bool) {
        let Some(row) = row_of(row) else { return };
        let notices = self
            .as_mut()
            .rust_mut()
            .list
            .calibrate_extrema(row, is_active);
        self.announce(&notices);
    }

    fn save(mut self: Pin<&mut Self>, row: i32) -> bool {
        let (done, notices) = match row_of(row) {
            Some(row) => self.as_mut().rust_mut().list.save(row),
            None => (false, Vec::new()),
        };
        self.announce(&notices);
        done
    }

    fn save_refused_reason(&self, row: i32) -> QString {
        let reason = row_of(row).map_or("", |r| self.list.save_refused_reason(r));
        QString::from(reason)
    }

    fn save_all_refused_reason(&self) -> QString {
        QString::from(self.list.save_all_refused_reason())
    }

    fn module_file_path(&self) -> QString {
        QString::from(self.list.module_file_path().as_str())
    }

    fn has_unsaved(&self) -> bool {
        self.list.has_unsaved()
    }

    fn save_all(mut self: Pin<&mut Self>) -> bool {
        let (done, notices) = self.as_mut().rust_mut().list.save_all();
        self.announce(&notices);
        done
    }

    fn discard(mut self: Pin<&mut Self>) {
        if !self.list.has_device() {
            return;
        }
        self.as_mut().begin_reset_model();
        let notices = self.as_mut().rust_mut().list.discard().unwrap_or_default();
        self.as_mut().announce(&notices);
        self.as_mut().end_reset_model();
        self.device_changed();
    }

    /// A live value: refreshes the row of the stick shown.
    fn axis_event(mut self: Pin<&mut Self>, guid: &str, axis_id: u32, raw: i64) {
        let notices = self.as_mut().rust_mut().list.axis_event(guid, axis_id, raw);
        self.announce(&notices);
    }

    /// The device list changed: the stick asked for while unplugged is read now it is back.
    fn device_list_changed(self: Pin<&mut Self>) {
        if let Some(slug) = self.list.wanted_after_device_change() {
            self.set_slug(QString::from(slug.as_str()));
        }
    }
}

/// A live axis value for every live model (called on the main thread).
pub fn axis_event(guid: &str, axis_id: u32, raw: i64) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        let guid = guid.to_string();
        handle
            .queue(move |model| {
                model.axis_event(&guid, axis_id, raw);
            })
            .is_ok()
    });
}

/// Tells every live model the connected sticks may have changed (called on the main thread).
pub fn devices_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        handle
            .queue(|model| {
                model.device_list_changed();
            })
            .is_ok()
    });
}
