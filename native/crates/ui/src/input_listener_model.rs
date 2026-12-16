// SPDX-License-Identifier: GPL-3.0-only

//! `InputListenerModel`: the Record Inputs prompt's listener (screen 25; moved from
//! `gremlin/ui/util.py`, the same name and signals; `InputListenerModel {}` in
//! `InputListener.qml` and `KeyboardPage.qml`, `import Gremlin.Backend`, and
//! `gremlin_ui.new_input_listener_model()` for Python's Search backend). The rules are
//! [`crate::input_listener`]; what the program does (connecting to its event signals, the
//! mouse hook, input highlighting, the 1 s Esc timer and the stateful input-thread filters)
//! is Python's `rust_install._ListenerRelay`, made per model by the factory installed with
//! `gremlin_ui.set_input_listener_backend` and a child of this object. The relay forwards
//! each event that passed its filters by calling `heard(kind, spec)` on the Qt thread.
//!
//! `listeningTerminated` carries the inputs as plain maps (`deviceGuid`, `eventType`,
//! `identifier`), the form `InputListener.qml`'s `plain` slot made (Python's carried events).
//! `currentInput` reads the way Python's list of events did in a QML label: one U+FFFF per
//! input.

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
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("gremlin_ui_input_listener.h");

        /// A new `InputListenerModel` with no parent, made in C++; the caller owns it.
        #[cxx_name = "gremlin_ui_new_input_listener_model"]
        fn new_input_listener_model() -> *mut InputListenerModel;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QStringList, event_types, READ = get_event_types, WRITE = set_event_types, NOTIFY = event_types_changed)]
        #[qproperty(bool, multiple_inputs, READ = get_multiple_inputs, WRITE = set_multiple_inputs, NOTIFY = multiple_inputs_changed)]
        #[qproperty(bool, enabled, READ = get_enabled, WRITE = set_enabled, NOTIFY = enabled_changed)]
        #[qproperty(QString, current_input, READ = get_current_input, NOTIFY = listening_terminated)]
        type InputListenerModel = super::InputListenerModelRust;

        /// Listening is done: the recorded inputs (plain maps), or none after Esc held.
        #[qsignal]
        fn listening_terminated(self: Pin<&mut InputListenerModel>, inputs: QVariant);
        #[qsignal]
        fn enabled_changed(self: Pin<&mut InputListenerModel>, enabled: bool);
        #[qsignal]
        fn event_types_changed(self: Pin<&mut InputListenerModel>);
        #[qsignal]
        fn multiple_inputs_changed(self: Pin<&mut InputListenerModel>, value: bool);

        fn get_event_types(self: &InputListenerModel) -> QStringList;
        fn set_event_types(self: Pin<&mut InputListenerModel>, value: &QStringList);
        fn get_multiple_inputs(self: &InputListenerModel) -> bool;
        fn set_multiple_inputs(self: Pin<&mut InputListenerModel>, value: bool);
        fn get_enabled(self: &InputListenerModel) -> bool;
        fn set_enabled(self: Pin<&mut InputListenerModel>, value: bool);
        fn get_current_input(self: &InputListenerModel) -> QString;

        /// One event the relay let through, on the Qt thread: `kind` is `button`, `single`,
        /// `key` or `aborted`; `spec` is `{"g": guid, "t": type name, "id": [ints],
        /// "p": pressed, "esc": bool}`.
        #[qinvokable]
        fn set_pointer_on_cancel(self: Pin<&mut InputListenerModel>, on: bool);

        #[qinvokable]
        fn heard(self: Pin<&mut InputListenerModel>, kind: &QString, spec: &QString);
    }

    impl cxx_qt::Initialize for InputListenerModel {}
    impl cxx_qt::Threading for InputListenerModel {}
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use serde_json::Value;

use crate::input_listener::relay::{self, Done, InputListener};
use crate::input_listener::Heard;
use crate::qjson::variant_of;

/// What the model needs of its listener: the Rust relay.
pub trait Core: Send + Sync {
    fn event_types(&self) -> Vec<String>;
    fn set_event_types(&self, names: &[String]) -> Result<bool, String>;
    fn multiple_inputs(&self) -> bool;
    fn set_multiple_inputs(&self, value: bool) -> bool;
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool) -> bool;
    fn input_count(&self) -> usize;
    /// The pointer is on (or left) the prompt's Cancel button: its clicks are not recorded.
    fn set_pointer_on_cancel(&self, on: bool);
    /// The Python relay's event hand-over (`heard`); the Rust relay has no such caller.
    fn heard(&self, _kind: &str, _spec: &str) {
        log::error!(target: "system", "InputListenerModel: heard() has no caller in the Rust program");
    }
}

