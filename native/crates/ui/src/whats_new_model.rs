// SPDX-License-Identifier: GPL-3.0-only

//! `WhatsNewModel`: the "Updated" banner and What's New window's model (01 S183), the
//! context property `whatsNew` in QML. Moved from `gremlin/ui/whats_new_model.py`; the
//! logic is in [`crate::whats_new`]. Python start-up code makes it with the version that
//! ran last before `UpdateModel` records the running one (01 S121), through
//! `gremlin_ui.new_whats_new_model`.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_whats_new.h");

        /// A new `WhatsNewModel` with no parent, made in C++; the caller owns it.
        #[cxx_name = "gremlin_ui_new_whats_new_model"]
        fn new_whats_new_model(
            current: &QString,
            last_run: &QString,
            notes_dir: &QString,
        ) -> *mut WhatsNewModel;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(bool, banner_visible, READ, NOTIFY = banner_changed)]
        #[qproperty(QString, banner_title, READ, NOTIFY = banner_changed)]
        #[qproperty(QString, banner_message, READ, NOTIFY = banner_changed)]
        #[qproperty(QString, notes_html, READ, NOTIFY = notes_changed)]
        type WhatsNewModel = super::WhatsNewModelRust;

        #[qsignal]
        fn banner_changed(self: Pin<&mut WhatsNewModel>);

        #[qsignal]
        fn notes_changed(self: Pin<&mut WhatsNewModel>);

        /// The banner's close: hides it until the next start.
        #[qinvokable]
        fn dismiss_banner(self: Pin<&mut WhatsNewModel>);

        /// The banner's What's New link: the notes of every version since the last run.
        #[qinvokable]
        fn show_banner_notes(self: Pin<&mut WhatsNewModel>);

        /// Help › What's New…: the running version's notes.
        #[qinvokable]
        fn show_current_notes(self: Pin<&mut WhatsNewModel>);
    }

    impl
        cxx_qt::Constructor<(QString, QString, QString), NewArguments = (QString, QString, QString)>
        for WhatsNewModel
    {
    }
}

use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::whats_new::{self, WhatsNew};

/// Rust state behind `WhatsNewModel`.
pub struct WhatsNewModelRust {
    banner_visible: bool,
    banner_title: QString,
    banner_message: QString,
    notes_html: QString,
    state: WhatsNew,
    notes_dir: PathBuf,
}

impl cxx_qt::Constructor<(QString, QString, QString)> for qobject::WhatsNewModel {
    type NewArguments = (QString, QString, QString);
    type BaseArguments = ();
    type InitializeArguments = ();

    fn route_arguments(
        args: (QString, QString, QString),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (args, (), ())
    }

    fn new((current, last_run, notes_dir): Self::NewArguments) -> WhatsNewModelRust {
        let notes_dir = PathBuf::from(notes_dir.to_string());
        let state = WhatsNew::new(&notes_dir, &current.to_string(), &last_run.to_string());
        WhatsNewModelRust {
            banner_visible: state.banner_shown(),
            banner_title: QString::from(state.banner_title().as_str()),
            banner_message: QString::from(state.banner_message()),
            notes_html: QString::default(),
            state,
            notes_dir,
        }
    }
}

impl qobject::WhatsNewModel {
    fn dismiss_banner(mut self: Pin<&mut Self>) {
        if self.banner_visible {
            self.as_mut().rust_mut().banner_visible = false;
            self.banner_changed();
        }
    }

    fn show_banner_notes(self: Pin<&mut Self>) {
        let versions = self.state.banner_notes_versions();
        self.set_notes(&versions);
    }

    fn show_current_notes(self: Pin<&mut Self>) {
        let versions = vec![self.state.current.clone()];
        self.set_notes(&versions);
    }

    fn set_notes(mut self: Pin<&mut Self>, versions: &[String]) {
        let html = whats_new::notes_html(&self.notes_dir, versions);
        self.as_mut().rust_mut().notes_html = QString::from(html.as_str());
        self.notes_changed();
    }
}

/// A new `WhatsNewModel` as a `QObject*` address, for `shiboken6.wrapInstance(ptr, QObject)`.
pub fn new_address(current: &str, last_run: &str, notes_dir: &str) -> usize {
    qobject::new_whats_new_model(
        &QString::from(current),
        &QString::from(last_run),
        &QString::from(notes_dir),
    ) as usize
}
