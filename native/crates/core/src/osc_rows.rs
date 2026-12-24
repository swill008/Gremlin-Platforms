// SPDX-License-Identifier: GPL-3.0-only

//! OSC's input rows, the one owner of the data (`OscRows` and `OscRow`
//! with `create`, `delete`, `set_label`, `update`, `to_dict`, `load_dict`, `set_layout`,
//! `mark_dirty`, the uid and number rules, `check_settings` and `check_address`). The rows
//! are pure data: no file, no notices; [`crate::osc_device::OscDevice`] holds them and says
//! what changed. An entry the file's `"inputs"` list holds that can't be read is skipped,
//! named in `load_warnings` and kept in `unreadable` with its place, for Save to write back.
//! Addresses fold with `core::pytext::casefold`, as the old program's `casefold`.
//!
//! A `GremlinError` the old program makes is a [`RowError`]: its text is made by
//! `ErrorText::made`, which logs unless the thread is [`Quiet`] (the old `quiet()`), and reads as
//! `repr(value)` as the old program's `str(error)` does. A load that fails for another reason
//! (an entry that isn't an object, an id that isn't a whole number) is a [`Fail::Unreadable`];
//! its text is told to the user in the load warning, in plain words (the note names the input
//! and says why).

use std::sync::Arc;

use serde_json::{Map, Number, Value};

use crate::error::{ErrorText, Quiet};
use crate::event::InputType;
use crate::osc;
use crate::py_repr::str_repr;
use crate::pyfloat;
use crate::pyjson;
use crate::pytext;

pub use crate::json_value::py_eq;
pub use crate::json_value::truthy;

pub const MODES: [&str; 4] = ["button", "axis", "change", "encoder"];
pub const ENC_FORMATS: [&str; 3] = ["auto", "direction", "signed"];
pub const ENC_OUTPUTS: [&str; 3] = ["axis", "pulse_cw", "pulse_ccw"];
pub const ENC_ACCELS: [&str; 4] = ["off", "low", "medium", "high"];
pub const CMD_MODES: [&str; 2] = ["message", "data"];
pub const MAX_DELAY_MS: i64 = 10_000;
pub const MAX_ENC_STEP: f64 = 2.0;
/// `SETTING_KEYS`: the per-input settings, in `_DEFAULTS` order.
pub const SETTING_KEYS: [&str; 14] = [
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
    "invert",
    "deadzone",
    "enc_accel",
];

/// `_reindex`'s answer: the exact rows by casefolded address, the pattern rows compiled.
type RowIndex<'a> = (
    Vec<(String, Vec<&'a OscRow>)>,
    Vec<(osc::Pattern, &'a OscRow)>,
);

/// A `GremlinError`: its `value` is the text it was made with; made, it logs (unless quiet).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowError {
    pub value: String,
}

impl RowError {
    pub fn new(value: String) -> Self {
        // The made `ErrorText` writes the line (unless quiet): `crate::error` owns it.
        Self {
            value: ErrorText::made(value).into_string(),
        }
    }
}

impl std::fmt::Display for RowError {
    /// `GremlinError.__str__`: the `repr` of its value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&str_repr(&self.value))
    }
}

impl std::error::Error for RowError {}

fn err<T>(text: String) -> Result<T, RowError> {
    Err(RowError::new(text))
}

/// Why one entry could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    Gremlin(RowError),
    /// An entry the load can't read for another reason: the text the load warning says.
    Unreadable(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // The note says the reason in plain words, not as the `repr` the old program's error
            // gives.
            Fail::Gremlin(e) => f.write_str(&e.value),
            Fail::Unreadable(text) => f.write_str(text),
        }
    }
}

impl From<RowError> for Fail {
    fn from(e: RowError) -> Self {
        Fail::Gremlin(e)
    }
}

/// The type of a kind as `str(InputType.X)` writes it.
pub fn py_type_name(kind: InputType) -> &'static str {
    match kind {
        InputType::Keyboard => "InputType.Keyboard",
        InputType::JoystickAxis => "InputType.JoystickAxis",
        InputType::JoystickButton => "InputType.JoystickButton",
        InputType::JoystickHat => "InputType.JoystickHat",
        InputType::Mouse => "InputType.Mouse",
        InputType::VirtualButton => "InputType.VirtualButton",
        InputType::Invalid => "InputType.Invalid",
    }
}

/// `InputType.to_enum(text)`: case-insensitive, the text exactly as it is (not trimmed).
pub fn to_enum(text: &str) -> Option<InputType> {
    let lower = pytext::lower(text);
    [
        InputType::JoystickAxis,
        InputType::JoystickButton,
        InputType::JoystickHat,
        InputType::Keyboard,
        InputType::Mouse,
        InputType::VirtualButton,
        InputType::Invalid,
    ]
    .into_iter()
    .find(|t| t.name() == lower)
}

/// The kind an entry asks for: a real type, or something else a file held in "type" (named
/// as the old program's f-string writes it).
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Type(InputType),
    Other(Value),
}

impl Kind {
    /// What the kind is, in the words of the "it should be an axis or a button" note.
    fn described(&self) -> &'static str {
        match self {
            Kind::Type(t) => match t {
                InputType::Keyboard => "a keyboard key",
                InputType::JoystickAxis => "an axis",
                InputType::JoystickButton => "a button",
                InputType::JoystickHat => "a hat",
                InputType::Mouse => "a mouse button",
                InputType::VirtualButton => "a virtual button",
                InputType::Invalid => "an unknown type",
            },
            Kind::Other(v) => match v {
                Value::Null => "nothing",
                Value::Bool(_) => "a Yes or No value",
                Value::Number(_) => "a number",
                Value::String(_) => "text",
                Value::Array(_) => "a list",
                Value::Object(_) => "a set of settings",
            },
        }
    }
}

