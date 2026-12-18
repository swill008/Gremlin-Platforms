// SPDX-License-Identifier: GPL-3.0-only

//! `ImportedSetup`: the question whether an imported setup is for the stick plugged in now
//! (03 S153, `DialogImportedSetup.qml`), registered in `Gremlin.UI` by `program_types` and
//! made by `ModelFactory` only. `next()` -> [the question, the file's line] or [];
//! `answer(apply)` -> whether it was done; `changed`: the devices changed, so ask `next()`
//! again. The setups are the installed [`SetupQuestions`]'.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_imported_setup"]
        fn new_imported_setup(parent: usize) -> *mut ImportedSetup;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        type ImportedSetup = super::ImportedSetupRust;

        #[qsignal]
        fn changed(self: Pin<&mut ImportedSetup>);

        #[qinvokable]
        fn next(self: &ImportedSetup) -> QStringList;

        #[qinvokable]
        fn answer(self: &ImportedSetup, apply: bool) -> bool;
    }

    impl cxx_qt::Threading for ImportedSetup {}
    impl cxx_qt::Initialize for ImportedSetup {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::Threading;
use cxx_qt_lib::{QString, QStringList};
use gremlin_core::sync::lock;

/// The setups waiting for a stick (the app's owner). Main thread.
pub trait SetupQuestions: Send + Sync {
    /// The next one to ask about: (the question, the line with its file); none when no
    /// plugged-in stick has one. [`answer`](Self::answer) is about this one.
    fn next(&self) -> Option<(String, String)>;
    /// Apply, or Not Now; false when it couldn't be done (the user was told).
    fn answer(&self, apply: bool) -> bool;
}

static SETUPS: Mutex<Option<Arc<dyn SetupQuestions>>> = Mutex::new(None);

/// Installs the setups' owner; replaces an earlier one.
pub fn install(setups: Arc<dyn SetupQuestions>) {
    *lock(&SETUPS) = Some(setups);
}

fn setups() -> Option<Arc<dyn SetupQuestions>> {
    lock(&SETUPS).clone()
}

/// Handles to the objects that exist (a handle fails once its object is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::ImportedSetup>>> = Mutex::new(Vec::new());

/// Rust state behind `ImportedSetup` (none: the setups are the owner's).
#[derive(Default)]
pub struct ImportedSetupRust;

impl cxx_qt::Initialize for qobject::ImportedSetup {
    fn initialize(self: Pin<&mut Self>) {
        lock(&LIVE).push(self.qt_thread());
    }
}

impl qobject::ImportedSetup {
    fn next(&self) -> QStringList {
        let mut list = QStringList::default();
        if let Some((question, file)) = setups().and_then(|s| s.next()) {
            list.append(QString::from(question.as_str()));
            list.append(QString::from(file.as_str()));
        }
        list
    }

    fn answer(&self, apply: bool) -> bool {
        setups().is_some_and(|s| s.answer(apply))
    }
}

/// The devices changed (any thread): every live object says `changed`.
pub fn changed() {
    lock(&LIVE).retain(|handle| handle.queue(|model| model.changed()).is_ok());
}

/// A new `ImportedSetup` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_address(parent: usize) -> usize {
    qobject::new_imported_setup(parent) as usize
}

/// Puts `ImportedSetup` in `ModelFactory`'s list.
pub fn register() {
    crate::program_types::factory_register("ImportedSetup", new_address);
}
