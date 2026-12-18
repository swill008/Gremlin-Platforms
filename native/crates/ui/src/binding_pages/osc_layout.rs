// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's rules (D-09-OSC-PAGE, 05 S131, 09 S122, S134, S141, S145-S164; moved from
//! `gremlin/ui/osc_layout.py`): one parent per OSC input, groups, order and your names kept in
//! OSC's rows, the settings line under each title, the live value and last seen, address
//! patterns, and Feedback rows with the pane's editor. The shared rows, Undo and pane are
//! [`ControlLayout`](super::control_layout::ControlLayout); this page is a
//! [`Page`](super::control_layout::Page) over an [`OscBackend`].
//!
//! No Qt. OSC's rows, its module file (feedback rows, targets), the live state and the
//! settings edits come through [`OscBackend`] (their owners stay Python:
//! `gremlin.osc_rows`, `gremlin.osc_device_file`, `gremlin.osc`, `gremlin.ui.osc_device_model`).
//! The feedback editor's choices (`OscFeedbackModel`) are not built here: the model asks the
//! Rust feedback rules (`osc_feedback_window.rs`) for them.

use gremlin_core::event::InputType;
use gremlin_core::py_repr::value_str;
use gremlin_core::pytext;
use gremlin_core::search_tags;
use serde_json::{json, Map, Value};

use super::control_layout::{
    default_filtering, group_key, input_type_value, parent_key, Event, Filter, Item, Link, Page,
    ProfileAccess, Raise, Res, Row, RowChange,
};
use super::hardware_layout::{normalize, smap_get, smap_set};
use super::keyboard_layout::{natural_cmp, squash, KeyLayout};
use crate::osc_feedback_window::{self as fw, Arg};
use crate::py_value::{float_value, Raise as PyRaise};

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
    /// An input from the dict the Python backend builds (its `OscRow` fields).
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

/// A notice of the program that came in while a call into Python ran (Python ran its handler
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

/// What the OSC page needs from the program (each call one Python owner's function).
pub trait OscBackend: ProfileAccess {
    /// The notices that came in during the last call into Python, oldest first (the page
    /// runs their handlers right after the call, nested in its step, as Python did).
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

// --- Text rules.

/// `_num`: `f"{value:g}"`.
pub fn num(value: f64) -> String {
    if value == 0.0 && value.is_sign_negative() {
        "-0".to_owned()
    } else {
        gremlin_core::control::fmt_g(value)
    }
}

/// `is_axis_input(mode, enc_output)` (S161).
pub fn is_axis_input(mode: &str, enc_output: &str) -> bool {
    mode == "axis" || (mode == "encoder" && enc_output == "axis")
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + &pytext::lower(chars.as_str()),
    }
}

fn format_word(name: &str) -> String {
    match name {
        "auto" => "Auto".to_owned(),
        "direction" => "1 = clockwise, 0 = counter-clockwise".to_owned(),
        "signed" => "+n and \u{2212}n".to_owned(),
        other => other.to_owned(),
    }
}

fn output_word(name: &str) -> String {
    match name {
        "axis" => "Axis".to_owned(),
        "pulse_cw" => "Pulses clockwise".to_owned(),
        "pulse_ccw" => "Pulses counter-clockwise".to_owned(),
        other => other.to_owned(),
    }
}

/// `settings_line` (S134): "Axis · Source value: P1 · Min: 0 · Max: 1".
pub fn settings_line(row: &OscInput) -> String {
    let mut parts: Vec<String> = vec![capitalize(&row.mode)];
    let source = format!("Source value: P{}", row.source + 1);
    if row.mode == "axis" {
        parts.push(source);
        parts.push(format!("Min: {}", num(row.range_min)));
        parts.push(format!("Max: {}", num(row.range_max)));
    } else if row.mode == "encoder" {
        parts.push(format!("Format: {}", format_word(&row.enc_format)));
        parts.push(format!("Output: {}", output_word(&row.enc_output)));
        if row.enc_output == "axis" {
            parts.push(format!("Step size: {}", num(row.enc_step)));
        } else if let Some(delay) = row.delay_ms {
            parts.push(format!("Release after: {delay} ms"));
        }
        if row.enc_accel != "off" {
            parts.push(format!("Acceleration: {}", capitalize(&row.enc_accel)));
        }
    } else {
        if row.cmd_mode == "data" {
            let data = row.data.join(", ");
            parts.push(if data.is_empty() {
                "Message + data".to_owned()
            } else {
                format!("Message + data: {data}")
            });
        } else {
            parts.push("Message only".to_owned());
            parts.push(source);
        }
        if row.trigger {
            parts.push("Trigger on message".to_owned());
            if let Some(delay) = row.delay_ms {
                parts.push(format!("{delay} ms"));
            }
        }
    }
    if is_axis_input(&row.mode, &row.enc_output) {
        if row.invert {
            parts.push("Inverted".to_owned());
        }
        let (low, high) = row.deadzone;
        if low != 0.0 || high != 0.0 {
            parts.push(format!("Deadzone: {}..{}", num(low), num(high)));
        }
    }
    parts.join(" \u{b7} ")
}

/// `last_seen_text`: "never", or "last seen 3 s ago" (min, h for older).
pub fn last_seen_text(at: f64, now: f64) -> String {
    if at == 0.0 || at.is_nan() {
        return "never".to_owned();
    }
    let gone = (now - at).max(0.0);
    if gone < 60.0 {
        format!("last seen {} s ago", gone as i64)
    } else if gone < 3600.0 {
        format!("last seen {} min ago", (gone / 60.0).floor() as i64)
    } else {
        format!("last seen {} h ago", (gone / 3600.0).floor() as i64)
    }
}

fn float_of(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

pub(crate) fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `live_fields(uid)`: the live roles of one input from `OscRuntime.live` (S141).
pub fn live_fields(live: Option<&Value>, now: f64) -> Vec<(String, Value)> {
    let f = |n: &str, v: Value| (n.to_owned(), v);
    let Some(live) = live else {
        return vec![
            f("liveValue", json!("")),
            f("livePressed", json!(false)),
            f("liveAxis", json!(0.0)),
            f("lastSeenAt", json!(0.0)),
            f("lastSeen", json!(last_seen_text(0.0, now))),
            f("liveSynthetic", json!(false)),
        ];
    };
    let pressed = live.get("pressed").filter(|v| !v.is_null());
    let axis = live.get("axis").filter(|v| !v.is_null());
    let text = if let Some(p) = pressed {
        if truthy(Some(p)) {
            "Pressed"
        } else {
            "Released"
        }
        .to_owned()
    } else if let Some(a) = axis {
        format!("{:.2}", float_of(Some(a)).unwrap_or(0.0))
    } else {
        match live.get("value") {
            None | Some(Value::Null) => String::new(),
            Some(v) => value_str(v),
        }
    };
    let at = if truthy(live.get("last_seen")) {
        float_of(live.get("last_seen")).unwrap_or(0.0)
    } else {
        0.0
    };
    vec![
        f("liveValue", json!(text)),
        f("livePressed", json!(truthy(pressed))),
        f(
            "liveAxis",
            json!(axis.map_or(0.0, |a| float_of(Some(a)).unwrap_or(0.0))),
        ),
        f("lastSeenAt", json!(at)),
        f("lastSeen", json!(last_seen_text(at, now))),
        f("liveSynthetic", json!(truthy(live.get("synthetic")))),
    ]
}

/// The text at the right end of an input's row (S141, D-OSC-ROW-NUMBERS): its live value
/// and when a message last reached it, "Released · last seen: never" before any message. A
/// button input reads Released until a message presses it; an axis has no value until one
/// comes; Send Test's value carries " (test)".
pub fn live_line(row: &OscInput, live: Option<&Value>, now: f64) -> String {
    let fields = live_fields(live, now);
    let field = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map_or(Value::Null, |(_, v)| v.clone())
    };
    let mut value = field("liveValue").as_str().unwrap_or("").to_owned();
    if value.is_empty() && !is_axis_input(&row.mode, &row.enc_output) {
        value = "Released".to_owned();
    }
    if !value.is_empty() && truthy(Some(&field("liveSynthetic"))) {
        value.push_str(" (test)");
    }
    let seen = field("lastSeen").as_str().unwrap_or("").to_owned();
    let seen = if seen == "never" {
        "last seen: never".to_owned()
    } else {
        seen
    };
    if value.is_empty() {
        seen
    } else {
        format!("{value}  \u{b7}  {seen}")
    }
}