/// One OSC input: its address, kind, number, label and permanent id.
#[derive(Clone, Debug, PartialEq)]
pub struct OscRow {
    /// The permanent id: text when made here; a file's `uid` is kept as it is, any truthy
    /// value.
    pub uid: Value,
    /// The id was made here (the file gave none or a falsy one).
    pub generated: bool,
    pub input_type: InputType,
    pub input_id: i64,
    pub label: String,
    pub mode: String,
    pub cmd_mode: String,
    pub data: Vec<String>,
    pub source: i64,
    pub range_min: f64,
    pub range_max: f64,
    pub trigger: Option<bool>,
    pub delay_ms: Option<i64>,
    pub enc_format: String,
    pub enc_step: f64,
    pub enc_output: String,
    pub invert: bool,
    pub deadzone: (f64, f64),
    pub enc_accel: String,
}

impl OscRow {
    /// The uid when it is text (what a lookup by a saved reference's uid compares).
    pub fn uid_text(&self) -> Option<&str> {
        self.uid.as_str()
    }

    /// `is_pattern`.
    pub fn is_pattern(&self) -> bool {
        osc::is_pattern(&self.label)
    }

    /// `match_key()`: two rows with the same key would answer the same messages.
    pub fn match_key(&self) -> MatchKey {
        match_key_of(&self.label, &self.cmd_mode, &self.data, self.source)
    }

    /// The settings as JSON, `to_dict`'s keys.
    fn settings_json(&self) -> Map<String, Value> {
        let float = |f: f64| Number::from_f64(f).map_or(Value::Null, Value::Number);
        let mut m = Map::new();
        m.insert("mode".into(), self.mode.clone().into());
        m.insert("cmd_mode".into(), self.cmd_mode.clone().into());
        m.insert(
            "data".into(),
            Value::Array(self.data.iter().cloned().map(Value::from).collect()),
        );
        m.insert("source".into(), self.source.into());
        m.insert("range_min".into(), float(self.range_min));
        m.insert("range_max".into(), float(self.range_max));
        m.insert(
            "trigger".into(),
            self.trigger.map_or(Value::Null, Value::Bool),
        );
        m.insert(
            "delay_ms".into(),
            self.delay_ms.map_or(Value::Null, Value::from),
        );
        m.insert("enc_format".into(), self.enc_format.clone().into());
        m.insert("enc_step".into(), float(self.enc_step));
        m.insert("enc_output".into(), self.enc_output.clone().into());
        m.insert("invert".into(), self.invert.into());
        m.insert(
            "deadzone".into(),
            Value::Array(vec![float(self.deadzone.0), float(self.deadzone.1)]),
        );
        m.insert("enc_accel".into(), self.enc_accel.clone().into());
        m
    }

    /// One row as the module file stores it.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("uid".into(), self.uid.clone());
        m.insert("type".into(), self.input_type.name().into());
        m.insert("id".into(), self.input_id.into());
        m.insert("label".into(), self.label.clone().into());
        m.extend(self.settings_json());
        Value::Object(m)
    }

    /// Sets a checked setting (the value `check_settings` gave).
    fn apply(&mut self, key: &str, v: &Value) {
        let text = || v.as_str().unwrap_or_default().to_owned();
        let num = || v.as_f64().unwrap_or_default();
        match key {
            "mode" => self.mode = text(),
            "cmd_mode" => self.cmd_mode = text(),
            "data" => {
                self.data = v
                    .as_array()
                    .map(|a| a.iter().map(value_str).collect())
                    .unwrap_or_default();
            }
            "source" => self.source = v.as_i64().unwrap_or_default(),
            "range_min" => self.range_min = num(),
            "range_max" => self.range_max = num(),
            "trigger" => self.trigger = v.as_bool(),
            "delay_ms" => self.delay_ms = v.as_i64(),
            "enc_format" => self.enc_format = text(),
            "enc_step" => self.enc_step = num(),
            "enc_output" => self.enc_output = text(),
            "invert" => self.invert = v.as_bool().unwrap_or_default(),
            "deadzone" => {
                if let Some([low, high]) = v.as_array().map(Vec::as_slice) {
                    self.deadzone = (
                        low.as_f64().unwrap_or_default(),
                        high.as_f64().unwrap_or_default(),
                    );
                }
            }
            "enc_accel" => self.enc_accel = text(),
            _ => {}
        }
    }

    fn new(
        uid: Value,
        generated: bool,
        input_type: InputType,
        input_id: i64,
        label: String,
    ) -> Self {
        Self {
            uid,
            generated,
            input_type,
            input_id,
            label,
            mode: "button".into(),
            cmd_mode: "message".into(),
            data: Vec::new(),
            source: 0,
            range_min: 0.0,
            range_max: 1.0,
            trigger: None,
            delay_ms: None,
            enc_format: "auto".into(),
            enc_step: 0.05,
            enc_output: "axis".into(),
            invert: false,
            deadzone: (0.0, 0.0),
            enc_accel: "off".into(),
        }
    }
}

/// `_norm_value`: numbers compare as numbers, everything else as text.
#[derive(Clone, Debug, PartialEq)]
pub enum Norm {
    Num(f64),
    Text(String),
}

/// `OscRow.match_key`.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchKey {
    address: String,
    cmd_mode: String,
    data: Vec<Norm>,
    source: i64,
}

