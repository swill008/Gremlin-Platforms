// SPDX-License-Identifier: GPL-3.0-only

//! `WhatsNewModel`: the "Updated" banner (01 S183) and the What's New window's list of every
//! version (01 S203-S203e), the context property `whatsNew` in QML. The logic is in
//! [`crate::whats_new`]. The app makes it at start with the version that ran last before the
//! Update model records the running one (01 S121); "" when **Show What's New after an update**
//! is off (S204). It lives as long as the program, so the open sections and how far the list
//! is shown last while the program runs (S203a, S203b). The releases a later update check
//! finds arrive through [`crate::update::on_found_releases_changed`] (S203c).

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
        #[qproperty(QString, sections_json, READ, NOTIFY = sections_changed)]
        #[qproperty(bool, has_more, READ, NOTIFY = sections_changed)]
        type WhatsNewModel = super::WhatsNewModelRust;

        #[qsignal]
        fn banner_changed(self: Pin<&mut WhatsNewModel>);

        #[qsignal]
        fn sections_changed(self: Pin<&mut WhatsNewModel>);

        /// The banner's What's New: an open window goes back to the top of its list.
        #[qsignal]
        fn scroll_to_top(self: Pin<&mut WhatsNewModel>);

        /// The banner's close: hides it until the next start.
        #[qinvokable]
        fn dismiss_banner(self: Pin<&mut WhatsNewModel>);

        /// The banner's What's New: the versions the update brought unfolded, every other
        /// one folded (S183).
        #[qinvokable]
        fn show_banner_notes(self: Pin<&mut WhatsNewModel>);

        /// A click on a section's header: opens or closes it (S203, S203a).
        #[qinvokable]
        fn toggle_section(self: Pin<&mut WhatsNewModel>, version: &QString);

        /// **Show more**: ten more older versions (S203b).
        #[qinvokable]
        fn show_more(self: Pin<&mut WhatsNewModel>);
    }

    impl cxx_qt::Threading for WhatsNewModel {}

    impl
        cxx_qt::Constructor<(QString, QString, QString), NewArguments = (QString, QString, QString)>
        for WhatsNewModel
    {
    }
}

use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::whats_new::{Changelog, WhatsNew};

/// Rust state behind `WhatsNewModel`.
pub struct WhatsNewModelRust {
    banner_visible: bool,
    banner_title: QString,
    banner_message: QString,
    sections_json: QString,
    has_more: bool,
    state: WhatsNew,
    changelog: Changelog,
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
        let current = current.to_string();
        let state = WhatsNew::new(&notes_dir, &current, &last_run.to_string());
        WhatsNewModelRust {
            banner_visible: state.banner_shown(),
            banner_title: QString::from(state.banner_title().as_str()),
            banner_message: QString::from(state.banner_message()),
            sections_json: QString::default(),
            has_more: false,
            state,
            changelog: Changelog::new(&notes_dir, &current),
        }
    }

    /// The releases already found, then each later check's (on any thread; the list is
    /// redone on the model's thread).
    fn initialize(mut self: Pin<&mut Self>, (): ()) {
        let handle = self.qt_thread();
        crate::update::on_found_releases_changed(Box::new(move || {
            // The model is gone only when the program ends: then nothing is redone.
            let _ = handle.queue(|model| model.take_found());
        }));
        self.as_mut().take_found();
    }
}

impl qobject::WhatsNewModel {
    fn dismiss_banner(mut self: Pin<&mut Self>) {
        if self.banner_visible {
            self.as_mut().rust_mut().banner_visible = false;
            self.banner_changed();
        }
    }

    fn show_banner_notes(mut self: Pin<&mut Self>) {
        let versions = self.state.versions.clone();
        self.as_mut().rust_mut().changelog.unfold_only(&versions);
        self.as_mut().publish();
        self.scroll_to_top();
    }

    fn toggle_section(mut self: Pin<&mut Self>, version: &QString) {
        self.as_mut()
            .rust_mut()
            .changelog
            .toggle(&version.to_string());
        self.publish();
    }

    fn show_more(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().changelog.show_more();
        self.publish();
    }

    fn take_found(mut self: Pin<&mut Self>) {
        let found = crate::update::found_releases();
        self.as_mut().rust_mut().changelog.set_found(found);
        self.publish();
    }

    /// The listed sections to QML as JSON, and whether Show more is there.
    fn publish(mut self: Pin<&mut Self>) {
        let mut rust = self.as_mut().rust_mut();
        let sections: Vec<serde_json::Value> = rust
            .changelog
            .sections()
            .iter()
            .map(|section| section.to_json())
            .collect();
        rust.sections_json = QString::from(serde_json::Value::Array(sections).to_string().as_str());
        rust.has_more = rust.changelog.has_more();
        self.sections_changed();
    }
}

/// A new `WhatsNewModel` as a `QObject*` address, for the engine's `whatsNew` context property.
pub fn new_address(current: &str, last_run: &str, notes_dir: &str) -> usize {
    qobject::new_whats_new_model(
        &QString::from(current),
        &QString::from(last_run),
        &QString::from(notes_dir),
    ) as usize
}
