// SPDX-License-Identifier: GPL-3.0-only

//! OSC in the test-mode app: the input rows of OSC's module file and the host the OSC
//! manager (`gremlin_os_win::osc_manager`) calls for each message (Python `gremlin/osc.py`
//! `OscRuntime._apply` and what hangs off it, `gremlin/osc_rows.py` `OscRows`).
//!
//! In test mode nothing listens on the network (13 S32), so no message arrives by itself and
//! the control API has no call that injects one; the host is the same code the real program
//! runs, and the tests drive `OscManager::dispatch` with a fake message. What an OSC input
//! does is all here:
//!
//! - the rows ([`OscRows`]): the file's inputs with their settings, and `matches` /
//!   `answered_by` (`OscRows.matches`, `answered_by`);
//! - `_apply`: button (press, release, auto-release pulse, held per address), Change, data
//!   and trigger inputs, axes (scaled, deadzone, invert), encoders (format, step, clamp,
//!   acceleration, pulses), as events on the input thread;
//! - the OSC state conditions, scripts and macros read (`input_cache.OscState`), the live
//!   values and last addresses (`_note_live`), the recorders (`_record`);
//! - Stop's releases (`release_held`), a macro step's `play` and Send Test (`send_test`).
//!
//! A Run started on the input thread ([`AppOscHost::set_input_thread`]) applies each
//! message there, queued in arrival order (`_on_input`); the live values, last addresses and
//! Listen are noted on the manager's thread (`_on_main`).
//!
//! Differences from Python: events go to the input thread through a sink the engine gives
//! ([`AppOscHost::set_sink`]; on the input thread the engine's sink hands them to the wiring
//! at once, `InputThread::deliver_now`, as Python's emit there does). Recorders are called on
//! the thread that made the event, not carried to a main thread; during Stop the engine collects them instead
//! ([`AppOscHost::collect_begin`]) and runs them through the wiring before it stops. There
//! are no Qt signals: the live value is read with [`AppOscHost::live`]. Feedback's sync
//! address is answered by [`crate::osc_feedback`] ([`AppOscHost::set_feedback`]); the
//! Monitor's traffic is noted by the manager, listener and sender (`osc_traffic`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::input_thread::InputThread;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::notices::{Notice, NoticeHub, Origin};
use gremlin_core::osc::{self, norm_text, norm_value, Norm, Pattern, Value};
use gremlin_core::profile_xml::Profile;
use gremlin_core::run_scope::{HostTimer, TimerHost};
use gremlin_core::sync::lock;
use gremlin_core::trace::{OscArea, OscOpts, Tracer};
use gremlin_os_win::osc_manager::{OscHost, OscRow};
use gremlin_os_win::osc_net::OscServerSettings;
use serde_json::Value as Json;

/// Most encoder ticks one turn plays (`MAX_ENC_TICKS`).
const MAX_ENC_TICKS: i64 = 32;
/// Encoder acceleration window (`ENC_ACCEL_WINDOW_S`) and ceiling (`ENC_ACCEL_MAX`).
const ENC_ACCEL_WINDOW_S: f64 = 0.1;
const ENC_ACCEL_MAX: f64 = 8.0;
/// The longest auto-release delay (`parse_delay_ms`).
const MAX_DELAY_MS: i64 = 10_000;

// ---- Rows ------------------------------------------------------------------------------

/// One OSC input (`osc_rows.OscRow`).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub uid: String,
    pub input_type: InputType,
    pub id: u32,
    pub label: String,
    pub mode: String,
    pub cmd_mode: String,
    pub data: Vec<String>,
    pub source: usize,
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
    pub is_pattern: bool,
}

impl Row {
    /// `osc.input_name`: "OSC Axis 3".
    pub fn name(&self) -> String {
        let kind = if self.input_type == InputType::JoystickAxis {
            "Axis"
        } else {
            "Button"
        };
        format!("OSC {kind} {}", self.id)
    }

    fn for_manager(&self) -> OscRow {
        OscRow {
            uid: self.uid.clone(),
            name: self.name(),
            is_axis: self.input_type == InputType::JoystickAxis,
            is_encoder: self.mode == "encoder",
            is_pattern: self.is_pattern,
            label: self.label.clone(),
            wants: self.data.join(" "),
        }
    }

    /// `state_key`: per address for a pattern input (any case), once for an exact one.
    fn state_key(&self, address: &str) -> Key {
        if self.is_pattern {
            (
                self.uid.clone(),
                gremlin_core::pytext::casefold(address.trim()),
            )
        } else {
            (self.uid.clone(), String::new())
        }
    }
}

/// Where a message's state is kept: the input's uid and, for a pattern input, the address.
type Key = (String, String);

/// A message without a value, or with an empty one, as the trace shows it.
const NO_VALUE: &str = "(empty)";

/// A received value as text.
fn text_of(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Int64(n) => n.to_string(),
        Value::Rgba(n) => n.to_string(),
        Value::Float(n) => f64::from(*n).to_string(),
        Value::Double(n) => n.to_string(),
        Value::Str(s) => s.clone(),
        Value::True => "True".to_owned(),
        Value::False => "False".to_owned(),
        Value::Nil => NO_VALUE.to_owned(),
        other => format!("{other:?}"),
    }
}

