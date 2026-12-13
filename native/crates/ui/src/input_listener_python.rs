// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-25): removed at J3 (the switch); the hybrid's Python relay factory, whole file

//! The hybrid's side of `InputListenerModel` (screen 25): the Python relay
//! (`rust_install._ListenerRelay`) made per model by the factory installed with
//! `gremlin_ui.set_input_listener_backend`. The relay does what the program does around the
//! rules (event signals, mouse hook, highlighting, the Esc timer, the input-thread filters)
//! and forwards each event that passed by calling the model's `heard(kind, spec)`. The Rust
//! program has its own relay ([`crate::input_listener::relay`]) and never loads this.

use std::sync::{Arc, Mutex, RwLock};

use pyo3::prelude::*;
use serde_json::Value;

use crate::input_listener::relay::Done;
use crate::input_listener::{Effect, Heard, ListenerRules};
use crate::input_listener_model::Core;
use crate::python::{is_guard, with_gil};

static FACTORY: RwLock<Option<Py<PyAny>>> = RwLock::new(None);

/// Installs the factory that makes a model's relay: `factory(address: int) -> relay` (`address`
/// the new model's `QObject*`). Replaces an earlier one.
pub fn set_factory(factory: Py<PyAny>) {
    *FACTORY.write().unwrap_or_else(|e| e.into_inner()) = Some(factory);
}

/// The Python-relay core for the model at `address`; `None` when no factory is installed.
pub(crate) fn core(address: usize, done: &Done) -> Option<Arc<dyn Core>> {
    let relay = with_gil(|py| {
        let factory = FACTORY
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|f| f.clone_ref(py))?;
        match factory.call1(py, (address,)) {
            Ok(relay) => Some(relay),
            Err(e) => {
                log::error!("InputListenerModel: backend failed: {}", e.value(py));
                None
            }
        }
    })?;
    Some(Arc::new(PyCore {
        rules: Mutex::new(ListenerRules::new()),
        relay,
        done: Arc::clone(done),
    }))
}

struct PyCore {
    rules: Mutex<ListenerRules>,
    relay: Py<PyAny>,
    done: Done,
}

impl PyCore {
    fn rules(&self) -> std::sync::MutexGuard<'_, ListenerRules> {
        self.rules.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Calls a method of the relay. A raising call is logged as a slot of Python's model
    /// would have shown it (RUST-H8-SLOT-RAISE) and the rest goes on.
    fn call(
        &self,
        name: &str,
        run: impl for<'py> FnOnce(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
    ) {
        with_gil(|py| {
            if let Err(e) = run(self.relay.bind(py)) {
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

    /// Carries out what the rules ask of the program, in order.
    fn run(&self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Hold => self.call("hold", |r| r.call_method0("hold")),
                Effect::Connect => {
                    self.call("connect_listeners", |r| r.call_method0("connect_listeners"))
                }
                Effect::CancelAbort => {
                    self.call("cancel_abort", |r| r.call_method0("cancel_abort"))
                }
                Effect::Disconnect => self.call("disconnect_listeners", |r| {
                    r.call_method0("disconnect_listeners")
                }),
                Effect::Release => self.call("release", |r| r.call_method0("release")),
                Effect::Terminated(inputs) => (self.done)(inputs),
            }
        }
    }
}

impl Core for PyCore {
    fn event_types(&self) -> Vec<String> {
        self.rules().event_types().to_vec()
    }

    fn set_event_types(&self, names: &[String]) -> Result<bool, String> {
        let changed = self.rules().set_event_types(names)?;
        if changed {
            let kept = self.event_types();
            self.call("set_event_types", |r| {
                r.call_method1("set_event_types", (kept,))
            });
        }
        Ok(changed)
    }

    fn multiple_inputs(&self) -> bool {
        self.rules().multiple_inputs()
    }

    fn set_multiple_inputs(&self, value: bool) -> bool {
        self.rules().set_multiple_inputs(value)
    }

    fn enabled(&self) -> bool {
        self.rules().enabled()
    }

    fn set_enabled(&self, on: bool) -> bool {
        let outcome = self.rules().set_enabled(on);
        if outcome.changed {
            self.run(outcome.effects);
        }
        outcome.changed
    }

    fn input_count(&self) -> usize {
        self.rules().inputs().len()
    }

    fn heard(&self, kind: &str, spec: &str) {
        let parsed: Option<Value> = gremlin_core::pyjson::parse(spec).ok();
        let heard = parsed.as_ref().and_then(Heard::from_json);
        let pressed = parsed
            .as_ref()
            .is_some_and(|v| v["p"].as_bool().unwrap_or(false));
        let esc = parsed
            .as_ref()
            .is_some_and(|v| v["esc"].as_bool().unwrap_or(false));
        let effects = {
            let mut rules = self.rules();
            match (kind, heard) {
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
