// SPDX-License-Identifier: GPL-3.0-only

//! OSC Feedback (Python `gremlin/osc_feedback.py`, D-09-OSC-FEEDBACK): while a profile runs,
//! OSC's feedback rows send the state of the current mode, vJoy buttons and axes, Logical
//! Device controls, OSC inputs, actions (`action_state`) and Running / Paused to their target.
//!
//! Sources are read on the Run's thread (the input thread) on a [`POLL`] timer and a row
//! sends when its value changes, at most `feedback_rate` messages a second per address (the
//! latest value wins). A full resend goes out at Run start, on a mode change, on a profile
//! switch (each behind its own switch) and when a message arrives on the sync address. Every
//! send happens on the input thread, through the Run's OSC sender. Every step, skip and
//! refusal is a Feedback line in Trace (D-09-OSC-TRACE).
//!
//! What is Qt-free and testable alone: the rows (`osc_device_file.clean_feedback`,
//! [`FeedbackRow::load`]) and the values ([`value_of`], `_shape`, `_send_types`). The sources
//! are a trait ([`FeedbackSources`]) the app fills from its engine.
//!
//! Threads (Python: a QObject on the input thread, its QTimer and a queued sync signal):
//! - the poll is one repeating input-thread timer per Run ([`PollHost`],
//!   `InputThread::repeat`): one clock timer for the whole Run (the real clock waits on one
//!   thread, never a new thread per tick), so the program's clock (the fake clock in tests)
//!   drives it; each tick carries the Run's generation, and a tick of an earlier Run (or one
//!   that fired across Stop) does nothing;
//! - a sync message (any thread) is posted to the input thread ([`Post`]), as the queued
//!   signal; it resends only if the Run is still on when it gets there;
//! - every send happens with the feedback's lock held, and Stop takes that lock, so nothing
//!   is sent once `stop` has returned.
//!
//! - a change to OSC's file ([`OscFeedback::file_changed`], Python's oscFeedbackChanged,
//!   oscServerSettingsChanged and oscDeviceReloaded) drops the held settings at once and,
//!   while a Run is on, reads the rows and settings again on the input thread ([`Post`], the
//!   queued slot `reload`).
//!
//! Differences from Python: no Qt signals. The sync's reply address is noted by the listener
//! for every message (`OscShared::note_sender`), so `_on_sync`'s `note_sender` step is
//! already done.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::event::{InputType, InputValue};
use gremlin_core::input_thread::InputThread;
use gremlin_core::output::{OscArg, OscRequest, OscSender, OscType, OscValue, VJoyReader};
use gremlin_core::py_repr::{float_repr, str_repr};
use gremlin_core::run_scope::HostTimer;
use gremlin_core::sync::lock;
use gremlin_core::trace::{OscArea, OscOpts, Tracer};
use gremlin_core::wiring::LogicalDevice;
use gremlin_os_win::osc_net::OscServerSettings;
use serde_json::Value as Json;

use crate::osc_host::AppOscHost;

/// How often the sources are read while feedback runs (`POLL_MS`).
pub const POLL: Duration = Duration::from_millis(10);
/// A row's target when none is set (`osc_device_file.REPLY`).
const REPLY: &str = "reply";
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

// ---- Rows ------------------------------------------------------------------------------

/// A row's source (`_source`): `device` and `input` as Python's `str()` of what the file has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub kind: String,
    pub device: Option<String>,
    pub input: Option<String>,
    pub action: Option<String>,
}

/// An off or on value (`_off_on`): a number, or text such as "#2a7a46".
#[derive(Clone, Debug, PartialEq)]
pub enum Fixed {
    Number(f64),
    Text(String),
}

/// One feedback row (`osc_device_file.clean_feedback`).
#[derive(Clone, Debug, PartialEq)]
pub struct FeedbackRow {
    pub id: String,
    pub enabled: bool,
    pub source: Source,
    pub target: String,
    pub address: String,
    pub min: f64,
    pub max: f64,
    /// "auto", "int", "float", "bool" or "text".
    pub kind: String,
    pub off_value: Option<Fixed>,
    pub on_value: Option<Fixed>,
}

/// Python's `bool(value)` of a JSON value.
fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64() != Some(0.0),
        Json::String(s) => !s.is_empty(),
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
    }
}

/// Python's `str(value)` of a JSON value.
fn py_str(value: &Json) -> String {
    match value {
        Json::Null => "None".to_owned(),
        Json::Bool(true) => "True".to_owned(),
        Json::Bool(false) => "False".to_owned(),
        Json::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(f)) => float_repr(f),
            _ => n.to_string(),
        },
        Json::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `str(value or default).strip()`.
fn text_or(value: Option<&Json>, default: &str) -> String {
    match value.filter(|v| truthy(v)) {
        Some(v) => py_str(v).trim().to_owned(),
        None => default.to_owned(),
    }
}

