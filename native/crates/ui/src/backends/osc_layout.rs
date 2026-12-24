// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's backend on Rust: the [`OscBackend`] the page's rules ([`OscPage`]) ask, over OSC's rows
//! and their file ([`OscDevice`], `core::osc_device`), OSC's module file ([`OscFilesOwner`]), the
//! Feedback section's backend (`osc_feedback.rs`: the new row, the address check, the vJoy ids
//! and the pickers' choices are asked of it, not built twice), OSC's live state ([`OscRuntime`]),
//! the open profile's actions ([`OscProfileActions`], [`StatefulActions`]) and what only the
//! program knows ([`OscPageEnv`]). The profile questions of the page itself are a
//! [`ProfileAccess`] (PG-P's `backends/layout_profile.rs` in the program), forwarded as they are.
//!
//! A call that failed is logged as `Binding page: <name> raised: <text>` and gives the
//! default the old adapter gave; a file error comes back as its text.
//!
//! Notices: the hub tells the page's model through [`follow`]; one that comes in while the
//! page's own call runs is kept in [`Notices`] for [`OscBackend::take_notices`] (the model does
//! that; handlers ran nested in the call before).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gremlin_core::clock::Clock;
use gremlin_core::event::InputType;
use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::osc_device::OscDevice;
use gremlin_core::osc_files::{clean_feedback, find_companion_target, OscError, OscResult};
use gremlin_core::osc_rows::OscRow;
use gremlin_core::owners::{Doc, OscFilesOwner};
use gremlin_core::profile_model::StepPlace;
use gremlin_core::py_repr::value_str;
use serde_json::{json, Map, Value};

use super::layout_profile::{MakeRestore, RustLayoutProfile};
use super::osc_feedback::StatefulActions;
use super::Clipboard;
use crate::binding_pages::control_layout::{Event, ProfileAccess, RowChange};
use crate::binding_pages::hardware_layout::normalize;
use crate::binding_pages::keyboard_layout::KeyLayout;
use crate::binding_pages::live_follow::{may_follow, FollowState};
use crate::binding_pages::osc_layout::{
    OscBackend, OscEvent, OscInput, OscNotice, FEEDBACK_WHO, KEY_PREFIX,
};
use crate::binding_pages::page_restore::RedrawNotice;
use crate::binding_pages::qt_base::EventQueue;
use crate::osc_feedback_window::{self as fw, FeedbackBackend};

#[cfg(test)]
mod tests;

/// `osc_device_model.SETTING_KEYS`.
pub const SETTING_KEYS: [&str; 12] = [
    "mode",
    "cmd_mode",
    "data",
    "source",
    "range_min",
    "range_max",
    "trigger",
    "delay_ms",
    "enc_format",
    "enc_step",
    "enc_output",
    "enc_accel",
];

/// `osc_device_model.SHAPING_KEYS`.
pub const SHAPING_KEYS: [&str; 3] = ["invert", "deadzone_low", "deadzone_high"];

/// The notices that came in while a call of the page ran, for the page to run nested.
pub type Notices = Rc<RefCell<Vec<OscNotice>>>;

/// One OSC input's last value (`OscRuntime().live(uid)`).
#[derive(Debug, Clone, PartialEq)]
pub struct LiveState {
    /// The value at its source; `None` for no value.
    pub value: Option<String>,
    /// -1..1 for an axis input.
    pub axis: Option<f64>,
    /// For a button input.
    pub pressed: Option<bool>,
    /// `clock.now()` when it came.
    pub last_seen: f64,
    /// From Send Test.
    pub synthetic: bool,
}

/// OSC's live state and Send Test (the app's `AppOscHost`).
pub trait OscRuntime: Send + Sync {
    /// `live(uid)`.
    fn live(&self, uid: &str) -> Option<LiveState>;
    /// `take_press(uid)`: pressed (not by Send Test) since the last call; clears the mark.
    fn take_press(&self, uid: &str) -> bool;
    /// `send_test(uid, kind[, value])`: false when nothing could be sent.
    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool;
}

/// One OSC input in the open profile with the ids of every action under it.
#[derive(Debug, Clone, PartialEq)]
pub struct OscInputActions {
    pub kind: InputType,
    pub id: i64,
    /// Each action and the actions nested in it, in `action_inputs`' walk order (a stack
    /// popped from its end, children pushed in order).
    pub actions: Vec<String>,
}