/// The match key of an address with these settings (what a row with them would have).
pub fn match_key_of(label: &str, cmd_mode: &str, data: &[String], source: i64) -> MatchKey {
    MatchKey {
        address: pytext::casefold(label),
        cmd_mode: cmd_mode.to_owned(),
        data: if cmd_mode == "data" {
            data.iter().map(|t| norm(t)).collect()
        } else {
            Vec::new()
        },
        source,
    }
}

fn norm(text: &str) -> Norm {
    match pyfloat::python_float(text) {
        Some(n) if n.is_finite() => Norm::Num(n),
        _ => Norm::Text(text.to_owned()),
    }
}

/// `repr(value)` of a parsed JSON value, a held NaN, infinity or big integer as the number
/// the old program made of it.
pub fn value_repr(value: &Value) -> String {
    match value {
        Value::String(s) => match pyjson::held_literal(s) {
            Some("NaN") => "nan".to_owned(),
            Some("Infinity") => "inf".to_owned(),
            Some("-Infinity") => "-inf".to_owned(),
            Some(digits) => digits.to_owned(),
            None => str_repr(s),
        },
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(value_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", str_repr(k), value_repr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        other => crate::py_repr::value_repr(other),
    }
}

/// `str(value)`: text as itself (a held number as its digits), the rest as `repr`.
pub fn value_str(value: &Value) -> String {
    match value {
        Value::String(s) if pyjson::held_literal(s).is_none() => s.clone(),
        other => value_repr(other),
    }
}

/// `type(value).__name__` of a parsed JSON value.
fn py_type_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(s) if pyjson::non_finite_of(s).is_some() => "float",
        Value::String(s) if pyjson::held_literal(s).is_some() => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// A float of a JSON value (not a bool): numbers, numeric text, held values.
pub fn float_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            if let Some(f) = pyjson::json_float(value) {
                return Some(f);
            }
            if let Some(digits) = pyjson::held_literal(s) {
                return digits.parse().ok();
            }
            pyfloat::python_float(s)
        }
        _ => None,
    }
}

/// An `int` (not a bool) a JSON value holds, as `isinstance(value, int)` sees it.
fn int_value(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) if !n.is_f64() => n.as_i64(),
        _ => None,
    }
}

/// The id as a whole number, as the file gives it. Err: the plain reason the note names
/// (`the id 'x1' isn't a whole number`).
pub fn py_int(value: &Value) -> Result<i64, String> {
    const TOO_BIG: &str = "OSC id too large for this program";
    let not_whole = || format!("the id {} isn't a whole number", value_repr(value));
    match value {
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Number(n) if !n.is_f64() => n.as_i64().ok_or_else(|| TOO_BIG.to_owned()),
        Value::Number(n) => float_to_int(n.as_f64().unwrap_or_default()).map_err(|big| {
            if big {
                TOO_BIG.to_owned()
            } else {
                not_whole()
            }
        }),
        Value::String(_) if pyjson::json_float(value).is_some() => {
            float_to_int(pyjson::json_float(value).unwrap_or_default()).map_err(|big| {
                if big {
                    TOO_BIG.to_owned()
                } else {
                    not_whole()
                }
            })
        }
        Value::String(s) if pyjson::held_literal(s).is_some() => Err(TOO_BIG.to_owned()),
        Value::String(s) => pyfloat::python_int(s).ok_or_else(not_whole),
        _ => Err(not_whole()),
    }
}

/// A float as a whole number. Err(true): too big for this program; Err(false): not a
/// number a whole number can come from (not-a-number, infinity).
fn float_to_int(f: f64) -> Result<i64, bool> {
    if f.is_nan() || f.is_infinite() {
        return Err(false);
    }
    if f.abs() >= 9.0e18 {
        return Err(true);
    }
    Ok(f.trunc() as i64)
}

fn finite_number(f: f64) -> Value {
    Number::from_f64(f).map_or(Value::Null, Value::Number)
}

/// `type_of_mode(mode, enc_output)`: an encoder's type follows its output: axis, or a
/// button for pulses.
pub fn type_of_mode(mode: &str, enc_output: &str) -> InputType {
    if mode == "axis" || (mode == "encoder" && enc_output == "axis") {
        InputType::JoystickAxis
    } else {
        InputType::JoystickButton
    }
}

/// `type_of_mode` over what a file held (any value).
fn type_of_mode_value(mode: &Value, enc_output: &Value) -> InputType {
    let is = |v: &Value, t: &str| v.as_str() == Some(t);
    if is(mode, "axis") || (is(mode, "encoder") && is(enc_output, "axis")) {
        InputType::JoystickAxis
    } else {
        InputType::JoystickButton
    }
}

/// `check_address(label)`: the address, trimmed; refused with the reason `osc_pattern.check`
/// gives (and the text after it when there is one).
pub fn check_address(label: &Value) -> Result<String, RowError> {
    let text = match label {
        Value::Null => String::new(),
        other => value_str(other),
    };
    let text = pytext::strip(&text).to_owned();
    let why = osc::check(&text, true);
    if why.is_empty() {
        return Ok(text);
    }
    if text.is_empty() {
        err(why)
    } else {
        err(format!("{why} ({text})"))
    }
}

