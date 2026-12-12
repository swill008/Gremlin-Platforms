// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page over Python (05 S131, S142; screen 24 part 2b): the page's store,
//! links and program questions are one Python object
//! (`gremlin.ui.rust_install._LogicalPageBackend`, made per model by the factory Python
//! installs with [`set_logical_layout_backend`]); this file is the Rust side of its calls.
//! A call that raises where Python's `LogicalLayoutModel` let the exception reach the slot comes
//! back as a [`Raise`] (class name, `str(exc)`); elsewhere it is logged and reads as nothing.
//! The engine's stream goes into the page's [`EventQueue`] (the contract in
//! [`super::qt_base`]); the page's own signals are queued by name: `stampChanged`,
//! `followInput|<parent key>` and `axisTimerStarted` (the model's own sink handles those two).

use std::rc::Rc;
use std::sync::{Arc, RwLock};

use gremlin_core::event::InputType;
use pyo3::prelude::*;
use serde_json::Value;

use super::control_layout::{Event, Item, Page, ProfileAccess, Raise, Res, RowChange};
use super::live_follow::FollowState;
use super::logical_layout::{
    AssignModule, Claim, KeyInfo, LinkSource, LogicalBackend, LogicalEvent, LogicalHooks, OscRow,
    SrcId,
};
use super::qt_base::{EventQueue, LayoutHost};
use crate::python::{with_gil, PyLayoutProfile};

/// An item as the backend hands it: `(kind name, id, group, system name, user name, label,
/// row title, choice label, hide system)`.
type PyItem = (
    String,
    i64,
    Option<String>,
    String,
    String,
    String,
    String,
    String,
    bool,
);

/// A link source: `(handle, device id, kind name, id or scan code, extended flag for a key,
/// mode, action id, axis mode, axis scaling, button inverted)`.
type PySource = (
    usize,
    String,
    String,
    i64,
    Option<bool>,
    String,
    String,
    String,
    f64,
    bool,
);

/// An Assign Hardware module: `(name, guid, bus, claimed ids by kind word, friendly names
/// (kind word, id, name))`.
type PyAssign = (
    String,
    String,
    String,
    Vec<(String, Vec<i64>)>,
    Vec<(String, i64, String)>,
);

static FACTORY: RwLock<Option<Py<PyAny>>> = RwLock::new(None);

/// Installs the factory that makes a model's page backend: `factory(address: int) ->
/// _LogicalPageBackend` (`address` the new model's `QObject*`; the factory connects the
/// program's signals to it). Replaces an earlier one.
#[pyfunction]
fn set_logical_layout_backend(factory: Py<PyAny>) {
    *FACTORY.write().unwrap_or_else(|e| e.into_inner()) = Some(factory);
}

/// Calls the slot `name` (0 to 2 string arguments) of the Logical page model at `address`.
#[pyfunction]
fn logical_invoke(address: usize, name: &str, args: Vec<String>) -> bool {
    crate::logical_layout_model::invoke(address, name, &args)
}

pub(crate) fn register(m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_logical_layout_backend, m)?)?;
    m.add_function(wrap_pyfunction!(logical_invoke, m)?)
}

/// A new model's page and host: the page backend (made by the factory, which connected the
/// program's signals to the model at `address`) and the program's side. `None`: no factory.
pub(crate) fn make(address: usize, queue: &EventQueue) -> Option<(PyLogical, Arc<dyn LayoutHost>)> {
    with_gil(|py| {
        let factory = FACTORY
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|f| f.clone_ref(py))?;
        let made = factory
            .call1(py, (address,))
            .and_then(|backend| {
                let guid: String = backend.call_method0(py, "device_guid")?.extract(py)?;
                Ok((backend, guid))
            })
            .map_err(|e| log::error!("LogicalLayoutModel: backend failed: {}", e.value(py)))
            .ok()?;
        let (backend, guid) = made;
        let host: Arc<dyn LayoutHost> =
            Arc::new(PyLayoutProfile::new(backend.clone_ref(py), &guid));
        let page = PyLogical {
            profile: PyLayoutProfile::new(backend.clone_ref(py), &guid),
            backend,
            guid,
            queue: queue.clone(),
        };
        Some((page, host))
    })
}

pub(crate) struct PyLogical {
    profile: PyLayoutProfile,
    backend: Py<PyAny>,
    guid: String,
    queue: EventQueue,
}

/// The Python guards (`RealCallBlocked`, `RealRunnerBlocked`) are never swallowed.
fn is_guard(py: Python<'_>, e: &PyErr) -> bool {
    e.get_type(py)
        .name()
        .is_ok_and(|n| n == "RealCallBlocked" || n == "RealRunnerBlocked")
}

impl Drop for PyLogical {
    /// The model is gone: Python lets go of its relay.
    fn drop(&mut self) {
        with_gil(|py| {
            if let Err(e) = self.backend.bind(py).call_method0("closed") {
                log::error!("Logical Device page: closed raised: {}", e.value(py));
            }
        });
    }
}

