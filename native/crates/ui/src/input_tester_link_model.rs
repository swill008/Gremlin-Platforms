// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3): `InputTesterLink` (`gremlin/ui/input_tester_model.py`), the QML object
//! behind Tools > Input Tester... (`main_commands.js`), registered in `Gremlin.UI` by
//! `program_types` and made by `ModelFactory` only: `launch()` -> "" or the message to
//! show, `built`, `resultChanged`. The link itself (`gremlin.input_tester_link`) is the
//! installed [`crate::program_types::TesterLink`].

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_input_tester_link"]
        fn new_input_tester_link(parent: usize) -> *mut InputTesterLink;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(bool, built, READ = get_built, NOTIFY = result_changed)]
        type InputTesterLink = super::InputTesterLinkRust;

        #[qsignal]
        fn result_changed(self: Pin<&mut InputTesterLink>);

        fn get_built(self: &InputTesterLink) -> bool;

        #[qinvokable]
        fn launch(self: &InputTesterLink) -> QString;
    }
}

use cxx_qt_lib::QString;

/// Rust state behind `InputTesterLink` (none: the link is the installed host's).
#[derive(Default)]
pub struct InputTesterLinkRust;

impl qobject::InputTesterLink {
    fn get_built(&self) -> bool {
        crate::program_types::hosts().is_some_and(|h| h.tester.built())
    }

    fn launch(&self) -> QString {
        let text = crate::program_types::hosts().map_or_else(String::new, |h| h.tester.launch());
        QString::from(text.as_str())
    }
}

/// A new `InputTesterLink` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_address(parent: usize) -> usize {
    qobject::new_input_tester_link(parent) as usize
}

/// Puts `InputTesterLink` in `ModelFactory`'s list.
pub fn register() {
    crate::program_types::factory_register("InputTesterLink", new_address);
}
