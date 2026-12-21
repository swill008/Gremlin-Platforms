// SPDX-License-Identifier: GPL-3.0-only

//! `XboxSetupModel`: the Xbox Setup window's pad count and Xbox output switch (06, D-XBOX-PADS),
//! made by QML
//! (`XboxSetupModel {}` in `DialogXboxSetup.qml`, `import Gremlin.Backend`). The rules are in
//! [`crate::xbox_setup`]. When the pad count changes (the signal hub's `xboxPadsChanged`, forwarded
//! by `gremlin_ui.xbox_pads_changed()`), every live model re-reads it and emits `padCountChanged`.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, pad_count, READ, NOTIFY = pad_count_changed)]
        #[qproperty(bool, output_on, READ, NOTIFY = output_on_changed)]
        #[qproperty(i32, max_pads, READ, CONSTANT)]
        type XboxSetupModel = super::XboxSetupModelRust;

        #[qsignal]
        fn pad_count_changed(self: Pin<&mut XboxSetupModel>);

        #[qsignal]
        fn output_on_changed(self: Pin<&mut XboxSetupModel>);

        /// Map to Xbox bindings (any mode) on the pads above `n`.
        #[qinvokable]
        fn bindings_outside(self: &XboxSetupModel, n: i32) -> QStringList;

        /// OK: turn pads 1 to `n` on and the Xbox output switch to `on` (the count is
        /// clamped; nothing when both are unchanged).
        #[qinvokable]
        fn apply(self: &XboxSetupModel, n: i32, on: bool);

        /// Re-reads the pad count and the switch and emits their signals.
        #[qinvokable]
        fn refresh(self: Pin<&mut XboxSetupModel>);
    }

    impl cxx_qt::Threading for XboxSetupModel {}
    impl cxx_qt::Initialize for XboxSetupModel {}
}

use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};

use crate::xbox_setup;

/// Rust state behind `XboxSetupModel`.
pub struct XboxSetupModelRust {
    pad_count: i32,
    output_on: bool,
    max_pads: i32,
}

impl Default for XboxSetupModelRust {
    fn default() -> Self {
        Self {
            pad_count: 1,
            output_on: true,
            max_pads: xbox_setup::MAX_PADS,
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::XboxSetupModel>>> = Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::XboxSetupModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().pad_count = xbox_setup::pad_count();
        self.as_mut().rust_mut().output_on = xbox_setup::output_on();
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

impl qobject::XboxSetupModel {
    fn bindings_outside(&self, n: i32) -> QStringList {
        xbox_setup::bindings_outside(n)
            .iter()
            .map(|s| QString::from(s.as_str()))
            .collect()
    }

    fn apply(&self, n: i32, on: bool) {
        xbox_setup::apply(n, on);
    }

    fn refresh(mut self: Pin<&mut Self>) {
        let count = xbox_setup::pad_count();
        if count != self.pad_count {
            self.as_mut().rust_mut().pad_count = count;
        }
        // Emitted even when equal: the model emitted on every hub signal, and a
        // SpinBox bound to the count must re-read after a refused or clamped apply.
        self.as_mut().pad_count_changed();
        let on = xbox_setup::output_on();
        if on != self.output_on {
            self.as_mut().rust_mut().output_on = on;
        }
        self.output_on_changed();
    }
}

/// Tells every live model the pad count may have changed (called on the main thread).
pub fn pads_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        handle
            .queue(|model| {
                model.refresh();
            })
            .is_ok()
    });
}