/// `check_settings(settings)`: validated copies of the per-input settings given, in the order
/// given; refuses unknown keys.
pub fn check_settings(settings: &Map<String, Value>) -> Result<Map<String, Value>, RowError> {
    if settings.keys().any(|k| !SETTING_KEYS.contains(&k.as_str())) {
        return err("it has settings the program doesn't know".to_owned());
    }
    let mut out = Map::new();
    for (key, raw) in settings {
        let bad = |what: &str| -> Result<Value, RowError> {
            let shown = value_repr(raw);
            err(match what {
                "OSC input mode" => format!("the mode {shown} isn't a known mode"),
                "OSC delay" => format!("the delay {shown} isn't allowed"),
                "OSC value index" => format!("the value number {shown} isn't allowed"),
                "OSC encoder output" => format!("the encoder output {shown} isn't a known output"),
                _ => format!("Invalid {what}: {shown}"),
            })
        };
        let one_of = |allowed: &[&str], what: &str| -> Result<Value, RowError> {
            if raw.as_str().is_some_and(|s| allowed.contains(&s)) {
                Ok(raw.clone())
            } else {
                bad(what)
            }
        };
        let value = match key.as_str() {
            "mode" => one_of(&MODES, "OSC input mode")?,
            "cmd_mode" => one_of(&CMD_MODES, "OSC command mode")?,
            "data" => match raw {
                Value::Null => Value::Array(Vec::new()),
                Value::Array(items) => {
                    Value::Array(items.iter().map(|v| Value::String(value_str(v))).collect())
                }
                _ => return err("OSC data must be a list of values".to_owned()),
            },
            "source" => match int_value(raw) {
                Some(n) if n >= 0 => raw.clone(),
                _ => bad("OSC value index")?,
            },
            "range_min" | "range_max" => {
                let what = format!("OSC {key}");
                if raw.is_boolean() {
                    return err(format!("Invalid {what}: {}", value_repr(raw)));
                }
                match float_of(raw) {
                    None => return err(format!("Invalid {what}: {}", value_repr(raw))),
                    Some(f) if !f.is_finite() => {
                        // The float, not the text it came from.
                        return err(format!("Invalid {what}: {}", crate::py_repr::float_repr(f)));
                    }
                    Some(f) => finite_number(f),
                }
            }
            "trigger" => {
                if raw.is_null() || raw.is_boolean() {
                    raw.clone()
                } else {
                    bad("OSC trigger")?
                }
            }
            "delay_ms" => {
                if raw.is_null() || int_value(raw).is_some_and(|n| (0..=MAX_DELAY_MS).contains(&n))
                {
                    raw.clone()
                } else {
                    bad("OSC delay")?
                }
            }
            "enc_format" => one_of(&ENC_FORMATS, "OSC encoder format")?,
            "enc_output" => one_of(&ENC_OUTPUTS, "OSC encoder output")?,
            "enc_step" => {
                if raw.is_boolean() {
                    return err(format!("Invalid OSC encoder step: {}", value_repr(raw)));
                }
                let Some(f) = float_of(raw) else {
                    return err(format!("Invalid OSC encoder step: {}", value_repr(raw)));
                };
                if !(f.is_finite() && 0.0 < f && f <= MAX_ENC_STEP) {
                    return err(format!(
                        "Invalid OSC encoder step: {}",
                        crate::py_repr::float_repr(f)
                    ));
                }
                finite_number(f)
            }
            "invert" => {
                if raw.is_boolean() {
                    raw.clone()
                } else {
                    bad("OSC invert")?
                }
            }
            "deadzone" => deadzone(raw)?,
            "enc_accel" => one_of(&ENC_ACCELS, "OSC encoder acceleration")?,
            _ => raw.clone(),
        };
        out.insert(key.clone(), value);
    }
    Ok(out)
}

/// `_deadzone`: (low, high) with -1 < low <= 0 <= high < 1.
fn deadzone(value: &Value) -> Result<Value, RowError> {
    let bad = || RowError::new(format!("the dead zone {} isn't allowed", value_repr(value)));
    let Some([low, high]) = value.as_array().map(Vec::as_slice).and_then(|a| match a {
        [x, y] => Some([x, y]),
        _ => None,
    }) else {
        return Err(bad());
    };
    if low.is_boolean() || high.is_boolean() {
        return Err(bad());
    }
    let (Some(l), Some(h)) = (float_of(low), float_of(high)) else {
        return Err(bad());
    };
    if !(l.is_finite() && h.is_finite()) {
        return Err(bad());
    }
    if !(-1.0 < l && l <= 0.0 && (0.0..1.0).contains(&h)) {
        return Err(bad());
    }
    Ok(Value::Array(vec![finite_number(l), finite_number(h)]))
}

/// How a note names a skipped entry after its place: ` (address /x)` when the entry has an
/// address (its `label`), nothing when it has none.
fn address_note(entry: &Value) -> String {
    match entry.get("label") {
        Some(Value::String(text)) if !text.trim().is_empty() => format!(" (address {text})"),
        _ => String::new(),
    }
}

/// What a skipped entry is, in plain words (`it should be a set of settings but it is ...`).
fn what_it_is(entry: &Value) -> &'static str {
    match py_type_of(entry) {
        "int" | "float" => "a number",
        "str" => "text",
        "bool" => "a Yes or No value",
        "NoneType" => "empty",
        _ => "a series of values",
    }
}

/// Where fresh uids come from (`uuid.uuid4().hex`).
pub type IdSource = Arc<dyn Fn() -> String + Send + Sync>;