/// `follows_press`: whether a live change should move the page to the input's row
/// (D-09-OSC-ROW-FOLLOW). `highlighting_free` is the program's answer (Options "Input
/// highlighting" on, nothing holding it).
pub fn follows_press(
    row: &OscInput,
    live: Option<&Value>,
    was_pressed: bool,
    tapped: bool,
    highlighting_free: impl FnOnce() -> bool,
) -> bool {
    let Some(live) = live else {
        return false;
    };
    if !tapped && (!truthy(live.get("pressed")) || was_pressed || truthy(live.get("synthetic"))) {
        return false;
    }
    if row.input_type != InputType::JoystickButton || row.mode == "encoder" {
        return false;
    }
    highlighting_free()
}

/// `pattern_line`: the start of a pattern input's subtitle (S147).
pub fn pattern_line(count: usize) -> String {
    let word = if count == 1 { "address" } else { "addresses" };
    format!("Pattern \u{b7} {count} {word} seen")
}

pub fn feedback_key(row_id: &str) -> String {
    format!("{FEEDBACK_PREFIX}{row_id}")
}

pub fn feedback_id(key: &str) -> String {
    key.strip_prefix(FEEDBACK_PREFIX).unwrap_or("").to_owned()
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => value_str(other),
    }
}

fn target_text(target: &str, targets: &[Value]) -> String {
    if target == fw::REPLY {
        return "the sender".to_owned();
    }
    for entry in targets {
        if entry.get("id").and_then(Value::as_str) == Some(target) {
            let name = text_of(entry.get("name"));
            return if name.is_empty() {
                format!(
                    "{}:{}",
                    text_of(entry.get("host")),
                    text_of(entry.get("port"))
                )
            } else {
                name
            };
        }
    }
    "a target that no longer exists".to_owned()
}

/// `placement`: the OSC input uid a row shows under (S153); `None`: the group "Feedback not
/// tied to an input".
pub fn placement(row: &Value, actions: &[(String, String)]) -> Option<String> {
    if truthy(row.get("input")) {
        return Some(value_str(&row["input"]));
    }
    let empty = Value::Null;
    let source = row
        .get("source")
        .filter(|s| truthy(Some(s)))
        .unwrap_or(&empty);
    let kind = source.get("kind").and_then(Value::as_str);
    let input = source.get("input");
    if kind == Some("osc_input") && !matches!(input, None | Some(Value::Null)) {
        let text = value_str(input.unwrap_or(&empty));
        if !text.is_empty() {
            return Some(text);
        }
    }
    if kind == Some("action_state") && truthy(source.get("action")) {
        return smap_get(actions, &value_str(&source["action"])).cloned();
    }
    None
}

/// What a feedback row sends, in words ("this input's value"). `osc` is OSC's inputs.
pub fn feedback_what(
    row: &Value,
    under: Option<&str>,
    actions: &[(String, String)],
    logical: &[(String, String)],
    osc: &[OscInput],
) -> String {
    let source = &row["source"];
    let kind = source["kind"].as_str().unwrap_or("");
    let device = source.get("device").unwrap_or(&Value::Null);
    let number = source.get("input").unwrap_or(&Value::Null);
    let shown = |v: &Value| value_str(v);
    match kind {
        "mode" => "the mode".to_owned(),
        "vjoy_button" => format!("vJoy {} button {}", shown(device), shown(number)),
        "vjoy_axis" => format!("vJoy {} axis {}", shown(device), shown(number)),
        "logical" => smap_get(logical, &shown(number))
            .cloned()
            .unwrap_or_else(|| "a Logical Device control".to_owned()),
        "osc_input" => {
            if under.is_some_and(|u| !u.is_empty() && shown(number) == u) {
                return "this input's value".to_owned();
            }
            let other = if truthy(Some(number)) {
                osc.iter().find(|r| r.uid == shown(number))
            } else {
                None
            };
            match other {
                Some(r) => format!("{}'s value", r.label),
                None => "an OSC input's value".to_owned(),
            }
        }
        "action_state" => {
            let id = if truthy(source.get("action")) {
                shown(&source["action"])
            } else {
                String::new()
            };
            match smap_get(actions, &id).filter(|l| !l.is_empty()) {
                Some(label) => format!("{label}'s state"),
                None => "an action's state".to_owned(),
            }
        }
        "paused" => "Running / Paused".to_owned(),
        other => other.to_owned(),
    }
}

/// `feedback_title`: "Sends <what> to <target> · <address>" (S153).
pub fn feedback_title(
    row: &Value,
    under: Option<&str>,
    actions: &[(String, String)],
    logical: &[(String, String)],
    targets: &[Value],
    osc: &[OscInput],
) -> String {
    format!(
        "Sends {} to {} \u{b7} {}",
        feedback_what(row, under, actions, logical, osc),
        target_text(row["target"].as_str().unwrap_or(""), targets),
        text_of(row.get("address"))
    )
}

/// `action_missing`: an Action state row whose action isn't in the current profile (S158).
pub fn action_missing(row: &Value, actions: &[(String, String)]) -> bool {
    let source = &row["source"];
    if source["kind"].as_str() != Some("action_state") {
        return false;
    }
    let id = if truthy(source.get("action")) {
        value_str(&source["action"])
    } else {
        String::new()
    };
    smap_get(actions, &id).is_none()
}

fn arg_text(arg: &Arg) -> String {
    if arg.truthy {
        arg.text.clone()
    } else {
        String::new()
    }
}

/// `check_address(text)`: why text can't be an outgoing OSC address ("" when it can).
fn check_address(check_pattern: impl FnOnce(&str) -> String, text: &str) -> String {
    let address = pytext::strip(text);
    if !address.starts_with('/') || address.contains(' ') {
        return "An OSC address starts with / and has no spaces, for example /fire.".to_owned();
    }
    check_pattern(address)
}

/// The filter rule the page shares: patterns only, or the base's.
pub fn filtering(patterns_only: bool, filter: &Filter) -> bool {
    patterns_only || default_filtering(filter)
}

/// A raise of Python's `int()` on a non-finite number.
type FieldRaise = PyRaise;

/// `set_field`: puts one editor field into a stored feedback row (in place); "" or why it
/// was refused. The same checks as Module Setup's rows. `Err` is what Python raises.
pub fn set_field(
    be: &dyn OscBackend,
    row: &mut Value,
    name: &str,
    value: &Arg,
) -> Result<String, FieldRaise> {
    let mut source = obj(&row["source"]);
    let text = |v: &Arg| pytext::strip(&arg_text(v)).to_owned();
    match name {
        "enabled" => row["enabled"] = json!(value.truthy),
        "kind" => {
            let kind = value.text.clone();
            if !fw::SOURCE_KINDS.contains(&kind.as_str()) {
                return Ok("Pick a source.".to_owned());
            }
            if Some(kind.as_str()) != source.get("kind").and_then(Value::as_str) {
                source = Map::new();
                source.insert("kind".into(), json!(kind));
                source.insert("device".into(), Value::Null);
                source.insert("input".into(), Value::Null);
                if kind == "vjoy_button" || kind == "vjoy_axis" {
                    source.insert("device".into(), json!(be.vjoy_ids()[0]));
                    source.insert("input".into(), json!(1));
                }
            }
        }
        "device" => {
            let number = fw::whole(&value.text)?;
            match number {
                Some(n) if n.at_least(1) && !n.at_least(17) => {
                    source.insert("device".into(), n.value());
                }
                _ => return Ok("Pick a vJoy device.".to_owned()),
            }
        }
        "input" => {
            let vjoy = matches!(
                source.get("kind").and_then(Value::as_str),
                Some("vjoy_button" | "vjoy_axis")
            );
            if vjoy {
                match fw::whole(&value.text)? {
                    Some(n) if n.at_least(1) => {
                        source.insert("input".into(), n.value());
                    }
                    _ => return Ok("Use a whole number, 1 or higher.".to_owned()),
                }
            } else {
                let t = arg_text(value);
                source.insert(
                    "input".into(),
                    if t.is_empty() { Value::Null } else { json!(t) },
                );
            }
        }
        "action" => {
            let t = text(value);
            if t.is_empty() {
                source.remove("action");
            } else {
                source.insert("action".into(), json!(t));
            }
        }
        "showUnder" => {
            let t = text(value);
            if t.is_empty() {
                if let Some(o) = row.as_object_mut() {
                    o.remove("input");
                }
            } else {
                row["input"] = json!(t);
            }
        }
        "target" => {
            let t = arg_text(value);
            row["target"] = json!(if t.is_empty() {
                fw::REPLY.to_owned()
            } else {
                t
            });
        }
        "address" => {
            let why = check_address(|a| be.check_pattern(a), &value.text);
            if !why.is_empty() {
                return Ok(why);
            }
            row["address"] = json!(pytext::strip(&value.text));
        }
        "min" | "max" => match fw::number(&value.text) {
            None => return Ok("Use numbers for Min and Max, for example 0 or 1.5.".to_owned()),
            Some(n) => row[name] = float_value(n),
        },
        "offValue" | "onValue" => {
            let stored = if name == "offValue" {
                "off_value"
            } else {
                "on_value"
            };
            match fw::off_on(&value.text) {
                None => {
                    if let Some(o) = row.as_object_mut() {
                        o.remove(stored);
                    }
                }
                Some(given) => row[stored] = given,
            }
        }
        "type" => {
            if !fw::VALUE_TYPES.contains(&value.text.as_str()) {
                return Ok("Pick a value type.".to_owned());
            }
            row["type"] = json!(value.text);
        }
        other => return Ok(format!("Unknown field {other}.")),
    }
    row["source"] = Value::Object(source);
    Ok(String::new())
}

