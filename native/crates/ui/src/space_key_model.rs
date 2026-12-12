// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceMapSpaceKey`: whether Space is held down, for Space + left-drag panning in Edit (07
//! S14); `DialogDeviceMappingEditor.qml` (`import Gremlin.Backend`). Moved from
//! `gremlin/ui/device_map_options.py`, the same name and signal (`heldChanged`). The rule is
//! [`crate::device_map::space_key`]; the application-wide key filter is `src/space_key.cpp`
//! (installed when the model is made, owned by it), which calls `_onEvent` with each key press
//! or release and each application deactivation. It only watches: no event is accepted.
//! `heldChanged` is sent from `_onEvent` once the new value is stored, as Python's was.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("gremlin_ui_space_key.h");

        /// Installs the application-wide key filter (`space_key.cpp`).
        #[cxx_name = "gremlin_ui_space_key_install"]
        fn space_key_install(model: Pin<&mut DeviceMapSpaceKey>);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, held, READ = get_held, NOTIFY = held_changed)]
        type DeviceMapSpaceKey = super::SpaceKeyRust;

        fn get_held(self: &DeviceMapSpaceKey) -> bool;

        #[qsignal]
        fn held_changed(self: Pin<&mut DeviceMapSpaceKey>);

        /// One event the filter saw: the event type, the key and the auto-repeat flag.
        #[qinvokable]
        #[cxx_name = "_onEvent"]
        fn on_event(self: Pin<&mut DeviceMapSpaceKey>, kind: i32, key: i32, auto_repeat: bool);
    }

    impl cxx_qt::Initialize for DeviceMapSpaceKey {}
}

use std::pin::Pin;

use cxx_qt::CxxQtType;

use crate::device_map::space_key::SpaceKey;

/// Rust state behind `DeviceMapSpaceKey`.
#[derive(Default)]
pub struct SpaceKeyRust {
    rules: SpaceKey,
}

impl cxx_qt::Initialize for qobject::DeviceMapSpaceKey {
    fn initialize(self: Pin<&mut Self>) {
        qobject::space_key_install(self);
    }
}

impl qobject::DeviceMapSpaceKey {
    fn get_held(&self) -> bool {
        self.rules.held()
    }

    fn on_event(mut self: Pin<&mut Self>, kind: i32, key: i32, auto_repeat: bool) {
        // The state is stored before the signal goes out; nothing is borrowed across it.
        let changed = self
            .as_mut()
            .rust_mut()
            .get_mut()
            .rules
            .event(kind, key, auto_repeat);
        if changed {
            self.held_changed();
        }
    }
}