fn json_f64(value: &Json) -> Option<f64> {
    match value {
        Json::Number(n) => n.as_f64(),
        Json::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// OSC's inputs as `OscRows.load_dict` loads them, with their settings.
#[derive(Clone, Debug, Default)]
pub struct OscRows {
    rows: Vec<Row>,
    /// Exact addresses by `casefold`, in file order.
    exact: BTreeMap<String, Vec<usize>>,
    patterns: Vec<(Pattern, usize)>,
}

impl OscRows {
    /// The module file's `"inputs"` (`gremlin_core::osc_rows` decides which entries load and
    /// their type and number; the settings come from the same entries).
    pub fn load(doc: &Json) -> Self {
        let Some(entries) = doc.get("inputs") else {
            return Self::default();
        };
        let loaded = gremlin_core::osc_rows::load_inputs(entries);
        let skipped: BTreeSet<usize> = loaded.skipped.iter().map(|(place, _)| *place).collect();
        let kept = entries
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(place, _)| !skipped.contains(place))
            .map(|(_, entry)| entry);
        let mut rows = Vec::new();
        for (number, (input, entry)) in loaded.rows.iter().zip(kept).enumerate() {
            let get = |key: &str| entry.get(key);
            let text = |key: &str, default: &str| {
                get(key)
                    .and_then(Json::as_str)
                    .unwrap_or(default)
                    .to_owned()
            };
            let float = |key: &str, default: f64| get(key).and_then(json_f64).unwrap_or(default);
            let deadzone = match get("deadzone").and_then(Json::as_array).map(Vec::as_slice) {
                Some([low, high]) => (json_f64(low).unwrap_or(0.0), json_f64(high).unwrap_or(0.0)),
                _ => (0.0, 0.0),
            };
            let default_mode = if input.input_type == InputType::JoystickAxis {
                "axis"
            } else {
                "button"
            };
            rows.push(Row {
                uid: input
                    .uid_text()
                    .map_or_else(|| format!("row-{number}"), str::to_owned),
                input_type: input.input_type,
                id: u32::try_from(input.id).unwrap_or(0),
                label: input.address.clone(),
                mode: text("mode", default_mode),
                cmd_mode: text("cmd_mode", "message"),
                data: get("data")
                    .and_then(Json::as_array)
                    .map(|items| items.iter().map(gremlin_core::py_repr::value_str).collect())
                    .unwrap_or_default(),
                source: get("source")
                    .and_then(Json::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0),
                range_min: float("range_min", 0.0),
                range_max: float("range_max", 1.0),
                trigger: get("trigger").and_then(Json::as_bool),
                delay_ms: get("delay_ms").and_then(Json::as_i64),
                enc_format: text("enc_format", "auto"),
                enc_step: float("enc_step", 0.05),
                enc_output: text("enc_output", "axis"),
                invert: get("invert").and_then(Json::as_bool).unwrap_or(false),
                deadzone,
                enc_accel: text("enc_accel", "off"),
                is_pattern: osc::is_pattern(&input.address),
            });
        }
        Self::from_rows(rows)
    }

    /// The rows indexed (`_reindex`).
    pub fn from_rows(rows: Vec<Row>) -> Self {
        let mut exact: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut patterns = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if row.is_pattern {
                if let Ok(pattern) = Pattern::compile(&row.label) {
                    patterns.push((pattern, index));
                }
            } else {
                exact
                    .entry(gremlin_core::pytext::casefold(&row.label))
                    .or_default()
                    .push(index);
            }
        }
        Self {
            rows,
            exact,
            patterns,
        }
    }

    /// Every input, in OSC's order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn by_uid(&self, uid: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.uid == uid)
    }

    /// `by_number`.
    pub fn by_number(&self, input_type: InputType, id: u32) -> Option<&Row> {
        self.rows
            .iter()
            .find(|r| r.input_type == input_type && r.id == id)
    }

    fn wanted(row: &Row, values: &[Norm]) -> bool {
        row.cmd_mode != "data"
            || row.data.iter().map(|d| norm_text(d)).collect::<Vec<_>>() == values
    }

    /// `OscRows.matches` (S147, S148): exact-address rows win; only when none answers do
    /// pattern rows (all that match). An incoming address that is itself a pattern reaches
    /// exact rows only. A "data" row also needs the message's values to equal its data.
    pub fn matches(&self, address: &str, args: &[Value]) -> Vec<&Row> {
        let text = address.trim();
        let values: Vec<Norm> = args.iter().map(norm_value).collect();
        if osc::is_pattern(text) {
            let Ok(pattern) = Pattern::compile(text) else {
                return Vec::new();
            };
            if !osc::check(text, true).is_empty() {
                return Vec::new();
            }
            return self
                .exact
                .iter()
                .filter(|(key, _)| pattern.matches(&gremlin_core::pytext::lower(key)))
                .flat_map(|(_, group)| group)
                .map(|&i| &self.rows[i])
                .filter(|row| Self::wanted(row, &values))
                .collect();
        }
        let found: Vec<&Row> = self
            .exact
            .get(&gremlin_core::pytext::casefold(text))
            .into_iter()
            .flatten()
            .map(|&i| &self.rows[i])
            .filter(|row| Self::wanted(row, &values))
            .collect();
        if !found.is_empty() {
            return found;
        }
        self.patterns
            .iter()
            .filter(|(pattern, _)| pattern.matches(text))
            .map(|(_, i)| &self.rows[*i])
            .filter(|row| Self::wanted(row, &values))
            .collect()
    }

    /// `answered_by`: rows (exact or pattern) whose address answers this one, whatever the
    /// data.
    pub fn answered_by(&self, address: &str) -> Vec<&Row> {
        let text = address.trim();
        self.exact
            .get(&gremlin_core::pytext::casefold(text))
            .into_iter()
            .flatten()
            .map(|&i| &self.rows[i])
            .chain(
                self.patterns
                    .iter()
                    .filter(|(pattern, _)| pattern.matches(text))
                    .map(|(_, i)| &self.rows[*i]),
            )
            .collect()
    }
}

// ---- Maths (osc.py, axis_shaping.py) -------------------------------------------------------

/// `scale_axis`: value from [low, high] to -1..1, clamped.
fn scale_axis(value: f64, low: f64, high: f64) -> f64 {
    if high == low {
        return 0.0;
    }
    ((value - low) / (high - low) * 2.0 - 1.0).clamp(-1.0, 1.0)
}

/// `axis_shaping.deadzone`.
fn deadzone(value: f64, low: f64, low_center: f64, high_center: f64, high: f64) -> f64 {
    if value >= 0.0 {
        ((value - high_center) / (high - high_center).abs().max(0.01)).clamp(0.0, 1.0)
    } else {
        ((value - low_center) / (low - low_center).abs().max(0.01)).clamp(-1.0, 0.0)
    }
}

/// `shape_axis` / `axis_shaping.shape`: the centre deadzone, then Invert.
fn shape_axis(row: &Row, value: f64) -> f64 {
    let (low, high) = row.deadzone;
    let shaped = if low != 0.0 || high != 0.0 {
        deadzone(value, -1.0, low, high, 1.0)
    } else {
        value
    };
    if row.invert {
        -shaped
    } else {
        shaped
    }
}

/// `encoder_turn`: steps turned (+ clockwise) for a format.
fn encoder_turn(format: &str, value: f64) -> f64 {
    if format == "direction" {
        if value == 0.0 {
            -1.0
        } else {
            1.0
        }
    } else {
        value
    }
}

fn accel_factor(name: &str) -> f64 {
    match name {
        "low" => 0.5,
        "medium" => 1.0,
        "high" => 2.0,
        _ => 0.0,
    }
}

/// `parse_delay_ms` of a number: whole milliseconds, 0..=10000.
fn clamp_delay(ms: i64) -> u64 {
    u64::try_from(ms.clamp(0, MAX_DELAY_MS)).unwrap_or(0)
}

/// Python's `format(value, "g")` (six significant digits).
pub(crate) fn g(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return if value.is_nan() {
            "nan".to_owned()
        } else if value.is_infinite() {
            if value < 0.0 { "-inf" } else { "inf" }.to_owned()
        } else {
            "0".to_owned()
        };
    }
    let exponent = value.abs().log10().floor();
    if !(-4.0..6.0).contains(&exponent) {
        let text = format!("{value:.5e}");
        let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
        let mantissa = if mantissa.contains('.') {
            mantissa.trim_end_matches('0').trim_end_matches('.')
        } else {
            mantissa
        };
        let exp: i32 = exp.parse().unwrap_or(0);
        return format!(
            "{mantissa}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        );
    }
    let decimals = usize::try_from((5.0 - exponent) as i64).unwrap_or(0);
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

// ---- The host ----------------------------------------------------------------------------

/// What a recorder hears (`_record`'s kind and value).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recorded {
    Button(bool),
    Axis(f64),
}

/// A recorder: (uid, what happened). Macro Record is the user in Python.
pub type Recorder = Arc<dyn Fn(&str, Recorded) + Send + Sync>;

/// An input's last value (`_note_live`).
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    /// The value at its source; None for no value.
    pub value: Option<String>,
    pub axis: Option<f64>,
    pub pressed: Option<bool>,
    pub last_seen: Duration,
    pub synthetic: bool,
}

/// What a state key last held for Change (`_last`).
#[derive(Clone, Debug, PartialEq)]
enum Last {
    Num(f64),
    Text(String),
}

