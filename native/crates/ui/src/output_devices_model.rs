// SPDX-License-Identifier: GPL-3.0-only

//! MH-OUTDEV: `OutputModuleDevices`, the vJoy
//! selector's model (`VJoySelector.qml`), registered in `Gremlin.Device` by `program_types`
//! and made by `ModelFactory` only (`FACTORY_ONLY`). The rules are
//! [`gremlin_core::output_devices`]; this file holds the Qt object, the installed
//! [`OutputDevicesPort`] (the app's adapter over the output module and the vJoy driver) and
//! the notice that makes every live object read its list again (`signal.cantSendChanged`,
//! D-05-CANT-SEND-LIVE).
//!
//! The notice reaches an object through the Qt event loop (a queued
//! call), not at once on the sending thread; the list is read again when the main thread
//! is next free.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_output_devices"]
        fn new_output_devices(parent: usize) -> *mut OutputModuleDevices;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(QList_QVariant, vjoy_devices, cxx_name = "vjoyDevices", READ = vjoy_devices_get, NOTIFY = choices_changed)]
        #[qproperty(QList_QVariant, input_choices, cxx_name = "inputChoices", READ = input_choices_get, NOTIFY = choices_changed)]
        #[qproperty(QList_QVariant, valid_types, cxx_name = "validTypes", READ = valid_types_get, WRITE = valid_types_set, NOTIFY = valid_types_changed)]
        #[qproperty(bool, has_valid, cxx_name = "hasValidVJoyDevices", READ = has_valid_get, NOTIFY = choices_changed)]
        #[qproperty(bool, current_unclaimed, cxx_name = "currentUnclaimed", READ = current_unclaimed_get, NOTIFY = choices_changed)]
        #[qproperty(QString, current_reason, cxx_name = "currentReason", READ = current_reason_get, NOTIFY = choices_changed)]
        type OutputModuleDevices = super::OutputModuleDevicesRust;

        #[qsignal]
        fn choices_changed(self: Pin<&mut OutputModuleDevices>);
        #[qsignal]
        fn valid_types_changed(self: Pin<&mut OutputModuleDevices>);
        #[qsignal]
        fn current_selection_changed(
            self: Pin<&mut OutputModuleDevices>,
            vjoy_id: i32,
            input_type: QString,
            input_id: i32,
        );
        #[qsignal]
        fn current_values_changed(
            self: Pin<&mut OutputModuleDevices>,
            vjoy_name: QString,
            input_name: QString,
        );

        fn vjoy_devices_get(self: &OutputModuleDevices) -> QList_QVariant;
        fn input_choices_get(self: &OutputModuleDevices) -> QList_QVariant;
        fn valid_types_get(self: &OutputModuleDevices) -> QList_QVariant;
        fn valid_types_set(self: Pin<&mut OutputModuleDevices>, value: &QList_QVariant);
        fn has_valid_get(self: &OutputModuleDevices) -> bool;
        fn current_unclaimed_get(self: &OutputModuleDevices) -> bool;
        fn current_reason_get(self: &OutputModuleDevices) -> QString;

        #[qinvokable]
        #[cxx_name = "setState"]
        fn set_state(
            self: Pin<&mut OutputModuleDevices>,
            vjoy_name: &QString,
            input_name: &QString,
        );
        #[qinvokable]
        #[cxx_name = "setInitialState"]
        fn set_initial_state(
            self: Pin<&mut OutputModuleDevices>,
            vjoy_id: i32,
            input_type: &QString,
            input_id: i32,
        );
        /// `_update_choices` slot: the list is read again.
        #[qinvokable]
        #[cxx_name = "_update_choices"]
        fn update_choices(self: Pin<&mut OutputModuleDevices>);
    }

    impl cxx_qt::Threading for OutputModuleDevices {}
    impl cxx_qt::Initialize for OutputModuleDevices {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QVariant};
use gremlin_core::notices::{Delivery, Topic};
use gremlin_core::output_devices::{Event, OutputDevices, OutputDevicesPort, PickerSnapshot};
use gremlin_core::sync::lock;

static PORT: Mutex<Option<Arc<dyn OutputDevicesPort>>> = Mutex::new(None);

/// Installs what the vJoy selector reads (the app's adapter); replaces an earlier one. Objects
/// made afterwards use it.
pub fn set_port(port: Arc<dyn OutputDevicesPort>) {
    *lock(&PORT) = Some(port);
}

fn port() -> Option<Arc<dyn OutputDevicesPort>> {
    lock(&PORT).clone()
}

/// Handles to the objects that exist (a handle fails once its object is deleted).
static LIVE: Mutex<Vec<CxxQtThread<qobject::OutputModuleDevices>>> = Mutex::new(Vec::new());

/// Rust state behind `OutputModuleDevices`: the rules' owner (none without an installed
/// port: every list is empty).
#[derive(Default)]
pub struct OutputModuleDevicesRust {
    devices: Option<OutputDevices>,
}

impl cxx_qt::Initialize for qobject::OutputModuleDevices {
    fn initialize(mut self: Pin<&mut Self>) {
        match port() {
            Some(port) => self.as_mut().rust_mut().devices = Some(OutputDevices::new(port)),
            None => log::error!(
                target: "system",
                "OutputModuleDevices made before its port was installed"
            ),
        }
        lock(&LIVE).push(self.qt_thread());
    }
}

fn strings(items: Vec<String>) -> QList<QVariant> {
    let mut out = QList::<QVariant>::default();
    for item in items {
        out.append(QVariant::from(&QString::from(item.as_str())));
    }
    out
}