/// `_flag`.
fn flag(value: Option<&Json>, default: bool) -> bool {
    match value {
        Some(Json::Bool(b)) => *b,
        Some(Json::String(s)) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" | "" => false,
            _ => default,
        },
        Some(Json::Number(n)) => n.as_f64() != Some(0.0),
        _ => default,
    }
}

/// `_float`: `float(str(value).replace(",", "").strip())`, else the default.
fn float_or(value: Option<&Json>, default: f64) -> f64 {
    let Some(value) = value else {
        return default;
    };
    if let Json::Number(n) = value {
        return n.as_f64().unwrap_or(default);
    }
    let text = py_str(value).replace(',', "");
    let text = text.trim();
    // Python's float() takes "inf" and "nan" too; Rust's parse does the same.
    gremlin_core::pyfloat::python_float(text).unwrap_or(default)
}

/// `_source`'s `part`: None for null or "", an int as it is, anything else as text.
fn part(value: Option<&Json>) -> Option<String> {
    match value? {
        Json::Null => None,
        Json::String(s) if s.is_empty() => None,
        other => Some(py_str(other)),
    }
}

fn source_of(raw: Option<&Json>) -> Source {
    let empty = serde_json::Map::new();
    let given = raw.and_then(Json::as_object).unwrap_or(&empty);
    // `str(given.get("kind") or "")`, no strip: anything not a kind is "mode".
    let kind = given
        .get("kind")
        .filter(|v| truthy(v))
        .map(py_str)
        .filter(|k| SOURCE_KINDS.contains(&k.as_str()))
        .unwrap_or_else(|| "mode".to_owned());
    let action = text_or(given.get("action"), "");
    Source {
        kind,
        device: part(given.get("device")),
        input: part(given.get("input")),
        action: (!action.is_empty()).then_some(action),
    }
}

/// `_off_on`: None (Min/Max are sent), a number, or text.
fn off_on(value: Option<&Json>) -> Option<Fixed> {
    match value? {
        Json::Null | Json::Bool(_) => None,
        Json::Number(n) => n.as_f64().map(Fixed::Number),
        other => {
            let text = py_str(other).trim().to_owned();
            (!text.is_empty()).then_some(Fixed::Text(text))
        }
    }
}

impl FeedbackRow {
    /// The module file's `feedback` list (`read_feedback` -> `clean_feedback`): entries that
    /// aren't objects are skipped; a missing or repeated id gets a new one.
    pub fn load(doc: Option<&Json>) -> Vec<Self> {
        let Some(list) = doc.and_then(|d| d.get("feedback")).and_then(Json::as_array) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (index, entry) in list.iter().enumerate() {
            let Some(row) = entry.as_object() else {
                continue;
            };
            let mut id = text_or(row.get("id"), "");
            if id.is_empty() || seen.contains(&id) {
                // `new_id()`: only this run's bookkeeping needs it.
                id = format!("\u{0}new {index}");
            }
            seen.insert(id.clone());
            let target = text_or(row.get("target"), REPLY);
            let kind = text_or(row.get("type"), "auto").to_lowercase();
            out.push(Self {
                id,
                enabled: flag(row.get("enabled"), true),
                source: source_of(row.get("source")),
                target: if target.is_empty() {
                    REPLY.to_owned()
                } else {
                    target
                },
                address: text_or(row.get("address"), ""),
                min: float_or(row.get("min"), 0.0),
                max: float_or(row.get("max"), 1.0),
                kind: if VALUE_TYPES.contains(&kind.as_str()) {
                    kind
                } else {
                    "auto".to_owned()
                },
                off_value: off_on(row.get("off_value")),
                on_value: off_on(row.get("on_value")),
            });
        }
        out
    }
}

// ---- Values ----------------------------------------------------------------------------

/// One value as Python holds it before sending.
#[derive(Clone, Debug)]
pub enum Val {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
}

impl Val {
    fn number(&self) -> Option<f64> {
        match self {
            #[allow(clippy::cast_precision_loss)]
            Self::Int(n) => Some(*n as f64),
            Self::Float(f) => Some(*f),
            Self::Bool(b) => Some(f64::from(u8::from(*b))),
            Self::Text(_) => None,
        }
    }

    /// `str(v)` / `repr(v)` as `_values_text` writes them.
    fn text(&self) -> String {
        match self {
            Self::Int(n) => n.to_string(),
            Self::Float(f) => float_repr(*f),
            Self::Bool(true) => "True".to_owned(),
            Self::Bool(false) => "False".to_owned(),
            Self::Text(s) => str_repr(s),
        }
    }
}

/// Python's `==`: numbers (and bools) compare as numbers, text as text.
impl PartialEq for Val {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Text(_), _) | (_, Self::Text(_)) => false,
            (a, b) => a.number() == b.number(),
        }
    }
}