struct Timer {
    generation: u64,
    handle: Box<dyn HostTimer>,
}

#[derive(Default)]
struct State {
    running: bool,
    timers: BTreeMap<Key, Timer>,
    next_generation: u64,
    last: BTreeMap<Key, Last>,
    /// Buttons pressed and not yet released: state key -> the mode pressed in.
    held: BTreeMap<Key, String>,
    last_address: BTreeMap<String, String>,
    enc_format: BTreeMap<Key, String>,
    enc_value: BTreeMap<Key, f64>,
    enc_pending: BTreeMap<Key, i64>,
    enc_ticks: BTreeMap<String, VecDeque<(f64, f64)>>,
    live: BTreeMap<String, Live>,
    pressed_since: BTreeSet<String>,
    /// `input_cache.OscState`: the last value of each input by uid.
    buttons: BTreeMap<String, bool>,
    axes: BTreeMap<String, f64>,
    recorders: Vec<(u64, Recorder)>,
    next_recorder: u64,
}

impl State {
    /// `_reset_state`: Run-time input state dropped without any event.
    fn reset(&mut self) {
        self.enc_pending.clear();
        for (_, timer) in std::mem::take(&mut self.timers) {
            timer.handle.cancel();
        }
        self.held.clear();
        self.last.clear();
        self.enc_format.clear();
        self.enc_value.clear();
        self.enc_ticks.clear();
    }
}

struct Inner {
    rows: OscRows,
    settings: OscServerSettings,
    uses_osc: bool,
    state: State,
}

/// Events made, and what the recorders are told, collected under the lock and sent after it.
#[derive(Default)]
struct Out {
    events: Vec<Event>,
    records: Vec<(String, Recorded)>,
    /// Made on the Run's thread by a message or an auto-release (`_on_input`, a timer there):
    /// to the wiring at once, as Python's emit there is direct. A macro's play and Send Test
    /// are queued (`_playRequested`).
    now: bool,
}

/// Hands one event on.
type Deliver = Arc<dyn Fn(Event) + Send + Sync>;

/// Where events go.
enum Sink {
    None,
    Deliver(Arc<dyn Fn(Event) + Send + Sync>),
    Collect(Vec<Event>),
}

/// Where the host reads OSC's module file (None: no readable file).
pub type DocSource = Arc<dyn Fn() -> Option<Json> + Send + Sync>;

/// Hears every packet (`OscRuntime().incoming`): address, data, sender.
pub type Incoming = Arc<dyn Fn(&str, &[Value], SocketAddr) + Send + Sync>;

/// Dropping it ends the subscription ([`AppOscHost::subscribe_incoming`]).
#[must_use = "dropping the guard unsubscribes"]
pub struct IncomingGuard {
    host: Weak<AppOscHost>,
    id: u64,
}

impl Drop for IncomingGuard {
    fn drop(&mut self) {
        if let Some(host) = self.host.upgrade() {
            lock(&host.incoming).retain(|(id, _)| *id != self.id);
        }
    }
}

/// The host the OSC manager calls (see the module docs).
pub struct AppOscHost {
    me: Weak<AppOscHost>,
    source: DocSource,
    /// Where the inputs are read from when the program has OSC's page open on them: what is on
    /// the page, saved or not (09 S141, S172a). None: `source` gives them too.
    rows_source: Mutex<Option<DocSource>>,
    mode: Arc<dyn Fn() -> String + Send + Sync>,
    timers: Arc<dyn TimerHost>,
    clock: Arc<dyn Clock>,
    tracer: Tracer,
    sink: Mutex<Sink>,
    inner: Mutex<Inner>,
    /// OSC Feedback, which answers the sync address (`osc_feedback.handle_incoming`).
    feedback: Mutex<Weak<crate::osc_feedback::OscFeedback>>,
    /// The Run's thread: a Run started there gets each message's inputs part there
    /// (`input_thread.call(self._on_input, ...)`); None: everything on the caller.
    input: Mutex<Option<InputThread<Event>>>,
    /// Where a message's or an auto-release's events go when made (`Out::now`); None: the
    /// sink.
    sink_now: Mutex<Option<Deliver>>,
    /// The `incoming` subscribers (`OscRuntime().incoming.connect`), by id.
    incoming: Mutex<Vec<(u64, Incoming)>>,
    next_incoming: AtomicU64,
    /// Where an error to show goes (`showError`); None until the program sets it.
    notices: Mutex<Option<Arc<dyn NoticeHub>>>,
}

