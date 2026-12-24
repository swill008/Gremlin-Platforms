// SPDX-License-Identifier: GPL-3.0-only

//! What the OSC page needs from OSC: the key and row constants, [`OscInput`], the events and
//! notices OSC raises, and [`OscBackend`] (OSC's rows, module file, live state and settings edits).

use gremlin_core::event::InputType;
use gremlin_core::json_value::truthy_opt as truthy;
use serde_json::{json, Value};

use crate::binding_pages::control_layout::{Event, ProfileAccess, RowChange};
use crate::binding_pages::keyboard_layout::KeyLayout;
use crate::osc_feedback_window as fw;

pub const KEY_PREFIX: &str = "osc:";
pub const TYPE_ORDER: [InputType; 2] = [InputType::JoystickButton, InputType::JoystickAxis];

pub const FEEDBACK_PREFIX: &str = "feedback:";
pub const FEEDBACK_GROUP: &str = "feedbackgroup";
pub const FEEDBACK_GROUP_TITLE: &str = "Feedback not tied to an input";
pub const FEEDBACK_WHO: &str = "OSC page";
pub const SHOW_UNDER_NONE: &str = "By its source";
pub const ACTION_MISSING: &str = "This action isn't in the current profile";

/// The roles the OSC page adds to the shared ones, with their defaults (`EXTRA_DEFAULTS`).
pub fn extra_defaults() -> Vec<(String, Value)> {
    [
        ("uid", json!("")),
        ("address", json!("")),
        ("inputMode", json!("")),
        ("liveValue", json!("")),
        ("livePressed", json!(false)),
        ("liveAxis", json!(0.0)),
        ("lastSeenAt", json!(0.0)),
        ("lastSeen", json!("")),
        ("liveSynthetic", json!(false)),
        ("isPattern", json!(false)),
        ("enabled", json!(false)),
        ("feedbackId", json!("")),
        ("fixedGroup", json!(false)),
        ("liveIndex", json!(-1)),
    ]
    .into_iter()
    .map(|(n, v)| (n.to_owned(), v))
    .collect()
}

/// The roles `_on_live` changes (`LIVE_ROLES`).
pub const LIVE_ROLES: [&str; 6] = [
    "liveValue",
    "livePressed",
    "liveAxis",
    "lastSeenAt",
    "lastSeen",
    "liveSynthetic",
];

/// One OSC input (`gremlin.osc_rows.OscRow`), the fields the page reads.
#[derive(Debug, Clone, PartialEq)]
pub struct OscInput {
    pub uid: String,
    pub input_type: InputType,
    pub input_id: i64,
    /// `row.label`: the input's address.
    pub label: String,
    pub mode: String,
    pub source: i64,
    pub range_min: f64,
    pub range_max: f64,
    pub enc_format: String,
    pub enc_output: String,
    pub enc_step: f64,
    pub enc_accel: String,
    pub delay_ms: Option<i64>,
    pub cmd_mode: String,
    pub data: Vec<String>,
    pub trigger: bool,
    pub invert: bool,
    pub deadzone: (f64, f64),
    pub is_pattern: bool,
}

impl OscInput {
    /// An input from the dict the backend builds (its `OscRow` fields).
    pub fn from_json(d: &Value) -> Option<Self> {
        let f = |k: &str| d.get(k).and_then(Value::as_f64);
        let t = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_owned);
        Some(Self {
            uid: t("uid")?,
            input_type: if d.get("kind").and_then(Value::as_str) == Some("axis") {
                InputType::JoystickAxis
            } else {
                InputType::JoystickButton
            },
            input_id: d.get("id")?.as_i64()?,
            label: t("label")?,
            mode: t("mode")?,
            source: d.get("source")?.as_i64()?,
            range_min: f("range_min")?,
            range_max: f("range_max")?,
            enc_format: t("enc_format")?,
            enc_output: t("enc_output")?,
            enc_step: f("enc_step")?,
            enc_accel: t("enc_accel")?,
            delay_ms: d.get("delay_ms").and_then(Value::as_i64),
            cmd_mode: t("cmd_mode")?,
            data: d
                .get("data")?
                .as_array()?
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_owned())
                .collect(),
            trigger: truthy(d.get("trigger")),
            invert: truthy(d.get("invert")),
            deadzone: (
                d.get("deadzone")?.get(0)?.as_f64()?,
                d.get("deadzone")?.get(1)?.as_f64()?,
            ),
            is_pattern: d.get("is_pattern")?.as_bool()?,
        })
    }
}