/// The open profile's OSC inputs and their actions (`osc_feedback_model.action_inputs`
/// reads them from `profile.inputs[OSC_DEVICE_UUID]`).
pub trait OscProfileActions {
    /// Every OSC input of the open profile, in the profile's order, in any mode; empty with
    /// no profile open.
    fn osc_inputs(&self) -> Vec<OscInputActions>;
}

/// What only the program knows, on the main thread.
pub trait OscPageEnv {
    /// Options "Input highlighting", highlighting held, a Run active.
    fn follow_state(&self) -> FollowState;
    /// `QTimer.singleShot(ms, job)`: runs `job` once on the main thread after `ms`.
    fn after(&self, ms: u64, job: Box<dyn FnOnce()>);
}

/// `OscNotice` of a hub topic the page follows.
fn notice_of(topic: Topic) -> Option<OscNotice> {
    Some(match topic {
        Topic::OscDeviceModified => OscNotice::Modified,
        Topic::OscFeedbackChanged => OscNotice::FeedbackChanged,
        Topic::OscDeviceReloaded => OscNotice::FileRead,
        Topic::LogicalDeviceModified => OscNotice::LogicalChanged,
        _ => return None,
    })
}

/// Tells the model what the hub says (`install_osc_layout`'s signal connections): its `sink`
/// is the model's notice entry (the Qt side implements it under `qt_base`). An input's live
/// state (`liveChanged(uid)`) is not a hub topic: the runtime's owner calls the sink with
/// [`OscNotice::Live`].
pub fn follow(
    hub: &Arc<dyn NoticeHub>,
    sink: Arc<dyn Fn(OscNotice) + Send + Sync>,
) -> Vec<SubscriptionId> {
    [
        Topic::OscFeedbackChanged,
        Topic::OscDeviceModified,
        Topic::OscDeviceReloaded,
        Topic::LogicalDeviceModified,
    ]
    .into_iter()
    .filter_map(|topic| {
        let notice = notice_of(topic)?;
        let sink = Arc::clone(&sink);
        Some(hub.subscribe(
            topic,
            Delivery::Auto,
            Arc::new(move |_| sink(notice.clone())),
        ))
    })
    .collect()
}

/// A call that failed: logged as `Binding page: <name> raised: <what happened>`.
fn raised(name: &str, why: &str) {
    log::error!("Binding page: {name} raised: {why}");
}

/// The text a file error carries.
fn why(error: &OscError) -> String {
    match error {
        OscError::Overflow(text) | OscError::Hook(text) => text.clone(),
    }
}

/// `quietly`: a read that raised is logged and gives `default`.
fn quietly<T>(name: &str, result: OscResult<T>, default: T) -> T {
    result.unwrap_or_else(|error| {
        raised(name, &why(&error));
        default
    })
}

/// The input as the page reads it (`inputs`): `None` for a row whose uid is not text (the
/// adapter drops those too).
fn input_of(row: &OscRow) -> Option<OscInput> {
    Some(OscInput {
        uid: row.uid_text()?.to_owned(),
        input_type: row.input_type,
        input_id: row.input_id,
        label: row.label.clone(),
        mode: row.mode.clone(),
        source: row.source,
        range_min: row.range_min,
        range_max: row.range_max,
        enc_format: row.enc_format.clone(),
        enc_output: row.enc_output.clone(),
        enc_step: row.enc_step,
        enc_accel: row.enc_accel.clone(),
        delay_ms: row.delay_ms,
        cmd_mode: row.cmd_mode.clone(),
        data: row.data.clone(),
        trigger: row.trigger.unwrap_or(false),
        invert: row.invert,
        deadzone: row.deadzone,
        is_pattern: row.is_pattern(),
    })
}

/// A document of a row (anything else cannot be a feedback row: the cleaning drops it).
fn docs_of(rows: &[Value]) -> Vec<Doc> {
    rows.iter().filter_map(|r| r.as_object().cloned()).collect()
}

fn values_of(rows: Vec<Doc>) -> Vec<Value> {
    rows.into_iter().map(Value::Object).collect()
}