impl AppOscHost {
    /// `source`: OSC's module file; `mode`: the current mode's name; `timers`: where the
    /// auto-release waits (the input thread).
    pub fn new(
        source: DocSource,
        mode: Arc<dyn Fn() -> String + Send + Sync>,
        timers: Arc<dyn TimerHost>,
        tracer: Tracer,
    ) -> Arc<Self> {
        let clock = timers.clock();
        let host = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            source,
            rows_source: Mutex::new(None),
            mode,
            timers,
            clock,
            tracer,
            sink: Mutex::new(Sink::None),
            feedback: Mutex::new(Weak::new()),
            input: Mutex::new(None),
            sink_now: Mutex::new(None),
            incoming: Mutex::new(Vec::new()),
            next_incoming: AtomicU64::new(0),
            notices: Mutex::new(None),
            inner: Mutex::new(Inner {
                rows: OscRows::default(),
                settings: OscServerSettings::default(),
                uses_osc: false,
                state: State::default(),
            }),
        });
        host.reload();
        host
    }

    /// Reads OSC's module file again: the rows and the server settings.
    pub fn reload(&self) {
        let doc = (self.source)();
        let page = lock(&self.rows_source).clone();
        // The page gone (it can't be read any more): the file's rows.
        let rows = page
            .and_then(|read| read())
            .or_else(|| doc.clone())
            .as_ref()
            .map(OscRows::load)
            .unwrap_or_default();
        let settings = doc
            .as_ref()
            .and_then(|d| d.as_object())
            .map(|doc| {
                OscServerSettings::from_module(&gremlin_core::stores::ModuleFile {
                    doc: doc.clone(),
                })
            })
            .unwrap_or_default();
        let mut inner = lock(&self.inner);
        inner.rows = rows;
        inner.settings = settings;
    }

    /// Reads the inputs from what the OSC page holds from now on, not from the file on disk
    /// (the server settings still come from the file).
    #[cfg_attr(not(feature = "qt"), allow(dead_code, reason = "the Qt program (J3)"))]
    pub fn set_rows_source(&self, source: DocSource) {
        *lock(&self.rows_source) = Some(source);
        self.reload();
    }

    /// The hub an error to show goes to (`ui_signal.showError`, osc.py:755, 1026).
    #[cfg_attr(not(feature = "qt"), allow(dead_code, reason = "the Qt program (J3)"))]
    pub fn set_notices(&self, notices: Arc<dyn NoticeHub>) {
        *lock(&self.notices) = Some(notices);
    }

    /// The Run's thread, where a Run started on it applies each message's inputs
    /// (`OscRuntime._on_input`, 06 S100).
    pub fn set_input_thread(&self, input: InputThread<Event>) {
        *lock(&self.input) = Some(input);
    }

    /// Where the events a message or an auto-release makes go (the engine: the input
    /// thread's `deliver_now`, to the wiring at once there); unset, they go to the sink.
    /// A macro's play and Send Test always go to the sink (queued, `_playRequested`).
    pub fn set_sink_now(&self, deliver: Arc<dyn Fn(Event) + Send + Sync>) {
        *lock(&self.sink_now) = Some(deliver);
    }

    /// Where the events go (the engine's input thread).
    pub fn set_sink(&self, deliver: Arc<dyn Fn(Event) + Send + Sync>) {
        *lock(&self.sink) = Sink::Deliver(deliver);
    }

    /// Events are collected, not sent, until [`collect_end`](Self::collect_end): Stop runs
    /// them through the wiring itself.
    pub fn collect_begin(&self) {
        let mut sink = lock(&self.sink);
        if let Sink::Deliver(_) | Sink::None = &*sink {
            // The deliver function is kept by the engine; collecting needs none.
            *sink = Sink::Collect(Vec::new());
        }
    }

    /// The events collected since `collect_begin`; sending resumes through `deliver`.
    pub fn collect_end(&self, deliver: Arc<dyn Fn(Event) + Send + Sync>) -> Vec<Event> {
        let mut sink = lock(&self.sink);
        let events = match std::mem::replace(&mut *sink, Sink::Deliver(deliver)) {
            Sink::Collect(events) => events,
            _ => Vec::new(),
        };
        drop(sink);
        events
    }

    /// Inputs held now (the Stop line counts them).
    #[cfg(test)]
    pub fn held_count_now(&self) -> usize {
        OscHost::held_count(self)
    }

    /// Stop's first stage (`release_held`): every held button gets its release.
    pub fn release_held_events(&self) {
        OscHost::release_held(self);
    }

    /// The profile has a binding or Assign Hardware link on an OSC input
    /// (`osc.profile_uses_osc`), set when a Run starts.
    pub fn set_uses_osc(&self, uses: bool) {
        lock(&self.inner).uses_osc = uses;
    }

    /// Where a sync message goes (`osc_feedback.handle_incoming`).
    pub fn set_feedback(&self, feedback: &Arc<crate::osc_feedback::OscFeedback>) {
        *lock(&self.feedback) = Arc::downgrade(feedback);
    }

    /// A Feedback source's OSC input by uid, else the first row its address reaches
    /// (`osc_feedback._osc_row`): its name and the Run's last value, neutral before any
    /// (`_osc_input`); None when it's gone.
    pub fn feedback_input(&self, key: &str) -> Option<(String, InputValue)> {
        let inner = lock(&self.inner);
        let row = inner
            .rows
            .by_uid(key)
            .or_else(|| inner.rows.matches(key, &[]).into_iter().next())?;
        let value = if row.input_type == InputType::JoystickAxis {
            InputValue::Axis(inner.state.axes.get(&row.uid).copied().unwrap_or(0.0))
        } else {
            InputValue::Button(inner.state.buttons.get(&row.uid).copied().unwrap_or(false))
        };
        Some((row.name(), value))
    }

    /// The rows now.
    pub fn rows(&self) -> OscRows {
        lock(&self.inner).rows.clone()
    }

    /// Run start (`OscRuntime.start`): state a recording made without a Run doesn't carry
    /// into it.
    pub fn run_started(&self) {
        // OSC trace and log limits count anew (D-09-OSC-TRACE; `trace.osc_reset()`).
        self.tracer.osc_reset();
        let mut inner = lock(&self.inner);
        if !inner.state.running {
            inner.state.reset();
        }
        inner.state.running = true;
    }

    /// `OscState.axis(number)`: by the input's number now (a renumbered input keeps its uid).
    pub fn axis_by_number(&self, number: u32) -> f64 {
        let inner = lock(&self.inner);
        inner
            .rows
            .by_number(InputType::JoystickAxis, number)
            .and_then(|row| inner.state.axes.get(&row.uid).copied())
            .unwrap_or(0.0)
    }

    /// `OscState.button(number)`.
    pub fn button_by_number(&self, number: u32) -> bool {
        let inner = lock(&self.inner);
        inner
            .rows
            .by_number(InputType::JoystickButton, number)
            .and_then(|row| inner.state.buttons.get(&row.uid).copied())
            .unwrap_or(false)
    }
}

#[allow(
    dead_code,
    reason = "the Monitor and Macro Record are not in the app yet; tests drive them"
)]
impl AppOscHost {
    /// `live(uid)`.
    pub fn live(&self, uid: &str) -> Option<Live> {
        lock(&self.inner).state.live.get(uid).cloned()
    }

    /// `last_address(uid)`.
    pub fn last_address(&self, uid: &str) -> Option<String> {
        lock(&self.inner).state.last_address.get(uid).cloned()
    }

    /// `take_press(uid)`: pressed (not by Send Test) since the last call; clears the mark.
    pub fn take_press(&self, uid: &str) -> bool {
        lock(&self.inner).state.pressed_since.remove(uid)
    }

    /// `reset_live`.
    pub fn reset_live(&self) {
        let mut inner = lock(&self.inner);
        inner.state.pressed_since.clear();
        inner.state.last_address.clear();
        inner.state.live.clear();
    }

    /// `incoming.connect`: `hear` is called for every packet, on the receiving thread, with
    /// no lock held. The guard disconnects (`incoming.disconnect`).
    pub fn subscribe_incoming(&self, hear: Incoming) -> IncomingGuard {
        let id = self.next_incoming.fetch_add(1, Ordering::Relaxed) + 1;
        lock(&self.incoming).push((id, hear));
        IncomingGuard {
            host: self.me.clone(),
            id,
        }
    }

    /// `add_recorder`: the callback hears every OSC input event, with or without a Run.
    /// Returns an id for [`remove_recorder`](Self::remove_recorder).
    pub fn add_recorder(&self, recorder: Recorder) -> u64 {
        let mut inner = lock(&self.inner);
        inner.state.next_recorder += 1;
        let id = inner.state.next_recorder;
        inner.state.recorders.push((id, recorder));
        id
    }

    /// Some recorder is registered.
    pub fn has_recorders(&self) -> bool {
        !lock(&self.inner).state.recorders.is_empty()
    }

    /// `remove_recorder`: with the last one gone and no Run, what recording alone started
    /// (pulses, held buttons) ends quietly.
    pub fn remove_recorder(&self, id: u64) {
        let mut inner = lock(&self.inner);
        inner.state.recorders.retain(|(i, _)| *i != id);
        if inner.state.recorders.is_empty() && !inner.state.running {
            inner.state.reset();
        }
    }
}

impl AppOscHost {
    // ---- Sending what a call made, after its lock ----

    fn flush(&self, out: Out) {
        if !out.records.is_empty() {
            let recorders: Vec<Recorder> = lock(&self.inner)
                .state
                .recorders
                .iter()
                .map(|(_, r)| Arc::clone(r))
                .collect();
            for (uid, what) in &out.records {
                for recorder in &recorders {
                    recorder(uid, *what);
                }
            }
        }
        let now = if out.now {
            lock(&self.sink_now).clone()
        } else {
            None
        };
        for event in out.events {
            let deliver = {
                let mut sink = lock(&self.sink);
                match &mut *sink {
                    Sink::Collect(events) => {
                        events.push(event);
                        continue;
                    }
                    Sink::Deliver(deliver) => now.clone().unwrap_or_else(|| Arc::clone(deliver)),
                    Sink::None => continue,
                }
            };
            deliver(event);
        }
    }

