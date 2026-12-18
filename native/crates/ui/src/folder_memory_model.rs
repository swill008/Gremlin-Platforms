// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3): `FolderMemory` (`gremlin/ui/folder_memory.py`), registered in
//! `Gremlin.UI` by `program_types` and made by `ModelFactory` only. QML:
//! `lastFolder(kind)` -> folder URL or "", `remember(kind, url)`, `kinds()`. The rules are
//! [`crate::folder_memory`]; Qt's URL handling is here.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_folder_memory"]
        fn new_folder_memory(parent: usize) -> *mut FolderMemory;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        type FolderMemory = super::FolderMemoryRust;

        #[qinvokable]
        fn last_folder(self: &FolderMemory, kind: &QString) -> QString;
        #[qinvokable]
        fn remember(self: &FolderMemory, kind: &QString, url: &QString) -> bool;
        /// Link… (05 S184): the folder URL where the file `path` (as the device file gave it)
        /// would be on this PC; "" when that folder isn't here.
        #[qinvokable]
        fn link_folder(self: &FolderMemory, path: &QString) -> QString;
        /// Whether the path waits to be linked (`file_refs::is_unlinked`).
        #[qinvokable]
        fn is_unlinked(self: &FolderMemory, path: &QString) -> bool;
        /// The path as windows show it (`file_refs::shown`): no mark.
        #[qinvokable]
        fn shown(self: &FolderMemory, path: &QString) -> QString;
        #[qinvokable]
        fn kinds(self: &FolderMemory) -> QStringList;
        #[qinvokable]
        fn to_local_path(self: &FolderMemory, url: &QString) -> QString;
    }
}

use cxx_qt_lib::{QString, QStringList, QUrl};

use crate::folder_memory::{self as rules, FolderStore, KINDS};

/// Rust state behind `FolderMemory` (none: the setting is the store's).
#[derive(Default)]
pub struct FolderMemoryRust;

/// `QUrl(url).toLocalFile()` when the URL is a local file.
fn local_file(url: &str) -> Option<String> {
    let parsed = QUrl::from(&QString::from(url));
    let scheme = parsed.scheme().map(|s| s.to_string());
    if scheme.as_deref() != Some("file") {
        return None;
    }
    parsed.to_local_file().map(|f| f.to_string())
}

fn store() -> Option<std::sync::Arc<dyn FolderStore>> {
    crate::program_types::hosts().map(|h| std::sync::Arc::clone(&h.folders))
}

impl qobject::FolderMemory {
    fn last_folder(&self, kind: &QString) -> QString {
        let Some(store) = store() else {
            return QString::default();
        };
        let folder = rules::last_folder(&*store, &kind.to_string());
        if folder.is_empty() {
            return QString::default();
        }
        QUrl::from_local_file(&QString::from(folder.as_str())).to_qstring()
    }

    fn remember(&self, kind: &QString, url: &QString) -> bool {
        store().is_some_and(|store| {
            rules::remember(&*store, &kind.to_string(), &url.to_string(), &local_file)
        })
    }

    fn link_folder(&self, path: &QString) -> QString {
        let Some(store) = store() else {
            return QString::default();
        };
        let folder = rules::link_folder(&*store, &path.to_string());
        if folder.is_empty() {
            return QString::default();
        }
        QUrl::from_local_file(&QString::from(folder.as_str())).to_qstring()
    }

    fn is_unlinked(&self, path: &QString) -> bool {
        gremlin_core::file_refs::is_unlinked(&path.to_string())
    }

    fn shown(&self, path: &QString) -> QString {
        QString::from(gremlin_core::file_refs::shown(&path.to_string()).as_str())
    }

    /// A chooser's file URL as the local path text (the shared converter).
    fn to_local_path(&self, url: &QString) -> QString {
        QString::from(crate::backends::scripts::to_local_path(&url.to_string()).as_str())
    }

    fn kinds(&self) -> QStringList {
        let mut list = QStringList::default();
        for kind in KINDS {
            list.append(QString::from(kind));
        }
        list
    }
}

/// A new `FolderMemory` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_address(parent: usize) -> usize {
    qobject::new_folder_memory(parent) as usize
}

/// Puts `FolderMemory` in `ModelFactory`'s list.
pub fn register() {
    crate::program_types::factory_register("FolderMemory", new_address);
}