impl Core for InputListener {
    fn event_types(&self) -> Vec<String> {
        InputListener::event_types(self)
    }
    fn set_event_types(&self, names: &[String]) -> Result<bool, String> {
        InputListener::set_event_types(self, names)
    }
    fn multiple_inputs(&self) -> bool {
        InputListener::multiple_inputs(self)
    }
    fn set_multiple_inputs(&self, value: bool) -> bool {
        InputListener::set_multiple_inputs(self, value)
    }
    fn enabled(&self) -> bool {
        InputListener::enabled(self)
    }
    fn set_enabled(&self, on: bool) -> bool {
        InputListener::set_enabled(self, on)
    }
    fn input_count(&self) -> usize {
        InputListener::input_count(self)
    }
    fn set_pointer_on_cancel(&self, on: bool) {
        InputListener::set_pointer_on_cancel(self, on);
    }
}

/// Rust state behind `InputListenerModel`.
#[derive(Default)]
pub struct InputListenerModelRust {
    core: Option<Arc<dyn Core>>,
}

/// Makes the listener behind a model whose Qt thread handle is `thread`.
fn make_core(
    address: usize,
    thread: CxxQtThread<qobject::InputListenerModel>,
) -> Option<Arc<dyn Core>> {
    // The queue's closure is `Send`: the handle goes behind a lock.
    let thread = Mutex::new(thread);
    let done: Done = Arc::new(move |inputs: Vec<Heard>| {
        // The inputs as plain maps, the form `InputListener.qml`'s `plain` slot made.
        let maps = Value::Array(inputs.iter().map(Heard::to_json).collect());
        let queued = gremlin_core::sync::lock(&thread).queue(move |model| {
            model.listening_terminated(variant_of(&maps));
        });
        if queued.is_err() {
            log::debug!(target: "system", "InputListenerModel: the model is gone");
        }
    });
    let _ = address;
    match relay::make(done) {
        Some(listener) => Some(listener),
        None => {
            log::error!("InputListenerModel: no backend installed");
            None
        }
    }
}

impl cxx_qt::Initialize for qobject::InputListenerModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let address = std::ptr::from_ref::<qobject::InputListenerModel>(&self) as usize;
        let core = make_core(address, self.qt_thread());
        self.as_mut().rust_mut().core = core;
    }
}

/// A `QStringList` as text.
fn strings_of(list: &QStringList) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

impl qobject::InputListenerModel {
    fn core(&self) -> Option<Arc<dyn Core>> {
        self.rust().core.clone()
    }

    fn get_event_types(&self) -> QStringList {
        let mut list = QStringList::default();
        if let Some(core) = self.core() {
            for name in core.event_types() {
                list.append(QString::from(name.as_str()));
            }
        }
        list
    }

    fn set_event_types(self: Pin<&mut Self>, value: &QStringList) {
        let Some(core) = self.core() else { return };
        match core.set_event_types(&strings_of(value)) {
            Ok(true) => self.event_types_changed(),
            Ok(false) => {}
            Err(text) => {
                log::error!(
                    target: "system",
                    "InputListenerModel: eventTypes raised: GremlinError: '{text}'"
                );
            }
        }
    }

    fn get_multiple_inputs(&self) -> bool {
        self.core().is_some_and(|c| c.multiple_inputs())
    }

    fn set_multiple_inputs(self: Pin<&mut Self>, value: bool) {
        if self.core().is_some_and(|c| c.set_multiple_inputs(value)) {
            self.multiple_inputs_changed(value);
        }
    }

    fn get_enabled(&self) -> bool {
        self.core().is_some_and(|c| c.enabled())
    }

    fn set_enabled(self: Pin<&mut Self>, value: bool) {
        if self.core().is_some_and(|c| c.set_enabled(value)) {
            self.enabled_changed(value);
        }
    }

    fn get_current_input(&self) -> QString {
        // Python's list of events read in a QML label as one U+FFFF each.
        let count = self.core().map_or(0, |c| c.input_count());
        QString::from("\u{ffff}".repeat(count).as_str())
    }

    fn set_pointer_on_cancel(self: Pin<&mut Self>, on: bool) {
        if let Some(core) = self.core() {
            core.set_pointer_on_cancel(on);
        }
    }

    fn heard(self: Pin<&mut Self>, kind: &QString, spec: &QString) {
        if let Some(core) = self.core() {
            core.heard(&kind.to_string(), &spec.to_string());
        }
    }
}

#[cfg(test)]
mod tests;