    // ---- Trace ----

    fn trace(&self, text: impl FnOnce() -> String, rate: bool, blocked: bool, key: &str) {
        if self.tracer.osc_on(OscArea::Inputs) {
            self.tracer.osc(
                OscArea::Inputs,
                &text(),
                OscOpts {
                    blocked,
                    rate,
                    key: Some(key),
                    ..OscOpts::default()
                },
            );
        }
    }

    fn not_running(&self, row: &Row) {
        self.trace(
            || format!("{}: not running (no event)", row.name()),
            false,
            true,
            &row.uid,
        );
    }

    // ---- The Run's input state (D-09-OSC-INPUT) ----

    fn event(&self, row: &Row, value: InputValue, mode: &str, synthetic: bool) -> Event {
        let (event_type, identifier) = (row.input_type, InputId::Index(row.id));
        let mut event = Event::new(event_type, identifier, UUID_OSC, value);
        event.mode = mode.to_owned();
        event.synthetic = synthetic;
        event
    }

    fn record(inner: &mut Inner, out: &mut Out, row: &Row, what: Recorded) {
        if !inner.state.recorders.is_empty() {
            out.records.push((row.uid.clone(), what));
        }
    }

    fn send_button(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        pressed: bool,
        mode: &str,
        synthetic: bool,
    ) {
        inner.state.buttons.insert(row.uid.clone(), pressed);
        self.trace(
            || {
                format!(
                    "event {} {}{}",
                    row.name(),
                    if pressed { "pressed" } else { "released" },
                    if synthetic { " (played)" } else { "" }
                )
            },
            true,
            false,
            &format!("{} event", row.uid),
        );
        out.events
            .push(self.event(row, InputValue::Button(pressed), mode, synthetic));
    }

    fn send_axis(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        value: f64,
        mode: &str,
        synthetic: bool,
    ) {
        inner.state.axes.insert(row.uid.clone(), value);
        self.trace(
            || {
                format!(
                    "event {} value {}{}",
                    row.name(),
                    g(value),
                    if synthetic { " (played)" } else { "" }
                )
            },
            true,
            false,
            &format!("{} event", row.uid),
        );
        out.events
            .push(self.event(row, InputValue::Axis(value), mode, synthetic));
    }

    fn emit_button(&self, inner: &mut Inner, out: &mut Out, row: &Row, pressed: bool, mode: &str) {
        Self::record(inner, out, row, Recorded::Button(pressed));
        if !inner.state.running {
            self.not_running(row);
            return;
        }
        self.send_button(inner, out, row, pressed, mode, false);
    }

    fn emit_axis(&self, inner: &mut Inner, out: &mut Out, row: &Row, value: f64, mode: &str) {
        Self::record(inner, out, row, Recorded::Axis(value));
        if !inner.state.running {
            self.not_running(row);
            return;
        }
        self.send_axis(inner, out, row, value, mode, false);
    }

