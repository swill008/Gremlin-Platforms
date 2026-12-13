// SPDX-License-Identifier: GPL-3.0-only

//! `VoiceSettingsModel`: the Voice Settings panel for QML (09 S181-S193; `VoiceSettingsModel {}`
//! with `import Gremlin.Backend`, in `OptionVoiceSettings.qml`). Every object reads the one
//! backend ([`crate::backends::voice_settings`]), which holds the rules; this file only shows
//! its [`View`] and passes the user's actions on.
//!
//! Downloads and Test voice end on program threads; those threads write the backend's shared
//! state, and the panel calls `refresh()` from a timer while it shows, so the model changes
//! only on the main thread (as `OscTestMode` does).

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
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QStringList, engine_names, READ = get_engine_names, NOTIFY = changed)]
        #[qproperty(i32, engine_index, READ = get_engine_index, WRITE = set_engine_index, NOTIFY = changed)]
        #[qproperty(QStringList, voice_names, READ = get_voice_names, NOTIFY = changed)]
        #[qproperty(QStringList, voice_details, READ = get_voice_details, NOTIFY = changed)]
        #[qproperty(i32, voice_index, READ = get_voice_index, WRITE = set_voice_index, NOTIFY = changed)]
        #[qproperty(f64, speed, READ = get_speed, WRITE = set_speed, NOTIFY = changed)]
        #[qproperty(i32, volume, READ = get_volume, WRITE = set_volume, NOTIFY = changed)]
        #[qproperty(bool, download_visible, READ = get_download_visible, NOTIFY = changed)]
        #[qproperty(QString, download_text, READ = get_download_text, NOTIFY = changed)]
        #[qproperty(QString, download_detail, READ = get_download_detail, NOTIFY = changed)]
        #[qproperty(bool, downloading, READ = get_downloading, NOTIFY = changed)]
        #[qproperty(f64, progress, READ = get_progress, NOTIFY = changed)]
        #[qproperty(bool, remove_visible, READ = get_remove_visible, NOTIFY = changed)]
        #[qproperty(bool, testing, READ = get_testing, NOTIFY = changed)]
        #[qproperty(QString, note, READ = get_note, NOTIFY = changed)]
        #[qproperty(bool, note_warn, READ = get_note_warn, NOTIFY = changed)]
        #[qproperty(QString, confirm_text, READ = get_confirm_text, NOTIFY = changed)]
        type VoiceSettingsModel = super::VoiceSettingsModelRust;

        fn get_engine_names(self: &VoiceSettingsModel) -> QStringList;
        fn get_engine_index(self: &VoiceSettingsModel) -> i32;
        fn set_engine_index(self: Pin<&mut VoiceSettingsModel>, index: i32);
        fn get_voice_names(self: &VoiceSettingsModel) -> QStringList;
        fn get_voice_details(self: &VoiceSettingsModel) -> QStringList;
        fn get_voice_index(self: &VoiceSettingsModel) -> i32;
        fn set_voice_index(self: Pin<&mut VoiceSettingsModel>, index: i32);
        fn get_speed(self: &VoiceSettingsModel) -> f64;
        fn set_speed(self: Pin<&mut VoiceSettingsModel>, speed: f64);
        fn get_volume(self: &VoiceSettingsModel) -> i32;
        fn set_volume(self: Pin<&mut VoiceSettingsModel>, volume: i32);
        fn get_download_visible(self: &VoiceSettingsModel) -> bool;
        fn get_download_text(self: &VoiceSettingsModel) -> QString;
        fn get_download_detail(self: &VoiceSettingsModel) -> QString;
        fn get_downloading(self: &VoiceSettingsModel) -> bool;
        fn get_progress(self: &VoiceSettingsModel) -> f64;
        fn get_remove_visible(self: &VoiceSettingsModel) -> bool;
        fn get_testing(self: &VoiceSettingsModel) -> bool;
        fn get_note(self: &VoiceSettingsModel) -> QString;
        fn get_note_warn(self: &VoiceSettingsModel) -> bool;
        fn get_confirm_text(self: &VoiceSettingsModel) -> QString;

        #[qsignal]
        fn changed(self: Pin<&mut VoiceSettingsModel>);

        /// Reads the backend again; `changed` when anything differs.
        #[qinvokable]
        fn refresh(self: Pin<&mut VoiceSettingsModel>);

        /// Engine row `index` was picked (Microsoft online may ask first: `confirmText`).
        #[qinvokable]
        fn choose_engine(self: Pin<&mut VoiceSettingsModel>, index: i32);

        /// Voice row `index` was picked.
        #[qinvokable]
        fn choose_voice(self: Pin<&mut VoiceSettingsModel>, index: i32);

        /// Download: starts only on this click.
        #[qinvokable]
        fn download(self: Pin<&mut VoiceSettingsModel>);

        #[qinvokable]
        fn cancel_download(self: Pin<&mut VoiceSettingsModel>);

        #[qinvokable]
        fn remove(self: Pin<&mut VoiceSettingsModel>);

        /// Test voice; pressing it while it speaks stops it.
        #[qinvokable]
        fn test_voice(self: Pin<&mut VoiceSettingsModel>);

        /// The answer to the Microsoft online question.
        #[qinvokable]
        fn confirm_online(self: Pin<&mut VoiceSettingsModel>, accepted: bool);
    }

    impl cxx_qt::Initialize for VoiceSettingsModel {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use crate::backends::voice_settings::{RustVoiceSettingsBackend, View};

static BACKEND: Mutex<Option<Arc<RustVoiceSettingsBackend>>> = Mutex::new(None);

/// Installs the backend the panels read (the program does, at start); replaces an earlier one.
pub fn set_backend(backend: Arc<RustVoiceSettingsBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

fn backend() -> Option<Arc<RustVoiceSettingsBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn snapshot() -> View {
    backend().map(|b| b.view()).unwrap_or_default()
}

/// Rust state behind `VoiceSettingsModel`: what the panel last read.
#[derive(Default)]
pub struct VoiceSettingsModelRust {
    shown: View,
}

fn list(items: &[String]) -> QStringList {
    let mut out = QStringList::default();
    for item in items {
        out.append(QString::from(item.as_str()));
    }
    out
}

impl cxx_qt::Initialize for qobject::VoiceSettingsModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().shown = snapshot();
    }
}

