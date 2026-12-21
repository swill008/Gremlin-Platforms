// SPDX-License-Identifier: GPL-3.0-only

//! `AutoMappingToolInputModel` and `AutoMappingToolOutputModel`: the Auto Mapping Tool's lists
//! of input modules and vJoy output modules (08 S90, S91), made by QML (`DialogAutoMappingTool.qml`,
//! `import Gremlin.Backend`). Moved from `gremlin/ui/auto_mapping_tool_modules.py`; the rules are
//! in [`crate::auto_mapping_tool_window`]. Every QML-facing name is kept: the roles `name`,
//! `slug`, `guid` and `vjoyId`, the property `count` with `countChanged`, and the slot `reload`.
//! the program's notices (`profileChanged`, `configChanged`, `moduleFilesChanged`, the device change
//! event), forwarded through `gremlin_ui.auto_mapping_tool_changed()`, make every live list
//! read again, one reset each.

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
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        type AutoMappingToolInputModel = super::AutoMappingToolInputModelRust;

        #[qsignal]
        fn count_changed(self: Pin<&mut AutoMappingToolInputModel>);

        #[cxx_override]
        fn row_count(self: &AutoMappingToolInputModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &AutoMappingToolInputModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &AutoMappingToolInputModel) -> QHash_i32_QByteArray;

        /// Reads the list again.
        #[qinvokable]
        fn reload(self: Pin<&mut AutoMappingToolInputModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut AutoMappingToolInputModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut AutoMappingToolInputModel>);
    }

    impl cxx_qt::Threading for AutoMappingToolInputModel {}
    impl cxx_qt::Initialize for AutoMappingToolInputModel {}

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, count, READ, NOTIFY = count_changed)]
        type AutoMappingToolOutputModel = super::AutoMappingToolOutputModelRust;

        #[qsignal]
        fn count_changed(self: Pin<&mut AutoMappingToolOutputModel>);

        #[cxx_override]
        fn row_count(self: &AutoMappingToolOutputModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &AutoMappingToolOutputModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &AutoMappingToolOutputModel) -> QHash_i32_QByteArray;

        /// Reads the list again.
        #[qinvokable]
        fn reload(self: Pin<&mut AutoMappingToolOutputModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut AutoMappingToolOutputModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut AutoMappingToolOutputModel>);
    }

    impl cxx_qt::Threading for AutoMappingToolOutputModel {}
    impl cxx_qt::Initialize for AutoMappingToolOutputModel {}
}

use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};

use crate::auto_mapping_tool_window::{self as win, Cell, Kind, ModuleList};

fn variant_of(cell: Option<Cell>) -> QVariant {
    match cell {
        Some(Cell::Text(t)) => QVariant::from(&QString::from(t.as_str())),
        // `int(...)` shown to QML as an int
        Some(Cell::Int(n)) => QVariant::from(&(n as i32)),
        None => QVariant::default(),
    }
}

fn roles() -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (i, name) in win::ROLES.iter().enumerate() {
        roles.insert(win::USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    roles
}

/// Reads one list again; a loader that raised is logged and the rows stay (a Rust slot cannot
/// raise into Python, RUST-H8-SLOT-RAISE). Whether it changed anything is the result.
fn read(list: &mut ModuleList) -> bool {
    let Some(be) = win::backend() else {
        return false;
    };
    match list.reload(be.as_ref()) {
        Ok(()) => true,
        Err(text) => {
            log::error!("Auto Mapping Tool: reload raised: {text}");
            false
        }
    }
}

/// Rust state behind `AutoMappingToolInputModel`.
pub struct AutoMappingToolInputModelRust {
    list: ModuleList,
    count: i32,
}

impl Default for AutoMappingToolInputModelRust {
    fn default() -> Self {
        // `_SlugListModel.__init__` reads once.
        let mut list = ModuleList::new(Kind::Input);
        read(&mut list);
        let count = list.count();
        Self { list, count }
    }
}

/// Handles to the lists that exist (a handle fails once its list is deleted).
static LIVE_INPUT: Mutex<Vec<cxx_qt::CxxQtThread<qobject::AutoMappingToolInputModel>>> =
    Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::AutoMappingToolInputModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE_INPUT.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

impl qobject::AutoMappingToolInputModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.count()
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        variant_of(self.list.data(row, role))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles()
    }

    fn reload(mut self: Pin<&mut Self>) {
        // `beginResetModel`, the rows, `endResetModel`, `countChanged`.
        self.as_mut().begin_reset_model();
        read(&mut self.as_mut().rust_mut().list);
        let count = self.list.count();
        self.as_mut().rust_mut().count = count;
        self.as_mut().end_reset_model();
        self.count_changed();
    }
}

/// Rust state behind `AutoMappingToolOutputModel`.
pub struct AutoMappingToolOutputModelRust {
    list: ModuleList,
    count: i32,
}

impl Default for AutoMappingToolOutputModelRust {
    fn default() -> Self {
        // `_SlugListModel.__init__` reads once.
        let mut list = ModuleList::new(Kind::Output);
        read(&mut list);
        let count = list.count();
        Self { list, count }
    }
}

/// Handles to the lists that exist (a handle fails once its list is deleted).
static LIVE_OUTPUT: Mutex<Vec<cxx_qt::CxxQtThread<qobject::AutoMappingToolOutputModel>>> =
    Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::AutoMappingToolOutputModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE_OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

impl qobject::AutoMappingToolOutputModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.count()
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        variant_of(self.list.data(row, role))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles()
    }

    fn reload(mut self: Pin<&mut Self>) {
        // `beginResetModel`, the rows, `endResetModel`, `countChanged`.
        self.as_mut().begin_reset_model();
        read(&mut self.as_mut().rust_mut().list);
        let count = self.list.count();
        self.as_mut().rust_mut().count = count;
        self.as_mut().end_reset_model();
        self.count_changed();
    }
}

/// the program's notices (any of them): every live list reads again, on the main thread.
pub fn changed() {
    let mut live = LIVE_INPUT.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|model| model.reload()).is_ok());
    drop(live);
    let mut live = LIVE_OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|model| model.reload()).is_ok());
}
