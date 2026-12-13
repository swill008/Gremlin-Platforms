// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3): `OscModuleSetupLink` (`gremlin/ui/osc_option.py`), Options' one OSC line,
//! registered in `Gremlin.Config` by `program_types` and made by `ModelFactory` only:
//! `open()` sends `openOscModuleSetup` and answers True. (Its Options row, the widget's QML
//! file, is the Options window backend's.)

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_osc_setup_link"]
        fn new_osc_setup_link(parent: usize) -> *mut OscModuleSetupLink;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        type OscModuleSetupLink = super::OscModuleSetupLinkRust;

        #[qinvokable]
        fn open(self: &OscModuleSetupLink) -> bool;
    }
}

use gremlin_core::notices::{Notice, Origin, Topic};

/// Rust state behind `OscModuleSetupLink` (none).
#[derive(Default)]
pub struct OscModuleSetupLinkRust;

impl qobject::OscModuleSetupLink {
    /// `signal.openOscModuleSetup.emit()`; True (the signal always exists in the program).
    fn open(&self) -> bool {
        match crate::program_types::hosts() {
            Some(hosts) => {
                hosts
                    .notices
                    .send(Notice::Plain(Topic::OpenOscModuleSetup), Origin::Rust);
                true
            }
            None => false,
        }
    }
}

/// A new `OscModuleSetupLink` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_address(parent: usize) -> usize {
    qobject::new_osc_setup_link(parent) as usize
}

/// Puts `OscModuleSetupLink` in `ModelFactory`'s list.
pub fn register() {
    crate::program_types::factory_register("OscModuleSetupLink", new_address);
}