impl qobject::VoiceSettingsModel {
    fn get_engine_names(&self) -> QStringList {
        list(&self.rust().shown.engine_names)
    }
    fn get_engine_index(&self) -> i32 {
        self.rust().shown.engine_index
    }
    fn get_voice_names(&self) -> QStringList {
        list(&self.rust().shown.voice_names)
    }
    fn get_voice_details(&self) -> QStringList {
        list(&self.rust().shown.voice_details)
    }
    fn get_voice_index(&self) -> i32 {
        self.rust().shown.voice_index
    }
    fn get_speed(&self) -> f64 {
        self.rust().shown.speed
    }
    fn get_volume(&self) -> i32 {
        self.rust().shown.volume
    }
    fn get_download_visible(&self) -> bool {
        self.rust().shown.download_visible
    }
    fn get_download_text(&self) -> QString {
        QString::from(self.rust().shown.download_text.as_str())
    }
    fn get_download_detail(&self) -> QString {
        QString::from(self.rust().shown.download_detail.as_str())
    }
    fn get_downloading(&self) -> bool {
        self.rust().shown.downloading
    }
    fn get_progress(&self) -> f64 {
        self.rust().shown.progress
    }
    fn get_remove_visible(&self) -> bool {
        self.rust().shown.remove_visible
    }
    fn get_testing(&self) -> bool {
        self.rust().shown.testing
    }
    fn get_note(&self) -> QString {
        QString::from(self.rust().shown.note.as_str())
    }
    fn get_note_warn(&self) -> bool {
        self.rust().shown.note_warn
    }
    fn get_confirm_text(&self) -> QString {
        QString::from(self.rust().shown.confirm_text.as_str())
    }

    fn refresh(mut self: Pin<&mut Self>) {
        let now = snapshot();
        if self.rust().shown != now {
            self.as_mut().rust_mut().shown = now;
            self.as_mut().changed();
        }
    }

    fn set_engine_index(self: Pin<&mut Self>, index: i32) {
        self.choose_engine(index);
    }

    fn set_voice_index(self: Pin<&mut Self>, index: i32) {
        self.choose_voice(index);
    }

    fn set_speed(self: Pin<&mut Self>, speed: f64) {
        if let Some(b) = backend() {
            b.set_speed(speed);
        }
        self.refresh();
    }

    fn set_volume(self: Pin<&mut Self>, volume: i32) {
        if let Some(b) = backend() {
            b.set_volume(volume);
        }
        self.refresh();
    }

    fn choose_engine(self: Pin<&mut Self>, index: i32) {
        if let (Some(b), Ok(row)) = (backend(), usize::try_from(index)) {
            // A NeedsConfirm answer is also held by the backend (`confirmText`).
            let _ = b.choose_engine(row);
        }
        self.refresh();
    }

    fn choose_voice(self: Pin<&mut Self>, index: i32) {
        if let (Some(b), Ok(row)) = (backend(), usize::try_from(index)) {
            b.choose_voice(row);
        }
        self.refresh();
    }

    fn download(self: Pin<&mut Self>) {
        if let Some(b) = backend() {
            b.download();
        }
        self.refresh();
    }

    fn cancel_download(self: Pin<&mut Self>) {
        if let Some(b) = backend() {
            b.cancel_download();
        }
        self.refresh();
    }

    fn remove(self: Pin<&mut Self>) {
        if let Some(b) = backend() {
            b.remove();
        }
        self.refresh();
    }

    fn test_voice(self: Pin<&mut Self>) {
        if let Some(b) = backend() {
            b.test_voice();
        }
        self.refresh();
    }

    fn confirm_online(self: Pin<&mut Self>, accepted: bool) {
        if let Some(b) = backend() {
            b.confirm_online(accepted);
        }
        self.refresh();
    }
}
