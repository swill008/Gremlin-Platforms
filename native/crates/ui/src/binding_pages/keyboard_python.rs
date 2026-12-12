// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's Python side (05 S128, S131): one Python object
//! (`gremlin.ui.rust_install._KeyboardBackend`, a `_LayoutProfileBackend` with the Keyboard's
//! own calls) answers the profile questions and the Keyboard module file's layout, names and
//! key table; the program's key events and unsaved-layout notices come in through
//! `keyboard_key` and `keyboard_pending`. A model made by QML finds its backend here
//! (`set_keyboard_backend`). Kept apart from `python.rs`, which holds the other screens'
//! blocks.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use pyo3::prelude::*;

use super::control_layout::{Event, InputKey, ProfileAccess};
use super::keyboard_layout::{
    Code, KeyHooks, KeyLayout, KeyboardBackend, KeyboardEnv, KeyboardEvent,
};
use super::live_follow::FollowState;
use super::qt_base::{EventQueue, LayoutHost};
use crate::python::{with_gil, PyLayoutProfile};

/// The Python test guards (`RealCallBlocked`, `RealRunnerBlocked`): never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

static BACKEND: Mutex<Option<Py<PyAny>>> = Mutex::new(None);

/// What a Keyboard model made by QML is made of.
pub(crate) struct Parts {
    pub backend: PyKeyboard,
    pub hooks: Rc<Shared>,
    pub queue: EventQueue,
    pub host: Arc<dyn LayoutHost>,
}

/// The queue and the Python object: what the page's backend and the
/// model's key events share.
pub(crate) struct Shared {
    py: Py<PyAny>,
    queue: EventQueue,
}

impl Shared {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.py
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("Keyboard page: {name} raised: {}", e.value(py));
                    default
                })
        })
    }
}

impl KeyHooks for Shared {
    fn keyboard_event(&self, event: &KeyboardEvent) {
        match event {
            KeyboardEvent::StampChanged => self.queue.page_signal("stampChanged"),
            KeyboardEvent::FollowInput(key) => self.queue.page_signal_text("followInput", key),
        }
    }
    fn follow_state(&self) -> FollowState {
        let (input_highlighting, suspended, runtime_active) =
            self.call("follow_state", (), (false, false, false), |v| v.extract());
        FollowState {
            input_highlighting,
            suspended,
            runtime_active,
        }
    }
}

/// [`KeyboardBackend`] over the Python object.
pub(crate) struct PyKeyboard {
    shared: Rc<Shared>,
    profile: PyLayoutProfile,
}

impl ProfileAccess for PyKeyboard {
    forward_profile!(profile);
}

impl KeyboardEnv for PyKeyboard {
    fn layout(&self) -> KeyLayout {
        let (groups, order, group_of): (Vec<String>, Vec<String>, Vec<(String, String)>) = self
            .shared
            .call("layout", (), Default::default(), |v| v.extract());
        KeyLayout {
            groups,
            order,
            group_of,
        }
    }
    fn friendly_name_for(&self, ident: i64) -> String {
        self.shared
            .call("friendly_name_for", (ident,), String::new(), |v| {
                v.extract()
            })
    }
    fn friendly_name(&self, ident: i64) -> String {
        self.shared
            .call("friendly_name", (ident,), String::new(), |v| v.extract())
    }
    fn set_pending(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        self.shared.call(
            "set_pending",
            (
                layout.groups.clone(),
                layout.order.clone(),
                layout.group_of.clone(),
                names.to_vec(),
            ),
            (),
            |_| Ok(()),
        );
    }
    fn profile_codes(&self) -> Vec<Code> {
        self.shared
            .call("profile_codes", (), Vec::new(), |v| v.extract())
    }
    fn key_name(&self, code: Code) -> String {
        self.shared
            .call("key_name", (code.0, code.1), String::new(), |v| v.extract())
    }
    fn virtual_code(&self, code: Code) -> Option<i64> {
        self.shared
            .call("virtual_code", (code.0, code.1), None, |v| v.extract())
    }
}