impl qobject::OutputModuleDevices {
    fn devices(&self) -> Option<&OutputDevices> {
        self.rust().devices.as_ref()
    }

    /// Sends what a call changed, in the order the rules give it.
    fn announce(mut self: Pin<&mut Self>, events: Vec<Event>) {
        for event in events {
            match event {
                Event::ChoicesChanged => self.as_mut().choices_changed(),
                Event::ValidTypesChanged => self.as_mut().valid_types_changed(),
                Event::CurrentSelectionChanged(vjoy_id, input_type, input_id) => {
                    self.as_mut().current_selection_changed(
                        i32::try_from(vjoy_id).unwrap_or_default(),
                        QString::from(input_type.as_str()),
                        i32::try_from(input_id).unwrap_or_default(),
                    );
                }
                Event::CurrentValuesChanged(vjoy_name, input_name) => {
                    self.as_mut().current_values_changed(
                        QString::from(vjoy_name.as_str()),
                        QString::from(input_name.as_str()),
                    );
                }
            }
        }
    }

    /// Runs `call` on the rules' owner and sends what it answers; an `Err` is logged as
    /// `what` (the call raised into Qt, which printed it).
    fn run(
        mut self: Pin<&mut Self>,
        what: &str,
        call: impl FnOnce(&mut OutputDevices) -> Result<Vec<Event>, String>,
    ) {
        let answer = {
            let mut state = self.as_mut().rust_mut();
            state.devices.as_mut().map(call)
        };
        match answer {
            Some(Ok(events)) => self.announce(events),
            Some(Err(error)) => {
                log::error!(target: "system", "OutputModuleDevices.{what}: {error}");
            }
            None => {}
        }
    }

    fn vjoy_devices_get(&self) -> QList<QVariant> {
        strings(
            self.devices()
                .map(OutputDevices::vjoy_devices)
                .unwrap_or_default(),
        )
    }

    fn input_choices_get(&self) -> QList<QVariant> {
        strings(
            self.devices()
                .map(OutputDevices::input_choices)
                .unwrap_or_default(),
        )
    }

    fn valid_types_get(&self) -> QList<QVariant> {
        strings(
            self.devices()
                .map(OutputDevices::valid_types)
                .unwrap_or_default(),
        )
    }

    fn valid_types_set(self: Pin<&mut Self>, value: &QList<QVariant>) {
        // A value that isn't a text is refused as an unknown type name (the type name's
        // `lower()` is refused).
        let names: Vec<String> = value
            .iter()
            .map(|v| {
                v.value::<QString>()
                    .map(|s| s.to_string())
                    .unwrap_or_default()
            })
            .collect();
        self.run("validTypes", |devices| devices.set_valid_types(&names));
    }

    fn has_valid_get(&self) -> bool {
        self.devices().is_some_and(OutputDevices::has_valid)
    }

    fn current_unclaimed_get(&self) -> bool {
        self.devices().is_some_and(OutputDevices::current_unclaimed)
    }

    fn current_reason_get(&self) -> QString {
        QString::from(
            self.devices()
                .map(OutputDevices::current_reason)
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn set_state(self: Pin<&mut Self>, vjoy_name: &QString, input_name: &QString) {
        let (vjoy_name, input_name) = (vjoy_name.to_string(), input_name.to_string());
        self.run("setState", |devices| {
            Ok(devices.set_state(&vjoy_name, &input_name))
        });
    }

    fn set_initial_state(self: Pin<&mut Self>, vjoy_id: i32, input_type: &QString, input_id: i32) {
        let input_type = input_type.to_string();
        self.run("setInitialState", |devices| {
            devices.set_initial_state(i64::from(vjoy_id), &input_type, i64::from(input_id))
        });
    }

    fn update_choices(self: Pin<&mut Self>) {
        self.run("_update_choices", |devices| Ok(devices.update_choices()));
    }

    /// The same, from a snapshot the notice read once for every live object.
    fn update_choices_from(self: Pin<&mut Self>, snapshot: &PickerSnapshot) {
        self.run("_update_choices", |devices| {
            Ok(devices.update_choices_from(snapshot))
        });
    }
}

/// `signal.cantSendChanged`: every live object reads its list again (main thread).
/// One snapshot of the modules and the driver is read for the notice, by the first object to
/// run on the main thread; the others use it (it is dropped with the notice).
fn cant_send_changed() {
    let Some(port) = port() else {
        return;
    };
    let shared: Arc<OnceLock<PickerSnapshot>> = Arc::new(OnceLock::new());
    lock(&LIVE).retain(|handle| {
        let (port, shared) = (Arc::clone(&port), Arc::clone(&shared));
        handle
            .queue(move |model| {
                let snapshot = shared.get_or_init(|| OutputDevices::snapshot(port.as_ref()));
                model.update_choices_from(snapshot);
            })
            .is_ok()
    });
}

/// A new `OutputModuleDevices` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_address(parent: usize) -> usize {
    qobject::new_output_devices(parent) as usize
}

/// Puts `OutputModuleDevices` in `ModelFactory`'s list and follows `cantSendChanged` on the
/// installed hub (`program_types::install` calls it once the hosts are installed).
pub fn register() {
    crate::program_types::factory_register("OutputModuleDevices", new_address);
    if let Some(hosts) = crate::program_types::hosts() {
        // For the program's life (the hub closes at quit, S13).
        let _ = hosts.notices.subscribe(
            Topic::CantSendChanged,
            Delivery::Auto,
            Arc::new(|_| cant_send_changed()),
        );
    }
}

#[cfg(test)]
mod tests;