/// The OSC inputs, in their saved order, with the rules for creating, renaming and loading them.
pub struct OscRows {
    rows: Vec<OscRow>,
    dirty: bool,
    /// Counts the changes: a save that started at one revision cleans the rows only if no
    /// edit came in while the file was written.
    revision: u64,
    ids: IdSource,
    pub load_warnings: Vec<String>,
    /// The file's entries `load_dict` couldn't read, as (place, entry): kept for Save, which
    /// writes them back in their places.
    pub unreadable: Vec<(usize, Value)>,
    /// The OSC page's groups and order (the file's "layout") and your names ("osc:<uid>" ->
    /// name; "" = remove it from the file), kept with the inputs so one Save writes them all.
    pub layout: Map<String, Value>,
    pub names: Map<String, Value>,
    /// The names as OSC's file held them.
    pub names_loaded: Map<String, Value>,
}

impl OscRows {
    pub fn new(ids: IdSource) -> Self {
        Self {
            rows: Vec::new(),
            dirty: false,
            revision: 0,
            ids,
            load_warnings: Vec::new(),
            unreadable: Vec::new(),
            layout: Map::new(),
            names: Map::new(),
            names_loaded: Map::new(),
        }
    }

    // -- state ---------------------------------------------------------------------

    /// True when the rows changed since the last save or load.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    /// The revision (changes so far), to give `mark_saved_at`.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// `mark_saved` for a save that began at `revision`: an edit made since stays to save.
    pub fn mark_saved_at(&mut self, revision: u64) {
        if self.revision == revision {
            self.dirty = false;
        }
    }

    /// `_changed`.
    pub fn changed(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// `mark_dirty`: something Save writes changed outside the rows' own edits.
    pub fn mark_dirty(&mut self) {
        self.changed();
    }

    /// `set_layout`: the page's groups, order and names; a change is an edit to save.
    pub fn set_layout(&mut self, layout: Map<String, Value>, names: Map<String, Value>) {
        if layout == self.layout && names == self.names {
            return;
        }
        self.layout = layout;
        self.names = names;
        self.changed();
    }

    pub fn reset(&mut self) {
        if !self.rows.is_empty() || !self.layout.is_empty() || !self.names.is_empty() {
            self.changed();
        }
        self.rows.clear();
        self.layout = Map::new();
        self.names = Map::new();
        self.names_loaded = Map::new();
    }

    // -- lookups -------------------------------------------------------------------

    pub fn rows(&self) -> Vec<OscRow> {
        self.rows.clone()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn by_uid(&self, uid: &str) -> Option<&OscRow> {
        self.rows.iter().find(|r| r.uid.as_str() == Some(uid))
    }

    fn position(&self, uid: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.uid.as_str() == Some(uid))
    }

    pub fn by_number(&self, input_type: InputType, input_id: i64) -> Option<&OscRow> {
        self.rows
            .iter()
            .find(|r| r.input_type == input_type && r.input_id == input_id)
    }

    /// `_reindex`'s exact side: the rows with a plain address, grouped by its casefold in the
    /// order each address first appears; and the pattern rows with their compiled patterns.
    fn index(&self) -> RowIndex<'_> {
        let mut exact: Vec<(String, Vec<&OscRow>)> = Vec::new();
        let mut patterns = Vec::new();
        for row in &self.rows {
            if row.is_pattern() {
                if let Ok(pattern) = osc::Pattern::compile(&row.label) {
                    patterns.push((pattern, row));
                }
                continue;
            }
            let key = pytext::casefold(&row.label);
            match exact.iter_mut().find(|(k, _)| *k == key) {
                Some((_, group)) => group.push(row),
                None => exact.push((key, vec![row])),
            }
        }
        (exact, patterns)
    }

    /// `OscRows.matches(address, args)` (S147, S148): the rows answering this message. A "data"
    /// row also needs the message's values to equal its data. Exact-address rows win; only
    /// when none answers do pattern rows (all that match) get it. An incoming address that is
    /// itself a pattern reaches exact rows only.
    pub fn matches(&self, address: &str, args: &[osc::Value]) -> Vec<OscRow> {
        let text = pytext::strip(address);
        let values: Vec<osc::Norm> = args.iter().map(osc::norm_value).collect();
        let wanted = |row: &OscRow| {
            row.cmd_mode != "data"
                || row
                    .data
                    .iter()
                    .map(|d| osc::norm_text(d))
                    .collect::<Vec<_>>()
                    == values
        };
        let (exact, patterns) = self.index();
        if osc::is_pattern(text) {
            if !osc::check(text, true).is_empty() {
                return Vec::new();
            }
            let Ok(pattern) = osc::Pattern::compile(text) else {
                return Vec::new();
            };
            return exact
                .iter()
                .filter(|(key, _)| pattern.matches(&pytext::lower(key)))
                .flat_map(|(_, group)| group.iter().copied())
                .filter(|row| wanted(row))
                .cloned()
                .collect();
        }
        let key = pytext::casefold(text);
        let found: Vec<OscRow> = exact
            .iter()
            .filter(|(k, _)| *k == key)
            .flat_map(|(_, group)| group.iter().copied())
            .filter(|row| wanted(row))
            .cloned()
            .collect();
        if !found.is_empty() {
            return found;
        }
        patterns
            .iter()
            .filter(|(pattern, row)| pattern.matches(text) && wanted(row))
            .map(|(_, row)| (*row).clone())
            .collect()
    }

    /// `OscRows.answered_by(address)`: rows (exact or pattern) whose address answers this one,
    /// whatever the data; Bulk capture skips these (S151).
    pub fn answered_by(&self, address: &str) -> Vec<OscRow> {
        let text = pytext::strip(address);
        let key = pytext::casefold(text);
        let (exact, patterns) = self.index();
        let mut found: Vec<OscRow> = exact
            .iter()
            .filter(|(k, _)| *k == key)
            .flat_map(|(_, group)| group.iter().copied().cloned())
            .collect();
        found.extend(
            patterns
                .iter()
                .filter(|(pattern, _)| pattern.matches(text))
                .map(|(_, row)| (*row).clone()),
        );
        found
    }