    /// `_button`: one address presses or releases the input. A pattern input is pressed while
    /// any of its addresses is (OR, S147).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors Python _button / _encoder"
    )]
    fn button(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        key: &Key,
        address: &str,
        pressed: bool,
        mode: &str,
    ) {
        let others = inner.state.held.keys().any(|k| k.0 == row.uid && k != key);
        if pressed {
            inner.state.held.insert(key.clone(), mode.to_owned());
        } else {
            inner.state.held.remove(key);
        }
        if !others && row.mode != "encoder" {
            Self::note_button(inner, &row.uid, pressed);
        }
        if others {
            self.trace(
                || {
                    format!(
                        "{}: {address} {}, another address still holds it (no event)",
                        row.name(),
                        if pressed { "pressed" } else { "released" }
                    )
                },
                true,
                false,
                &format!("{} hold", row.uid),
            );
            return;
        }
        self.emit_button(inner, out, row, pressed, mode);
    }

    /// A button's live pressed state follows the button itself, not only the messages: an
    /// auto-release (its wait ran out) and Stop letting go of a held button read Released
    /// again on the row (S141, S40a), and a message noted before an older one was applied
    /// ends as the button is. Last seen stays the last message's; an encoder's pulses
    /// leave it alone (its row never tints).
    fn note_button(inner: &mut Inner, uid: &str, pressed: bool) {
        if let Some(live) = inner
            .state
            .live
            .get_mut(uid)
            .filter(|l| l.pressed.is_some())
        {
            live.pressed = Some(pressed);
        }
    }

    fn cancel_release(inner: &mut Inner, key: &Key) {
        if let Some(timer) = inner.state.timers.remove(key) {
            timer.handle.cancel();
        }
    }

    fn delay_of(inner: &Inner, row: &Row) -> Duration {
        let ms = match row.delay_ms {
            Some(ms) => clamp_delay(ms),
            None => u64::from(inner.settings.autorelease_delay_ms).min(MAX_DELAY_MS as u64),
        };
        Duration::from_millis(ms)
    }

    /// `_pulse`: press, then release after the input's delay; a new press restarts the wait.
    fn pulse(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        key: &Key,
        address: &str,
        mode: &str,
    ) {
        self.button(inner, out, row, key, address, true, mode);
        Self::cancel_release(inner, key);
        let delay = Self::delay_of(inner, row);
        inner.state.next_generation += 1;
        let generation = inner.state.next_generation;
        let (me, uid, key_owned) = (self.me.clone(), row.uid.clone(), key.clone());
        let (address_owned, mode_owned) = (address.to_owned(), mode.to_owned());
        let handle = self.timers.schedule(
            "OSC auto-release",
            delay,
            Box::new(move || {
                if let Some(host) = me.upgrade() {
                    host.release_due(&uid, &key_owned, generation, &address_owned, &mode_owned);
                }
            }),
        );
        inner
            .state
            .timers
            .insert(key.clone(), Timer { generation, handle });
    }

    /// `_release` / `_release_locked`: the wait is over.
    fn release_due(&self, uid: &str, key: &Key, generation: u64, address: &str, mode: &str) {
        let mut out = Out {
            now: true,
            ..Out::default()
        };
        {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            if inner.state.timers.get(key).map(|t| t.generation) != Some(generation) {
                return;
            }
            // Its own wait has run out: only the entry goes.
            inner.state.timers.remove(key);
            let Some(row) = inner.rows.by_uid(uid).cloned() else {
                return;
            };
            self.button(inner, &mut out, &row, key, address, false, mode);
            // An encoder's queued ticks: one more press + release each.
            let pending = inner.state.enc_pending.get(key).copied().unwrap_or(0);
            if pending > 0 {
                inner.state.enc_pending.insert(key.clone(), pending - 1);
                self.pulse(inner, &mut out, &row, key, address, mode);
            } else {
                inner.state.enc_pending.remove(key);
            }
        }
        self.flush(out);
    }

    fn accel(&self, inner: &mut Inner, row: &Row, ticks: f64) -> f64 {
        let factor = accel_factor(&row.enc_accel);
        if factor <= 0.0 {
            return 1.0;
        }
        let now = self.clock.monotonic().as_secs_f64();
        let recent = inner.state.enc_ticks.entry(row.uid.clone()).or_default();
        while recent
            .front()
            .is_some_and(|(at, _)| now - at > ENC_ACCEL_WINDOW_S)
        {
            recent.pop_front();
        }
        recent.push_back((now, ticks));
        let in_window: f64 = recent.iter().map(|(_, t)| t).sum();
        ENC_ACCEL_MAX.min(1.0 + factor * (in_window - 1.0).max(0.0))
    }

    /// `_encoder` (D-09-OSC-ENCODER).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors Python _button / _encoder"
    )]
    fn encoder(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        key: &Key,
        address: &str,
        value: Option<&Value>,
        mode: &str,
    ) {
        let Some(number) = value.and_then(osc::number) else {
            self.trace(
                || format!("{}: value is not a number", row.name()),
                false,
                true,
                &row.uid,
            );
            return;
        };
        let mut format = row.enc_format.clone();
        if format == "auto" {
            format = inner
                .state
                .enc_format
                .get(key)
                .cloned()
                .unwrap_or_else(|| "direction".to_owned());
            if number != 0.0 && number != 1.0 {
                format = "signed".to_owned();
            }
            inner.state.enc_format.insert(key.clone(), format.clone());
        }
        let mut turn = encoder_turn(&format, number);
        if turn == 0.0 {
            self.trace(
                || format!("{}: no turn ({format} {})", row.name(), g(number)),
                true,
                false,
                &format!("{} enc", row.uid),
            );
            return;
        }
        let accel = self.accel(inner, row, turn.abs());
        self.trace(
            || {
                format!(
                    "{}: {} ticks \u{d7}{} ({format})",
                    row.name(),
                    g(turn),
                    g(accel)
                )
            },
            true,
            false,
            &format!("{} enc", row.uid),
        );
        turn *= accel;
        if row.enc_output == "axis" {
            let moved =
                inner.state.enc_value.get(key).copied().unwrap_or(0.0) + row.enc_step * turn;
            let current = moved.clamp(-1.0, 1.0);
            inner.state.enc_value.insert(key.clone(), current);
            if current != moved {
                self.trace(
                    || format!("{}: axis stops at {} (its end)", row.name(), g(current)),
                    true,
                    false,
                    &format!("{} clamp", row.uid),
                );
            }
            let shaped = shape_axis(row, current);
            self.emit_axis(inner, out, row, shaped, mode);
            return;
        }
        if (turn > 0.0) != (row.enc_output == "pulse_cw") {
            self.trace(
                || format!("{}: turned the other way (no pulse)", row.name()),
                true,
                false,
                &format!("{} dir", row.uid),
            );
            return;
        }
        // Python's round() is half-to-even.
        let wanted = round_half_even(turn.abs()).max(1);
        let ticks = MAX_ENC_TICKS.min(wanted);
        if inner.state.timers.contains_key(key) {
            // A pulse is under way: these follow it.
            let before = inner.state.enc_pending.get(key).copied().unwrap_or(0);
            let now = MAX_ENC_TICKS.min(before + ticks);
            inner.state.enc_pending.insert(key.clone(), now);
            self.ticks_dropped(row, wanted - (now - before));
            return;
        }
        self.ticks_dropped(row, wanted - ticks);
        inner.state.enc_pending.insert(key.clone(), ticks - 1);
        self.pulse(inner, out, row, key, address, mode);
    }

    fn ticks_dropped(&self, row: &Row, dropped: i64) {
        if dropped > 0 && self.tracer.osc_on(OscArea::Inputs) {
            self.trace(
                || format!("{}: ticks dropped (most is {MAX_ENC_TICKS})", row.name()),
                false,
                true,
                &row.uid,
            );
        }
    }

    /// `_apply`: one message (received at `address`) on one input.
    fn apply_row(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        args: &[Value],
        mode: &str,
        address: &str,
    ) {
        let key = row.state_key(address);
        let value = args.get(row.source).filter(|v| !matches!(v, Value::Nil));
        if row.mode == "encoder" {
            self.encoder(inner, out, row, &key, address, value, mode);
            return;
        }
        if row.input_type == InputType::JoystickAxis {
            let Some(number) = value.and_then(osc::number) else {
                self.trace(
                    || format!("{}: value is not a number", row.name()),
                    false,
                    true,
                    &row.uid,
                );
                return;
            };
            let scaled = scale_axis(number, row.range_min, row.range_max);
            let shaped = shape_axis(row, scaled);
            self.trace(
                || {
                    format!(
                        "{}: {} \u{2192} {} \u{2192} {}",
                        row.name(),
                        g(number),
                        g(scaled),
                        g(shaped)
                    )
                },
                true,
                false,
                &format!("{} shape", row.uid),
            );
            self.emit_axis(inner, out, row, shaped, mode);
            return;
        }
        if row.cmd_mode == "data" || row.trigger == Some(true) {
            self.pulse(inner, out, row, &key, address, mode);
            return;
        }
        if row.mode == "change" {
            let current = Self::change_value(value);
            let previous = inner.state.last.insert(key.clone(), current.clone());
            if previous.as_ref() != Some(&current) {
                self.pulse(inner, out, row, &key, address, mode);
            } else {
                self.trace(
                    || {
                        let shown = match &current {
                            Last::Num(n) => g(*n),
                            Last::Text(t) => t.clone(),
                        };
                        format!("{}: {shown} unchanged (no press)", row.name())
                    },
                    true,
                    false,
                    &format!("{} change", row.uid),
                );
            }
            return;
        }
        let Some(value) = value else {
            let trigger = row.trigger.unwrap_or(inner.settings.autorelease_no_arg);
            if trigger {
                self.pulse(inner, out, row, &key, address, mode);
            } else {
                Self::cancel_release(inner, &key);
                self.button(inner, out, row, &key, address, true, mode);
            }
            return;
        };
        Self::cancel_release(inner, &key);
        let pressed = osc::is_pressed(std::slice::from_ref(value));
        self.button(inner, out, row, &key, address, pressed, mode);
    }

    /// What a Change input compares: the number, else the text, else [`NO_VALUE`].
    fn change_value(value: Option<&Value>) -> Last {
        match value {
            Some(v) => osc::number(v).map_or_else(|| Last::Text(text_of(v)), Last::Num),
            None => Last::Text(NO_VALUE.to_owned()),
        }
    }

    /// Whether a Change input presses for this message: its value differs from the last one
    /// that reached the same state key (`apply_row` does the same).
    fn change_will_press(inner: &Inner, row: &Row, value: Option<&Value>) -> bool {
        let Some(address) = inner.state.last_address.get(&row.uid) else {
            return true;
        };
        let current = Self::change_value(value);
        inner.state.last.get(&row.state_key(address)) != Some(&current)
    }

    /// `_note_live`.
    fn note_live_in(&self, inner: &mut Inner, row: &Row, args: &[Value], synthetic: bool) {
        let value = args.get(row.source).filter(|v| !matches!(v, Value::Nil));
        let mut axis = None;
        let mut pressed = None;
        if row.input_type == InputType::JoystickAxis {
            if let Some(number) = value.and_then(osc::number) {
                if row.mode != "encoder" {
                    axis = Some(scale_axis(number, row.range_min, row.range_max));
                }
            }
        } else {
            let seen = value.is_none_or(|v| osc::is_pressed(std::slice::from_ref(v)));
            // An input that pulses (Change, data, trigger) shows the button's own state, not
            // the message's: an unchanged value presses nothing. The press and its release
            // then follow it (`note_button`). Send Test shows the value it sent.
            let pulses =
                row.mode == "change" || row.cmd_mode == "data" || row.trigger == Some(true);
            let now_pressed = if row.mode == "change" && !synthetic {
                Self::change_will_press(inner, row, value)
            } else {
                seen
            };
            pressed = Some(if pulses && !synthetic {
                inner.state.held.keys().any(|k| k.0 == row.uid)
            } else {
                seen
            });
            let was = inner
                .state
                .live
                .get(&row.uid)
                .and_then(|l| l.pressed)
                .unwrap_or(false);
            if now_pressed && !was && !synthetic {
                inner.state.pressed_since.insert(row.uid.clone());
            }
        }
        inner.state.live.insert(
            row.uid.clone(),
            Live {
                value: value.map(text_of),
                axis,
                pressed,
                last_seen: self.clock.monotonic(),
                synthetic,
            },
        );
    }
}

