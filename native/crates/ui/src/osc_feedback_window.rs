// SPDX-License-Identifier: GPL-3.0-only

//! The Feedback section of OSC's Module Setup (09 D-09-OSC-FEEDBACK, D-09-OSC-COMPANION,
//! S149-S158; moved from `OscFeedbackModel` in `gremlin/ui/osc_feedback_model.py`, frozen
//! copy in `testdata/`): the feedback switches and the feedback rows, checked, then written
//! at once.
//!
//! No Qt. OSC's file, the OSC address checker, the vJoy list, the Logical Device and the
//! profile's stateful actions stay with their owners in Python; the model reaches them
//! through [`FeedbackBackend`]. The app's feedback engine (`app/osc_feedback`) reads the same
//! file and is not touched by this window.

use std::sync::{Arc, Mutex};

use gremlin_core::py_repr::float_repr;
use gremlin_core::pytext::strip;
use serde_json::{json, Map, Value};

use crate::py_value::{
    float_of, float_value, int_of_float, int_of_non_finite, plain_number, py_str, PyInt, Raise,
};

pub const WHO: &str = "OSC Module Setup";
pub const REPLY: &str = "reply";
pub const NOT_SAVED: &str = "Not written. The OSC file could not be saved.";
pub const VARIABLE_NOTE: &str = "Create the custom variable in Companion first.";
pub const KEY_NOTE: &str = "Turn on Companion's OSC Listener (Settings \u{203a} OSC) first.";
const COLOR_OFF: &str = "#333333";
const COLOR_ON: &str = "#2a7a46";
const FLAGS: [&str; 5] = [
    "feedback_enabled",
    "resend_run",
    "resend_mode",
    "resend_profile",
    "sync_enabled",
];
const SOURCE_KINDS: [&str; 7] = [
    "mode",
    "vjoy_button",
    "vjoy_axis",
    "logical",
    "osc_input",
    "action_state",
    "paused",
];
const VALUE_TYPES: [&str; 5] = ["auto", "int", "float", "bool", "text"];
const TEMPLATES: [&str; 3] = ["companion_variable", "companion_text", "companion_color"];

/// `KIND_LABELS`.
pub const KIND_LABELS: [(&str, &str); 7] = [
    ("mode", "Current mode"),
    ("vjoy_button", "vJoy button"),
    ("vjoy_axis", "vJoy axis"),
    ("logical", "Logical Device control"),
    ("osc_input", "OSC input"),
    ("action_state", "Action state"),
    ("paused", "Running / Paused"),
];

/// `TYPE_LABELS`.
pub const TYPE_LABELS: [(&str, &str); 5] = [
    ("auto", "Auto"),
    ("int", "Int"),
    ("float", "Float"),
    ("bool", "Bool"),
    ("text", "Text"),
];

pub const REPLY_LABEL: &str = "Reply to sender";

/// One thing the page must be told, in the order it happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Changed,
    Message,
    /// Not a signal: the model's own handler for this notice comes next, so the models made
    /// before it hear the notice first (Python ran every model's handler in the order they
    /// were made, the writer's nested among them).
    NoticeStart,
    /// Not a signal: the model's own handler for this notice is done, so the models made
    /// after it hear the notice.
    NoticeDone,
}

/// `osc_device_file.SERVER_DEFAULTS` of the keys this page reads.
fn server_default(key: &str) -> Value {
    match key {
        "feedback_enabled" | "resend_run" | "resend_mode" | "resend_profile" | "sync_enabled" => {
            json!(true)
        }
        "sync_address" => json!("/gremlin/sync"),
        "feedback_rate" => json!(50),
        _ => Value::Null,
    }
}

/// Python `float(text)` for a string (surrounding white space, one sign, underscores between
/// digits, `inf`, `nan`); `None` when Python raises `ValueError`.
pub fn py_float(text: &str) -> Option<f64> {
    // Digits of any script read as their value.
    let ascii: String = strip(text)
        .chars()
        .map(|c| gremlin_core::pytext::decimal_digit(c).map_or(c, |d| char::from(b'0' + d as u8)))
        .collect();
    let s = ascii.as_str();
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    if body.is_empty() || body.starts_with('_') || body.ends_with('_') || body.contains("__") {
        return None;
    }
    // An underscore must sit between two digits.
    let chars: Vec<char> = body.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '_' && !(chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit()) {
            return None;
        }
    }
    let cleaned: String = s.chars().filter(|c| *c != '_').collect();
    let lower = cleaned.to_ascii_lowercase();
    let word = lower.trim_start_matches(['+', '-']);
    if matches!(word, "inf" | "infinity" | "nan")
        || word
            .bytes()
            .all(|b| b.is_ascii_digit() || b".eE+-".contains(&b))
    {
        cleaned.parse::<f64>().ok().filter(|_| !word.is_empty())
    } else {
        None
    }
}

