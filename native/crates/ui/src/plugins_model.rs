// SPDX-License-Identifier: GPL-3.0-only

//! `PluginsModel`: the Plugins window's list (15 S4, S5; CONTRACT section 5), made by QML
//! (`PluginsModel {}` in `WindowPlugins.qml`, `import Gremlin.Backend`). Everything it shows
//! and does is the program's plugin host, read through [`crate::plugins_port`]; this file only
//! carries it to QML.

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
        #[qproperty(i32, count, READ = get_count, NOTIFY = changed)]
        #[qproperty(QString, notice, READ = get_notice, NOTIFY = changed)]
        #[qproperty(bool, profile_running, READ = get_profile_running, NOTIFY = changed)]
        #[qproperty(QString, notices_json, READ = get_notices_json, NOTIFY = notices_changed)]
        #[qproperty(i32, notice_count, READ = get_notice_count, NOTIFY = notices_changed)]
        type PluginsModel = super::PluginsModelRust;

        /// The list, a state, the notice or the Run changed.
        #[qsignal]
        fn changed(self: Pin<&mut PluginsModel>);
        /// A plugin notice was added or dismissed (`noticesJson` has the new list).
        #[qsignal]
        fn notices_changed(self: Pin<&mut PluginsModel>);

        #[cxx_override]
        fn row_count(self: &PluginsModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &PluginsModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &PluginsModel) -> QHash_i32_QByteArray;

        fn get_count(self: &PluginsModel) -> i32;
        fn get_notice(self: &PluginsModel) -> QString;
        fn get_profile_running(self: &PluginsModel) -> bool;
        fn get_notices_json(self: &PluginsModel) -> QString;
        fn get_notice_count(self: &PluginsModel) -> i32;

        /// Dismisses one plugin notice (the footer line and Health's Plugins part).
        #[qinvokable]
        fn dismiss_notice(self: Pin<&mut PluginsModel>, id: i32);

        /// Looks in the plugins folders again.
        #[qinvokable]
        fn refresh(self: Pin<&mut PluginsModel>);
        /// `{name, maker, version, dllPath}` for the turn-on question.
        #[qinvokable]
        fn turn_on_question(self: &PluginsModel, id: &QString) -> QString;
        /// `{ok, text}`.
        #[qinvokable]
        fn turn_on(self: Pin<&mut PluginsModel>, id: &QString) -> QString;
        #[qinvokable]
        fn turn_off(self: Pin<&mut PluginsModel>, id: &QString);
        /// `{ok, text}`: the plugin's folder goes to the Recycle Bin.
        #[qinvokable]
        fn remove(self: Pin<&mut PluginsModel>, id: &QString) -> QString;
        #[qinvokable]
        fn open_plugins_folder(self: &PluginsModel);
        /// Opens the plugin's own folder (Open Plugin's Folder).
        #[qinvokable]
        fn open_folder(self: &PluginsModel, id: &QString);
        /// `{ok, text}`: opens the plugin's window; a QML error names its file and line.
        #[qinvokable]
        fn open(self: &PluginsModel, id: &QString) -> QString;
        /// `[{id, name}]` of the plugins that are on (the Plugins menu).
        #[qinvokable]
        fn enabled_list(self: &PluginsModel) -> QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut PluginsModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut PluginsModel>);
    }

    impl cxx_qt::Threading for PluginsModel {}
    impl cxx_qt::Initialize for PluginsModel {}
}

use std::pin::Pin;
use std::sync::{Mutex, Once};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};
use gremlin_core::sync::lock;

use crate::plugins_port::{self, PluginRow, PortEvent};

/// The roles, in order from `Qt::UserRole + 1` (CONTRACT section 5).
pub const ROLES: [&str; 14] = [
    "pluginId",
    "name",
    "version",
    "maker",
    "description",
    "can",
    "reads",
    "writes",
    "folder",
    "dllFile",
    "sha256",
    "shipped",
    "state",
    "note",
];

const USER_ROLE: i32 = 0x0100;

/// Rust state behind `PluginsModel`: the rows as last read.
#[derive(Default)]
pub struct PluginsModelRust {
    rows: Vec<PluginRow>,
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::PluginsModel>>> = Mutex::new(Vec::new());

/// The port's events reach every live model (once per program).
fn follow_port() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        plugins_port::listen(Box::new(|event| {
            if matches!(event, PortEvent::Changed | PortEvent::RunningChanged) {
                lock(&LIVE).retain(|handle| handle.queue(|model| model.reload()).is_ok());
            }
            if event == PortEvent::NoticesChanged {
                lock(&LIVE).retain(|handle| handle.queue(|model| model.notices_changed()).is_ok());
            }
            true
        }));
    });
}

impl cxx_qt::Initialize for qobject::PluginsModel {
    fn initialize(mut self: Pin<&mut Self>) {
        follow_port();
        lock(&LIVE).push(self.qt_thread());
        let rows = plugins_port::port().map(|p| p.rows()).unwrap_or_default();
        self.as_mut().rust_mut().rows = rows;
    }
}

