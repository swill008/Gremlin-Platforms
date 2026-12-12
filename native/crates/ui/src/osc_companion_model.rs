// SPDX-License-Identifier: GPL-3.0-only

//! `OscCompanionCheck`: runs the Companion setup check for the Output tab of OSC's Module
//! Setup, made by QML (`OscCompanionCheck {}`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/osc_companion_model.py`; the rules are in [`crate::osc_companion_window`].

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QList_QVariant, lines, READ = get_lines, NOTIFY = lines_changed)]
        type OscCompanionCheck = super::OscCompanionCheckRust;

        #[qsignal]
        fn lines_changed(self: Pin<&mut OscCompanionCheck>);

        fn get_lines(self: &OscCompanionCheck) -> QList_QVariant;

        /// Runs the check; `lines` is filled.
        #[qinvokable]
        fn run(self: Pin<&mut OscCompanionCheck>);
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};

use crate::osc_companion_window::{self as win, Companion};

/// Rust state behind `OscCompanionCheck`.
#[derive(Default)]
pub struct OscCompanionCheckRust {
    st: Companion,
}

impl qobject::OscCompanionCheck {
    fn get_lines(&self) -> QList<QVariant> {
        let mut list = QList::<QVariant>::default();
        for line in self.st.lines() {
            let mut map = QMap::<QMapPair_QString_QVariant>::default();
            if let Some(object) = line.as_object() {
                for (key, value) in object {
                    let variant = match value {
                        serde_json::Value::Bool(b) => QVariant::from(b),
                        serde_json::Value::String(s) => QVariant::from(&QString::from(s.as_str())),
                        other => QVariant::from(&QString::from(other.to_string().as_str())),
                    };
                    map.insert(QString::from(key.as_str()), variant);
                }
            }
            list.append(QVariant::from(&map));
        }
        list
    }

    fn run(mut self: Pin<&mut Self>) {
        if let Some(be) = win::backend() {
            self.as_mut().rust_mut().st.run(be.as_ref());
        }
        self.lines_changed();
    }
}