#[allow(
    dead_code,
    reason = "the Monitor and Macro Record are not in the app yet; tests drive them"
)]
impl AppOscHost {
    // ---- Macro playback and Send Test ----

    /// `play`: a macro step plays the input (S159): kind "button" (value pressed) or "axis"
    /// (value -1..1, already shaped, as recorded). Marked synthetic, not shaped again, not
    /// recorded; only while a profile runs. Returns false when it was refused.
    pub fn play(&self, uid: &str, kind: &str, value: f64) -> bool {
        let mut out = Out::default();
        // The mode locks the engine state: read before the OSC lock, never under it.
        let mode = (self.mode)();
        let played = {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            let refused = |text: String| {
                self.trace(|| text, false, true, uid);
                false
            };
            if !inner.state.running {
                return refused(format!("macro step on {uid}: not running"));
            }
            let Some(row) = inner.rows.by_uid(uid).cloned() else {
                return refused(format!("macro step: no OSC input {uid}"));
            };
            let (live_axis, live_pressed);
            if kind == "axis" && row.input_type == InputType::JoystickAxis {
                if !value.is_finite() {
                    return refused(format!(
                        "macro step on {}: value is not a number",
                        row.name()
                    ));
                }
                let axis = value.clamp(-1.0, 1.0);
                (live_axis, live_pressed) = (Some(axis), None);
                self.note_played(inner, &row, live_axis, live_pressed);
                self.send_axis(inner, &mut out, &row, axis, &mode, true);
            } else if kind == "button" && row.input_type == InputType::JoystickButton {
                let pressed = value != 0.0;
                (live_axis, live_pressed) = (None, Some(pressed));
                self.note_played(inner, &row, live_axis, live_pressed);
                self.send_button(inner, &mut out, &row, pressed, &mode, true);
            } else {
                return refused(format!(
                    "macro step on {}: a {kind} step doesn't fit it",
                    row.name()
                ));
            }
            true
        };
        self.flush(out);
        played
    }

    fn note_played(&self, inner: &mut Inner, row: &Row, axis: Option<f64>, pressed: Option<bool>) {
        inner.state.live.insert(
            row.uid.clone(),
            Live {
                value: None,
                axis,
                pressed,
                last_seen: self.clock.monotonic(),
                synthetic: true,
            },
        );
    }

    /// `send_test`: as if the input received a message: kind "press", "release" or "value"
    /// (with `value`). The live value updates with or without a Run; the input fires only
    /// while a profile runs. True when it reached the running input.
    pub fn send_test(&self, uid: &str, kind: &str, value: f64) -> bool {
        let mut out = Out::default();
        // The mode locks the engine state: read before the OSC lock, never under it.
        let mode = (self.mode)();
        let reached = {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            let Some(row) = inner.rows.by_uid(uid).cloned() else {
                self.trace(
                    || format!("Send Test {kind} on {uid}: can't be tested"),
                    false,
                    true,
                    uid,
                );
                return false;
            };
            if !matches!(kind, "press" | "release" | "value") {
                self.trace(
                    || format!("Send Test {kind} on {uid}: can't be tested"),
                    false,
                    true,
                    uid,
                );
                return false;
            }
            let value = match kind {
                "press" => 1.0,
                "release" => 0.0,
                _ => value,
            };
            let payload = vec![Value::Double(value); row.source + 1];
            self.note_live_in(inner, &row, &payload, true);
            if !inner.state.running {
                self.trace(
                    || format!("Send Test on {}: not running (live value only)", row.name()),
                    false,
                    true,
                    uid,
                );
                return false;
            }
            let address = inner
                .state
                .last_address
                .get(&row.uid)
                .cloned()
                .unwrap_or_else(|| row.label.clone());
            let key = row.state_key(&address);
            if kind == "release"
                && row.input_type == InputType::JoystickButton
                && (row.cmd_mode == "data" || row.trigger == Some(true) || row.mode != "button")
            {
                // A pulsing input: a release only ends a held or pending press.
                Self::cancel_release(inner, &key);
                if inner.state.held.contains_key(&key) {
                    self.button(inner, &mut out, &row, &key, &address, false, &mode);
                }
            } else {
                self.apply_row(inner, &mut out, &row, &payload, &mode, &address);
            }
            true
        };
        self.flush(out);
        reached
    }
}

fn is_osc_device(device_id: &str) -> bool {
    gremlin_core::event::normalize_guid(device_id) == gremlin_core::event::normalize_guid(UUID_OSC)
}

/// `osc.profile_uses_osc`: the profile has an input item on the OSC device.
pub fn profile_uses_osc(profile: &Profile) -> bool {
    profile
        .inputs
        .iter()
        .any(|input| is_osc_device(&input.device_id))
}

/// `Profile.refresh_osc_items` and `_setup_profile`: every OSC input item takes its uid's
/// current type and number (a saved uid wins, else type and number find the row); an item
/// whose input OSC's file doesn't have is dropped. Returns how many were dropped.
pub fn refresh_osc_items(profile: &mut Profile, rows: &OscRows) -> usize {
    let before = profile.inputs.len();
    profile.inputs.retain_mut(|input| {
        if !is_osc_device(&input.device_id) {
            return true;
        }
        let found = match &input.osc_uid {
            Some(uid) => rows.by_uid(uid),
            None => {
                let number = gremlin_core::pyfloat::python_int(&input.input_id)
                    .and_then(|n| u32::try_from(n).ok());
                match (InputType::from_name(&input.input_type).ok(), number) {
                    (Some(kind), Some(number)) => rows.by_number(kind, number),
                    _ => None,
                }
            }
        };
        match found {
            Some(row) => {
                input.osc_uid = Some(row.uid.clone());
                input.input_type = row.input_type.name().to_owned();
                input.input_id = row.id.to_string();
                true
            }
            None => false,
        }
    });
    before - profile.inputs.len()
}

/// Python's `round()` of a non-negative number: half to even.
fn round_half_even(value: f64) -> i64 {
    let floor = value.floor();
    let diff = value - floor;
    let base = floor as i64;
    if diff > 0.5 || (diff == 0.5 && base % 2 != 0) {
        base + 1
    } else {
        base
    }
}

impl OscHost for AppOscHost {
    /// `showError`: "The program couldn't start the OSC listener." and a bind failure reach the window.
    fn show_error(&self, title: &str, detail: &str) {
        let hub = lock(&self.notices).clone();
        if let Some(hub) = hub {
            hub.send(
                Notice::ShowError {
                    message: title.to_owned(),
                    details: detail.to_owned(),
                },
                Origin::Rust,
            );
        }
    }