/// The types a row sends with; None: Auto, the sender picks (`_send_types`).
pub type Types = Option<Vec<OscType>>;

fn values_text(values: &[Val]) -> String {
    values.iter().map(Val::text).collect::<Vec<_>>().join(" ")
}

fn scale(fraction: f64, low: f64, high: f64) -> f64 {
    low + fraction * (high - low)
}

/// `_convert`.
fn convert(number: f64, kind: &str) -> Val {
    match kind {
        #[allow(clippy::cast_possible_truncation)]
        "int" => Val::Int(number.round_ties_even() as i64),
        "bool" => Val::Bool(number != 0.0),
        "text" => Val::Text(crate::osc_host::g(number)),
        _ => Val::Float(number),
    }
}

/// `_color_address`: Companion's key colours.
fn color_address(address: &str) -> bool {
    let trimmed = address.trim_end_matches('/');
    trimmed.ends_with("/style/bgcolor") || trimmed.ends_with("/style/color")
}

/// `_color`: "#rrggbb" or "r g b" as three ints 0-255.
fn color(value: &str) -> Option<[i64; 3]> {
    let text = value.trim();
    if text.starts_with('#') && text.chars().count() == 7 {
        let mut out = [0; 3];
        for (slot, start) in out.iter_mut().zip([1, 3, 5]) {
            *slot = i64::from_str_radix(text.get(start..start + 2)?, 16).ok()?;
        }
        return Some(out);
    }
    let parts: Vec<&str> = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() != 3 {
        return None;
    }
    let mut out = [0; 3];
    for (slot, part) in out.iter_mut().zip(&parts) {
        *slot = gremlin_core::pyfloat::python_int(part)?;
    }
    out.iter().all(|n| (0..=255).contains(n)).then_some(out)
}

/// `_send_types`.
pub fn send_types(row: &FeedbackRow, values: &[Val]) -> Types {
    if values.len() == 3
        && values.iter().all(|v| matches!(v, Val::Int(_)))
        && color_address(&row.address)
    {
        return Some(vec![OscType::Int; 3]);
    }
    if row.kind == "auto" {
        // Auto: the sender picks the type last received on the address; a mode name is
        // always text.
        return matches!(values.first(), Some(Val::Text(_))).then(|| vec![OscType::Text]);
    }
    Some(vec![OscType::from_name(&row.kind).unwrap_or(OscType::Auto)])
}

/// What a source has now (Python's raw value: a bool, a number or a hat direction).
#[derive(Clone, Debug, PartialEq)]
pub enum Raw {
    Bool(bool),
    Number(f64),
    Hat(String),
}

impl From<InputValue> for Raw {
    fn from(value: InputValue) -> Self {
        match value {
            InputValue::Button(b) => Self::Bool(b),
            InputValue::Axis(f) => Self::Number(f),
            // The enum member's name, as Python's `HatDirection.name`.
            InputValue::Hat(d) => Self::Hat(format!("{d:?}")),
        }
    }
}

/// Where the sources are read (the app's engine; fakes in tests). Called on the input
/// thread with the feedback's lock held: none may call back into the feedback.
pub trait FeedbackSources: Send + Sync {
    /// The current mode's name.
    fn mode(&self) -> String;
    /// `output.vjoy_value`.
    fn vjoy(&self, device: u32, input_type: InputType, input: u32) -> InputValue;
    /// A Logical Device control by uid, else by label (`_logical`); None when it's gone.
    fn logical(&self, key: &str) -> Option<InputValue>;
    /// An OSC input by uid, else by address: its name and value now (no value yet: the
    /// neutral one); None when it's gone (`_osc_row`, `_osc_input`).
    fn osc_input(&self, key: &str) -> Option<(String, InputValue)>;
    /// `action_state.read`.
    fn action_state(&self, action: &str) -> Option<bool> {
        gremlin_actions::action_state::read(action)
    }
    /// `action_state.paused_state`: Some(true) paused, Some(false) running, None no Run.
    fn paused(&self) -> Option<bool>;
}

/// `source_text`: a row's source in Trace words.
pub fn source_text(source: &Source, sources: &dyn FeedbackSources) -> String {
    let part = |p: &Option<String>| p.clone().unwrap_or_else(|| "None".to_owned());
    match source.kind.as_str() {
        "mode" => "mode".to_owned(),
        "vjoy_button" | "vjoy_axis" => {
            let what = if source.kind == "vjoy_button" {
                "button"
            } else {
                "axis"
            };
            format!(
                "vJoy {} {what} {}",
                part(&source.device),
                part(&source.input)
            )
        }
        "logical" => format!("Logical Device {}", part(&source.input)),
        // Named like the match and event lines; the id only once it's gone.
        "osc_input" => source
            .input
            .as_deref()
            .and_then(|key| sources.osc_input(key))
            .map_or_else(
                || format!("OSC input {}", part(&source.input)),
                |(name, _)| name,
            ),
        "action_state" => format!("action {}", part(&source.action)),
        "paused" => "Running / Paused".to_owned(),
        other => format!("unknown source {other}"),
    }
}

