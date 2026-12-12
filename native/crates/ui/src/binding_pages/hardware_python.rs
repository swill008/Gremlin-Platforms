// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-17): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! The Device Bindings page's Python side (05 S142): [`PyHardwareBackend`] answers the page's
//! [`HardwareBackend`] over one Python object (`gremlin.ui.rust_install._HardwareBackend`,
//! one per model: the pane's draft is its own) and sends the engine's stream into the page's
//! [`EventQueue`]. The profile questions go through [`PyLayoutProfile`]; the factory that makes
//! the Python object is installed once (`set_hardware_backend`, like `EditLock`'s backend).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Mutex;

use pyo3::prelude::*;

use super::control_layout::{Event, InputKey, Leaf, ProfileAccess, RowChange};
use super::hardware_layout::{DeviceInfo, HardwareBackend, HardwareEnv, HardwareEvent};
use super::keyboard_layout::KeyLayout;
use super::logical_layout::Claim;
use super::qt_base::EventQueue;
use crate::python::{py_key, PyLayoutProfile};

/// The announced input indices, in the order their `_emitInputItemChanged` page signals were
/// queued (the page signal has no arguments; the model reads its index here).
pub type AnnouncedInputs = Rc<RefCell<VecDeque<i64>>>;

static FACTORY: Mutex<Option<Py<PyAny>>> = Mutex::new(None);

/// Installs the factory (Python at start-up): a callable that returns a new backend object
/// for each model. Installing again replaces it.
#[pyfunction]
pub(crate) fn set_hardware_backend(factory: Py<PyAny>) {
    *FACTORY.lock().unwrap_or_else(|e| e.into_inner()) = Some(factory);
}

/// A new backend object for a model; `None` (logged) when none is installed or it raises.
pub(crate) fn make_backend() -> Option<Py<PyAny>> {
    crate::python::with_gil(|py| {
        let factory = FACTORY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|f| f.clone_ref(py));
        let Some(factory) = factory else {
            log::error!("Device Bindings page: no backend installed");
            return None;
        };
        match factory.call0(py) {
            Ok(backend) => Some(backend),
            Err(e) => {
                log::error!("Device Bindings page: backend failed: {}", e.value(py));
                None
            }
        }
    })
}

/// The page's [`HardwareBackend`] over a Python object.
pub(crate) struct PyHardwareBackend {
    profile: PyLayoutProfile,
    queue: EventQueue,
    inputs: AnnouncedInputs,
}

impl PyHardwareBackend {
    pub(crate) fn new(backend: Py<PyAny>, queue: EventQueue, inputs: AnnouncedInputs) -> Self {
        Self {
            // No device yet: the page's uuid is the zero one (`device_uuid` of an empty guid).
            profile: PyLayoutProfile::new(backend, "00000000-0000-0000-0000-000000000000"),
            queue,
            inputs,
        }
    }
}

type Pairs = Vec<(String, String)>;
type ClaimIds = Vec<(String, Vec<i64>)>;
type ClaimNames = Vec<(String, i64, String)>;

impl HardwareEnv for PyHardwareBackend {
    fn device_info(&self, guid: &str) -> Option<DeviceInfo> {
        let got: Option<(Vec<i64>, i64, i64, i64)> =
            self.profile
                .call("device_info", (guid,), None, |v| v.extract());
        got.map(
            |(axis_indices, axis_count, button_count, hat_count)| DeviceInfo {
                axis_indices,
                axis_count,
                button_count,
                hat_count,
            },
        )
    }

    fn device_uuid(&self, guid: &str) -> Option<String> {
        self.profile
            .call("device_uuid", (guid,), None, |v| v.extract())
    }

    fn claim(&self, guid: &str, device_name: &str) -> Claim {
        let (ids, friendly): (ClaimIds, ClaimNames) =
            self.profile
                .call("claim", (guid, device_name), Default::default(), |v| {
                    v.extract()
                });
        Claim { ids, friendly }
    }

    fn mapping_name(&self, device_guid: &str, kind: &str, hid: i64) -> Option<String> {
        self.profile
            .call("mapping_name", (device_guid, kind, hid), None, |v| {
                v.extract()
            })
    }

    fn plain_name(&self, kind: &str, hid: i64) -> String {
        self.profile
            .call("plain_name", (kind, hid), String::new(), |v| v.extract())
    }

    fn layout_for(&self, guid: &str, device_name: &str) -> KeyLayout {
        let (groups, order, group_of): (Vec<String>, Vec<String>, Pairs) =
            self.profile
                .call("layout_for", (guid, device_name), Default::default(), |v| {
                    v.extract()
                });
        KeyLayout {
            groups,
            order,
            group_of,
        }
    }

    fn pending_names(&self, guid: &str) -> Option<Pairs> {
        self.profile
            .call("pending_names", (guid,), None, |v| v.extract())
    }

    fn set_pending(
        &mut self,
        guid: &str,
        layout: &KeyLayout,
        names: &[(String, String)],
        name: &str,
    ) {
        self.profile.call(
            "set_pending",
            (
                guid,
                layout.groups.clone(),
                layout.order.clone(),
                layout.group_of.clone(),
                names.to_vec(),
                name,
            ),
            (),
            |_| Ok(()),
        );
    }

    fn follow_device(&self, uuid: &str) {
        self.profile.set_guid(uuid);
    }
}

impl ProfileAccess for PyHardwareBackend {
    forward_profile!(profile);
}

impl HardwareBackend for PyHardwareBackend {
    fn event(&self, event: &Event) {
        self.queue.event(event);
    }

    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }

    fn hardware_event(&self, event: &HardwareEvent) {
        match event {
            HardwareEvent::PaneChanged => self.queue.page_signal("paneChanged"),
            HardwareEvent::FiltersChanged => self.queue.page_signal("filtersChanged"),
            HardwareEvent::DeviceChanged => self.queue.page_signal("deviceChanged"),
            HardwareEvent::InputItemChanged(index) => {
                // `signal.inputItemChanged.emit(index)`, sent in its place in the stream.
                self.inputs.borrow_mut().push_back(*index);
                self.queue.page_signal("_emitInputItemChanged");
            }
        }
    }

    fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String {
        self.profile.call(
            "item_note",
            (real.map(py_key), indices.map(<[usize]>::to_vec)),
            String::new(),
            |v| v.extract(),
        )
    }

    fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf> {
        self.profile
            .call("sequence_leaves", (py_key(real), index), Vec::new(), |v| {
                v.extract()
            })
    }

    fn sequence_is_simple(&self, real: Option<&InputKey>, index: usize) -> bool {
        self.profile
            .call("sequence_is_simple", (real.map(py_key), index), true, |v| {
                v.extract()
            })
    }

    fn run_edit(&self) -> super::control_layout::Res<()> {
        self.profile.call_res("run_edit", (), |_| Ok(()))
    }

    fn type_filter_names(&self) -> Vec<String> {
        self.profile
            .call("type_filter_names", (), Vec::new(), |v| v.extract())
    }
}
