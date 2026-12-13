// SPDX-License-Identifier: GPL-3.0-only

//! `OscTestMode`: OSC test mode for QML (09 S178-S180; OSC-SWITCH). `OscTestMode {}`,
//! `import Gremlin.Backend`, in the Trace window's OSC area, the OSC Monitor panel and the
//! Home OSC card. Every object reads the one backend ([`crate::backends::osc_test`]); the
//! switch and the status line are the OSC manager's, not this object's, so a switch made in one
//! place shows in the others. QML calls `refresh()` from a 250 ms timer while it shows: Send
//! test message ends on a program thread, so its result is picked up there.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, on, READ = get_on, NOTIFY = changed)]
        #[qproperty(QString, status_text, READ = get_status_text, NOTIFY = changed)]
        #[qproperty(QString, result_text, READ = get_result_text, NOTIFY = changed)]
        #[qproperty(bool, busy, READ = get_busy, NOTIFY = changed)]
        type OscTestMode = super::OscTestModeRust;

        fn get_on(self: &OscTestMode) -> bool;
        fn get_status_text(self: &OscTestMode) -> QString;
        fn get_result_text(self: &OscTestMode) -> QString;
        fn get_busy(self: &OscTestMode) -> bool;

        #[qsignal]
        fn changed(self: Pin<&mut OscTestMode>);

        /// Reads the backend again; `changed` when anything differs.
        #[qinvokable]
        fn refresh(self: Pin<&mut OscTestMode>);

        /// The switch: on or off.
        #[qinvokable]
        fn turn(self: Pin<&mut OscTestMode>, on: bool);

        /// Send test message (only while on).
        #[qinvokable]
        fn send(self: Pin<&mut OscTestMode>);
    }

    impl cxx_qt::Initialize for OscTestMode {}
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::backends::osc_test::backend;

/// What the views last read.
#[derive(Clone, Default, PartialEq)]
struct Shown {
    on: bool,
    status: String,
    result: String,
    busy: bool,
}

fn snapshot() -> Shown {
    backend()
        .map(|b| Shown {
            on: b.on(),
            status: b.status_text(),
            result: b.result_text(),
            busy: b.busy(),
        })
        .unwrap_or_default()
}

/// Rust state behind `OscTestMode`.
#[derive(Default)]
pub struct OscTestModeRust {
    shown: Shown,
}

impl cxx_qt::Initialize for qobject::OscTestMode {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().shown = snapshot();
    }
}

impl qobject::OscTestMode {
    fn get_on(&self) -> bool {
        self.rust().shown.on
    }
    fn get_status_text(&self) -> QString {
        QString::from(self.rust().shown.status.as_str())
    }
    fn get_result_text(&self) -> QString {
        QString::from(self.rust().shown.result.as_str())
    }
    fn get_busy(&self) -> bool {
        self.rust().shown.busy
    }

    fn refresh(mut self: Pin<&mut Self>) {
        let now = snapshot();
        if self.rust().shown != now {
            self.as_mut().rust_mut().shown = now;
            self.as_mut().changed();
        }
    }

    fn turn(self: Pin<&mut Self>, on: bool) {
        if let Some(b) = backend() {
            b.set_on(on);
        }
        self.refresh();
    }

    fn send(self: Pin<&mut Self>) {
        if let Some(b) = backend() {
            b.send_test();
        }
        self.refresh();
    }
}