/// A vJoy source's numbers (`int(source["device"])`); None when either isn't a whole number.
fn vjoy_numbers(source: &Source) -> Option<(u32, u32)> {
    let device = gremlin_core::pyfloat::python_int(source.device.as_deref()?)?;
    let input = gremlin_core::pyfloat::python_int(source.input.as_deref()?)?;
    Some((u32::try_from(device).ok()?, u32::try_from(input).ok()?))
}

/// The raw value of a row's source now; None when it has none.
fn raw_of(source: &Source, sources: &dyn FeedbackSources) -> Option<Raw> {
    match source.kind.as_str() {
        "vjoy_button" | "vjoy_axis" => {
            let (device, input) = vjoy_numbers(source)?;
            let kind = if source.kind == "vjoy_button" {
                InputType::JoystickButton
            } else {
                InputType::JoystickAxis
            };
            Some(sources.vjoy(device, kind, input).into())
        }
        "logical" => sources.logical(source.input.as_deref()?).map(Raw::from),
        "osc_input" => sources
            .osc_input(source.input.as_deref()?)
            .map(|(_, value)| value.into()),
        "action_state" => sources
            .action_state(source.action.as_deref()?)
            .map(Raw::Bool),
        // On while the profile runs, off while it is paused (RP1).
        "paused" => sources.paused().map(|paused| Raw::Bool(!paused)),
        _ => None,
    }
}

/// `value_of`: the values a row sends now; None when its source has none. `colour` hears
/// each colour turned into three ints (for the trace line).
pub fn value_of(
    row: &FeedbackRow,
    sources: &dyn FeedbackSources,
    colour: &mut dyn FnMut(&str, [i64; 3]),
) -> Option<Vec<Val>> {
    if row.source.kind == "mode" {
        return Some(vec![Val::Text(sources.mode())]);
    }
    let (low, high) = (row.min, row.max);
    let number = match raw_of(&row.source, sources)? {
        Raw::Bool(on) => {
            // Off/on values, when set, go instead of Min/Max.
            let chosen = if on { &row.on_value } else { &row.off_value };
            if let Some(chosen) = chosen {
                return Some(shape(row, chosen, colour));
            }
            if on {
                high
            } else {
                low
            }
        }
        // Axes are -1..1.
        Raw::Number(n) => scale((n.clamp(-1.0, 1.0) + 1.0) / 2.0, low, high),
        // A hat direction: its name.
        Raw::Hat(name) => return Some(vec![Val::Text(name)]),
    };
    Some(vec![convert(number, &row.kind)])
}

/// `_shape`: a colour to a colour address goes as three ints r g b (Companion v3+); a
/// number is converted like Min/Max; other text goes as it is.
fn shape(row: &FeedbackRow, value: &Fixed, colour: &mut dyn FnMut(&str, [i64; 3])) -> Vec<Val> {
    match value {
        Fixed::Text(text) => {
            if color_address(&row.address) {
                if let Some(rgb) = color(text) {
                    colour(text, rgb);
                    return rgb.iter().map(|n| Val::Int(*n)).collect();
                }
            }
            vec![Val::Text(text.clone())]
        }
        Fixed::Number(n) => vec![convert(*n, &row.kind)],
    }
}

/// The message for a row's values.
fn args_of(values: &[Val], types: &Types) -> Vec<OscArg> {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let kind = types
                .as_ref()
                .and_then(|t| t.get(index).or_else(|| t.last()).copied())
                .unwrap_or(OscType::Auto);
            let value = match value {
                Val::Text(text) => OscValue::Text(text.clone()),
                other => OscValue::Number(other.number().unwrap_or(0.0)),
            };
            OscArg { value, kind }
        })
        .collect()
}

// ---- The running feedback ---------------------------------------------------------------

/// Runs a job on the input thread (the queued signal).
pub type Post = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// OSC's module file document (`store.read_path`: None when it is missing or damaged); an
/// `Err` is a reader that failed (Python's exception in `_read_server` / `_read_rows`).
pub type FeedbackDoc = Arc<dyn Fn() -> Result<Option<Json>, String> + Send + Sync>;

/// The poll's timer (Python: the `QTimer` living on the input thread): `repeat` calls `f`
/// on the input thread every period of the clock until the timer is cancelled.
pub trait PollHost: Send + Sync {
    fn repeat(
        &self,
        name: &str,
        period: Duration,
        f: Box<dyn Fn() + Send + Sync>,
    ) -> Box<dyn HostTimer>;
    /// The clock the timer runs on (the rate limit reads the time from it).
    fn clock(&self) -> Arc<dyn Clock>;
}