/// What the page tells the outside besides the shared engine's [`Event`]s.
#[derive(Debug, Clone, PartialEq)]
pub enum OscEvent {
    /// `feedbackMessageChanged`.
    FeedbackMessageChanged,
    /// `feedbackEditorChanged`.
    FeedbackEditorChanged,
    /// `stampChanged`.
    StampChanged,
    /// `followInput(key)`.
    FollowInput(String),
}

/// A notice of the program that came in while a call into the program ran (its handler runs
/// inside that call, nested in the page's step).
#[derive(Debug, Clone, PartialEq)]
pub enum OscNotice {
    /// `oscDeviceModified`.
    Modified,
    /// `oscFeedbackChanged`.
    FeedbackChanged,
    /// `logicalDeviceModified`.
    LogicalChanged,
    /// `oscDeviceReloaded`.
    FileRead,
    /// `liveChanged(uid)`.
    Live(String),
}

/// What the OSC page needs from the program (each call is one owner's function).
pub trait OscBackend: ProfileAccess {
    /// B1: the OSC page layouts the one Undo list put back that this backend could not write
    /// under the profile's lock (oldest first). Its once-registered restore keeps each and sends
    /// the redraw notice; the page applies them when it is loaded (`reload_saved`). A backend
    /// that writes OSC's file itself in its restore gives none (the default).
    fn take_restored(&mut self) -> Vec<Value> {
        Vec::new()
    }
    /// The notices that came in during the last call into the program, oldest first (the page
    /// runs their handlers right after the call, nested in its step).
    fn take_notices(&self) -> Vec<OscNotice> {
        Vec::new()
    }
    fn event(&self, event: &Event);
    /// The engine's row hook ([`Page::rows_changed`]); the default sends the row event.
    fn rows_changed(&self, change: RowChange) {
        self.event(&change.event());
    }
    fn osc_event(&self, event: &OscEvent);

    // --- OSC's rows (`OscDevice().rows`).
    /// `rows.rows()`.
    fn inputs(&self) -> Vec<OscInput>;
    /// `rows.uid_of(kind, id)`.
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String>;
    /// `store.normalize_layout(rows.layout)` and `rows.names` (key `osc:<uid>`).
    fn layout(&self) -> (KeyLayout, Vec<(String, String)>);
    /// `rows.set_layout(layout, names)` (keys `osc:<uid>`).
    fn set_layout(&mut self, layout: &KeyLayout, names: &[(String, String)]);
    /// `rows.to_dict()["inputs"]`.
    fn rows_dict(&self) -> Value;
    /// `rows.load_dict({"inputs": rows}, keep_unreadable=True)` then `rows.mark_dirty()`.
    fn load_rows(&mut self, rows: &Value);
    /// `rows.delete(uid)`.
    fn delete_row(&mut self, uid: &str);

