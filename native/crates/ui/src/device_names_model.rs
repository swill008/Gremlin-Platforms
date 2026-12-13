// SPDX-License-Identifier: GPL-3.0-only

//! QML-TYPES (J3): `DeviceNames` (`gremlin/ui/device_names.py`), the shown name of a device
//! for QML (`DialogDeviceMappingEditor.qml`), registered in `Gremlin.Device` by
//! `program_types` and made by `ModelFactory` only. `display(key, default)` is the alias the
//! user gave, else `default`; `changed` is the one "shown name changed" notice
//! (`signal.deviceNamesChanged`, D-01-OWNER-NOTICES). The names' owner is
//! `gremlin_core::device_aliases`; the app installs it as a [`NameSource`].
//!
//! Difference from Python: the notice reaches an object through the Qt event loop (a queued
//! call), not at once on the sending thread (as `output_devices_model`).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_device_names"]
        fn new_device_names(parent: usize) -> *mut DeviceNames;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        type DeviceNames = super::DeviceNamesRust;

        #[qsignal]
        fn changed(self: Pin<&mut DeviceNames>);

        #[qinvokable]
        fn display(self: &DeviceNames, key: &QString, fallback: &QString) -> QString;
    }

    impl cxx_qt::Threading for DeviceNames {}
    impl cxx_qt::Initialize for DeviceNames {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use gremlin_core::notices::{Delivery, Topic};
use gremlin_core::sync::lock;

/// Where a device's shown name comes from (`device_aliases.display_name`).
pub trait NameSource: Send + Sync {
    /// The alias the user gave `key`, else `fallback`.
    fn display(&self, key: &str, fallback: &str) -> String;
}

static SOURCE: Mutex<Option<Arc<dyn NameSource>>> = Mutex::new(None);

/// Installs the names' owner (the app, once the device names exist); replaces an earlier one.
pub fn set_source(source: Arc<dyn NameSource>) {
    *lock(&SOURCE) = Some(source);
}

/// What `display` answers: the source's name, else `fallback` (no source installed).
pub fn shown_name(key: &str, fallback: &str) -> String {
    let source = lock(&SOURCE).clone();
    source.map_or_else(|| fallback.to_owned(), |s| s.display(key, fallback))
}

/// Handles to the objects that exist (a handle fails once its object is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::DeviceNames>>> = Mutex::new(Vec::new());

/// Rust state behind `DeviceNames` (none: the names are the owner's).
#[derive(Default)]
pub struct DeviceNamesRust;

impl cxx_qt::Initialize for qobject::DeviceNames {
    fn initialize(self: Pin<&mut Self>) {
        lock(&LIVE).push(self.qt_thread());
    }
}

impl qobject::DeviceNames {
    fn display(&self, key: &QString, fallback: &QString) -> QString {
        QString::from(shown_name(&key.to_string(), &fallback.to_string()).as_str())
    }
}

/// `signal.deviceNamesChanged`: every live object says `changed` (main thread).
fn names_changed() {
    lock(&LIVE).retain(|handle| handle.queue(|model| model.changed()).is_ok());
}

/// A new `DeviceNames` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_address(parent: usize) -> usize {
    qobject::new_device_names(parent) as usize
}

/// Puts `DeviceNames` in `ModelFactory`'s list and follows `deviceNamesChanged` on the
/// installed hub (`program_types::install` calls it once the hosts are installed).
pub fn register() {
    crate::program_types::factory_register("DeviceNames", new_address);
    if let Some(hosts) = crate::program_types::hosts() {
        // For the program's life (the hub closes at quit, S13).
        let _ = hosts.notices.subscribe(
            Topic::DeviceNamesChanged,
            Delivery::Auto,
            Arc::new(|_| names_changed()),
        );
    }
}