    pub fn uid_of(&self, input_type: InputType, input_id: i64) -> Option<String> {
        self.by_number(input_type, input_id)
            .map(|r| value_str(&r.uid))
    }

    /// `identifier_of_uid`: the input's current type and number.
    pub fn identifier_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        self.by_uid(uid).map(|r| (r.input_type, r.input_id))
    }

    // -- edits ---------------------------------------------------------------------

    fn get(&self, uid: &str) -> Result<usize, RowError> {
        self.position(uid)
            .map_or_else(|| err(format!("No OSC input with id {uid}")), Ok)
    }

    fn lowest_free(&self, input_type: InputType, skip: Option<usize>) -> i64 {
        let taken = |n: i64| {
            self.rows
                .iter()
                .enumerate()
                .any(|(i, r)| r.input_type == input_type && Some(i) != skip && r.input_id == n)
        };
        (1..).find(|n| !taken(*n)).unwrap_or(1)
    }

    fn check_unique(&self, candidate: &OscRow, skip: Option<usize>) -> Result<(), RowError> {
        let key = candidate.match_key();
        if self
            .rows
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != skip && r.match_key() == key)
        {
            return err(format!("OSC address '{}' already exists", candidate.label));
        }
        Ok(())
    }

    /// `create(input_type, label, uid=..., input_id=..., **settings)`: adds an input. Its mode
    /// follows the type unless given (axis mode needs an axis); `input_id` is kept when free,
    /// else the lowest free.
    pub fn create(
        &mut self,
        input_type: InputType,
        label: &str,
        uid: Option<&str>,
        input_id: Option<i64>,
        settings: &Map<String, Value>,
    ) -> Result<OscRow, RowError> {
        self.create_kind(
            &Kind::Type(input_type),
            &Value::String(label.to_owned()),
            uid.map(|u| Value::String(u.to_owned())),
            input_id,
            settings,
        )
    }

    /// `create` with what a file held: any kind, label and uid.
    pub fn create_kind(
        &mut self,
        kind: &Kind,
        label: &Value,
        uid: Option<Value>,
        input_id: Option<i64>,
        settings: &Map<String, Value>,
    ) -> Result<OscRow, RowError> {
        let input_type = match kind {
            Kind::Type(t @ (InputType::JoystickAxis | InputType::JoystickButton)) => *t,
            other => {
                return err(format!(
                    "it should be an axis or a button, but it is {}",
                    other.described()
                ))
            }
        };
        let address = check_address(label)?;
        let mut row = OscRow::new(Value::Null, false, input_type, 0, address);
        row.mode = if input_type == InputType::JoystickAxis {
            "axis"
        } else {
            "button"
        }
        .into();
        for (key, value) in check_settings(settings)? {
            row.apply(&key, &value);
        }
        if type_of_mode(&row.mode, &row.enc_output) != input_type {
            return err(format!(
                "OSC mode {} doesn't fit {}",
                row.mode,
                py_type_name(input_type)
            ));
        }
        if row.range_min == row.range_max {
            return err("OSC range needs two different ends".to_owned());
        }
        if let Some(u) = uid.as_ref().filter(|u| truthy(u)) {
            if self.rows.iter().any(|r| py_eq(&r.uid, u)) {
                return err(format!("OSC input id {} already exists", value_str(u)));
            }
        }
        row.input_id = match input_id {
            Some(n) if self.by_number(input_type, n).is_none() => n,
            _ => self.lowest_free(input_type, None),
        };
        match uid.filter(truthy) {
            Some(u) => row.uid = u,
            None => {
                row.uid = Value::String((self.ids)());
                row.generated = true;
            }
        }
        self.check_unique(&row, None)?;
        self.rows.push(row.clone());
        self.changed();
        Ok(row)
    }

    pub fn delete(&mut self, uid: &str) -> Result<(), RowError> {
        let at = self.get(uid)?;
        self.rows.remove(at);
        self.changed();
        Ok(())
    }

    pub fn set_label(&mut self, uid: &str, label: &str) -> Result<(), RowError> {
        let at = self.get(uid)?;
        let address = check_address(&Value::String(label.to_owned()))?;
        if address == self.rows[at].label {
            return Ok(());
        }
        let mut candidate = self.rows[at].clone();
        candidate.label.clone_from(&address);
        self.check_unique(&candidate, Some(at))?;
        self.rows[at].label = address;
        self.changed();
        Ok(())
    }

    /// The input with `row`'s uid set to `row` (a row as OSC's file holds one: `type`, `label` = its address, `id`,
    /// and [`SETTING_KEYS`]) where it is: its place in the list is kept (an Undo of an in-place edit gives the list
    /// back exactly). Ok(false), nothing changed, when no input has that uid; Ok(true) when it is there (changed or
    /// already the same). Refused, nothing changed, by the rules `create` and `update` apply (the address, the
    /// settings, the type and its mode, an address or a number another input has).
    pub fn replace(&mut self, row: &Map<String, Value>) -> Result<bool, RowError> {
        let uid = row.get("uid").map(value_str).unwrap_or_default();
        let Some(at) = self.position(&uid) else {
            return Ok(false);
        };
        let mut new = self.rows[at].clone();
        new.label = check_address(row.get("label").unwrap_or(&Value::Null))?;
        let settings: Map<String, Value> = SETTING_KEYS
            .iter()
            .filter_map(|key| Some(((*key).to_owned(), row.get(*key)?.clone())))
            .collect();
        for (key, value) in check_settings(&settings)? {
            new.apply(&key, &value);
        }
        if let Some(kind) = row
            .get("type")
            .and_then(Value::as_str)
            .and_then(|name| InputType::from_name(name).ok())
        {
            new.input_type = kind;
        }
        if let Some(id) = row.get("id").and_then(Value::as_i64) {
            new.input_id = id;
        }
        if new.range_min == new.range_max {
            return err("OSC range needs two different ends".to_owned());
        }
        if type_of_mode(&new.mode, &new.enc_output) != new.input_type {
            return err(format!(
                "OSC mode {} doesn't fit {}",
                new.mode,
                py_type_name(new.input_type)
            ));
        }
        self.check_unique(&new, Some(at))?;
        if self
            .rows
            .iter()
            .enumerate()
            .any(|(i, r)| i != at && r.input_type == new.input_type && r.input_id == new.input_id)
        {
            return err(format!("OSC input number {} is taken", new.input_id));
        }
        if new != self.rows[at] {
            self.rows[at] = new;
            self.changed();
        }
        Ok(true)
    }

    /// `update(uid, **settings)`: changes per-input settings. A mode change to or from axis
    /// moves the input to the other type (lowest free number there; uid kept).
    pub fn update(&mut self, uid: &str, settings: &Map<String, Value>) -> Result<OscRow, RowError> {
        let at = self.get(uid)?;
        let values = check_settings(settings)?;
        let mut new = self.rows[at].clone();
        for (key, value) in &values {
            new.apply(key, value);
        }
        if new.range_min == new.range_max {
            return err("OSC range needs two different ends".to_owned());
        }
        let new_type = type_of_mode(&new.mode, &new.enc_output);
        if new_type != self.rows[at].input_type {
            new.input_type = new_type;
            new.input_id = self.lowest_free(new_type, Some(at));
        }
        self.check_unique(&new, Some(at))?;
        if new == self.rows[at] {
            return Ok(self.rows[at].clone());
        }
        self.rows[at] = new.clone();
        self.changed();
        Ok(new)
    }

    // -- file format ---------------------------------------------------------------

    /// `to_dict()["inputs"]`: the rows as stored in OSC's module file.
    pub fn to_dict(&self) -> Value {
        let mut m = Map::new();
        m.insert(
            "inputs".into(),
            Value::Array(self.rows.iter().map(OscRow::to_json).collect()),
        );
        Value::Object(m)
    }

    /// `load_dict(data, keep_unreadable=...)`: replaces the rows with a `to_dict()` layout,
    /// then counts as saved. An entry that can't be read is skipped, named in
    /// `load_warnings` and kept in `unreadable`, so the rows after it still load and Save
    /// writes it back. `keep_unreadable`: the ones already held stay (the same file's rows
    /// read again), else they are this layout's.
    ///
    /// Numbers (C2): each entry keeps its own number while no earlier row has it. An entry
    /// whose number an earlier row has, or that has none, takes the lowest number no row and
    /// no entry of the file has, so no later entry is moved; each one moved is named in one
    /// load warning ([`renumbered_line`]).
    pub fn load_dict(&mut self, data: &Value, keep_unreadable: bool) {
        let held = self.unreadable.clone();
        self.rows.clear();
        let mut skipped: Vec<(usize, Value)> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let entries = data
            .get("inputs")
            .filter(|v| truthy(v))
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        let entries = entries.as_array().cloned().unwrap_or_default();
        let claimed: Vec<(InputType, i64)> = {
            let _quiet = Quiet::enter();
            entries
                .iter()
                .filter_map(|entry| read_entry(entry).ok())
                .filter_map(|read| match read.kind {
                    Kind::Type(t) => read.input_id.map(|n| (t, n)),
                    Kind::Other(_) => None,
                })
                .collect()
        };
        let mut moved: Vec<String> = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            match self.load_entry(entry, &claimed) {
                Ok(Some(line)) => moved.push(line),
                Ok(None) => {}
                Err(fail) => {
                    skipped.push((index, entry.clone()));
                    let reason = fail.to_string();
                    let stop = if reason.ends_with('.') { "" } else { "." };
                    warnings.push(format!(
                        "OSC input {}{} skipped: {reason}{stop} It is kept in the file as it is.",
                        index + 1,
                        address_note(entry)
                    ));
                }
            }
        }
        warnings.extend(renumbered_line("OSC input", "OSC inputs", &moved));
        self.unreadable = if keep_unreadable { held } else { skipped };
        self.load_warnings = warnings;
        self.mark_saved();
    }

    /// One entry of the file. `Some(name)`: it was given a new number, named for the load
    /// warning ("<address> (Button 1 is now Button 3)").
    fn load_entry(
        &mut self,
        entry: &Value,
        claimed: &[(InputType, i64)],
    ) -> Result<Option<String>, Fail> {
        let read = read_entry(entry)?;
        let mut input_id = read.input_id;
        let mut was = None;
        if let Kind::Type(t) = read.kind {
            let chosen = number_at_load(t, input_id, |n| self.by_number(t, n).is_some(), claimed);
            was = input_id.filter(|n| *n != chosen);
            input_id = Some(chosen);
        }
        let row = self
            .create_kind(&read.kind, &read.label, read.uid, input_id, &read.settings)
            .map_err(Fail::Gremlin)?;
        Ok(was.map(|n| {
            let kind = row.input_type.control_word();
            format!("{} ({kind} {n} is now {kind} {})", row.label, row.input_id)
        }))
    }
}