/// `_number(text)`: `float(str(text).replace(",", "").strip())`.
pub fn number(text: &str) -> Option<f64> {
    py_float(&text.replace(',', ""))
}

/// `_whole(text)`: a whole number of any size; `None` when it isn't one. Python raises when the
/// text is `inf` or `nan` (`int()` of an infinity or a `nan`): that is the `Err`.
pub fn whole(text: &str) -> Result<Option<PyInt>, Raise> {
    let Some(n) = number(text) else {
        return Ok(None);
    };
    if !n.is_finite() {
        return Err(int_of_non_finite(n));
    }
    if n != n.trunc() {
        return Ok(None);
    }
    Ok(Some(int_of_float(n)))
}

/// `_show(number)`.
pub fn show(n: f64) -> String {
    if n.is_finite() && n == n.trunc() {
        // `str(int(n))`: no sign on a negative zero.
        if n == 0.0 {
            "0".to_owned()
        } else {
            format!("{n:.0}")
        }
    } else {
        float_repr(n)
    }
}

/// A number as JSON the way Python writes `int(n) if n.is_integer() else n`.
fn int_or_float(n: f64) -> Value {
    if n.is_finite() && n == n.trunc() {
        int_of_float(n).value()
    } else {
        float_value(n)
    }
}

fn show_off_on(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        // A held wide int or non-finite float: `_show(float(value))`.
        Some(Value::String(t)) if t.starts_with('\u{0}') => {
            show(plain_number(&Value::String(t.clone())).unwrap_or(0.0))
        }
        Some(Value::Number(n)) => show(n.as_f64().unwrap_or(0.0)),
        Some(Value::String(t)) => t.clone(),
        Some(other) => other.to_string(),
    }
}

/// `_off_on(value)`: what an Off/On box holds; blank is not set.
pub fn off_on(text: &str) -> Option<Value> {
    let text = strip(text);
    if text.is_empty() {
        return None;
    }
    match number(text) {
        Some(n) if !text.starts_with('#') => Some(int_or_float(n)),
        _ => Some(json!(text)),
    }
}

/// Python `==` of two JSON values (`1 == 1.0`, `True == 1`).
pub fn py_eq(a: &Value, b: &Value) -> bool {
    fn num(v: &Value) -> Option<f64> {
        match v {
            Value::Number(n) => n.as_f64(),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| py_eq(v, w)))
        }
        _ => match (num(a), num(b)) {
            (Some(p), Some(q)) => p == q,
            _ => a == b,
        },
    }
}

/// `_entry(row)`: a row flattened for QML.
pub fn entry(row: &Map<String, Value>) -> Value {
    let source = row
        .get("source")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let text = |m: &Map<String, Value>, k: &str| -> Value {
        match m.get(k) {
            None | Some(Value::Null) => json!(""),
            Some(v) => v.clone(),
        }
    };
    let falsy = |v: Option<&Value>| match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(Value::Bool(b)) => !b,
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        _ => false,
    };
    let or_empty = |m: &Map<String, Value>, k: &str| -> Value {
        if falsy(m.get(k)) {
            json!("")
        } else {
            m[k].clone()
        }
    };
    json!({
        "id": row.get("id").cloned().unwrap_or(Value::Null),
        "enabled": row.get("enabled").cloned().unwrap_or(Value::Null),
        "kind": source.get("kind").cloned().unwrap_or(Value::Null),
        "device": text(&source, "device"),
        "input": text(&source, "input"),
        "action": or_empty(&source, "action"),
        "target": row.get("target").cloned().unwrap_or(Value::Null),
        "address": row.get("address").cloned().unwrap_or(Value::Null),
        "min": show(row.get("min").and_then(float_of).unwrap_or(0.0)),
        "max": show(row.get("max").and_then(float_of).unwrap_or(0.0)),
        "type": row.get("type").cloned().unwrap_or(Value::Null),
        "offValue": show_off_on(row.get("off_value")),
        "onValue": show_off_on(row.get("on_value")),
        "template": or_empty(row, "template"),
        "showUnder": or_empty(row, "input"),
    })
}