    fn incoming(&self, address: &str, args: &[Value], peer: SocketAddr) {
        let hearers: Vec<Incoming> = lock(&self.incoming)
            .iter()
            .map(|(_, h)| h.clone())
            .collect();
        for hear in hearers {
            hear(address, args, peer);
        }
    }

    fn settings(&self) -> OscServerSettings {
        lock(&self.inner).settings.clone()
    }

    fn profile_uses_osc(&self) -> bool {
        lock(&self.inner).uses_osc
    }

    fn matches(&self, address: &str, args: &[Value]) -> Vec<OscRow> {
        let inner = lock(&self.inner);
        inner
            .rows
            .matches(address, args)
            .into_iter()
            .map(Row::for_manager)
            .collect()
    }

    fn answered_by(&self, address: &str) -> Vec<OscRow> {
        let inner = lock(&self.inner);
        inner
            .rows
            .answered_by(address)
            .into_iter()
            .map(Row::for_manager)
            .collect()
    }

    fn current_mode(&self) -> String {
        (self.mode)()
    }

    fn apply(&self, row: &OscRow, args: &[Value], mode: &str, address: &str) {
        let mut out = Out {
            now: true,
            ..Out::default()
        };
        {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            let Some(row) = inner.rows.by_uid(&row.uid).cloned() else {
                return;
            };
            self.apply_row(inner, &mut out, &row, args, mode, address);
        }
        self.flush(out);
    }

    /// `osc_feedback.handle_incoming`: the sync address is Feedback's.
    fn handle_sync(&self, address: &str, _args: &[Value], peer: std::net::SocketAddr) -> bool {
        // Taken out first: Feedback is never called with the host's locks held.
        let feedback = lock(&self.feedback).upgrade();
        feedback.is_some_and(|f| f.handle_incoming(address, Some(peer)))
    }

    fn on_input_thread(&self) -> bool {
        lock(&self.input)
            .as_ref()
            .is_some_and(InputThread::is_input_thread)
    }

    fn post_inputs(&self, job: Box<dyn FnOnce() + Send>) {
        let input = lock(&self.input).clone();
        match input {
            // Dropped when the input thread has ended (quit), as Python's RuntimeError.
            Some(input) => {
                let _ = input.call(job);
            }
            None => job(),
        }
    }

    fn is_sync_address(&self, address: &str) -> bool {
        let feedback = lock(&self.feedback).upgrade();
        feedback.is_some_and(|f| f.is_sync_address(address))
    }

    fn note_matched(&self, row: &OscRow, args: &[Value], address: &str) {
        let mut guard = lock(&self.inner);
        let inner = &mut *guard;
        let Some(row) = inner.rows.by_uid(&row.uid).cloned() else {
            return;
        };
        inner
            .state
            .last_address
            .insert(row.uid.clone(), address.to_owned());
        self.note_live_in(inner, &row, args, false);
    }

    fn recording(&self) -> bool {
        !lock(&self.inner).state.recorders.is_empty()
    }

    fn held_count(&self) -> usize {
        let inner = lock(&self.inner);
        inner
            .state
            .held
            .keys()
            .map(|k| k.0.as_str())
            .collect::<BTreeSet<_>>()
            .len()
    }

    /// `release_held` / `_take_held`: auto-releases cancelled, held buttons dropped, one
    /// release per input however many addresses.
    fn release_held(&self) {
        let mut out = Out::default();
        {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            inner.state.enc_pending.clear();
            for (_, timer) in std::mem::take(&mut inner.state.timers) {
                timer.handle.cancel();
            }
            let held = std::mem::take(&mut inner.state.held);
            let mut released = BTreeSet::new();
            for ((uid, _), mode) in held {
                if !released.insert(uid.clone()) {
                    continue;
                }
                Self::note_button(inner, &uid, false);
                let Some(row) = inner.rows.by_uid(&uid).cloned() else {
                    continue;
                };
                Self::record(inner, &mut out, &row, Recorded::Button(false));
                if !inner.state.running {
                    self.not_running(&row);
                    continue;
                }
                self.send_button(inner, &mut out, &row, false, &mode, false);
            }
        }
        self.flush(out);
    }

    /// Stop: running ends, the Run's last values are dropped (`_osc_state("clear")`).
    fn run_stopped(&self) {
        let mut inner = lock(&self.inner);
        inner.state.running = false;
        inner.state.last.clear();
        inner.state.enc_format.clear();
        inner.state.enc_value.clear();
        inner.state.enc_ticks.clear();
        inner.state.axes.clear();
        inner.state.buttons.clear();
    }
}

impl AppOscHost {
    /// The bounded log line for a Condition's missing OSC input (`trace.log_limited`): 10
    /// per input per Run, then one with the note, then none until Run start.
    fn condition_missing_line(&self, uid: &str) -> Option<String> {
        let text =
            format!("Condition: OSC input {uid} is missing; the condition runs neither branch.");
        self.tracer
            .log_limited("system", &format!("condition-osc {uid}"), &text)
    }
}

/// What actions reach of OSC (`osc_persist.osc_rows()`, `OscRuntime().play`): the macro OSC
/// step and a Condition on an OSC input (09 S159).
impl gremlin_core::output::OscRuntime for AppOscHost {
    fn identifier_of_uid(&self, uid: &str) -> Option<(InputType, u32)> {
        let inner = lock(&self.inner);
        inner.rows.by_uid(uid).map(|r| (r.input_type, r.id))
    }

    fn uid_of_number(&self, input_type: InputType, id: u32) -> Option<String> {
        let inner = lock(&self.inner);
        inner.rows.by_number(input_type, id).map(|r| r.uid.clone())
    }

    /// `OscAction.__call__` (gremlin/macro.py:1010).
    fn play_step(&self, uid: Option<&str>, value: f64) -> bool {
        let row = uid.and_then(|u| lock(&self.inner).rows.by_uid(u).cloned());
        let Some(row) = row else {
            // No input chosen, or one OSC doesn't have (D-09-OSC-TRACE).
            let shown = uid.unwrap_or("(none chosen)");
            self.trace(
                || format!("macro OSC step: input {shown} is missing (not played)"),
                false,
                true,
                &format!("macro {}", uid.unwrap_or("None")),
            );
            return false;
        };
        if row.input_type == InputType::JoystickAxis {
            self.play(&row.uid, "axis", value.clamp(-1.0, 1.0))
        } else {
            self.play(&row.uid, "button", value)
        }
    }

    /// `JoystickCondition.State.get` for a missing OSC input: a bounded log line (10 per
    /// input per Run, cleared at Run start, `trace.log_limited`) and a trace line.
    fn condition_missing(&self, uid: Option<&str>) {
        let uid = uid.unwrap_or("None");
        if let Some(line) = self.condition_missing_line(uid) {
            log::warn!(target: "system", "{line}");
        }
        if self.tracer.osc_on(OscArea::Inputs) {
            self.tracer.osc(
                OscArea::Inputs,
                &format!("condition: OSC input {uid} is missing (no branch runs)"),
                OscOpts {
                    blocked: true,
                    warning: true,
                    key: Some(&format!("condition {uid}")),
                    ..OscOpts::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn norm_text_reads_python_float() {
        assert_eq!(norm_text("1_0"), Norm::Num(10.0));
        assert_eq!(norm_text("\u{ff11}"), Norm::Num(1.0));
    }
}