// --- The layout store.

/// `OscLayoutStore`: groups, order and your names for OSC's inputs, over OSC's rows. Inputs
/// are known by uid, so a type change (a new number) keeps the place and the name.
#[derive(Debug, Clone, Default)]
pub struct OscStore {
    groups: Vec<String>,
    order: Vec<String>,
    group_of: Vec<(String, String)>,
    names: Vec<(String, String)>,
}

fn same_group(a: &str, b: &str) -> bool {
    pytext::casefold(&squash(a)) == pytext::casefold(&squash(b))
}

fn uid_of_key(key: &str) -> String {
    key.strip_prefix(KEY_PREFIX).unwrap_or("").to_owned()
}

impl OscStore {
    /// `load`: takes the layout and names OSC's rows hold.
    pub fn load(&mut self, b: &dyn OscBackend) {
        let (layout, names) = b.layout();
        self.groups = layout.groups.clone();
        self.order = layout
            .order
            .iter()
            .map(|k| uid_of_key(k))
            .filter(|u| !u.is_empty())
            .collect();
        self.group_of = Vec::new();
        for (key, name) in &layout.group_of {
            let uid = uid_of_key(key);
            if !uid.is_empty() {
                smap_set(&mut self.group_of, &uid, name.clone());
            }
        }
        self.names = Vec::new();
        for (key, value) in &names {
            let text = pytext::strip(value).to_owned();
            let uid = uid_of_key(key);
            if !uid.is_empty() && !text.is_empty() {
                smap_set(&mut self.names, &uid, text);
            }
        }
    }

    fn layout_doc(&self) -> KeyLayout {
        normalize(&KeyLayout {
            groups: self.groups.clone(),
            order: self
                .order
                .iter()
                .map(|u| format!("{KEY_PREFIX}{u}"))
                .collect(),
            group_of: self
                .group_of
                .iter()
                .map(|(u, n)| (format!("{KEY_PREFIX}{u}"), n.clone()))
                .collect(),
        })
    }

    fn save(&self, b: &mut dyn OscBackend) {
        let names: Vec<(String, String)> = self
            .names
            .iter()
            .map(|(u, n)| (format!("{KEY_PREFIX}{u}"), n.clone()))
            .collect();
        b.set_layout(&self.layout_doc(), &names);
    }

    // --- Undo.

    pub fn memento(&self, b: &dyn OscBackend) -> Value {
        let dict = |v: &[(String, String)]| {
            Value::Object(v.iter().map(|(k, n)| (k.clone(), json!(n))).collect())
        };
        json!({
            "feedback": b.stored_feedback(),
            "rows": b.rows_dict(),
            "groups": self.groups,
            "order": self.order,
            "group_of": dict(&self.group_of),
            "names": dict(&self.names),
        })
    }

    pub fn restore(&mut self, b: &mut dyn OscBackend, memo: &Value) -> Res<()> {
        if !fw::py_eq(&b.rows_dict(), &memo["rows"]) {
            b.load_rows(&memo["rows"]);
        }
        let stored = Value::Array(b.stored_feedback());
        if !fw::py_eq(&stored, &memo["feedback"]) {
            let rows: Vec<Value> = memo["feedback"].as_array().cloned().unwrap_or_default();
            b.write_feedback(&rows)
                .map_err(|e| Raise::new("OSError", &e))?;
        }
        let strs = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| a.iter().map(|x| text_of(Some(x))).collect())
                .unwrap_or_default()
        };
        let pairs = |v: &Value| -> Vec<(String, String)> {
            v.as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, n)| (k.clone(), text_of(Some(n))))
                        .collect()
                })
                .unwrap_or_default()
        };
        self.groups = strs(&memo["groups"]);
        self.order = strs(&memo["order"]);
        self.group_of = pairs(&memo["group_of"]);
        self.names = pairs(&memo["names"]);
        self.save(b);
        Ok(())
    }

    // --- Reading.

    pub fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }

    fn item(&self, row: &OscInput) -> Item {
        let group = smap_get(&self.group_of, &row.uid)
            .cloned()
            .unwrap_or_default();
        let group = if self.groups.contains(&group) {
            group
        } else {
            String::new()
        };
        let second = smap_get(&self.names, &row.uid).cloned().unwrap_or_default();
        let word = if row.input_type == InputType::JoystickAxis {
            "Axis"
        } else {
            "Button"
        };
        let title = format!("{word} {} - {}", row.input_id, row.label);
        let row_title = if second.is_empty() {
            title
        } else {
            format!("{title}   {second}")
        };
        Item {
            kind: row.input_type,
            id: row.input_id,
            identifier: row.uid.clone(),
            group: if group.is_empty() { None } else { Some(group) },
            system_name: row.label.clone(),
            second_name: second,
            label: row.label.clone(),
            row_title,
            choice_label: row.label.clone(),
            hide_system: None,
            code: None,
        }
    }

    /// `_uids`: every input's uid in page order: the saved order, then the rest (buttons,
    /// then axes, by number).
    fn uids(&self, rows: &[OscInput]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for uid in &self.order {
            if rows.iter().any(|r| r.uid == *uid) && !out.contains(uid) {
                out.push(uid.clone());
            }
        }
        let mut rest: Vec<&OscInput> = rows.iter().filter(|r| !out.contains(&r.uid)).collect();
        rest.sort_by_key(|r| {
            (
                TYPE_ORDER
                    .iter()
                    .position(|t| *t == r.input_type)
                    .unwrap_or(0),
                r.input_id,
            )
        });
        out.extend(rest.iter().map(|r| r.uid.clone()));
        out
    }

    pub fn ordered(&self, b: &dyn OscBackend) -> Vec<Item> {
        let rows = b.inputs();
        self.uids(&rows)
            .iter()
            .filter_map(|uid| rows.iter().find(|r| r.uid == *uid))
            .map(|r| self.item(r))
            .collect()
    }

    pub fn exists(&self, b: &dyn OscBackend, identifier: &str) -> bool {
        self.get(b, identifier).is_some()
    }

    pub fn get(&self, b: &dyn OscBackend, identifier: &str) -> Option<Item> {
        if identifier.is_empty() {
            return None;
        }
        b.inputs()
            .iter()
            .find(|r| r.uid == identifier)
            .map(|r| self.item(r))
    }

    // --- Edits.

    fn ensure(&mut self, name: &str) -> String {
        let text = squash(name);
        if text.is_empty() {
            return text;
        }
        if let Some(existing) = self.groups.iter().find(|g| same_group(g, &text)) {
            return existing.clone();
        }
        self.groups.push(text.clone());
        text
    }

    pub fn ensure_group(&mut self, b: &mut dyn OscBackend, name: &str) {
        self.ensure(name);
        self.save(b);
    }

    pub fn rename_group(
        &mut self,
        b: &mut dyn OscBackend,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), String> {
        let old = pytext::strip(old_name).to_owned();
        let new = squash(new_name);
        if old.is_empty() || !self.groups.contains(&old) {
            return Err(format!("There's no group named '{old_name}'."));
        }
        if new.is_empty() {
            return Err("Give the group a name.".into());
        }
        if let Some(clash) = self
            .groups
            .iter()
            .find(|n| **n != old && same_group(n, &new))
        {
            return Err(format!(
                "There's already a group named '{clash}'. Choose another name."
            ));
        }
        for g in &mut self.groups {
            if *g == old {
                g.clone_from(&new);
            }
        }
        for (_, n) in &mut self.group_of {
            if *n == old {
                n.clone_from(&new);
            }
        }
        self.save(b);
        Ok(())
    }

    pub fn delete_group(&mut self, b: &mut dyn OscBackend, name: &str) {
        let text = pytext::strip(name).to_owned();
        self.groups.retain(|g| *g != text);
        self.group_of.retain(|(_, g)| *g != text);
        self.save(b);
    }

    pub fn place(
        &mut self,
        b: &mut dyn OscBackend,
        identifier: &str,
        group: Option<&str>,
        before: Option<&str>,
    ) {
        let uid = identifier.to_owned();
        let folder = self.ensure(group.unwrap_or(""));
        if folder.is_empty() {
            self.group_of.retain(|(k, _)| *k != uid);
        } else {
            smap_set(&mut self.group_of, &uid, folder);
        }
        let rows = b.inputs();
        let mut order: Vec<String> = self.uids(&rows).into_iter().filter(|e| *e != uid).collect();
        match before
            .filter(|x| *x != uid)
            .and_then(|x| order.iter().position(|e| e == x))
        {
            Some(at) => order.insert(at, uid),
            None => order.push(uid),
        }
        self.order = order;
        self.save(b);
    }

    pub fn move_group_before(&mut self, b: &mut dyn OscBackend, name: &str, before: Option<&str>) {
        let text = pytext::strip(name).to_owned();
        if !self.groups.contains(&text) {
            return;
        }
        self.groups.retain(|g| *g != text);
        match before
            .filter(|x| !x.is_empty())
            .and_then(|x| self.groups.iter().position(|g| g == x))
        {
            Some(at) => self.groups.insert(at, text),
            None => self.groups.push(text),
        }
        self.save(b);
    }

    /// `sort_within`: "system" by address (Order > By Address, S28), "user" by your name (else
    /// the address).
    pub fn sort_within(&mut self, b: &mut dyn OscBackend, how: &str) {
        let items = self.ordered(b);
        let mut order: Vec<String> = Vec::new();
        let mut folders = vec![String::new()];
        folders.extend(self.groups.clone());
        for folder in folders {
            let mut bucket: Vec<&Item> = items.iter().filter(|i| i.group_str() == folder).collect();
            if how == "user" {
                let name = |i: &Item| {
                    if i.second_name.is_empty() {
                        i.system_name.clone()
                    } else {
                        i.second_name.clone()
                    }
                };
                bucket.sort_by(|a, c| natural_cmp(&name(a), &name(c)).then(a.id.cmp(&c.id)));
            } else {
                bucket.sort_by(|a, c| {
                    pytext::casefold(&a.system_name)
                        .cmp(&pytext::casefold(&c.system_name))
                        .then(input_type_value(a.kind).cmp(&input_type_value(c.kind)))
                        .then(a.id.cmp(&c.id))
                });
            }
            order.extend(bucket.iter().map(|i| i.identifier.clone()));
        }
        self.order = order;
        self.save(b);
    }

    pub fn sort_groups(&mut self, b: &mut dyn OscBackend) {
        self.groups.sort_by(|a, c| natural_cmp(a, c));
        self.save(b);
    }

    pub fn set_user_label(&mut self, b: &mut dyn OscBackend, identifier: &str, text: &str) {
        let uid = identifier.to_owned();
        let row = b.inputs().into_iter().find(|r| r.uid == uid);
        let mut cleaned = pytext::strip(text).to_owned();
        if row.is_some_and(|r| cleaned == r.label) {
            cleaned.clear();
        }
        if cleaned.is_empty() {
            self.names.retain(|(k, _)| *k != uid);
        } else {
            smap_set(&mut self.names, &uid, cleaned);
        }
        self.save(b);
    }

    pub fn delete(&mut self, b: &mut dyn OscBackend, identifier: &str) {
        let uid = identifier.to_owned();
        b.delete_row(&uid);
        self.order.retain(|e| *e != uid);
        self.group_of.retain(|(k, _)| *k != uid);
        self.names.retain(|(k, _)| *k != uid);
        self.save(b);
    }
}