impl KeyboardBackend for PyKeyboard {
    fn event(&self, event: &Event) {
        self.shared.queue.event(event);
        // `groupsChanged.connect(keyGroupsChanged)`: it follows at once.
        if *event == Event::GroupsChanged {
            self.shared.queue.page_signal("keyGroupsChanged");
        }
    }
    fn rows_changed(&self, change: super::control_layout::RowChange) {
        self.shared.queue.rows(change);
    }
    fn keyboard_event(&self, event: &KeyboardEvent) {
        self.shared.keyboard_event(event);
    }
    fn guid_text(&self) -> String {
        self.shared
            .call("guid_text", (), String::new(), |v| v.extract())
    }
    fn item_note(&self, real: Option<&InputKey>) -> String {
        let key = real.map(|k| (k.device.clone(), k.kind.name(), k.id, k.mode.clone()));
        self.shared
            .call("item_note", (key,), String::new(), |v| v.extract())
    }
    fn follow_state(&self) -> FollowState {
        self.shared.follow_state()
    }
}

/// The parts of a model made by QML; `None` (logged) when no backend was set.
pub(crate) fn new_parts() -> Option<Parts> {
    let backend = with_gil(|py| {
        BACKEND
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|b| b.clone_ref(py))
    });
    let Some(backend) = backend else {
        log::error!("KeyboardLayoutModel: no backend (gremlin_ui.set_keyboard_backend)");
        return None;
    };
    let guid: String = with_gil(|py| {
        backend
            .bind(py)
            .call_method0("guid_text")
            .and_then(|v| v.extract())
            .unwrap_or_default()
    });
    // The key events and the notices come in through the backend (connected once).
    with_gil(|py| {
        if let Err(e) = backend.bind(py).call_method0("attach") {
            log::error!("Keyboard page: attach raised: {}", e.value(py));
        }
    });
    let queue = EventQueue::new();
    let shared = Rc::new(Shared {
        py: with_gil(|py| backend.clone_ref(py)),
        queue: queue.clone(),
    });
    let host: Arc<dyn LayoutHost> =
        with_gil(|py| Arc::new(PyLayoutProfile::new(backend.clone_ref(py), &guid)));
    let profile = PyLayoutProfile::new(backend, &guid);
    Some(Parts {
        backend: PyKeyboard {
            shared: shared.clone(),
            profile,
        },
        hooks: shared,
        queue,
        host,
    })
}

/// Installs the Python side of the Keyboard page (`rust_install._KeyboardBackend`).
/// Replaces an earlier one.
#[pyfunction]
fn set_keyboard_backend(backend: Py<PyAny>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// A key of the Keyboard module's claim was pressed or released (`ident` is
/// `key_id_of(event.identifier)`; `None`: not a key, nothing happens): every live model counts
/// it now.
#[pyfunction]
fn keyboard_key(ident: Option<i64>, pressed: bool, synthetic: bool) {
    let Some(ident) = ident else {
        return;
    };
    crate::keyboard_layout_model::deliver_key(ident, pressed, synthetic);
}

/// The unsaved Keyboard layout was discarded or replaced (`store.add_pending_listener`): every
/// live model reads it again and drops its Undo steps.
#[pyfunction]
fn keyboard_pending() {
    crate::keyboard_layout_model::deliver_pending();
}

/// One of the program's change notices (`signal.profileChanged`, `modeRenamed`, `modeDeleted`,
/// `cantSendChanged`) for every live model: `name` is the Python hook's name (`_on_profile`,
/// `_on_mode_renamed`, `_on_mode_deleted`, `_on_cant_send`), `a` and `b` its arguments.
#[pyfunction]
fn keyboard_notice(name: &str, a: &str, b: &str) {
    crate::keyboard_layout_model::deliver_notice(name, a, b);
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_keyboard_backend, m)?)?;
    m.add_function(wrap_pyfunction!(keyboard_key, m)?)?;
    m.add_function(wrap_pyfunction!(keyboard_pending, m)?)?;
    m.add_function(wrap_pyfunction!(keyboard_notice, m)?)?;
    Ok(())
}
