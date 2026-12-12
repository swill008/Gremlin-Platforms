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
        fn heard(self: Pin<&mut InputListenerModel>, kind: &QString, spec: &QString);
    }

    impl cxx_qt::Initialize for InputListenerModel {}
}

use std::pin::Pin;
use std::sync::RwLock;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};
use pyo3::prelude::*;
use serde_json::Value;

use crate::control_layout_model::{strings_of, variant_of};
use crate::input_listener::{Effect, Heard, ListenerRules};
use crate::python::{is_guard, with_gil};

// TEMP (TMP-25): removed at J2 screen 25 (Record Inputs backend); the Python relay factory (FACTORY, set_factory, relay)
static FACTORY: RwLock<Option<Py<PyAny>>> = RwLock::new(None);

/// Installs the factory that makes a model's relay: `factory(address: int) -> relay` (`address`
/// the new model's `QObject*`). Replaces an earlier one.
pub fn set_factory(factory: Py<PyAny>) {
    *FACTORY.write().unwrap_or_else(|e| e.into_inner()) = Some(factory);
}

/// A new model, parentless, as a `QObject*` address (the caller owns it).
pub fn new_address() -> usize {
    qobject::new_input_listener_model() as usize
}

/// Rust state behind `InputListenerModel`.
#[derive(Default)]
pub struct InputListenerModelRust {
    rules: ListenerRules,
    relay: Option<Py<PyAny>>,
}

impl InputListenerModelRust {
    /// Calls a method of the relay. A raising call is logged as a slot of Python's model
    /// would have shown it (RUST-H8-SLOT-RAISE) and the rest goes on.
    fn call(
        &self,
        name: &str,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
    ) {
        let Some(relay) = &self.relay else { return };
        with_gil(|py| {
            if let Err(e) = run(relay.bind(py)) {
                if is_guard(py, &e) {
                    panic!("{}", e.value(py));
                }
                log::error!(
                    target: "system",
                    "InputListenerModel: {name} raised: {}: {}",
                    e.get_type(py).name().map(|n| n.to_string()).unwrap_or_default(),
                    e.value(py)
                );
            }
        });
    }
}

impl cxx_qt::Initialize for qobject::InputListenerModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let address = std::ptr::from_ref::<qobject::InputListenerModel>(&self) as usize;
        let relay = with_gil(|py| {
            let factory = FACTORY
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .map(|f| f.clone_ref(py));
            let Some(factory) = factory else {
                log::error!("InputListenerModel: no backend installed");
                return None;
            };
            match factory.call1(py, (address,)) {
                Ok(relay) => Some(relay),
                Err(e) => {
                    log::error!("InputListenerModel: backend failed: {}", e.value(py));
                    None
                }
            }
        });
        self.as_mut().rust_mut().relay = relay;
    }
}

impl qobject::InputListenerModel {
    /// Carries out what the rules ask of the program, in order.
    fn run(mut self: Pin<&mut Self>, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Hold => self.rust().call("hold", |r| r.call_method0("hold")),
                Effect::Connect => self
                    .rust()
                    .call("connect_listeners", |r| r.call_method0("connect_listeners")),
                Effect::CancelAbort => self
                    .rust()
                    .call("cancel_abort", |r| r.call_method0("cancel_abort")),
                Effect::Disconnect => self.rust().call("disconnect_listeners", |r| {
                    r.call_method0("disconnect_listeners")
                }),
                Effect::Release => self.rust().call("release", |r| r.call_method0("release")),
                Effect::Terminated(inputs) => {
                    let maps = Value::Array(inputs.iter().map(Heard::to_json).collect());
                    self.as_mut().listening_terminated(variant_of(&maps));
                }
            }
        }
    }

    fn get_event_types(&self) -> QStringList {
        let mut list = QStringList::default();
        for name in self.rust().rules.event_types() {
            list.append(QString::from(name.as_str()));
        }
        list
    }

    fn set_event_types(mut self: Pin<&mut Self>, value: &QStringList) {
        let names = strings_of(value);
        let result = self.as_mut().rust_mut().rules.set_event_types(&names);
        match result {
            Ok(true) => {
                let kept: Vec<String> = self.rust().rules.event_types().to_vec();
                self.rust().call("set_event_types", |r| {
                    r.call_method1("set_event_types", (kept,))
                });
                self.event_types_changed();
            }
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
        self.rust().rules.multiple_inputs()
    }

    fn set_multiple_inputs(mut self: Pin<&mut Self>, value: bool) {
        if self.as_mut().rust_mut().rules.set_multiple_inputs(value) {
            self.multiple_inputs_changed(value);
        }
    }

    fn get_enabled(&self) -> bool {
        self.rust().rules.enabled()
    }

    fn set_enabled(mut self: Pin<&mut Self>, value: bool) {
        let outcome = self.as_mut().rust_mut().rules.set_enabled(value);
        if outcome.changed {
            self.as_mut().run(outcome.effects);
            self.enabled_changed(value);
        }
    }

    fn get_current_input(&self) -> QString {
        // Python's list of events read in a QML label as one U+FFFF each.
        let count = self.rust().rules.inputs().len();
        QString::from("\u{ffff}".repeat(count).as_str())
    }

    fn heard(mut self: Pin<&mut Self>, kind: &QString, spec: &QString) {
        let kind = kind.to_string();
        let parsed: Option<Value> = gremlin_core::pyjson::parse(&spec.to_string()).ok();
        let heard = parsed.as_ref().and_then(Heard::from_json);
        let pressed = parsed
            .as_ref()
            .is_some_and(|v| v["p"].as_bool().unwrap_or(false));
        let esc = parsed
            .as_ref()
            .is_some_and(|v| v["esc"].as_bool().unwrap_or(false));
        let effects = {
            let rules = &mut self.as_mut().rust_mut().rules;
            match (kind.as_str(), heard) {
                ("button", Some(h)) => rules.button(h, pressed),
                ("single", Some(h)) => rules.single(h),
                ("key", Some(h)) => rules.key(h, pressed, esc),
                ("aborted", _) => rules.aborted(),
                _ => {
                    log::error!(target: "system", "InputListenerModel: unreadable event {kind}");
                    Vec::new()
                }
            }
        };
        self.run(effects);
    }
}