/// What a file's entry holds, read but not made.
struct ReadEntry {
    kind: Kind,
    label: Value,
    uid: Option<Value>,
    input_id: Option<i64>,
    settings: Map<String, Value>,
}

/// `_load_entry`'s reading half: the entry's kind, address, uid, number and settings.
fn read_entry(entry: &Value) -> Result<ReadEntry, Fail> {
    let Some(map) = entry.as_object() else {
        return Err(Fail::Unreadable(format!(
            "it should be a set of settings but it is {}",
            what_it_is(entry)
        )));
    };
    let mut kind = match map.get("type") {
        None => Kind::Type(InputType::JoystickButton),
        Some(Value::String(name)) if pyjson::non_finite_of(name).is_none() => match to_enum(name) {
            Some(t) => Kind::Type(t),
            None => {
                return Err(Fail::Gremlin(RowError::new(
                    "the type isn't one the program knows".to_owned(),
                )))
            }
        },
        Some(other) => Kind::Other(other.clone()),
    };
    let mut settings = Map::new();
    for key in SETTING_KEYS {
        if let Some(v) = map.get(key) {
            settings.insert(key.to_owned(), v.clone());
        }
    }
    if let Some(mode) = settings.get("mode") {
        let enc_output = settings
            .get("enc_output")
            .cloned()
            .unwrap_or_else(|| Value::from("axis"));
        kind = Kind::Type(type_of_mode_value(mode, &enc_output));
    }
    let input_id = match map.get("id") {
        None | Some(Value::Null) => None,
        Some(v) => match py_int(v) {
            Ok(n) => Some(n),
            Err(text) => return Err(Fail::Unreadable(text)),
        },
    };
    let label = map.get("label").cloned().unwrap_or_else(|| Value::from(""));
    let uid = map.get("uid").filter(|u| truthy(u)).cloned();
    Ok(ReadEntry {
        kind,
        label,
        uid,
        input_id,
        settings,
    })
}