impl PyLogical {
    fn call<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        default: T,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> T {
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
                .unwrap_or_else(|e| {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    log::error!("Logical Device page: {name} raised: {}", e.value(py));
                    default
                })
        })
    }

    fn call_res<T>(
        &self,
        name: &str,
        args: impl for<'py> pyo3::call::PyCallArgs<'py>,
        extract: impl FnOnce(Bound<'_, PyAny>) -> PyResult<T>,
    ) -> Res<T> {
        with_gil(|py| {
            match self
                .backend
                .bind(py)
                .call_method1(name, args)
                .and_then(extract)
            {
                Ok(v) => Ok(v),
                Err(e) => {
                    if is_guard(py, &e) {
                        panic!("{}", e.value(py));
                    }
                    let kind = e
                        .get_type(py)
                        .name()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|_| "Exception".into());
                    let message = e.value(py).str().map(|s| s.to_string()).unwrap_or_default();
                    Err(Raise::new(&kind, &message))
                }
            }
        })
    }

    fn json_text(v: &Bound<'_, PyAny>) -> PyResult<Value> {
        let text: String = v.extract()?;
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn item_of(t: PyItem) -> Option<Item> {
        let kind = InputType::from_name(&t.0).ok()?;
        Some(Item {
            kind,
            id: t.1,
            identifier: format!("{}-{}", kind.name(), t.1),
            group: t.2.filter(|g| !g.is_empty()),
            system_name: t.3,
            second_name: t.4,
            label: t.5,
            row_title: t.6,
            choice_label: t.7,
            hide_system: Some(t.8),
            code: None,
        })
    }
}

impl ProfileAccess for PyLogical {
    forward_profile!(profile);
}

impl Page for PyLogical {
    fn event(&self, event: &Event) {
        self.queue.event(event);
    }
    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }
    fn device_guid(&self) -> String {
        self.guid.clone()
    }
    fn identifier(&self, kind: InputType, input_id: i64) -> String {
        format!("{}-{input_id}", kind.name())
    }
    /// `signal.logicalDeviceModified.emit()`, at once: the program's listeners (this page's
    /// own notice is skipped while the step runs) hear it inside the step, as in Python.
    fn emit_store_changed(&mut self) {
        self.call("emit_store_changed", (), (), |_| Ok(()));
    }
    fn memento(&self) -> Value {
        self.call("store_memento", (), Value::Null, |v| Self::json_text(&v))
    }
    fn restore_memento(&mut self, memento: &Value) -> Res<()> {
        self.call_res("store_restore", (memento.to_string(),), |_| Ok(()))
    }
    fn group_names(&self) -> Vec<String> {
        self.call("group_names", (), Vec::new(), |v| v.extract())
    }
    fn ordered(&self) -> Vec<Item> {
        self.call("store_items", (), Vec::new(), |v| {
            let items: Vec<PyItem> = v.extract()?;
            Ok(items.into_iter().filter_map(Self::item_of).collect())
        })
    }
    fn exists(&self, identifier: &str) -> bool {
        self.call("store_exists", (identifier,), false, |v| v.extract())
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.call("store_item", (identifier,), None, |v| {
            Ok(v.extract::<Option<PyItem>>()?.and_then(Self::item_of))
        })
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.call_res("store_ensure_group", (name,), |_| Ok(()))
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        self.call_res("store_rename_group", (old, new), |_| Ok(()))
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.call_res("store_delete_group", (name,), |_| Ok(()))
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.call_res("store_place", (identifier, group, before), |_| Ok(()))
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.call_res("store_move_group_before", (name, before), |_| Ok(()))
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.call_res("store_sort_within", (how,), |_| Ok(()))
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.call_res("store_sort_groups", (), |_| Ok(()))
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.call_res("store_set_user_label", (identifier, text), |_| Ok(()))
    }
    fn delete(&mut self, identifier: &str) -> Res<()> {
        self.call_res("store_delete", (identifier,), |_| Ok(()))
    }
    fn set_hide_system(&mut self, identifier: &str, hide: bool) {
        self.call("store_set_hide_system", (identifier, hide), (), |_| Ok(()));
    }
}

fn src_json(id: &SrcId) -> Value {
    match id {
        SrcId::Num(n) => Value::from(*n),
        SrcId::Key(scan, ext) => serde_json::json!([scan, ext]),
    }
}