/// `str(text or "")` of a layout name.
fn name_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(false) => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) if n.as_f64() == Some(0.0) => String::new(),
        Value::Array(a) if a.is_empty() => String::new(),
        Value::Object(o) if o.is_empty() => String::new(),
        other => value_str(other),
    }
}

fn strings_of(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| a.iter().map(value_str).collect())
        .unwrap_or_default()
}

/// The page's backend.
pub struct RustOscBackend<P: ProfileAccess> {
    profile: P,
    device: Arc<OscDevice>,
    files: Arc<dyn OscFilesOwner>,
    feedback: Arc<dyn FeedbackBackend>,
    runtime: Arc<dyn OscRuntime>,
    actions: Rc<dyn OscProfileActions>,
    stateful: Arc<dyn StatefulActions>,
    env: Rc<dyn OscPageEnv>,
    clock: Arc<dyn Clock>,
    clipboard: Arc<dyn Clipboard>,
    queue: EventQueue,
    notices: Notices,
}

/// `rows.to_dict()["inputs"]`.
fn rows_of(device: &OscDevice) -> Value {
    device
        .to_dict()
        .get("inputs")
        .cloned()
        .unwrap_or(Value::Null)
}

/// `rows.load_dict({"inputs": rows}, keep_unreadable=True)` then `rows.mark_dirty()`.
fn load_rows_on(device: &OscDevice, rows: &Value) {
    // `load_dict` counts as saved; this is an edit to save. One step, so no save comes
    // between the two.
    let data = json!({ "inputs": rows });
    device.with_rows(|r| {
        r.load_dict(&data, true);
        r.mark_dirty();
    });
}

/// `rows.set_layout(layout, names)` (keys `osc:<uid>`).
fn set_layout_on(device: &OscDevice, layout: &KeyLayout, names: &[(String, String)]) {
    let group_of: Map<String, Value> = layout
        .group_of
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    let mut doc = Map::new();
    doc.insert("groups".into(), json!(layout.groups));
    doc.insert("order".into(), json!(layout.order));
    doc.insert("group_of".into(), Value::Object(group_of));
    let names: Map<String, Value> = names
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    device.set_layout(doc, names);
}

/// The feedback rows as stored (uncleaned).
fn stored_on(files: &dyn OscFilesOwner) -> Vec<Value> {
    quietly("stored_feedback", files.stored_feedback(), Vec::new())
}

fn write_feedback_on(files: &dyn OscFilesOwner, rows: &[Value]) -> Result<(), String> {
    files
        .write_feedback(&docs_of(rows), FEEDBACK_WHO)
        .map(|_| ())
        .map_err(|error| why(&error))
}