/// C2's number rule, the ONE owner for every load that numbers inputs from a file: OSC's
/// ([`OscRows::load_dict`]) and both of the Logical Device file's (the editor's,
/// `LogicalRows::load_dict`, and the Run's, `wiring::LogicalDevice::from_rows`), so no two of them
/// disagree about an input's number. An input keeps its own number while no input kept before it
/// has it (`taken`); else, or when it has none (`None`), it takes the lowest number no kept input
/// and no input of the file (`claimed`) has, so no later input moves.
pub fn number_at_load(
    kind: InputType,
    own: Option<i64>,
    taken: impl Fn(i64) -> bool,
    claimed: &[(InputType, i64)],
) -> i64 {
    if let Some(own) = own.filter(|n| !taken(*n)) {
        return own;
    }
    (1..)
        .find(|n| !taken(*n) && !claimed.contains(&(kind, *n)))
        .unwrap_or_else(|| own.unwrap_or(1))
}

/// The one load warning for the inputs a load gave a new number (C2), in the form of the
/// profile load's line for ids (`flow::xml::fresh_ids_line`): `one` / `many` name the rows
/// ("OSC input" / "OSC inputs"); `moved` names each one moved, in file order. None when none
/// moved.
pub fn renumbered_line(one: &str, many: &str, moved: &[String]) -> Option<String> {
    let names = moved.join(", ");
    match moved.len() {
        0 => None,
        1 => Some(format!(
            "1 {one} had the same number as another; it was given a new number and kept: \
             {names}."
        )),
        n => Some(format!(
            "{n} {many} had the same number as others; they were given new numbers and kept: \
             {names}."
        )),
    }
}

/// What a load gives the other systems (health, usages, the app): the rows, and the entries
/// it couldn't read.
#[derive(Clone, Debug, PartialEq)]
pub struct OscInput {
    /// The permanent id as the file gave it (the old program keeps any truthy value as it is, a
    /// number too); None: the file gave none or a falsy one, so the old program made a fresh
    /// `uuid4` that nothing can look up.
    pub uid: Option<Value>,
    pub input_type: InputType,
    /// The number (any integer, as the old program's `int`).
    pub id: i64,
    pub address: String,
}

impl OscInput {
    /// The uid when it is text (what every lookup by a saved reference's uid compares).
    pub fn uid_text(&self) -> Option<&str> {
        self.uid.as_ref().and_then(Value::as_str)
    }
}

/// What a load gives: the rows, and the entries it couldn't read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
    pub rows: Vec<OscInput>,
    /// (place in the file's list, the entry as it is), in file order (`unreadable`).
    pub skipped: Vec<(usize, Value)>,
}

/// Loads the file's `"inputs"` entries like `OscRows.load_dict` (the same code: one owner).
pub fn load_inputs(entries: &Value) -> Loaded {
    let _quiet = Quiet::enter();
    let mut rows = OscRows::new(Arc::new(String::new));
    let mut data = Map::new();
    data.insert("inputs".into(), entries.clone());
    rows.load_dict(&Value::Object(data), false);
    Loaded {
        rows: rows
            .rows
            .iter()
            .map(|r| OscInput {
                uid: (!r.generated).then(|| r.uid.clone()),
                input_type: r.input_type,
                id: r.input_id,
                address: r.label.clone(),
            })
            .collect(),
        skipped: rows.unreadable,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn norm_reads_python_float_text() {
        assert_eq!(norm("1_0"), Norm::Num(10.0));
        assert_eq!(norm("\u{ff11}"), Norm::Num(1.0));
    }
}