/// A notice Python's signals sent while a call into Python was running (its nested handlers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// `oscFeedbackChanged` / `oscServerSettingsChanged` / `oscDeviceReloaded`: read OSC's
    /// file again.
    Reload,
}

/// What the page needs from OSC's file and Python's other owners.
pub trait FeedbackBackend: Send + Sync {
    /// The notices that came in during the last call (Python ran its handlers inside the
    /// call; the model runs them right after it, before anything else).
    fn take_notices(&self) -> Vec<Notice> {
        Vec::new()
    }
    fn read_server(&self) -> Map<String, Value>;
    fn read_feedback(&self) -> Vec<Map<String, Value>>;
    fn read_targets(&self) -> Vec<Map<String, Value>>;
    /// `write_server(settings, WHO)`; a failed write is logged and traced by the owner and
    /// reads false.
    fn write_server(&self, settings: &Map<String, Value>) -> bool;
    /// `write_feedback(rows, WHO)`; the same.
    fn write_feedback(&self, rows: &[Map<String, Value>]) -> bool;
    /// `new_row()`: a cleaned new row (current mode name, reply to sender).
    fn new_row(&self) -> Map<String, Value>;
    /// `osc_pattern.check(address, allow_pattern=False)`: why not ("" when it can).
    fn check_pattern(&self, address: &str) -> String;
    /// `_vjoy_ids()`: never empty.
    fn vjoy_ids(&self) -> Vec<i64>;
    /// The Companion target's id, added when missing; `None` when the file can't be written
    /// (logged and traced by the owner).
    fn companion_target(&self, targets: &[Map<String, Value>]) -> Option<String>;
    /// `logical_choices()`.
    fn logical_choices(&self) -> Vec<Value>;
    /// `osc_device_file.read_inputs()` as choices.
    fn osc_choices(&self) -> Vec<Value>;
    /// The current profile's Smart Toggles and Tempos as choices.
    fn action_choices(&self) -> Vec<Value>;
}

static BACKEND: Mutex<Option<Arc<dyn FeedbackBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn FeedbackBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn FeedbackBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `check_address`: why text can't be an outgoing OSC address ("" when it can).
pub fn check_address(be: &dyn FeedbackBackend, text: &str) -> String {
    let address = strip(text);
    if !address.starts_with('/') || address.contains(' ') {
        return "An OSC address starts with / and has no spaces, e.g. /fire.".to_owned();
    }
    be.check_pattern(address)
}

/// Why a template row or an edit stops: a text for the page, or what Python raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    Why(String),
    Raise(Raise),
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Why(s)
    }
}

impl From<&str> for Fail {
    fn from(s: &str) -> Fail {
        Fail::Why(s.to_owned())
    }
}

impl From<Raise> for Fail {
    fn from(r: Raise) -> Fail {
        Fail::Raise(r)
    }
}