/// B1: puts a page step's memento (OSC's rows, its feedback rows and the page's groups, order and
/// names, as `OscStore::memento` makes it) into OSC's owners: the same writes
/// `OscStore::restore` makes through the backend, over the `Send` owners alone, so an Undo
/// played while the page is unloaded still lands.
fn restore_on(device: &OscDevice, files: &dyn OscFilesOwner, memo: &Value) -> Result<(), String> {
    if !gremlin_core::json_value::py_eq(&rows_of(device), &memo["rows"]) {
        load_rows_on(device, &memo["rows"]);
    }
    let stored = Value::Array(stored_on(files));
    if !gremlin_core::json_value::py_eq(&stored, &memo["feedback"]) {
        let rows: Vec<Value> = memo["feedback"].as_array().cloned().unwrap_or_default();
        write_feedback_on(files, &rows)?;
    }
    let strs = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().map(value_str).collect())
            .unwrap_or_default()
    };
    let keyed = |v: &Value| -> Vec<(String, String)> {
        v.as_object()
            .map(|o| {
                o.iter()
                    .map(|(uid, n)| (format!("{KEY_PREFIX}{uid}"), value_str(n)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let layout = normalize(&KeyLayout {
        groups: strs(&memo["groups"]),
        order: strs(&memo["order"])
            .into_iter()
            .map(|uid| format!("{KEY_PREFIX}{uid}"))
            .collect(),
        group_of: keyed(&memo["group_of"]),
    });
    set_layout_on(device, &layout, &keyed(&memo["names"]));
    Ok(())
}

/// B1: what the OSC page's Undo and Redo put back, kept by the backend (not by a page that may
/// be unloaded): OSC's owners are written from the step's memento, then the notice tells a
/// loaded page to read them. The restore holds only `Arc`s.
pub fn restore_maker(
    device: Arc<OscDevice>,
    files: Arc<dyn OscFilesOwner>,
    notice: RedrawNotice,
) -> MakeRestore {
    Arc::new(move || {
        let (device, files, notice) = (Arc::clone(&device), Arc::clone(&files), notice.clone());
        Box::new(move |memo: &Value| {
            if let Err(error) = restore_on(&device, &*files, memo) {
                raised("restore", &error);
            }
            notice.notify();
        })
    })
}

/// The OSC place's restore, registered once on the profile questions of the page being made
/// (they put it on every model they edit, B1).
pub fn keep_restore(profile: &RustLayoutProfile, parts: &OscPageParts) {
    profile.keep_restore(
        StepPlace::Osc,
        parts.redraw.clone(),
        restore_maker(
            Arc::clone(&parts.device),
            Arc::clone(&parts.files),
            parts.redraw.clone(),
        ),
    );
}

/// What the program gives the OSC page (made once at start).
pub struct OscPageParts {
    /// OSC's rows and their file (the program's one OSC device, `app::program_owners`).
    pub device: Arc<OscDevice>,
    /// OSC's module file (feedback rows, targets, the server's settings).
    pub files: Arc<dyn OscFilesOwner>,
    /// The Feedback section's backend (the same one `osc_feedback::install` sets).
    pub feedback: Arc<dyn FeedbackBackend>,
    /// OSC's live state and Send Test (the app's OSC host).
    pub runtime: Arc<dyn OscRuntime>,
    /// The open profile's OSC inputs and actions.
    pub actions: Rc<dyn OscProfileActions>,
    /// The open profile's stateful actions (Smart Toggles and Tempos).
    pub stateful: Arc<dyn StatefulActions>,
    pub env: Rc<dyn OscPageEnv>,
    pub clock: Arc<dyn Clock>,
    pub clipboard: Arc<dyn Clipboard>,
    /// The place's "the saved layout changed" notice, one for the program (B1).
    pub redraw: RedrawNotice,
}

/// The backend of one new `OscLayoutModel`: `profile` is the page's `ProfileAccess` (PG-P's
/// `backends/layout_profile.rs`), `queue` the model's event queue and `notices` the list the
/// model keeps a notice in while a step runs. `osc_layout_model.rs` builds its page as
/// `OscPage::new(install(..))`, subscribes [`follow`] once, and forwards the runtime's
/// `liveChanged(uid)` as `OscNotice::Live`.
pub fn install<P: ProfileAccess>(
    parts: &OscPageParts,
    profile: P,
    queue: EventQueue,
    notices: Notices,
) -> RustOscBackend<P> {
    RustOscBackend {
        profile,
        device: Arc::clone(&parts.device),
        files: Arc::clone(&parts.files),
        feedback: Arc::clone(&parts.feedback),
        runtime: Arc::clone(&parts.runtime),
        actions: Rc::clone(&parts.actions),
        stateful: Arc::clone(&parts.stateful),
        env: Rc::clone(&parts.env),
        clock: Arc::clone(&parts.clock),
        clipboard: Arc::clone(&parts.clipboard),
        queue,
        notices,
    }
}

impl<P: ProfileAccess> RustOscBackend<P> {
    /// The open profile's questions.
    pub fn profile(&self) -> &P {
        &self.profile
    }

    #[cfg(test)]
    pub fn profile_mut(&mut self) -> &mut P {
        &mut self.profile
    }

    /// OSC's rows and their file.
    pub fn device(&self) -> &Arc<OscDevice> {
        &self.device
    }

    fn row(&self, uid: &str) -> Option<OscRow> {
        self.device.by_uid(uid)
    }
}

impl<P: ProfileAccess> ProfileAccess for RustOscBackend<P> {
    crate::binding_pages::forward_profile!(profile);
}

impl<P: ProfileAccess> OscBackend for RustOscBackend<P> {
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
            OscEvent::FollowInput(key) => self.queue.page_signal_text("followInput", key),
        }
    }

    // --- OSC's rows.

    fn inputs(&self) -> Vec<OscInput> {
        self.device.rows().iter().filter_map(input_of).collect()
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        let kind = if kind == InputType::JoystickAxis {
            InputType::JoystickAxis
        } else {
            InputType::JoystickButton
        };
        self.device.uid_of(kind, id)
    }
    fn layout(&self) -> (KeyLayout, Vec<(String, String)>) {
        let doc = gremlin_core::device_pack::normalize_layout(&Value::Object(self.device.layout()));
        let group_of = doc
            .get("group_of")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, v)| (k.clone(), value_str(v))).collect())
            .unwrap_or_default();
        let names = self
            .device
            .names()
            .iter()
            .map(|(k, v)| (k.clone(), name_text(v)))
            .collect();
        (
            KeyLayout {
                groups: strings_of(doc.get("groups")),
                order: strings_of(doc.get("order")),
                group_of,
            },
            names,
        )
    }
    fn set_layout(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        set_layout_on(&self.device, layout, names);
    }
    fn rows_dict(&self) -> Value {
        rows_of(&self.device)
    }
    fn load_rows(&mut self, rows: &Value) {
        load_rows_on(&self.device, rows);
    }
    fn delete_row(&mut self, uid: &str) {
        if let Err(error) = self.device.delete(uid) {
            raised("delete_row", &error.to_string());
        }
    }

    // --- The feedback rows in OSC's module file.

    fn stored_feedback(&self) -> Vec<Value> {
        stored_on(&*self.files)
    }
    fn read_feedback(&self) -> Vec<Value> {
        values_of(quietly(
            "read_feedback",
            self.files.read_feedback(),
            Vec::new(),
        ))
    }
    fn write_feedback(&mut self, rows: &[Value]) -> Result<(), String> {
        write_feedback_on(&*self.files, rows)
    }
    fn read_targets(&self) -> Vec<Value> {
        values_of(quietly(
            "read_targets",
            self.files.read_targets(),
            Vec::new(),
        ))
    }
    fn clean_row(&self, row: &Value) -> Value {
        let list = Value::Array(vec![row.clone()]);
        match clean_feedback(Some(&list), &mut || self.files.new_id()) {
            Ok(rows) => rows.into_iter().next().map_or_else(
                || {
                    raised("clean_row", "no row came back");
                    row.clone()
                },
                Value::Object,
            ),
            Err(error) => {
                raised("clean_row", &why(&error));
                row.clone()
            }
        }
    }
    fn new_id(&self) -> String {
        quietly("new_id", self.files.new_id(), String::new())
    }
    fn new_row(&self) -> Value {
        Value::Object(self.feedback.new_row())
    }
    fn action_inputs(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for input in self.actions.osc_inputs() {
            let Some(uid) = self.device.uid_of(input.kind, input.id) else {
                continue;
            };
            if uid.is_empty() {
                continue;
            }
            for action in input.actions {
                if !out.iter().any(|(id, _)| *id == action) {
                    out.push((action, uid.clone()));
                }
            }
        }
        out
    }
    fn stateful_labels(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for (id, label) in self.stateful.actions().unwrap_or_default() {
            if !out.iter().any(|(held, _)| *held == id) {
                out.push((id, label));
            }
        }
        out
    }
    fn logical_names(&self) -> Vec<(String, String)> {
        self.feedback
            .logical_choices()
            .iter()
            .map(|c| (value_str(&c["value"]), value_str(&c["text"])))
            .collect()
    }
    fn vjoy_ids(&self) -> Vec<i64> {
        self.feedback.vjoy_ids()
    }
    fn check_pattern(&self, address: &str) -> String {
        self.feedback.check_pattern(address)
    }
    fn companion_target(&self) -> Result<String, String> {
        let targets = self.files.read_targets().map_err(|e| why(&e))?;
        let found = match find_companion_target(&targets) {
            Some(found) => found,
            None => self
                .files
                .ensure_companion_target(FEEDBACK_WHO)
                .map_err(|e| why(&e))?,
        };
        // `str(found["id"])`.
        found
            .get("id")
            .map(value_str)
            .ok_or_else(|| "'id'".to_owned())
    }
    fn template_row(&self, kind: &str, target_id: &str) -> Result<Value, String> {
        match fw::template_row(self.feedback.as_ref(), kind, &Map::new(), target_id) {
            Ok(row) => Ok(Value::Object(row)),
            Err(fw::Fail::Why(text)) => Err(text),
            Err(fw::Fail::Number(e)) => {
                raised("template_row", &e.to_string());
                Err(String::new())
            }
        }
    }
    fn logical_choices(&self) -> Vec<Value> {
        self.feedback.logical_choices()
    }
    fn osc_choices(&self) -> Vec<Value> {
        self.feedback.osc_choices()
    }
    fn action_choices(&self) -> Vec<Value> {
        self.feedback.action_choices()
    }

    // --- Live state and settings edits.

    fn live(&self, uid: &str) -> Option<Value> {
        if uid.is_empty() {
            return None;
        }
        self.runtime.live(uid).map(|l| {
            json!({
                "value": l.value,
                "axis": l.axis,
                "pressed": l.pressed,
                "last_seen": l.last_seen,
                "synthetic": l.synthetic,
            })
        })
    }
    fn take_press(&self, uid: &str) -> bool {
        self.runtime.take_press(uid)
    }
    fn now(&self) -> f64 {
        self.clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }
    fn seen_addresses(&self) -> Vec<String> {
        self.device.seen_addresses()
    }
    fn seen_matching(&self, address: &str, seen: Option<&[String]>) -> Vec<String> {
        self.device.seen_matching(address, seen)
    }
    fn last_edit(&self) -> (i64, String) {
        self.device.last_edit()
    }
    fn emit_modified(&self) {
        self.device.emit_modified();
    }
    fn highlighting_free(&self) -> bool {
        may_follow(self.env.follow_state())
    }
    fn update_settings(&mut self, uid: &str, settings: &Value) -> String {
        let settings = settings.as_object().cloned().unwrap_or_default();
        self.device.update_settings(uid, &settings)
    }
    fn has_actions(&self, uid: &str) -> bool {
        self.row(uid)
            .is_some_and(|r| self.device.has_actions(r.input_type, r.input_id))
    }
    fn settings_of(&self, uid: &str) -> Value {
        Value::Object(
            self.row(uid)
                .map(|r| gremlin_core::osc_device_model::settings_of(&r))
                .unwrap_or_default(),
        )
    }
    fn companion_text(&self, uid: &str) -> String {
        let Some(row) = self.row(uid) else {
            raised("companion_text", "no such input");
            return String::new();
        };
        quietly(
            "companion_text",
            self.device.companion_text(&row),
            String::new(),
        )
    }
    fn copy_text(&self, text: &str) {
        if !text.is_empty() {
            self.clipboard.set_text(text);
        }
    }
    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool {
        self.runtime.send_test(uid, kind, value)
    }
    fn release_delay_ms(&self) -> i64 {
        let server = quietly("release_delay_ms", self.files.read_server(), Doc::new());
        match server.get("autorelease_delay_ms") {
            Some(Value::Number(n)) => n
                .as_i64()
                .or_else(|| n.as_f64().map(|f| f as i64))
                .unwrap_or(0),
            Some(Value::Bool(b)) => i64::from(*b),
            Some(other) => {
                raised(
                    "release_delay_ms",
                    &format!("not a whole number: {}", value_str(other)),
                );
                0
            }
            None => {
                raised("release_delay_ms", "no autorelease_delay_ms setting");
                0
            }
        }
    }
    fn schedule_release(&self, uid: &str, ms: i64) {
        let runtime = Arc::clone(&self.runtime);
        let uid = uid.to_owned();
        self.env.after(
            u64::try_from(ms.max(1)).unwrap_or(1),
            Box::new(move || {
                runtime.send_test(&uid, "release", None);
            }),
        );
    }
    fn address_error(&self, address: &str) -> String {
        gremlin_core::osc::check(address, true)
    }
    fn setting_keys(&self) -> Vec<String> {
        SETTING_KEYS.iter().map(|s| (*s).to_owned()).collect()
    }
    fn shaping_keys(&self) -> Vec<String> {
        SHAPING_KEYS.iter().map(|s| (*s).to_owned()).collect()
    }
}