impl<E: Send + 'static> PollHost for InputThread<E> {
    fn repeat(
        &self,
        name: &str,
        period: Duration,
        f: Box<dyn Fn() + Send + Sync>,
    ) -> Box<dyn HostTimer> {
        Box::new(InputThread::repeat(self, name, period, f))
    }

    fn clock(&self) -> Arc<dyn Clock> {
        InputThread::clock(self)
    }
}

struct Pending {
    row: FeedbackRow,
    values: Vec<Val>,
    types: Types,
}

#[derive(Default)]
struct State {
    running: bool,
    /// Bumped at every start and stop: a tick or sync of an earlier Run does nothing.
    generation: u64,
    timer: Option<Box<dyn HostTimer>>,
    rows: Vec<FeedbackRow>,
    /// The Run's settings (`self._settings`), read with the rows.
    settings: OscServerSettings,
    /// The settings held for the sync address (the module's `_settings`, E2): read again
    /// at every reload and at once when OSC's file changes, Run or not.
    held: OscServerSettings,
    /// Row id -> (values, types) last sent.
    last: HashMap<String, (Vec<Val>, Types)>,
    /// Address -> clock time of its last send.
    sent_at: HashMap<String, Duration>,
    /// Waiting for the rate limit, by address, in the order they came (a dict in Python).
    pending: Vec<(String, Pending)>,
    profile_path: Option<String>,
    /// Row id -> its number on the Feedback tab (1 first), for Trace.
    numbers: HashMap<String, usize>,
}

/// The running feedback (`OscFeedback`); one for the program, across Runs.
pub struct OscFeedback {
    me: Weak<OscFeedback>,
    doc: FeedbackDoc,
    sources: Arc<dyn FeedbackSources>,
    timers: Arc<dyn PollHost>,
    post: Post,
    clock: Arc<dyn Clock>,
    tracer: Tracer,
    sender: Mutex<Box<dyn OscSender>>,
    state: Mutex<State>,
    /// The ERROR lines logged (the tests read them; the process has one logger).
    #[cfg(test)]
    logged: Mutex<Vec<String>>,
}