/// The row a Companion template builds, or why it can't (text).
pub fn template_row(
    be: &dyn FeedbackBackend,
    kind: &str,
    params: &Map<String, Value>,
    target_id: &str,
) -> Result<Map<String, Value>, Fail> {
    let mut row = be.new_row();
    row.insert("target".into(), json!(target_id));
    row.insert("template".into(), json!(kind));
    let param_text = |k: &str, default: Option<&str>| -> String {
        match params.get(k) {
            Some(Value::String(s)) => s.clone(),
            None => default.unwrap_or("").to_owned(),
            Some(other) => py_str(other),
        }
    };
    // `str(params.get(key) or default)`: a falsy value is the default.
    let truthy_text = |k: &str, default: &str| -> String {
        match params.get(k) {
            None | Some(Value::Null) => default.to_owned(),
            Some(Value::String(s)) if s.is_empty() => default.to_owned(),
            Some(Value::Bool(false)) => default.to_owned(),
            Some(Value::Number(n)) if n.as_f64() == Some(0.0) => default.to_owned(),
            Some(other) => py_str(other),
        }
    };
    if kind == "companion_variable" {
        let name = strip(&truthy_text("name", "")).to_owned();
        if name.is_empty() || name.chars().any(|c| " /$():".contains(c)) {
            return Err("A variable name has no spaces, e.g. gremlin_mode.".into());
        }
        row.insert(
            "address".into(),
            json!(format!("/custom-variable/{name}/value")),
        );
        row.insert("type".into(), json!("text"));
        return Ok(row);
    }
    let page = whole(&param_text("page", Some("1")))?;
    let key_row = whole(&param_text("row", Some("0")))?;
    let column = whole(&param_text("column", Some("0")))?;
    let Some(page) = page.filter(|p| p.at_least(1)) else {
        return Err("Page is a whole number, 1 or more.".into());
    };
    let (Some(key_row), Some(column)) = (
        key_row.filter(|r| r.at_least(0)),
        column.filter(|c| c.at_least(0)),
    ) else {
        return Err("Row and column are whole numbers, 0 or more.".into());
    };
    let where_ = format!("/location/{page}/{key_row}/{column}/style");
    match kind {
        "companion_text" => {
            row.insert("address".into(), json!(format!("{where_}/text")));
            row.insert("type".into(), json!("text"));
            Ok(row)
        }
        "companion_color" => {
            let mut colors = Vec::new();
            for (key, default) in [("off", COLOR_OFF), ("on", COLOR_ON)] {
                let mut text = strip(&truthy_text(key, default)).to_owned();
                if !text.starts_with('#') {
                    text.insert(0, '#');
                }
                let digits = &text[1..];
                if digits.chars().count() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err("A color is #rrggbb, e.g. #2a7a46.".into());
                }
                colors.push(text.to_ascii_lowercase());
            }
            row.insert("address".into(), json!(format!("{where_}/bgcolor")));
            row.insert("type".into(), json!("auto"));
            row.insert(
                "source".into(),
                json!({"kind": "vjoy_button", "device": be.vjoy_ids()[0], "input": 1}),
            );
            row.insert("off_value".into(), json!(colors[0]));
            row.insert("on_value".into(), json!(colors[1]));
            Ok(row)
        }
        _ => Err("Unknown template.".into()),
    }
}

/// A value from QML as the rules read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    /// Python's `str(value)`.
    pub text: String,
    /// Python's `bool(value)`.
    pub truthy: bool,
}

impl Arg {
    pub fn text(text: &str) -> Arg {
        Arg {
            text: text.to_owned(),
            truthy: !text.is_empty(),
        }
    }
    pub fn flag(on: bool) -> Arg {
        Arg {
            text: if on { "True" } else { "False" }.to_owned(),
            truthy: on,
        }
    }
}

/// `OscFeedbackModel`'s state.
#[derive(Debug, Clone, Default)]
pub struct Feedback {
    server: Map<String, Value>,
    rows: Vec<Map<String, Value>>,
    targets: Vec<Map<String, Value>>,
    message: String,
}