// --- The page.

/// The pane's Feedback editor: the stored row and its draft.
#[derive(Debug, Clone, Default)]
pub struct Editor {
    pub id: String,
    pub saved: Option<Value>,
    pub draft: Option<Value>,
    pub error: String,
}

/// The page: the layout store, the feedback rows and the editor, over a backend.
pub struct OscPage<B: OscBackend> {
    pub b: B,
    pub store: OscStore,
    patterns_only: bool,
    seen: Vec<String>,
    /// Feedback rows of this rebuild: input uid to page entries; the rest go to the bottom group.
    fb_under: Vec<(String, Vec<Value>)>,
    fb_loose: Vec<Value>,
    fb_actions: Vec<(String, String)>,
    fb_message: String,
    fb_writing: bool,
    /// A feedback edit goes on while a profile runs (`_fb_unlocked`).
    fb_unlocked: bool,
    pub editor: Editor,
    baseline: Option<Value>,
    seen_edit: i64,
    live_uids: Vec<String>,
    stamp: i64,
}

impl<B: OscBackend> OscPage<B> {
    /// `__init__` up to the first rebuild (the model connects its notices, then rebuilds).
    pub fn new(b: B) -> Self {
        let seen_edit = b.last_edit().0;
        let mut store = OscStore::default();
        store.load(&b);
        Self {
            b,
            store,
            patterns_only: false,
            seen: Vec::new(),
            fb_under: Vec::new(),
            fb_loose: Vec::new(),
            fb_actions: Vec::new(),
            fb_message: String::new(),
            fb_writing: false,
            fb_unlocked: false,
            editor: Editor::default(),
            baseline: None,
            seen_edit,
            live_uids: Vec::new(),
            stamp: 0,
        }
    }

    pub fn feedback_message(&self) -> &str {
        &self.fb_message
    }
    pub fn stamp(&self) -> i64 {
        self.stamp
    }
    /// How many inputs have a live index (`len(_live_uids)`).
    pub fn live_count(&self) -> usize {
        self.live_uids.len()
    }
    pub fn patterns_only(&self) -> bool {
        self.patterns_only
    }

    fn gremlin(&self, message: &str) -> Raise {
        self.b.event(&Event::Log("error", message.to_owned()));
        Raise::new("GremlinError", &gremlin_core::py_repr::str_repr(message))
    }

    fn osc_row(&self, item: Option<&Item>) -> Option<OscInput> {
        let item = item?;
        self.b
            .inputs()
            .into_iter()
            .find(|r| r.uid == item.identifier)
    }

    fn subtitle_of(&self, row: &OscInput) -> String {
        let line = settings_line(row);
        if !row.is_pattern {
            return line;
        }
        let seen = self.b.seen_matching(&row.label, Some(&self.seen));
        format!("{} \u{b7} {line}", pattern_line(seen.len()))
    }

    fn live_index(&mut self, uid: &str) -> i64 {
        let at = match self.live_uids.iter().position(|u| u == uid) {
            Some(at) => at,
            None => {
                self.live_uids.push(uid.to_owned());
                self.live_uids.len() - 1
            }
        };
        at as i64
    }

    /// `_live_at`.
    fn live_at(&self, index: i64) -> Option<Value> {
        let uid = usize::try_from(index)
            .ok()
            .and_then(|i| self.live_uids.get(i))?;
        self.b.live(uid)
    }

    /// `kindAt`: "button" for a button input (its row tints while pressed), "axis" for a
    /// fader, else "" (an encoder: no tint, no bar).
    pub fn kind_at(&self, index: i64) -> String {
        let Some(live) = self.live_at(index) else {
            return String::new();
        };
        if live.get("pressed").is_some_and(|v| !v.is_null()) {
            return "button".to_owned();
        }
        if live.get("axis").is_some_and(|v| !v.is_null()) {
            "axis".to_owned()
        } else {
            String::new()
        }
    }

    /// `valueAt`: 1/0 for a button, the axis value for a fader.
    pub fn value_at(&self, index: i64) -> f64 {
        let Some(live) = self.live_at(index) else {
            return 0.0;
        };
        if live.get("pressed").is_some_and(|v| !v.is_null()) {
            return if truthy(live.get("pressed")) {
                1.0
            } else {
                0.0
            };
        }
        float_of(live.get("axis")).unwrap_or(0.0)
    }

    fn say(&mut self, text: &str) {
        if text != self.fb_message {
            self.fb_message = text.to_owned();
            self.b.osc_event(&OscEvent::FeedbackMessageChanged);
        }
    }

    // --- Feedback rows (S153-S158).