impl OscFeedback {
    /// `doc`: OSC's module file; `timers`: the input thread's timers (the poll); `post`: runs
    /// a job on the input thread; `sender`: the Run's OSC output.
    pub fn new(
        doc: FeedbackDoc,
        sources: Arc<dyn FeedbackSources>,
        timers: Arc<dyn PollHost>,
        post: Post,
        sender: Box<dyn OscSender>,
        tracer: Tracer,
    ) -> Arc<Self> {
        let clock = timers.clock();
        let feedback = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            doc,
            sources,
            timers,
            post,
            clock,
            tracer,
            sender: Mutex::new(sender),
            state: Mutex::new(State::default()),
            #[cfg(test)]
            logged: Mutex::default(),
        });
        // The settings held for the sync address before any Run (E2).
        lock(&feedback.state).held = feedback.read_settings();
        feedback
    }

    /// `_read_server`: the server settings, the defaults when the file has none; a reader
    /// that failed is logged (limited) and gives the defaults.
    fn read_settings(&self) -> OscServerSettings {
        match (self.doc)() {
            Ok(doc) => doc
                .as_ref()
                .and_then(Json::as_object)
                .map(|doc| {
                    OscServerSettings::from_module(&gremlin_core::stores::ModuleFile {
                        doc: doc.clone(),
                    })
                })
                .unwrap_or_default(),
            Err(error) => {
                self.log_error(
                    "osc-feedback-settings",
                    &format!("OSC feedback: settings could not be read: {error}"),
                );
                OscServerSettings::default()
            }
        }
    }

    /// `_read_rows`: the feedback rows, none when the file has none; a reader that failed is
    /// logged (limited) and gives none.
    fn read_rows(&self) -> Vec<FeedbackRow> {
        match (self.doc)() {
            Ok(doc) => FeedbackRow::load(doc.as_ref()),
            Err(error) => {
                self.log_error(
                    "osc-feedback-rows",
                    &format!("OSC feedback: rows could not be read: {error}"),
                );
                Vec::new()
            }
        }
    }

    /// `trace.log_limited("system", key, logging.ERROR, text)`.
    fn log_error(&self, key: &str, text: &str) {
        if let Some(line) = self.tracer.log_limited("system", key, text) {
            log::error!(target: "system", "{line}");
            #[cfg(test)]
            lock(&self.logged).push(line);
        }
    }

    // ---- Trace ----

    fn on(&self) -> bool {
        self.tracer.osc_on(OscArea::Feedback)
    }

    fn tr(&self, text: &str, opts: OscOpts<'_>) {
        self.tracer.osc(OscArea::Feedback, text, opts)
    }

    fn tr_plain(&self, text: &str) {
        self.tr(text, OscOpts::default());
    }

    fn tr_rate(&self, text: &str, key: &str) {
        self.tr(
            text,
            OscOpts {
                rate: true,
                key: Some(key),
                ..OscOpts::default()
            },
        );
    }

    // ---- Run ----

    /// A Run starts (`CodeRunner` after the Initial Values): feedback runs until `stop`.
    /// Input thread.
    pub fn start(&self, profile_path: Option<&str>) {
        let mut s = lock(&self.state);
        let switched =
            matches!((&s.profile_path, profile_path), (Some(old), Some(new)) if old != new);
        s.profile_path = profile_path.map(str::to_owned);
        s.running = true;
        s.generation += 1;
        s.last.clear();
        s.sent_at.clear();
        s.pending.clear();
        self.reload_in(&mut s);
        if self.on() {
            let off = if s.settings.feedback_enabled {
                ""
            } else {
                "; Feedback is Off"
            };
            let active = Self::active_rows(&s).len();
            self.tr_plain(&format!(
                "start ({active} of {} rows on{off})",
                s.rows.len()
            ));
        }
        if s.settings.resend_run || (switched && s.settings.resend_profile) {
            self.resend_in(
                &mut s,
                if switched {
                    "profile switch"
                } else {
                    "run start"
                },
            );
        } else {
            // No resend: only later changes send.
            self.seed(&mut s);
        }
    }

    fn seed(&self, s: &mut State) {
        for row in Self::active_rows(s) {
            if let Some(values) = self.value(&row) {
                let types = send_types(&row, &values);
                s.last.insert(row.id.clone(), (values, types));
            }
        }
    }

    /// Stop (CUT_INPUT, first): nothing is polled or sent after this returns.
    pub fn stop(&self) {
        let mut s = lock(&self.state);
        let was = s.running;
        s.running = false;
        s.generation += 1;
        if let Some(timer) = s.timer.take() {
            timer.cancel();
        }
        s.pending.clear();
        s.last.clear();
        if was {
            self.tr_plain("stop");
        }
    }

    /// Rows or settings changed: read them again (`reload`). Input thread.
    #[cfg_attr(not(test), allow(dead_code, reason = "called by the tests"))]
    pub fn reload(&self) {
        let mut s = lock(&self.state);
        self.reload_in(&mut s);
    }

    /// Any thread: OSC's file changed (written, replaced or restored; Python's
    /// oscFeedbackChanged, oscServerSettingsChanged, oscDeviceReloaded). The held settings
    /// are read again at once (`_invalidate`: the sync address follows the file, Run or
    /// not); while a Run is on, the rows and settings are read again on the input thread
    /// (the queued `reload`), unless that Run has ended by then.
    pub fn file_changed(&self) {
        let fresh = self.read_settings();
        let generation = {
            let mut s = lock(&self.state);
            s.held = fresh;
            if !s.running {
                return;
            }
            s.generation
        };
        let weak = self.me.clone();
        (self.post)(Box::new(move || {
            let Some(feedback) = weak.upgrade() else {
                return;
            };
            let mut s = lock(&feedback.state);
            if s.running && s.generation == generation {
                feedback.reload_in(&mut s);
            }
        }));
    }

    fn reload_in(&self, s: &mut State) {
        s.settings = self.read_settings();
        s.held = s.settings.clone();
        s.rows = self.read_rows();
        s.numbers = s
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| (row.id.clone(), i + 1))
            .collect();
        if s.running && self.on() {
            self.tr_plain(&format!("rows read ({})", s.rows.len()));
        }
        let live: std::collections::HashSet<String> = s.rows.iter().map(|r| r.id.clone()).collect();
        s.last.retain(|id, _| live.contains(id));
        s.pending.clear();
        if s.running && !Self::active_rows(s).is_empty() {
            if s.timer.is_none() {
                self.schedule_tick(s);
            }
        } else if let Some(timer) = s.timer.take() {
            timer.cancel();
        }
    }

    fn active_rows(s: &State) -> Vec<FeedbackRow> {
        if !s.settings.feedback_enabled {
            return Vec::new();
        }
        s.rows
            .iter()
            .filter(|r| r.enabled && !r.address.is_empty())
            .cloned()
            .collect()
    }

    // ---- The poll ----

    /// The poll's one timer for this Run (`self._timer.start()`).
    fn schedule_tick(&self, s: &mut State) {
        let (weak, generation) = (self.me.clone(), s.generation);
        s.timer = Some(self.timers.repeat(
            "OSC feedback",
            POLL,
            Box::new(move || {
                if let Some(feedback) = weak.upgrade() {
                    feedback.tick(generation);
                }
            }),
        ));
    }

    /// One poll of the timer; a tick of an earlier Run (or one across Stop) does nothing.
    fn tick(&self, generation: u64) {
        let mut s = lock(&self.state);
        if !s.running || s.generation != generation {
            return;
        }
        self.poll_in(&mut s);
    }

    fn number(s: &State, row: &FeedbackRow) -> usize {
        s.numbers.get(&row.id).copied().unwrap_or(0)
    }

    fn value(&self, row: &FeedbackRow) -> Option<Vec<Val>> {
        let traced = self.on();
        value_of(row, &*self.sources, &mut |text, rgb| {
            if traced {
                self.tr_rate(
                    &format!(
                        "{}: colour {text} \u{2192} {} {} {} (Companion)",
                        row.address, rgb[0], rgb[1], rgb[2]
                    ),
                    &format!("colour {}", row.address),
                );
            }
        })
    }

    fn poll_in(&self, s: &mut State) {
        if !s.running {
            return;
        }
        let traced = self.on();
        for row in Self::active_rows(s) {
            let n = Self::number(s, &row);
            let Some(values) = self.value(&row) else {
                if traced {
                    let source = source_text(&row.source, &*self.sources);
                    self.tr_rate(
                        &format!("row {n} {source} has no value (not sent)"),
                        &format!("row {n} none"),
                    );
                }
                continue;
            };
            let types = send_types(&row, &values);
            if s.last.get(&row.id) == Some(&(values.clone(), types.clone())) {
                if traced {
                    self.tr_rate(
                        &format!("row {n} unchanged (not sent)"),
                        &format!("row {n} same"),
                    );
                }
                continue;
            }
            s.last
                .insert(row.id.clone(), (values.clone(), types.clone()));
            let address = row.address.clone();
            let pending = Pending { row, values, types };
            match s.pending.iter_mut().find(|(a, _)| *a == address) {
                Some((_, slot)) => *slot = pending,
                None => s.pending.push((address, pending)),
            }
        }
        self.flush(s);
    }

    fn min_gap(s: &State) -> Duration {
        let rate = s.settings.feedback_rate;
        if rate > 0 {
            Duration::from_secs_f64(1.0 / f64::from(rate))
        } else {
            Duration::ZERO
        }
    }

    fn flush(&self, s: &mut State) {
        if s.pending.is_empty() {
            return;
        }
        let now = self.clock.monotonic();
        let gap = Self::min_gap(s);
        let addresses: Vec<String> = s.pending.iter().map(|(a, _)| a.clone()).collect();
        for address in addresses {
            let Some(index) = s.pending.iter().position(|(a, _)| *a == address) else {
                continue;
            };
            let due = s
                .sent_at
                .get(&address)
                .is_none_or(|last| now.saturating_sub(*last) >= gap);
            if due {
                let (_, p) = s.pending.remove(index);
                self.send(s, &p.row, &p.values, &p.types);
            } else if self.on() {
                let n = Self::number(s, &s.pending[index].1.row);
                self.tr_rate(
                    &format!("row {n} held back (rate {}/s)", s.settings.feedback_rate),
                    &format!("row {n} held"),
                );
            }
        }
    }

    fn send(&self, s: &mut State, row: &FeedbackRow, values: &[Val], types: &Types) {
        let n = Self::number(s, row);
        s.sent_at
            .insert(row.address.clone(), self.clock.monotonic());
        s.pending.retain(|(a, _)| *a != row.address);
        if self.on() {
            let source = source_text(&row.source, &*self.sources);
            self.tr_rate(
                &format!(
                    "row {n} {source} \u{2192} {} {}",
                    row.address,
                    values_text(values)
                ),
                &format!("row {n}"),
            );
        }
        let request = OscRequest {
            target: row.target.clone(),
            address: row.address.clone(),
            args: args_of(values, types),
            source: format!("feedback row {n}"),
        };
        let (sent, refusal) = {
            let mut sender = lock(&self.sender);
            let sent = sender.send(request);
            (sent, if sent { None } else { sender.refusal() })
        };
        if !sent {
            // Refused (output off, no reply address yet): forget it, so the value goes out
            // once sending works again (no stale controller).
            s.last.remove(&row.id);
            if self.on() {
                let reason = refusal.filter(|r| !r.is_empty());
                let reason = reason.as_deref().unwrap_or("not sent");
                self.tr(
                    &format!("row {n} refused: {reason} (sent again when sending works)"),
                    OscOpts {
                        blocked: true,
                        key: Some(&format!("row {n}")),
                        ..OscOpts::default()
                    },
                );
            }
        }
    }

    /// Sends every row's current value now; the number sent (`resend_all`).
    pub fn resend_all(&self, reason: &str) -> usize {
        let mut s = lock(&self.state);
        self.resend_in(&mut s, reason)
    }

    fn resend_in(&self, s: &mut State, reason: &str) -> usize {
        if !s.running {
            self.tr_plain(&format!("resend skipped ({reason}): not running"));
            return 0;
        }
        let mut count = 0;
        for row in Self::active_rows(s) {
            let Some(values) = self.value(&row) else {
                if self.on() {
                    let n = Self::number(s, &row);
                    let source = source_text(&row.source, &*self.sources);
                    self.tr_plain(&format!("row {n} {source} has no value (not resent)"));
                }
                continue;
            };
            let types = send_types(&row, &values);
            s.last
                .insert(row.id.clone(), (values.clone(), types.clone()));
            self.send(s, &row, &values, &types);
            count += 1;
        }
        if count > 0 {
            log::debug!(target: "system", "OSC feedback: resent {count} rows ({reason})");
        }
        self.tr_plain(&format!("resent {count} rows ({reason})"));
        count
    }

    /// The mode changed (input thread, `_on_mode_changed`).
    pub fn mode_changed(&self) {
        let mut s = lock(&self.state);
        if !s.running {
            return;
        }
        if s.settings.resend_mode {
            self.resend_in(&mut s, "mode change");
        } else {
            self.tr_plain("mode change: no resend (Resend on mode change is Off)");
        }
    }

    // ---- The sync address ----

    /// Any thread, no side effects: `address` is the sync address (`is_sync_address`).
    pub fn is_sync_address(&self, address: &str) -> bool {
        let s = lock(&self.state);
        if !s.held.sync_enabled {
            return false;
        }
        let sync = s.held.sync_address.trim();
        // OSC addresses match without regard to case.
        !sync.is_empty()
            && gremlin_core::pytext::casefold(address.trim())
                == gremlin_core::pytext::casefold(sync)
    }

    /// Any thread (the OSC manager, first for every message): true when `address` is the
    /// sync address; the message is consumed and, while a profile runs, every row is sent
    /// again on the input thread (`handle_incoming`).
    pub fn handle_incoming(&self, address: &str, peer: Option<SocketAddr>) -> bool {
        if !self.is_sync_address(address) {
            return false;
        }
        let running = lock(&self.state).running;
        let key = OscOpts {
            key: Some("sync"),
            ..OscOpts::default()
        };
        if running {
            self.tr(&format!("sync {address}: resend asked"), key);
            self.request_sync(peer);
        } else {
            self.tr(
                &format!("sync {address}: not running (no resend)"),
                OscOpts {
                    blocked: true,
                    ..key
                },
            );
        }
        true
    }

    /// `request_sync`: a resend on the input thread; one that gets there after Stop is
    /// skipped ("resend skipped (...): not running").
    fn request_sync(&self, peer: Option<SocketAddr>) {
        let weak = self.me.clone();
        (self.post)(Box::new(move || {
            let Some(feedback) = weak.upgrade() else {
                return;
            };
            let who = peer.map_or_else(
                || "an unknown sender".to_owned(),
                |p| format!("{}:{}", p.ip(), p.port()),
            );
            feedback.resend_all(&format!("sync from {who}"));
        }));
    }
}