/// One role of a row.
fn role_value(row: &PluginRow, role: usize) -> QVariant {
    let text = |s: &str| QVariant::from(&QString::from(s));
    match ROLES.get(role).copied() {
        Some("pluginId") => text(&row.id),
        Some("name") => text(&row.name),
        Some("version") => text(&row.version),
        Some("maker") => text(&row.maker),
        Some("description") => text(&row.description),
        Some("can") => text(&row.can),
        Some("reads") => text(&row.reads),
        Some("writes") => text(&row.writes),
        Some("folder") => text(&row.folder),
        Some("dllFile") => text(&row.dll_file),
        Some("sha256") => text(&row.sha256),
        Some("shipped") => QVariant::from(&row.shipped),
        Some("state") => text(&row.state),
        Some("note") => text(&row.note),
        _ => QVariant::default(),
    }
}

fn ok_text(ok: bool, text: &str) -> QString {
    QString::from(
        serde_json::json!({"ok": ok, "text": text})
            .to_string()
            .as_str(),
    )
}

const NO_HOST: &str = "The plugins are not available.";

impl qobject::PluginsModel {
    /// The rows read again; `changed`.
    fn reload(mut self: Pin<&mut Self>) {
        let rows = plugins_port::port().map(|p| p.rows()).unwrap_or_default();
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().rows = rows;
        self.as_mut().end_reset_model();
        self.changed();
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        i32::try_from(self.rows.len()).unwrap_or(i32::MAX)
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Ok(row), Ok(role)) = (
            usize::try_from(index.row()),
            usize::try_from(role - USER_ROLE - 1),
        ) else {
            return QVariant::default();
        };
        self.rows
            .get(row)
            .map_or_else(QVariant::default, |r| role_value(r, role))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (i, name) in ROLES.iter().enumerate() {
            roles.insert(USER_ROLE + 1 + i as i32, QByteArray::from(*name));
        }
        roles
    }

    fn get_count(&self) -> i32 {
        i32::try_from(self.rows.len()).unwrap_or(i32::MAX)
    }

    fn get_notice(&self) -> QString {
        QString::from(
            plugins_port::port()
                .map(|p| p.notice())
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn get_profile_running(&self) -> bool {
        plugins_port::port().is_some_and(|p| p.profile_running())
    }

    fn get_notices_json(&self) -> QString {
        let notices = plugins_port::port()
            .map(|p| p.notices())
            .unwrap_or_default();
        QString::from(plugins_port::notices_json(&notices).as_str())
    }

    fn get_notice_count(&self) -> i32 {
        let count = plugins_port::port().map_or(0, |p| p.notices().len());
        i32::try_from(count).unwrap_or(i32::MAX)
    }

    fn dismiss_notice(self: Pin<&mut Self>, id: i32) {
        if let (Some(port), Ok(id)) = (plugins_port::port(), u64::try_from(id)) {
            port.dismiss_notice(id);
        }
    }

    fn refresh(self: Pin<&mut Self>) {
        match plugins_port::port() {
            Some(port) => port.refresh(),
            None => self.reload(),
        }
    }

    fn turn_on_question(&self, id: &QString) -> QString {
        let text = plugins_port::port()
            .map(|p| p.turn_on_question(&id.to_string()))
            .unwrap_or_else(|| "{}".to_owned());
        QString::from(text.as_str())
    }

    fn turn_on(self: Pin<&mut Self>, id: &QString) -> QString {
        match plugins_port::port() {
            Some(port) => QString::from(port.turn_on(&id.to_string()).as_str()),
            None => ok_text(false, NO_HOST),
        }
    }

    fn turn_off(self: Pin<&mut Self>, id: &QString) {
        if let Some(port) = plugins_port::port() {
            port.turn_off(&id.to_string());
        }
    }

    fn remove(self: Pin<&mut Self>, id: &QString) -> QString {
        match plugins_port::port() {
            Some(port) => QString::from(port.remove(&id.to_string()).as_str()),
            None => ok_text(false, NO_HOST),
        }
    }

    fn open_plugins_folder(&self) {
        if let Some(port) = plugins_port::port() {
            port.open_plugins_folder();
        }
    }

    fn open_folder(&self, id: &QString) {
        if let Some(port) = plugins_port::port() {
            port.open_folder(&id.to_string());
        }
    }

    fn open(&self, id: &QString) -> QString {
        match plugins_port::port() {
            Some(port) => QString::from(port.open(&id.to_string()).as_str()),
            None => ok_text(false, NO_HOST),
        }
    }

    fn enabled_list(&self) -> QString {
        let text = plugins_port::port()
            .map(|p| p.enabled_list())
            .unwrap_or_else(|| "[]".to_owned());
        QString::from(text.as_str())
    }
}
