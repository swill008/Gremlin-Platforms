// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-20): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! The OSC page's Python side (09 S122, S141, S145-S164): [`PyOscBackend`] answers the page's
//! [`OscBackend`] over one Python object (`gremlin.ui.rust_install._OscLayoutBackend`, one per
//! model: the pane's draft is its own) and sends the engine's stream into the page's
//! [`EventQueue`]. Lists and dicts cross as JSON text. The profile questions go through
//! [`PyLayoutProfile`]; the factory that makes the Python object is installed once
//! (`set_osc_layout_backend`).
//!
//! A notice that comes in while the page's own call into Python runs is kept in
//! [`OscNotices`] for [`OscBackend::take_notices`] (the page runs its handler nested in the
//! step, as Python's signal did).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

use gremlin_core::event::InputType;
use pyo3::prelude::*;
use serde_json::Value;

use super::control_layout::{Event, ProfileAccess, RowChange};
use super::keyboard_layout::KeyLayout;
use super::osc_layout::{OscBackend, OscEvent, OscInput, OscNotice, OSC_DEVICE_UUID};
use super::qt_base::EventQueue;
use crate::python::PyLayoutProfile;

/// Notices that arrived during a step, for the page to run nested.
pub type OscNotices = Rc<RefCell<Vec<OscNotice>>>;

static FACTORY: Mutex<Option<Py<PyAny>>> = Mutex::new(None);

/// Installs the factory (Python at start-up): a callable that returns a new backend object
/// for each model. Installing again replaces it.
#[pyfunction]
pub(crate) fn set_osc_layout_backend(factory: Py<PyAny>) {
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
            log::error!("OSC page: no backend installed");
            return None;
        };
        match factory.call0(py) {
            Ok(backend) => Some(backend),
            Err(e) => {
                log::error!("OSC page: backend failed: {}", e.value(py));
                None
            }
        }
    })
}

/// The page's [`OscBackend`] over a Python object.
pub(crate) struct PyOscBackend {
    profile: PyLayoutProfile,
    queue: EventQueue,
    notices: OscNotices,
}

type Pairs = Vec<(String, String)>;

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn rows_of(text: &str) -> Vec<Value> {
    match parse(text) {
        Value::Array(a) => a,
        _ => Vec::new(),
    }
}

impl PyOscBackend {
    pub(crate) fn new(backend: Py<PyAny>, queue: EventQueue, notices: OscNotices) -> Self {
        Self {
            profile: PyLayoutProfile::new(backend, OSC_DEVICE_UUID),
            queue,
            notices,
        }
    }

    fn text(&self, name: &str) -> String {
        self.profile.call(name, (), String::new(), |v| v.extract())
    }

    fn json_rows(&self, name: &str) -> Vec<Value> {
        rows_of(&self.text(name))
    }
}

impl ProfileAccess for PyOscBackend {
    forward_profile!(profile);
}