    // --- The feedback rows in OSC's module file.
    /// The rows as stored (uncleaned).
    fn stored_feedback(&self) -> Vec<Value>;
    /// `read_feedback()` (cleaned).
    fn read_feedback(&self) -> Vec<Value>;
    /// `write_feedback(rows, FEEDBACK_WHO)`; `Err` is an `OSError`'s text.
    fn write_feedback(&mut self, rows: &[Value]) -> Result<(), String>;
    /// `read_targets()`.
    fn read_targets(&self) -> Vec<Value>;
    /// `clean_feedback([row])[0]`.
    fn clean_row(&self, row: &Value) -> Value;
    /// `osc_device_file.new_id()`.
    fn new_id(&self) -> String;
    /// `osc_feedback_model.new_row()`.
    fn new_row(&self) -> Value;
    /// `action_inputs(profile)`: action id to the OSC input uid it is under (empty with no
    /// profile): `placement` needs it.
    fn action_inputs(&self) -> Vec<(String, String)>;
    /// `stateful_labels(profile)`: action id to label, in order.
    fn stateful_labels(&self) -> Vec<(String, String)>;
    /// `logical_choices()` as value to text.
    fn logical_names(&self) -> Vec<(String, String)>;
    /// `_vjoy_ids()`: never empty.
    fn vjoy_ids(&self) -> Vec<i64>;
    /// `osc_pattern.check(address, allow_pattern=False)`: why not ("" when it can).
    fn check_pattern(&self, address: &str) -> String;
    /// The Companion target's id (found, else added); `Err` is an `OSError`'s text.
    fn companion_target(&self) -> Result<String, String>;
    /// `osc_feedback_model.template_row(kind, {}, target_id)`: the row, or why not (text).
    fn template_row(&self, kind: &str, target_id: &str) -> Result<Value, String>;
    /// `logical_choices()` as the pickers list them (value and text).
    fn logical_choices(&self) -> Vec<Value> {
        Vec::new()
    }
    /// The OSC inputs as choices (`osc_device_file.read_inputs()`).
    fn osc_choices(&self) -> Vec<Value> {
        Vec::new()
    }
    /// The profile's Smart Toggles and Tempos as choices.
    fn action_choices(&self) -> Vec<Value> {
        Vec::new()
    }
    /// `osc_feedback_model.KEY_NOTE`.
    fn key_note(&self) -> String {
        fw::KEY_NOTE.to_owned()
    }

    // --- Live state and settings edits.
    /// `OscRuntime().live(uid)`.
    fn live(&self, uid: &str) -> Option<Value>;
    /// `OscRuntime().take_press(uid)`.
    fn take_press(&self, uid: &str) -> bool;
    /// `clock.now()`.
    fn now(&self) -> f64;
    /// `osc_device_model.seen_addresses()`.
    fn seen_addresses(&self) -> Vec<String>;
    /// `osc_device_model.seen_matching(address, seen)` (`None`: read the seen ones again).
    fn seen_matching(&self, address: &str, seen: Option<&[String]>) -> Vec<String>;
    /// `osc_device_model.last_edit()`.
    fn last_edit(&self) -> (i64, String);
    /// `osc_device_model._emit_modified()`.
    fn emit_modified(&self);
    /// Options "Input highlighting" on and nothing holding highlighting (Run, 03 S114).
    fn highlighting_free(&self) -> bool;
    /// `osc_device_model.update_settings(uid, settings)`: "" or the error.
    fn update_settings(&mut self, uid: &str, settings: &Value) -> String;
    /// `osc_device_model.has_actions(row)`.
    fn has_actions(&self, uid: &str) -> bool;
    /// `osc_device_model.settings_of(row)` (every setting key and the shaping keys).
    fn settings_of(&self, uid: &str) -> Value;
    /// `osc_device_model.companion_text(row)`.
    fn companion_text(&self, uid: &str) -> String;
    /// `osc_device_model.copy_text(text)`.
    fn copy_text(&self, text: &str);
    /// `OscRuntime().send_test(uid, kind, value)`.
    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool;
    /// `read_server()["autorelease_delay_ms"]`.
    fn release_delay_ms(&self) -> i64;
    /// `QTimer.singleShot(ms, lambda: send_test(uid, "release"))`.
    fn schedule_release(&self, uid: &str, ms: i64);
    /// `osc_pattern.check(address)` (patterns allowed).
    fn address_error(&self, address: &str) -> String;
    /// `osc_device_model.SETTING_KEYS`.
    fn setting_keys(&self) -> Vec<String>;
    /// `osc_device_model.SHAPING_KEYS`.
    fn shaping_keys(&self) -> Vec<String>;
}