impl LogicalBackend for PyLogical {
    fn hooks(&self) -> Rc<dyn LogicalHooks> {
        Rc::new(PyHooks {
            backend: with_gil(|py| self.backend.clone_ref(py)),
            queue: self.queue.clone(),
        })
    }
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource> {
        self.call("links_for", (kind.name(), id), Vec::new(), |v| {
            let rows: Vec<PySource> = v.extract()?;
            Ok(rows
                .into_iter()
                .filter_map(|r| {
                    Some(LinkSource {
                        handle: r.0,
                        device_id: r.1,
                        kind: InputType::from_name(&r.2).ok()?,
                        id: match r.4 {
                            Some(ext) => SrcId::Key(r.3, ext),
                            None => SrcId::Num(r.3),
                        },
                        mode: r.5,
                        action_id: r.6,
                        axis_mode: r.7,
                        axis_scaling: r.8,
                        button_inverted: r.9,
                    })
                })
                .collect())
        })
    }
    fn link_record(&self, source: &LinkSource, op: &str) -> Value {
        self.call("link_record", (source.handle, op), Value::Null, |v| {
            Self::json_text(&v)
        })
    }
    fn add_link(&mut self, record: &Value) -> bool {
        self.call("add_link", (record.to_string(),), false, |v| v.extract())
    }
    fn remove_link(&mut self, record: &Value) -> bool {
        self.call("remove_link", (record.to_string(),), false, |v| v.extract())
    }
    fn detach_links(&mut self, kind: InputType, id: i64) -> Vec<Value> {
        self.call("detach_links", (kind.name(), id), Vec::new(), |v| {
            let texts: Vec<String> = v.extract()?;
            Ok(texts
                .iter()
                .map(|t| serde_json::from_str(t).unwrap_or(Value::Null))
                .collect())
        })
    }
    fn device_name(&self, guid: &str) -> String {
        self.call("device_name", (guid,), "Device".to_owned(), |v| v.extract())
    }
    fn key_name(&self, scan: i64, extended: bool) -> Option<String> {
        self.call("key_name", (scan, extended), None, |v| v.extract())
    }
    fn action_exists(&self, id: &str) -> bool {
        self.call("action_exists", (id,), false, |v| v.extract())
    }
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()> {
        self.call_res("set_axis_mode", (id, mode), |_| Ok(()))
    }
    fn set_axis_scaling(&mut self, id: &str, scale: f64) {
        self.call("set_axis_scaling", (id, scale), (), |_| Ok(()));
    }
    fn set_button_inverted(&mut self, id: &str, inverted: bool) {
        self.call("set_button_inverted", (id, inverted), (), |_| Ok(()));
    }
    fn create_many(
        &mut self,
        kind: InputType,
        count: i64,
        group: &str,
        user_name: &str,
    ) -> Res<()> {
        self.call_res(
            "create_many",
            (kind.name(), count, group, user_name),
            |_| Ok(()),
        )
    }
    fn assign_modules(&self) -> Vec<AssignModule> {
        self.call("assign_modules", (), Vec::new(), |v| {
            let rows: Vec<PyAssign> = v.extract()?;
            Ok(rows
                .into_iter()
                .map(|(name, guid, bus, ids, friendly)| AssignModule {
                    name,
                    guid,
                    bus,
                    claim: Claim { ids, friendly },
                })
                .collect())
        })
    }
    fn keyboard_keys(&self) -> Vec<KeyInfo> {
        self.call("keyboard_keys", (), Vec::new(), |v| {
            let rows: Vec<(i64, bool, String)> = v.extract()?;
            Ok(rows
                .into_iter()
                .map(|(scan_code, is_extended, name)| KeyInfo {
                    scan_code,
                    is_extended,
                    name,
                })
                .collect())
        })
    }
    fn osc_rows(&self) -> Vec<OscRow> {
        self.call("osc_rows", (), Vec::new(), |v| {
            let rows: Vec<(String, i64, String)> = v.extract()?;
            Ok(rows
                .into_iter()
                .filter_map(|(kind, input_id, label)| {
                    Some(OscRow {
                        input_type: InputType::from_name(&kind).ok()?,
                        input_id,
                        label,
                    })
                })
                .collect())
        })
    }
    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String> {
        let id = src_json(id).to_string();
        self.call("osc_uid_of", (kind.name(), id), None, |v| v.extract())
    }
    fn is_osc(&self, guid: &str) -> bool {
        self.call("is_osc", (guid,), false, |v| v.extract())
    }
    fn keyboard_guid(&self) -> String {
        self.call("keyboard_guid", (), String::new(), |v| v.extract())
    }
}

/// What an input event's handling asks of the program, off the engine: the page's signals into
/// its queue and the follow options from Python.
struct PyHooks {
    backend: Py<PyAny>,
    queue: EventQueue,
}

impl LogicalHooks for PyHooks {
    fn logical_event(&self, event: &LogicalEvent) {
        match event {
            LogicalEvent::StampChanged => self.queue.page_signal("stampChanged"),
            LogicalEvent::FollowInput(key) => {
                self.queue.page_signal(&format!("followInput|{key}"));
            }
            LogicalEvent::AxisTimerStarted => self.queue.page_signal("axisTimerStarted"),
        }
    }
    fn follow_state(&self) -> FollowState {
        let off = FollowState {
            input_highlighting: false,
            suspended: false,
            runtime_active: false,
        };
        with_gil(|py| {
            self.backend
                .bind(py)
                .call_method0("follow_state")
                .and_then(|v| v.extract::<(bool, bool, bool)>())
                .map(
                    |(input_highlighting, suspended, runtime_active)| FollowState {
                        input_highlighting,
                        suspended,
                        runtime_active,
                    },
                )
                .unwrap_or_else(|e| {
                    log::error!("Logical Device page: follow_state raised: {}", e.value(py));
                    off
                })
        })
    }
}