    /// `_place_feedback`.
    fn place_feedback(&mut self) {
        let rows = self.b.read_feedback();
        self.fb_actions = self.b.stateful_labels();
        let logical = if rows
            .iter()
            .any(|r| r["source"]["kind"].as_str() == Some("logical"))
        {
            self.b.logical_names()
        } else {
            Vec::new()
        };
        let targets = self.b.read_targets();
        let osc = self.b.inputs();
        self.fb_under = Vec::new();
        self.fb_loose = Vec::new();
        let action_inputs = self.b.action_inputs();
        for row in &rows {
            // `rows_for_page`: the entry and its placement.
            let mut entry = fw::entry(&obj(row));
            let under = placement(row, &action_inputs).filter(|p| osc.iter().any(|r| r.uid == *p));
            let title = feedback_title(
                row,
                under.as_deref(),
                &self.fb_actions,
                &logical,
                &targets,
                &osc,
            );
            entry["title"] = json!(title);
            entry["note"] = json!(if action_missing(row, &self.fb_actions) {
                ACTION_MISSING
            } else {
                ""
            });
            match under {
                Some(uid) => match self.fb_under.iter_mut().find(|(u, _)| *u == uid) {
                    Some((_, list)) => list.push(entry),
                    None => self.fb_under.push((uid, vec![entry])),
                },
                None => self.fb_loose.push(entry),
            }
        }
    }

    fn feedback_row(&self, entry: &Value, parent: &str, group: &str, group_name: &str) -> Row {
        let mut row = Row::new(&extra_defaults());
        row.row_kind = "feedback".into();
        row.key = feedback_key(&text_of(entry.get("id")));
        row.title = text_of(entry.get("title"));
        row.subtitle = text_of(entry.get("note"));
        row.parent_key = parent.to_owned();
        row.group_key = group.to_owned();
        row.group_name = group_name.to_owned();
        row.set("enabled", json!(truthy(entry.get("enabled"))));
        row.set("feedbackId", json!(text_of(entry.get("id"))));
        row
    }

    fn under(&self, uid: &str) -> &[Value] {
        self.fb_under
            .iter()
            .find(|(u, _)| u == uid)
            .map_or(&[][..], |(_, list)| list.as_slice())
    }

    /// `_loose_rows`: the bottom group "Feedback not tied to an input" and its rows.
    fn loose_rows(&self, filter: &Filter) -> Vec<Row> {
        let mut entries: Vec<&Value> = self.fb_loose.iter().collect();
        if filtering(self.patterns_only, filter) {
            if self.patterns_only
                || !matches!(filter.type_filter.as_str(), "" | "all")
                || filter.ungrouped_only
                || filter.no_writer
                || filter.no_actions
            {
                return Vec::new();
            }
            entries.retain(|e| search_tags::finds(&filter.search, &text_of(e.get("title"))));
        }
        if entries.is_empty() {
            return Vec::new();
        }
        let count = entries.len();
        let mut head = Row::new(&extra_defaults());
        head.row_kind = "group".into();
        head.key = FEEDBACK_GROUP.into();
        head.title = FEEDBACK_GROUP_TITLE.into();
        head.subtitle = format!("{count} feedback row{}", if count == 1 { "" } else { "s" });
        head.group_key = FEEDBACK_GROUP.into();
        head.child_count = count as i64;
        head.set("fixedGroup", json!(true));
        let mut out = vec![head];
        out.extend(
            entries
                .iter()
                .map(|e| self.feedback_row(e, FEEDBACK_GROUP, FEEDBACK_GROUP, "")),
        );
        out
    }

    fn stored_row(&self, row_id: &str) -> Option<Value> {
        let rows = self.b.read_feedback();
        index_of(&rows, row_id).map(|i| rows[i].clone())
    }

    /// `_refresh_editor`: after a write (Undo, another window): an unchanged draft follows
    /// the stored row; a deleted row closes the editor.
    fn refresh_editor(&mut self) {
        if self.editor.id.is_empty() {
            return;
        }
        let Some(stored) = self.stored_row(&self.editor.id.clone()) else {
            self.end_feedback();
            return;
        };
        if self.editor.saved.as_ref() != Some(&stored) {
            if self.editor.draft == self.editor.saved {
                self.editor.draft = Some(stored.clone());
            }
            self.editor.saved = Some(stored);
        }
        self.b.osc_event(&OscEvent::FeedbackEditorChanged);
    }

    pub fn end_feedback(&mut self) {
        if self.editor.id.is_empty() && self.editor.draft.is_none() {
            return;
        }
        self.editor = Editor::default();
        self.b.osc_event(&OscEvent::FeedbackEditorChanged);
    }

    /// The editor's pickers (`_choices()`): the Rust feedback rules' lists.
    pub fn choices_json(&self) -> Value {
        let pairs = |labels: &[(&str, &str)]| -> Vec<Value> {
            labels
                .iter()
                .map(|(v, t)| json!({"value": v, "text": t}))
                .collect()
        };
        let mut targets: Vec<Value> = self
            .b
            .read_targets()
            .iter()
            .map(|t| {
                let name = text_of(t.get("name"));
                let text = if name.is_empty() {
                    format!("{}:{}", text_of(t.get("host")), text_of(t.get("port")))
                } else {
                    name
                };
                json!({"value": t.get("id").cloned().unwrap_or(Value::Null), "text": text})
            })
            .collect();
        targets.push(json!({"value": fw::REPLY, "text": fw::REPLY_LABEL}));
        let osc = self.b.osc_choices();
        let mut show_under = vec![json!({"value": "", "text": SHOW_UNDER_NONE})];
        show_under.extend(osc.iter().cloned());
        json!({
            "kinds": pairs(&fw::KIND_LABELS),
            "targets": targets,
            "types": pairs(&fw::TYPE_LABELS),
            "vjoy": self
                .b
                .vjoy_ids()
                .iter()
                .map(|i| json!({"value": i, "text": format!("vJoy {i}")}))
                .collect::<Vec<_>>(),
            "logical": self.b.logical_choices(),
            "osc": osc,
            "actions": self.b.action_choices(),
            "showUnder": show_under,
        })
    }

    /// `_editor()` with `choices` ({} with no draft).
    pub fn editor_full(&self) -> Value {
        let mut editor = self.editor_json();
        if let Some(o) = editor.as_object_mut() {
            if !o.is_empty() {
                o.insert("choices".into(), self.choices_json());
            }
        }
        editor
    }

    /// `_editor()` without `choices` (the golden file's form).
    pub fn editor_json(&self) -> Value {
        let Some(draft) = &self.editor.draft else {
            return json!({});
        };
        let entry = fw::entry(&obj(draft));
        let mut out = Map::new();
        out.insert("key".into(), json!(feedback_key(&self.editor.id)));
        out.insert("id".into(), json!(self.editor.id));
        for name in [
            "kind",
            "device",
            "input",
            "action",
            "target",
            "address",
            "min",
            "max",
            "type",
            "offValue",
            "onValue",
            "showUnder",
            "enabled",
        ] {
            out.insert(name.into(), entry[name].clone());
        }
        out.insert(
            "dirty".into(),
            json!(self.editor.draft != self.editor.saved),
        );
        out.insert("error".into(), json!(self.editor.error));
        out.insert(
            "note".into(),
            json!(if action_missing(draft, &self.fb_actions) {
                ACTION_MISSING
            } else {
                ""
            }),
        );
        Value::Object(out)
    }
}

fn index_of(rows: &[Value], row_id: &str) -> Option<usize> {
    rows.iter().position(|r| r["id"].as_str() == Some(row_id))
}

impl<B: OscBackend> ProfileAccess for OscPage<B> {
    forward_profile!(b);
}

impl<B: OscBackend> Page for OscPage<B> {
    fn rows_changed(&self, change: RowChange) {
        self.b.rows_changed(change);
    }
    fn event(&self, event: &Event) {
        self.b.event(event);
    }
    fn device_guid(&self) -> String {
        OSC_DEVICE_UUID.to_owned()
    }
    fn identifier(&self, kind: InputType, id: i64) -> String {
        self.b.uid_of(kind, id).unwrap_or_default()
    }
    fn emit_store_changed(&mut self) {
        self.b.emit_modified();
    }
    fn memento(&self) -> Value {
        self.store.memento(&self.b)
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.store.restore(&mut self.b, m)
    }
    fn group_names(&self) -> Vec<String> {
        self.store.group_names()
    }
    fn ordered(&self) -> Vec<Item> {
        self.store.ordered(&self.b)
    }
    fn exists(&self, identifier: &str) -> bool {
        self.store.exists(&self.b, identifier)
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.store.get(&self.b, identifier)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.store.ensure_group(&mut self.b, name);
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        self.store
            .rename_group(&mut self.b, old, new)
            .map_err(|m| self.gremlin(&m))
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.store.delete_group(&mut self.b, name);
        Ok(())
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.store.place(&mut self.b, identifier, group, before);
        Ok(())
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.store.move_group_before(&mut self.b, name, before);
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.store.sort_within(&mut self.b, how);
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.store.sort_groups(&mut self.b);
        Ok(())
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.store.set_user_label(&mut self.b, identifier, text);
        Ok(())
    }
    fn delete(&mut self, identifier: &str) -> Res<()> {
        self.store.delete(&mut self.b, identifier);
        Ok(())
    }
    fn set_hide_system(&mut self, _identifier: &str, _hide: bool) {}