// ---- The app's sources ------------------------------------------------------------------

/// The engine's mode and Run state: (mode name, Some(paused) while a Run is on, else None).
pub type RunState = Arc<dyn Fn() -> (String, Option<bool>) + Send + Sync>;

/// The sources as the test-mode app has them (the Logical Device with its labels from its
/// module file, `LogicalDevice::with_labels`).
pub struct AppFeedbackSources {
    pub run: RunState,
    pub vjoy: Arc<dyn VJoyReader>,
    pub logical: LogicalDevice,
    pub osc: Weak<AppOscHost>,
}

impl FeedbackSources for AppFeedbackSources {
    fn mode(&self) -> String {
        (self.run)().0
    }

    fn vjoy(&self, device: u32, input_type: InputType, input: u32) -> InputValue {
        self.vjoy.vjoy_value(device, input_type, input)
    }

    /// `_logical`: `by_uid(key)`, else `device[key]` (the label).
    fn logical(&self, key: &str) -> Option<InputValue> {
        let (input_type, id) = match self.logical.controls().iter().find(|c| c.uid == key) {
            Some(control) => (control.input_type, control.id),
            None => self.logical.by_label(key)?,
        };
        self.logical.value(input_type, id)
    }

    fn osc_input(&self, key: &str) -> Option<(String, InputValue)> {
        self.osc.upgrade()?.feedback_input(key)
    }

    fn paused(&self) -> Option<bool> {
        (self.run)().1
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_python() {
        assert_eq!(float_or(Some(&Json::String("1_0.5".into())), 0.0), 10.5);
        let source = Source {
            kind: "vjoy".into(),
            device: Some("\u{ff11}".into()),
            input: Some("1_0".into()),
            action: None,
        };
        assert_eq!(vjoy_numbers(&source), Some((1, 10)));
    }
}