impl OscBackend for PyOscBackend {
    fn take_notices(&self) -> Vec<OscNotice> {
        std::mem::take(&mut *self.notices.borrow_mut())
    }
    fn event(&self, event: &Event) {
        self.queue.event(event);
    }
    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }
    fn osc_event(&self, event: &OscEvent) {
        match event {
            OscEvent::FeedbackMessageChanged => self.queue.page_signal("feedbackMessageChanged"),
            OscEvent::FeedbackEditorChanged => self.queue.page_signal("feedbackEditorChanged"),
            OscEvent::StampChanged => self.queue.page_signal("stampChanged"),
            OscEvent::FollowInput(key) => {
                self.notices_follow(key);
            }
        }
    }

    fn inputs(&self) -> Vec<OscInput> {
        self.json_rows("inputs")
            .iter()
            .filter_map(OscInput::from_json)
            .collect()
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        let word = if kind == InputType::JoystickAxis {
            "axis"
        } else {
            "button"
        };
        self.profile
            .call("uid_of", (word, id), None, |v| v.extract())
    }
    fn layout(&self) -> (KeyLayout, Pairs) {
        let (groups, order, group_of, names): (Vec<String>, Vec<String>, Pairs, Pairs) = self
            .profile
            .call("layout", (), Default::default(), |v| v.extract());
        (
            KeyLayout {
                groups,
                order,
                group_of,
            },
            names,
        )
    }
    fn set_layout(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        self.profile.call(
            "set_layout",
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
    fn rows_dict(&self) -> Value {
        parse(&self.text("rows_dict"))
    }
    fn load_rows(&mut self, rows: &Value) {
        self.profile
            .call("load_rows", (rows.to_string(),), (), |_| Ok(()));
    }
    fn delete_row(&mut self, uid: &str) {
        self.profile.call("delete_row", (uid,), (), |_| Ok(()));
    }

    fn stored_feedback(&self) -> Vec<Value> {
        self.json_rows("stored_feedback")
    }
    fn read_feedback(&self) -> Vec<Value> {
        self.json_rows("read_feedback")
    }
    fn write_feedback(&mut self, rows: &[Value]) -> Result<(), String> {
        self.profile
            .call_res(
                "write_feedback",
                (Value::Array(rows.to_vec()).to_string(),),
                |_| Ok(()),
            )
            .map_err(|e| e.message)
    }
    fn read_targets(&self) -> Vec<Value> {
        self.json_rows("read_targets")
    }
    fn clean_row(&self, row: &Value) -> Value {
        parse(
            &self
                .profile
                .call("clean_row", (row.to_string(),), row.to_string(), |v| {
                    v.extract()
                }),
        )
    }
    fn new_id(&self) -> String {
        self.text("new_id")
    }
    fn new_row(&self) -> Value {
        parse(&self.text("new_row"))
    }
    fn action_inputs(&self) -> Pairs {
        self.profile
            .call("action_inputs", (), Vec::new(), |v| v.extract())
    }
    fn stateful_labels(&self) -> Pairs {
        self.profile
            .call("stateful_labels", (), Vec::new(), |v| v.extract())
    }
    fn logical_names(&self) -> Pairs {
        self.profile
            .call("logical_names", (), Vec::new(), |v| v.extract())
    }
    fn vjoy_ids(&self) -> Vec<i64> {
        self.profile.call("vjoy_ids", (), vec![1], |v| v.extract())
    }
    fn check_pattern(&self, address: &str) -> String {
        self.profile
            .call("check_pattern", (address,), String::new(), |v| v.extract())
    }
    fn companion_target(&self) -> Result<String, String> {
        self.profile
            .call_res("companion_target", (), |v| v.extract())
            .map_err(|e| e.message)
    }
    fn template_row(&self, kind: &str, target_id: &str) -> Result<Value, String> {
        let (ok, text): (bool, String) = self.profile.call(
            "template_row",
            (kind, target_id),
            (false, String::new()),
            |v| v.extract(),
        );
        if ok {
            Ok(parse(&text))
        } else {
            Err(text)
        }
    }

    fn logical_choices(&self) -> Vec<Value> {
        crate::osc_feedback_window::backend()
            .map(|b| b.logical_choices())
            .unwrap_or_default()
    }
    fn osc_choices(&self) -> Vec<Value> {
        crate::osc_feedback_window::backend()
            .map(|b| b.osc_choices())
            .unwrap_or_default()
    }
    fn action_choices(&self) -> Vec<Value> {
        crate::osc_feedback_window::backend()
            .map(|b| b.action_choices())
            .unwrap_or_default()
    }
    fn live(&self, uid: &str) -> Option<Value> {
        let text: Option<String> = self.profile.call("live", (uid,), None, |v| v.extract());
        text.map(|t| parse(&t))
    }
    fn take_press(&self, uid: &str) -> bool {
        self.profile
            .call("take_press", (uid,), false, |v| v.extract())
    }
    fn now(&self) -> f64 {
        self.profile.call("now", (), 0.0, |v| v.extract())
    }
    fn seen_addresses(&self) -> Vec<String> {
        self.profile
            .call("seen_addresses", (), Vec::new(), |v| v.extract())
    }
    fn seen_matching(&self, address: &str, seen: Option<&[String]>) -> Vec<String> {
        self.profile.call(
            "seen_matching",
            (address, seen.map(<[String]>::to_vec)),
            Vec::new(),
            |v| v.extract(),
        )
    }
    fn last_edit(&self) -> (i64, String) {
        self.profile
            .call("last_edit", (), (0, String::new()), |v| v.extract())
    }
    fn emit_modified(&self) {
        self.profile.call("emit_modified", (), (), |_| Ok(()));
    }
    fn highlighting_free(&self) -> bool {
        self.profile
            .call("highlighting_free", (), false, |v| v.extract())
    }
    fn update_settings(&mut self, uid: &str, settings: &Value) -> String {
        self.profile.call(
            "update_settings",
            (uid, settings.to_string()),
            String::new(),
            |v| v.extract(),
        )
    }
    fn has_actions(&self, uid: &str) -> bool {
        self.profile
            .call("has_actions", (uid,), false, |v| v.extract())
    }
    fn settings_of(&self, uid: &str) -> Value {
        parse(
            &self
                .profile
                .call("settings_of", (uid,), "{}".to_owned(), |v| v.extract()),
        )
    }
    fn companion_text(&self, uid: &str) -> String {
        self.profile
            .call("companion_text", (uid,), String::new(), |v| v.extract())
    }
    fn copy_text(&self, text: &str) {
        self.profile.call("copy_text", (text,), (), |_| Ok(()));
    }
    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool {
        self.profile
            .call("send_test", (uid, kind, value), false, |v| v.extract())
    }
    fn release_delay_ms(&self) -> i64 {
        self.profile
            .call("release_delay_ms", (), 0, |v| v.extract())
    }
    fn schedule_release(&self, uid: &str, ms: i64) {
        self.profile
            .call("schedule_release", (uid, ms), (), |_| Ok(()));
    }
    fn address_error(&self, address: &str) -> String {
        self.profile
            .call("address_error", (address,), String::new(), |v| v.extract())
    }
    fn setting_keys(&self) -> Vec<String> {
        self.profile
            .call("setting_keys", (), Vec::new(), |v| v.extract())
    }
    fn shaping_keys(&self) -> Vec<String> {
        self.profile
            .call("shaping_keys", (), Vec::new(), |v| v.extract())
    }
}

impl PyOscBackend {
    /// `followInput(key)` has an argument: the model reads it from here (queued with the page
    /// signal `_emitFollowInput`).
    fn notices_follow(&self, key: &str) {
        FOLLOW.with(|f| f.borrow_mut().push_back(key.to_owned()));
        self.queue.page_signal("_emitFollowInput");
    }
}

thread_local! {
    /// The keys of `followInput`, in the order their page signals were queued.
    pub(crate) static FOLLOW: RefCell<std::collections::VecDeque<String>> =
        const { RefCell::new(std::collections::VecDeque::new()) };
}