    fn type_order(&self) -> Vec<InputType> {
        TYPE_ORDER.to_vec()
    }
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        extra_defaults()
    }
    fn parent_subtitle(&self, item: &Item, _extra: &[Row], _mode: &str) -> String {
        match self.osc_row(Some(item)) {
            Some(row) => self.subtitle_of(&row),
            None => String::new(),
        }
    }
    fn parent_fields(&mut self, item: &Item, _extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
        let Some(row) = self.osc_row(Some(item)) else {
            return Vec::new();
        };
        let axis = is_axis_input(&row.mode, &row.enc_output);
        let mut out: Vec<(String, Value)> = vec![
            ("uid".into(), json!(row.uid)),
            ("address".into(), json!(row.label)),
            ("inputMode".into(), json!(row.mode)),
            ("isPattern".into(), json!(row.is_pattern)),
            ("canInvert".into(), json!(axis)),
            ("inverted".into(), json!(row.invert)),
        ];
        out.extend(live_fields(self.b.live(&row.uid).as_ref(), self.b.now()));
        let index = self.live_index(&row.uid);
        out.push(("liveIndex".into(), json!(index)));
        out
    }
    fn rows_after_actions(&mut self, item: &Item, _extra: &[Row]) -> Vec<Row> {
        let key = parent_key(item.kind, item.id);
        self.under(&item.identifier)
            .iter()
            .map(|e| {
                self.feedback_row(e, &key, &group_key(item.group.as_deref()), item.group_str())
            })
            .collect()
    }
    fn rows_at_end_filtered(&mut self, _base: &Row, filter: &Filter) -> Vec<Row> {
        self.loose_rows(filter)
    }
    fn extra_child_count(&self, item: &Item) -> i64 {
        self.under(&item.identifier).len() as i64
    }
    fn filtering(&self, filter: &Filter) -> bool {
        filtering(self.patterns_only, filter)
    }
    fn visible_parent(
        &self,
        filter: &Filter,
        item: &Item,
        extra_count: usize,
        action_count: usize,
        _mode: &str,
    ) -> bool {
        if self.patterns_only {
            match self.osc_row(Some(item)) {
                Some(row) if row.is_pattern => {}
                _ => return false,
            }
        }
        super::control_layout::default_visible_parent(filter, item, extra_count, action_count)
    }
    fn sort_system_label(&self) -> String {
        "Sort by Address".into()
    }
    fn edit_lock_bypassed(&self) -> bool {
        self.fb_unlocked
    }
    fn before_rebuild(&mut self, _mode: &str) {
        self.seen = self.b.seen_addresses();
        self.place_feedback();
    }
    fn after_rebuild(&mut self) {
        self.baseline = Some(self.store.memento(&self.b));
        self.refresh_editor();
    }
}

/// `OSC_DEVICE_UUID`.
pub const OSC_DEVICE_UUID: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";

use super::control_layout::ControlLayout;

// --- The page's notices and slots.

impl<B: OscBackend> ControlLayout<OscPage<B>> {
    /// `_row_of_key`.
    fn row_of_key(&self, key: &str) -> Option<OscInput> {
        let item = self.item_for(key);
        self.page.osc_row(item.as_ref())
    }

    fn rows_for(&self, keys: &[String]) -> Vec<OscInput> {
        let mut found: Vec<OscInput> = Vec::new();
        for key in keys {
            if let Some(row) = self.row_of_key(key) {
                if !found.contains(&row) {
                    found.push(row);
                }
            }
        }
        found
    }