impl Feedback {
    pub fn new(be: &dyn FeedbackBackend) -> Feedback {
        let mut f = Feedback::default();
        f.reload(be);
        f
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn get(&self, key: &str) -> Value {
        self.server
            .get(key)
            .cloned()
            .unwrap_or_else(|| server_default(key))
    }

    pub fn flag(&self, key: &str) -> bool {
        match self.get(key) {
            Value::Bool(b) => b,
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::String(s) => !s.is_empty(),
            Value::Null => false,
            _ => true,
        }
    }

    /// `str(self._get(key))`.
    pub fn text(&self, key: &str) -> String {
        py_str(&self.get(key))
    }

    /// `rows`: each row flattened for QML.
    pub fn rows(&self) -> Vec<Value> {
        self.rows.iter().map(entry).collect()
    }

    /// `targetChoices`.
    pub fn target_choices(&self) -> Vec<Value> {
        let mut out: Vec<Value> = self
            .targets
            .iter()
            .map(|t| {
                let name = t.get("name").and_then(Value::as_str).unwrap_or("");
                let text = if name.is_empty() {
                    let host = t.get("host").and_then(Value::as_str).unwrap_or("");
                    let port = t
                        .get("port")
                        .map_or_else(String::new, |p| match p.as_i64() {
                            Some(i) => i.to_string(),
                            None => p.to_string(),
                        });
                    format!("{host}:{port}")
                } else {
                    name.to_owned()
                };
                json!({"value": t.get("id").cloned().unwrap_or(Value::Null), "text": text})
            })
            .collect();
        out.push(json!({"value": REPLY, "text": REPLY_LABEL}));
        out
    }

    pub fn reload(&mut self, be: &dyn FeedbackBackend) -> Vec<Event> {
        self.server = be.read_server();
        self.rows = be.read_feedback();
        self.targets = be.read_targets();
        vec![Event::Changed]
    }

    /// The handlers Python ran inside the call that just ended, in their order.
    pub fn drain(&mut self, be: &dyn FeedbackBackend, out: &mut Vec<Event>) {
        for notice in be.take_notices() {
            let Notice::Reload = notice;
            out.push(Event::NoticeStart);
            out.extend(self.reload(be));
            out.push(Event::NoticeDone);
        }
    }

    fn say(&mut self, text: &str, out: &mut Vec<Event>) {
        if text != self.message {
            self.message = text.to_owned();
            out.push(Event::Message);
        }
    }

    /// `setSetting(key, value)`.
    pub fn set_setting(
        &mut self,
        be: &dyn FeedbackBackend,
        key: &str,
        value: &Arg,
    ) -> Result<(bool, Vec<Event>), Raise> {
        let mut out = Vec::new();
        let new = if FLAGS.contains(&key) {
            json!(value.truthy)
        } else if key == "sync_address" {
            let why = check_address(be, &value.text);
            if !why.is_empty() {
                self.say(&why, &mut out);
                return Ok((false, out));
            }
            json!(strip(&value.text))
        } else if key == "feedback_rate" {
            match whole(&value.text)?.filter(|n| n.at_least(1)) {
                Some(n) => n.value(),
                None => {
                    self.say(
                        "Messages per second is a whole number, 1 or more.",
                        &mut out,
                    );
                    return Ok((false, out));
                }
            }
        } else {
            return Ok((false, out));
        };
        self.say("", &mut out);
        if self.server.get(key).is_some_and(|v| py_eq(v, &new)) {
            return Ok((true, out));
        }
        let mut settings = self.server.clone();
        settings.insert(key.to_owned(), new.clone());
        let written = be.write_server(&settings);
        self.drain(be, &mut out);
        if !written {
            self.say(NOT_SAVED, &mut out);
            return Ok((false, out));
        }
        out.extend(self.reload(be));
        Ok((self.server.get(key).is_some_and(|v| py_eq(v, &new)), out))
    }

    /// `_write(rows)`.
    fn write(
        &mut self,
        be: &dyn FeedbackBackend,
        rows: &[Map<String, Value>],
        out: &mut Vec<Event>,
    ) -> bool {
        let written = be.write_feedback(rows);
        self.drain(be, out);
        if !written {
            self.say(NOT_SAVED, out);
            return false;
        }
        self.say("", out);
        out.extend(self.reload(be));
        true
    }

    /// `addRow`.
    pub fn add_row(&mut self, be: &dyn FeedbackBackend) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        let mut rows = self.rows.clone();
        rows.push(be.new_row());
        let ok = self.write(be, &rows, &mut out);
        (ok, out)
    }

    /// `addTemplateRow(kind, params)`: the text to show.
    pub fn add_template_row(
        &mut self,
        be: &dyn FeedbackBackend,
        kind: &str,
        params: &Map<String, Value>,
    ) -> Result<(String, Vec<Event>), Raise> {
        if kind == "blank" {
            let (ok, out) = self.add_row(be);
            return Ok((
                if ok {
                    String::new()
                } else {
                    self.message.clone()
                },
                out,
            ));
        }
        let mut out = Vec::new();
        if !TEMPLATES.contains(&kind) {
            return Ok(("Unknown template.".into(), out));
        }
        match template_row(be, kind, params, REPLY) {
            Err(Fail::Why(why)) => {
                self.say(&why, &mut out);
                return Ok((why, out));
            }
            Err(Fail::Raise(raise)) => return Err(raise),
            Ok(_) => {}
        }
        let target = be.companion_target(&self.targets);
        self.drain(be, &mut out);
        let Some(target) = target else {
            self.say(NOT_SAVED, &mut out);
            return Ok((self.message.clone(), out));
        };
        let Ok(row) = template_row(be, kind, params, &target) else {
            return Ok((String::new(), out));
        };
        let mut rows = self.rows.clone();
        rows.push(row);
        if !self.write(be, &rows, &mut out) {
            return Ok((self.message.clone(), out));
        }
        let note = if kind == "companion_variable" {
            VARIABLE_NOTE
        } else {
            KEY_NOTE
        };
        Ok((note.to_owned(), out))
    }

