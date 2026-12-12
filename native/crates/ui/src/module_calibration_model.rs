// SPDX-License-Identifier: GPL-3.0-only

//! `CalibrationModuleModel`: the Calibration window's drop-down of sticks (03), made by QML
//! (`CalibrationModuleModel {}` in `DialogCalibration.qml`, `import Gremlin.Backend`). Moved
//! from `gremlin/ui/module_calibration.py`; the rules are in [`crate::calibration`]. One row
//! per connected stick with an input module; Python's `device_change_event`, forwarded by
//! `gremlin_ui.calibration_devices_changed()`, makes every live model list the sticks again.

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
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, module_count, READ, NOTIFY = count_changed)]
        type CalibrationModuleModel = super::CalibrationModuleModelRust;

        #[qsignal]
        fn count_changed(self: Pin<&mut CalibrationModuleModel>);

        #[cxx_override]
        fn row_count(self: &CalibrationModuleModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &CalibrationModuleModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &CalibrationModuleModel) -> QHash_i32_QByteArray;

        /// The connected sticks changed: list them again (only on a change, so an open
        /// drop-down is left alone otherwise).
        #[qinvokable]
        fn reload(self: Pin<&mut CalibrationModuleModel>);

        /// The id key History entries hold for the row picked by key ("" when none).
        #[qinvokable]
        fn device_id_of(self: &CalibrationModuleModel, key: &QString) -> QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut CalibrationModuleModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut CalibrationModuleModel>);
    }

    impl cxx_qt::Threading for CalibrationModuleModel {}
    impl cxx_qt::Initialize for CalibrationModuleModel {}
}

use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};

use crate::calibration::{self, ModuleList};

const NAME: i32 = 0x100 + 1;
const SLUG: i32 = 0x100 + 2;
const KEY: i32 = 0x100 + 3;

/// Rust state behind `CalibrationModuleModel`.
pub struct CalibrationModuleModelRust {
    list: ModuleList,
    module_count: i32,
}

impl Default for CalibrationModuleModelRust {
    fn default() -> Self {
        let list = ModuleList::new(calibration::backend());
        let module_count = list.rows().len() as i32;
        Self { list, module_count }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::CalibrationModuleModel>>> =
    Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::CalibrationModuleModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

impl qobject::CalibrationModuleModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.rows().len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = usize::try_from(index.row())
            .ok()
            .and_then(|r| self.list.rows().get(r))
        else {
            return QVariant::default();
        };
        let text = match role {
            NAME => &row.name,
            SLUG => &row.slug,
            KEY => &row.key,
            _ => return QVariant::default(),
        };
        QVariant::from(&QString::from(text.as_str()))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(NAME, QByteArray::from("name"));
        roles.insert(SLUG, QByteArray::from("slug"));
        roles.insert(KEY, QByteArray::from("key"));
        roles
    }

    fn reload(mut self: Pin<&mut Self>) {
        // Compared before the reset: an unchanged list is left alone.
        let mut fresh = ModuleList::new(calibration::backend());
        if fresh.rows() == self.list.rows() {
            return;
        }
        self.as_mut().begin_reset_model();
        std::mem::swap(&mut self.as_mut().rust_mut().list, &mut fresh);
        let count = self.list.rows().len() as i32;
        self.as_mut().rust_mut().module_count = count;
        self.as_mut().end_reset_model();
        self.count_changed();
    }

    fn device_id_of(&self, key: &QString) -> QString {
        QString::from(self.list.device_id_of(&key.to_string()).as_str())
    }
}

/// Tells every live model the sticks may have changed (called on the main thread).
pub fn devices_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        handle
            .queue(|model| {
                model.reload();
            })
            .is_ok()
    });
}