    /// `_feedback_step`: lets one feedback edit (or its Undo) through while running.
    fn feedback_step<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.page.fb_unlocked = true;
        self.page.fb_writing = true;
        let out = f(self);
        self.page.fb_unlocked = false;
        self.page.fb_writing = false;
        out
    }

    // --- Notices.

    /// Runs the handlers of the notices a call into Python caused, in order (nested).
    fn drain_notices(&mut self) {
        loop {
            let notices = self.page.b.take_notices();
            if notices.is_empty() {
                return;
            }
            for notice in notices {
                match notice {
                    OscNotice::Modified => self.on_osc_modified(),
                    OscNotice::FeedbackChanged => self.on_feedback_changed(),
                    OscNotice::LogicalChanged => self.on_logical_changed(),
                    OscNotice::FileRead => self.on_file_read(),
                    OscNotice::Live(uid) => self.on_live(&uid),
                }
            }
        }
    }

    /// `_on_feedback_changed`.
    pub fn on_feedback_changed(&mut self) {
        if self.writing() || self.page.fb_writing {
            return;
        }
        self.rebuild();
    }

    /// `_on_logical_changed`.
    pub fn on_logical_changed(&mut self) {
        if self.writing() || self.page.fb_writing {
            return;
        }
        let any_logical = self
            .page
            .b
            .read_feedback()
            .iter()
            .any(|r| r["source"]["kind"].as_str() == Some("logical"));
        if !self.page.editor.id.is_empty() || any_logical {
            self.rebuild();
        }
    }

    /// `_on_external` (`oscDeviceModified`): an edit made in a window becomes a page Undo step.
    pub fn on_osc_modified(&mut self) {
        if self.writing() {
            return;
        }
        let (serial, label) = self.page.b.last_edit();
        if !label.is_empty() && serial != self.page.seen_edit {
            if let Some(before) = self.page.baseline.clone() {
                let after = self.page.store.memento(&self.page.b);
                if after != before {
                    self.push_external_step(before, after, &label);
                }
            }
        }
        self.page.seen_edit = serial;
        self.rebuild();
    }

    /// `_on_file_read` (`oscDeviceReloaded`).
    pub fn on_file_read(&mut self) {
        let OscPage { store, b, .. } = &mut self.page;
        store.load(b);
        self.on_reloaded();
    }

    /// `_on_live(uid)`: only that input's row changes (S141).
    pub fn on_live(&mut self, uid: &str) {
        let tapped = self.page.b.take_press(uid);
        let at = self.rows().iter().position(|r| {
            r.row_kind == "parent"
                && r.get("uid").and_then(|v| v.as_str().map(str::to_owned)) == Some(uid.to_owned())
        });
        let Some(index) = at else {
            return;
        };
        let was_pressed = self.rows()[index]
            .get("livePressed")
            .is_some_and(|v| truthy(Some(&v)));
        let fields = live_fields(self.page.b.live(uid).as_ref(), self.page.b.now());
        let osc_row = self.page.b.inputs().into_iter().find(|r| r.uid == uid);
        let mut subtitle: Option<String> = None;
        if let Some(row) = &osc_row {
            if row.is_pattern {
                // A new address may have been seen: "Pattern · N addresses seen".
                self.page.seen = self.page.b.seen_addresses();
                subtitle = Some(self.page.subtitle_of(row));
            }
        }
        let mut names: Vec<&str> = LIVE_ROLES.to_vec();
        if subtitle.is_some() {
            names.push("subtitle");
        }
        self.update_row(index, &names, |row| {
            for (name, value) in fields {
                row.set(&name, value);
            }
            if let Some(text) = subtitle {
                row.subtitle = text;
            }
        });
        self.page.stamp += 1;
        self.page.b.osc_event(&OscEvent::StampChanged);
        if let Some(row) = osc_row {
            let live = self.page.b.live(uid);
            let b = &self.page.b;
            if follows_press(&row, live.as_ref(), was_pressed, tapped, || {
                b.highlighting_free()
            }) {
                let key = self.rows()[index].key.clone();
                self.page.b.osc_event(&OscEvent::FollowInput(key));
            }
        }
    }

    // --- Undo / Redo of a feedback step work while running too (S155, S156).

    pub fn osc_undo(&mut self) -> Res<()> {
        if self.top_feedback_only(false) {
            return self.feedback_step(|e| e.undo());
        }
        self.undo()
    }

    pub fn osc_redo(&mut self) -> Res<()> {
        if self.top_feedback_only(true) {
            return self.feedback_step(|e| e.redo());
        }
        self.redo()
    }

    // --- Slots.

    /// `liveLine(uid)`: the live value and last seen at the right end of the input's row
    /// (S141); "" for a uid OSC doesn't have.
    pub fn live_line(&self, uid: &str) -> String {
        let b = &self.page.b;
        b.inputs()
            .iter()
            .find(|r| r.uid == uid)
            .map_or_else(String::new, |row| {
                live_line(row, b.live(uid).as_ref(), b.now())
            })
    }

    pub fn key_of_uid(&self, uid: &str) -> String {
        self.page
            .b
            .inputs()
            .iter()
            .find(|r| r.uid == uid)
            .map_or_else(String::new, |r| parent_key(r.input_type, r.input_id))
    }

    pub fn address_of(&self, key: &str) -> String {
        self.row_of_key(key).map_or_else(String::new, |r| r.label)
    }

    pub fn kind_of(&self, key: &str) -> String {
        let page = &self.page;
        match super::control_layout::parse_parent_with(key, || {
            page.event(&super::control_layout::invalid_type_log());
        }) {
            None => String::new(),
            Some((kind, _)) => if kind == InputType::JoystickAxis {
                "axis"
            } else {
                "button"
            }
            .to_owned(),
        }
    }

    /// `sendTest`: Send Test Press / Send Test Value (S145). A press is let go after the
    /// input's delay.
    pub fn send_test(&mut self, key: &str, kind: &str, value: f64) -> bool {
        let Some(row) = self.row_of_key(key) else {
            return false;
        };
        if kind == "value" {
            let sent = self.page.b.send_test(&row.uid, "value", Some(value));
            // The runtime's `liveChanged` ran its handler inside the call.
            self.drain_notices();
            return sent;
        }
        if kind != "press" && kind != "release" {
            return false;
        }
        let fired = self.page.b.send_test(&row.uid, kind, None);
        self.drain_notices();
        if kind == "press" {
            let b = &self.page.b;
            let delay = row.delay_ms.unwrap_or_else(|| b.release_delay_ms());
            b.schedule_release(&row.uid, delay.max(1));
        }
        fired
    }

    /// `changeAddress`: "" or the error to show.
    pub fn change_address(&mut self, key: &str, address: &str) -> Res<String> {
        let Some(row) = self.row_of_key(key) else {
            return Ok("That input isn't there anymore.".to_owned());
        };
        let (uid, old) = (row.uid.clone(), row.label.clone());
        let mut error: Option<String> = None;
        let done = self.apply_engine(&format!("Change Address of {old}"), |e| {
            error = Some(
                e.page
                    .b
                    .update_settings(&uid, &json!({ "address": address })),
            );
            e.drain_notices();
            Ok(Vec::new())
        })?;
        if !done {
            return Ok("The profile is running, so this can't change. Stop it first.".to_owned());
        }
        Ok(error.unwrap_or_default())
    }

    /// `editSettingsFor`: the shared values; a setting that differs is "" and named in "mixed".
    pub fn edit_settings_for(&self, keys: &[String]) -> Value {
        let rows = self.rows_for(keys);
        let b = &self.page.b;
        let mut out = Map::new();
        out.insert("count".into(), json!(rows.len()));
        out.insert(
            "keys".into(),
            json!(rows
                .iter()
                .map(|r| parent_key(r.input_type, r.input_id))
                .collect::<Vec<_>>()),
        );
        out.insert(
            "address".into(),
            json!(if rows.len() == 1 {
                rows[0].label.clone()
            } else {
                String::new()
            }),
        );
        out.insert(
            "locked".into(),
            json!(rows.iter().any(|r| b.has_actions(&r.uid))),
        );
        let mut mixed: Vec<Value> = Vec::new();
        let settings: Vec<Value> = rows.iter().map(|r| b.settings_of(&r.uid)).collect();
        let shaping =
            !rows.is_empty() && rows.iter().all(|r| is_axis_input(&r.mode, &r.enc_output));
        out.insert("shaping".into(), json!(shaping));
        let mut names = b.setting_keys();
        if shaping {
            names.extend(b.shaping_keys());
        }
        for name in names {
            let values: Vec<Value> = settings
                .iter()
                .map(|s| s.get(&name).cloned().unwrap_or(Value::Null))
                .collect();
            if !values.is_empty() && values.iter().all(|v| fw::py_eq(v, &values[0])) {
                out.insert(name, values[0].clone());
            } else {
                out.insert(name.clone(), json!(""));
                if !values.is_empty() {
                    mixed.push(json!(name));
                }
            }
        }
        out.insert("mixed".into(), Value::Array(mixed));
        Value::Object(out)
    }

    /// `applySettings`: only the given settings, to each input, as one Undo step; "" or a line
    /// per refused input.
    pub fn apply_settings(&mut self, keys: &[String], changed: &Value) -> Res<String> {
        let rows = self.rows_for(keys);
        if rows.is_empty() {
            return Ok("Those inputs aren't there anymore.".to_owned());
        }
        let mut src = obj(changed);
        if rows.len() > 1 {
            src.remove("address");
        }
        let src = Value::Object(src);
        let targets: Vec<(String, String)> = rows
            .iter()
            .map(|r| (r.uid.clone(), r.label.clone()))
            .collect();
        let mut refused: Vec<String> = Vec::new();
        let label = if targets.len() == 1 {
            format!("Edit Settings of {}", targets[0].1)
        } else {
            format!("Edit Settings of {} inputs", targets.len())
        };
        let done = self.apply_engine(&label, |e| {
            for (uid, address) in &targets {
                let why = e.page.b.update_settings(uid, &src);
                e.drain_notices();
                if !why.is_empty() {
                    refused.push(format!("{address}: {why}"));
                }
            }
            Ok(Vec::new())
        })?;
        if !done {
            return Ok("The profile is running, so this can't change. Stop it first.".to_owned());
        }
        Ok(refused.join("\n"))
    }

    /// `setInverted`: the parent row's Invert check box (S161), one Undo step.
    pub fn set_inverted(&mut self, key: &str, on: bool) -> Res<bool> {
        let Some(row) = self.row_of_key(key) else {
            return Ok(false);
        };
        if !is_axis_input(&row.mode, &row.enc_output) {
            return Ok(false);
        }
        if row.invert == on {
            return Ok(true);
        }
        let (uid, address) = (row.uid.clone(), row.label.clone());
        let mut error = String::new();
        let state = if on { "On" } else { "Off" };
        let done = self.apply_engine(&format!("Turn Invert {state} \u{b7} {address}"), |e| {
            error = e.page.b.update_settings(&uid, &json!({ "invert": on }));
            e.drain_notices();
            Ok(Vec::new())
        })?;
        Ok(done && error.is_empty())
    }

    /// `copyForCompanion`: the text, also put on the clipboard.
    pub fn copy_for_companion(&mut self, key: &str) -> String {
        let Some(row) = self.row_of_key(key) else {
            return String::new();
        };
        let text = self.page.b.companion_text(&row.uid);
        self.page.b.copy_text(&text);
        text
    }

    /// `clearAll`: every input and its actions, one Undo step.
    pub fn clear_all(&mut self) -> Res<()> {
        let items = self.page.ordered();
        if items.is_empty() {
            return Ok(());
        }
        let mode = self.mode().to_owned();
        self.apply("Clear all inputs", |page| {
            let mut links: Vec<Link> = Vec::new();
            for item in &items {
                if page.exists(&item.identifier) {
                    links.extend(page.delete_parent(item, &mode)?);
                }
            }
            Ok(links)
        })?;
        Ok(())
    }

    /// `setPatternsOnly`: Find's "Patterns" tick.
    pub fn set_patterns_only(&mut self, on: bool) {
        self.page.patterns_only = on;
        self.rebuild();
    }

    /// `matchesSeen`.
    pub fn matches_seen(&self, address: &str) -> i64 {
        self.page.b.seen_matching(address, None).len() as i64
    }

    /// `addressError`: why an input address is refused ("" when it's fine).
    pub fn address_error(&self, address: &Arg) -> String {
        let text = arg_text(address);
        self.page.b.address_error(pytext::strip(&text))
    }

    pub fn is_feedback_key(&self, key: &str) -> bool {
        !feedback_id(key).is_empty()
    }

    // --- Feedback rows (S153-S156): each edit is a page Undo step and works while running.

    /// `_apply_feedback`: `change(rows)` edits the stored rows in place and returns what to hand
    /// back ("": nothing to write).
    fn apply_feedback(
        &mut self,
        label: &str,
        change: impl FnOnce(&B, &mut Vec<Value>) -> String,
    ) -> Res<String> {
        let top = self.pushed();
        let mut result: Option<String> = None;
        let outcome = self.feedback_step(|e| {
            e.apply_engine(label, |e| {
                let mut rows = e.page.b.read_feedback();
                let out = change(&e.page.b, &mut rows);
                if !out.is_empty() {
                    e.page
                        .b
                        .write_feedback(&rows)
                        .map_err(|m| Raise::new("OSError", &m))?;
                    e.drain_notices();
                }
                result = Some(out);
                Ok(Vec::new())
            })
        });
        match outcome {
            Err(e) if e.kind == "OSError" => {
                self.page
                    .say(&gremlin_core::stores::last_write_failure_notice());
                self.rebuild();
                return Ok(String::new());
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        if self.pushed() != top {
            self.mark_top_feedback_only();
        }
        Ok(result.unwrap_or_default())
    }

    fn add_row(&mut self, row: &Value, label: &str) -> Res<String> {
        let mut cleaned = self.page.b.clean_row(row);
        let id = self.page.b.new_id();
        cleaned["id"] = json!(id);
        let stored = cleaned.clone();
        let new_id = self.apply_feedback(label, move |_, rows| {
            rows.push(stored);
            id
        })?;
        Ok(if new_id.is_empty() {
            String::new()
        } else {
            feedback_key(&new_id)
        })
    }

    /// `addFeedback`: its value back to the sender, at its own address (a pattern input:
    /// /gremlin/feedback, S149). The new row's key, "" when refused.
    pub fn add_feedback(&mut self, parent: &str) -> Res<String> {
        let Some(osc_row) = self.row_of_key(parent) else {
            return Ok(String::new());
        };
        let mut row = self.page.b.new_row();
        row["source"] = json!({"kind": "osc_input", "device": null, "input": osc_row.uid});
        row["target"] = json!(fw::REPLY);
        row["address"] = json!(if osc_row.is_pattern {
            "/gremlin/feedback".to_owned()
        } else {
            osc_row.label.clone()
        });
        self.page.say("");
        self.add_row(&row, &format!("Add Feedback to {}", osc_row.label))
    }

    /// `addCompanionFeedback`: Companion Key text ("text") or Key color ("color") for an
    /// input. The new row's key or "".
    pub fn add_companion_feedback(&mut self, parent: &str, kind: &str) -> Res<String> {
        let osc_row = self.row_of_key(parent);
        let template = match kind {
            "text" => Some("companion_text"),
            "color" => Some("companion_color"),
            _ => None,
        };
        let (Some(osc_row), Some(template)) = (osc_row, template) else {
            return Ok(String::new());
        };
        let found = match self.page.b.companion_target() {
            Ok(id) => id,
            Err(_) => {
                self.page
                    .say(&gremlin_core::stores::last_write_failure_notice());
                return Ok(String::new());
            }
        };
        let mut row = match self.page.b.template_row(template, &found) {
            Ok(row) => row,
            Err(why) => {
                self.page.say(&why);
                return Ok(String::new());
            }
        };
        row["source"] = json!({"kind": "osc_input", "device": null, "input": osc_row.uid});
        let word = if kind == "text" {
            "Key text"
        } else {
            "Key color"
        };
        let key = self.add_row(&row, &format!("Add Companion {word} to {}", osc_row.label))?;
        if !key.is_empty() {
            let note = self.page.b.key_note();
            self.page.say(&note);
        }
        Ok(key)
    }

    fn edit_row(
        &mut self,
        key: &str,
        label: &str,
        edit: impl FnOnce(&B, &mut Vec<Value>, usize) -> String,
    ) -> Res<String> {
        let row_id = feedback_id(key);
        let stored = if row_id.is_empty() {
            None
        } else {
            self.page.stored_row(&row_id)
        };
        let Some(stored) = stored else {
            return Ok(String::new());
        };
        let label = format!("{label} \u{b7} {}", text_of(stored.get("address")));
        self.apply_feedback(&label, move |b, rows| match index_of(rows, &row_id) {
            Some(index) => edit(b, rows, index),
            None => String::new(),
        })
    }

    pub fn set_feedback_enabled(&mut self, key: &str, on: bool) -> Res<bool> {
        let word = if on { "On" } else { "Off" };
        self.edit_row(key, &format!("Turn Feedback {word}"), |_, rows, index| {
            if truthy(rows[index].get("enabled")) == on {
                return String::new();
            }
            rows[index]["enabled"] = json!(on);
            "done".to_owned()
        })?;
        let stored = self.page.stored_row(&feedback_id(key));
        Ok(stored.is_some_and(|s| truthy(s.get("enabled")) == on))
    }

    /// `duplicateFeedback`: a copy (new id) right after the row; its key or "".
    pub fn duplicate_feedback(&mut self, key: &str) -> Res<String> {
        let new_id = self.edit_row(key, "Duplicate Feedback", move |b, rows, index| {
            let id = b.new_id();
            let mut twin = rows[index].clone();
            twin["id"] = json!(id);
            rows.insert(index + 1, twin);
            id
        })?;
        Ok(if new_id.is_empty() {
            String::new()
        } else {
            feedback_key(&new_id)
        })
    }

    pub fn delete_feedback(&mut self, key: &str) -> Res<bool> {
        let id = feedback_id(key);
        if !id.is_empty() && id == self.page.editor.id {
            self.page.end_feedback();
        }
        let done = self.edit_row(key, "Delete Feedback", |_, rows, index| {
            rows.remove(index);
            "done".to_owned()
        })?;
        Ok(!done.is_empty())
    }

    // --- The pane's Feedback editor.

    /// `beginFeedback`: opens the editor on a feedback row; {} when it is gone.
    pub fn begin_feedback(&mut self, key: &str) -> Value {
        let row_id = feedback_id(key);
        let stored = if row_id.is_empty() {
            None
        } else {
            self.page.stored_row(&row_id)
        };
        let Some(stored) = stored else {
            self.page.end_feedback();
            return json!({});
        };
        self.page.editor = Editor {
            id: row_id,
            saved: Some(stored.clone()),
            draft: Some(stored),
            error: String::new(),
        };
        self.page.fb_actions = self.page.b.stateful_labels();
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
        self.page.editor_json()
    }

    /// `setFeedbackField`: changes one field of the draft; "" or why it was refused.
    pub fn set_feedback_field(
        &mut self,
        name: &str,
        value: &Arg,
    ) -> Result<String, crate::py_value::Raise> {
        let Some(draft) = self.page.editor.draft.clone() else {
            return Ok("No feedback row is open, so there's nothing to change.".to_owned());
        };
        let mut draft = draft;
        let why = set_field(&self.page.b, &mut draft, name, value)?;
        if why.is_empty() {
            self.page.editor.draft = Some(draft);
        }
        self.page.editor.error.clone_from(&why);
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
        Ok(why)
    }

    pub fn feedback_dirty(&self) -> bool {
        self.page.editor.draft.is_some() && self.page.editor.draft != self.page.editor.saved
    }

    /// `commitFeedback`: writes the draft as one Undo step; true when written or when nothing
    /// changed.
    pub fn commit_feedback(&mut self) -> Res<bool> {
        let Some(draft) = self.page.editor.draft.clone() else {
            return Ok(false);
        };
        if self.page.editor.draft == self.page.editor.saved {
            return Ok(true);
        }
        let why = check_address(
            |a| self.page.b.check_pattern(a),
            &text_of(draft.get("address")),
        );
        if !why.is_empty() {
            self.page.editor.error = why;
            self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
            return Ok(false);
        }
        let new = draft;
        let key = feedback_key(&self.page.editor.id);
        let wrote = self.edit_row(&key, "Edit Feedback", move |_, rows, index| {
            rows[index] = new;
            "done".to_owned()
        })?;
        if wrote.is_empty() {
            if self.page.stored_row(&self.page.editor.id.clone()).is_none() {
                self.page.say("That feedback row isn't there anymore.");
                self.page.end_feedback();
            }
            return Ok(false);
        }
        let stored = self.page.stored_row(&self.page.editor.id.clone());
        self.page.editor.saved.clone_from(&stored);
        self.page.editor.draft = stored;
        self.page.editor.error = String::new();
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
        Ok(true)
    }

    pub fn discard_feedback(&mut self) {
        let Some(saved) = self.page.editor.saved.clone() else {
            return;
        };
        self.page.editor.draft = Some(saved);
        self.page.editor.error = String::new();
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
    }

    pub fn end_feedback(&mut self) {
        self.page.end_feedback();
    }
}

#[cfg(test)]
mod tests;