    /// `removeRow(index)`.
    pub fn remove_row(&mut self, be: &dyn FeedbackBackend, index: i64) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        let Ok(i) = usize::try_from(index) else {
            return (false, out);
        };
        if i >= self.rows.len() {
            return (false, out);
        }
        let rows: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != i)
            .map(|(_, r)| r.clone())
            .collect();
        let ok = self.write(be, &rows, &mut out);
        (ok, out)
    }

    /// `setRowValue(index, key, value)`.
    pub fn set_row_value(
        &mut self,
        be: &dyn FeedbackBackend,
        index: i64,
        key: &str,
        value: &Arg,
    ) -> Result<(bool, Vec<Event>), Raise> {
        let mut out = Vec::new();
        let Some(i) = usize::try_from(index).ok().filter(|i| *i < self.rows.len()) else {
            return Ok((false, out));
        };
        let mut row = self.rows[i].clone();
        let mut source = row
            .get("source")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let source_kind = source
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        match key {
            "enabled" => {
                row.insert("enabled".into(), json!(value.truthy));
            }
            "kind" => {
                if !SOURCE_KINDS.contains(&value.text.as_str()) {
                    return Ok((false, out));
                }
                if value.text != source_kind {
                    source = Map::new();
                    source.insert("kind".into(), json!(value.text));
                    source.insert("device".into(), Value::Null);
                    source.insert("input".into(), Value::Null);
                    if value.text == "vjoy_button" || value.text == "vjoy_axis" {
                        source.insert("device".into(), json!(be.vjoy_ids()[0]));
                        source.insert("input".into(), json!(1));
                    }
                }
            }
            "device" => match whole(&value.text)?
                .and_then(|n| n.small())
                .filter(|n| (1..=16).contains(n))
            {
                Some(n) => {
                    source.insert("device".into(), json!(n));
                }
                None => {
                    self.say("Pick a vJoy device.", &mut out);
                    return Ok((false, out));
                }
            },
            "input" => {
                if source_kind == "vjoy_button" || source_kind == "vjoy_axis" {
                    match whole(&value.text)?.filter(|n| n.at_least(1)) {
                        Some(n) => {
                            source.insert("input".into(), n.value());
                        }
                        None => {
                            self.say("The number is a whole number, 1 or more.", &mut out);
                            return Ok((false, out));
                        }
                    }
                } else if value.truthy && !value.text.is_empty() {
                    source.insert("input".into(), json!(value.text));
                } else {
                    source.insert("input".into(), Value::Null);
                }
            }
            "action" => {
                let text = strip(if value.truthy { &value.text } else { "" });
                if text.is_empty() {
                    source.remove("action");
                } else {
                    source.insert("action".into(), json!(text));
                }
            }
            "showUnder" | "show_under" => {
                let text = strip(if value.truthy { &value.text } else { "" });
                if text.is_empty() {
                    row.remove("input");
                } else {
                    row.insert("input".into(), json!(text));
                }
            }
            "target" => {
                let text = if value.truthy {
                    value.text.as_str()
                } else {
                    ""
                };
                row.insert(
                    "target".into(),
                    json!(if text.is_empty() { REPLY } else { text }),
                );
            }
            "address" => {
                let why = check_address(be, &value.text);
                if !why.is_empty() {
                    self.say(&why, &mut out);
                    return Ok((false, out));
                }
                row.insert("address".into(), json!(strip(&value.text)));
            }
            "min" | "max" => match number(&value.text) {
                Some(n) => {
                    row.insert(key.to_owned(), float_value(n));
                }
                None => {
                    self.say("Min and Max are numbers, e.g. 0 or 1.5.", &mut out);
                    return Ok((false, out));
                }
            },
            "off_value" | "on_value" => {
                row.insert(key.to_owned(), off_on(&value.text).unwrap_or(Value::Null));
            }
            "type" => {
                if !VALUE_TYPES.contains(&value.text.as_str()) {
                    return Ok((false, out));
                }
                row.insert("type".into(), json!(value.text));
            }
            _ => return Ok((false, out)),
        }
        row.insert("source".into(), Value::Object(source));
        if py_eq(
            &Value::Object(row.clone()),
            &Value::Object(self.rows[i].clone()),
        ) {
            self.say("", &mut out);
            return Ok((true, out));
        }
        let mut rows = self.rows.clone();
        rows[i] = row;
        let ok = self.write(be, &rows, &mut out);
        Ok((ok, out))
    }
}

#[cfg(test)]
mod tests;
