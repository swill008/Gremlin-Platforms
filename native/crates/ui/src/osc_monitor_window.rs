// SPDX-License-Identifier: GPL-3.0-only

//! The OSC Monitor's list and the Home OSC card's line, and the Add window's Listening text
//! (09 S138 D-09-OSC-MONITOR, D-09-OSC-CARD-LINE, D-09-OSC-FILE point 4). Moved from
//! `gremlin/ui/osc_monitor_model.py`, `osc_card_status.py` and `osc_settings_info.py`.
//!
//! No Qt. The traffic itself (the last 200 messages, its listeners), the OSC runtime (holding
//! OSC's port open, the listen state), the Allowed senders file and the trace stay with
//! their owners in Python until the OSC core is the program's (stage H/J); these rules reach
//! them through [`MonitorBackend`], [`CardBackend`] and [`InfoBackend`].
//!
//! Entries cross as JSON (`Entry::from_json`): `{"seq", "time", "utc_offset", "direction",
//! "address", "args": [[tag, ...]...], "peer", "matched": []}`. An argument is `["b", bool]`,
//! `["i", int]` (64 bit), `["f", "<repr of the float>"]`, `["s", text]`, `["y", length,
//! float-of-the-bytes or null]` or `["o", str(value)]` (any other Python value).

use std::sync::{Arc, Mutex};

use gremlin_core::control::fmt_g;
use gremlin_core::pytext::{casefold, is_space, strip};
use gremlin_core::search_tags;
use serde_json::{json, Value};

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;
/// The messages the traffic log keeps (`osc_traffic.LIMIT`).
pub const LIMIT: usize = 200;
/// The matched text of a row no input took.
pub const NO_INPUT: &str = "no input";
/// What the runtime notes as the matched input of a message from a sender not on the
/// allow-list (`gremlin.osc.BLOCKED`, S160).
pub const BLOCKED: &str = "blocked";

/// The roles, in the order of their ids (`UserRole + 1 + index`).
pub const ROLES: [&str; 10] = [
    "time",
    "direction",
    "address",
    "values",
    "peer",
    "matched",
    "noInput",
    "hoverText",
    "blocked",
    "senderHost",
];

/// The role id of a role name.
pub fn role_id(name: &str) -> Option<i32> {
    ROLES
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// One message value, as the Python entry holds it.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// A bytes value: its length and `float(value)` when Python can make one.
    Bytes(usize, Option<f64>),
    /// Any other Python value, as `str(value)`.
    Other(String),
}

/// One OSC message of the traffic log.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub seq: u64,
    pub time: f64,
    /// Seconds east of UTC at `time` (`time.localtime(time).tm_gmtoff`).
    pub utc_offset: i64,
    pub outgoing: bool,
    pub address: String,
    pub args: Vec<Arg>,
    pub peer: String,
    pub matched: Vec<String>,
}

impl Entry {
    /// An entry from its JSON text (module doc); `None` when it isn't one.
    pub fn from_json(text: &str) -> Option<Entry> {
        entry_of(&gremlin_core::pyjson::parse(text).ok()?)
    }
}

fn entry_of(v: &Value) -> Option<Entry> {
    let args = v["args"].as_array()?.iter().filter_map(arg_of).collect();
    Some(Entry {
        seq: v["seq"].as_u64()?,
        time: v["time"].as_f64()?,
        utc_offset: v["utc_offset"].as_i64().unwrap_or(0),
        outgoing: v["direction"].as_str() == Some("out"),
        address: v["address"].as_str()?.to_owned(),
        args,
        peer: v["peer"].as_str().unwrap_or("").to_owned(),
        matched: v["matched"]
            .as_array()?
            .iter()
            .filter_map(|m| m.as_str().map(str::to_owned))
            .collect(),
    })
}

fn arg_of(v: &Value) -> Option<Arg> {
    let items = v.as_array()?;
    let text = |i: usize| items.get(i).and_then(Value::as_str);
    Some(match items.first()?.as_str()? {
        "b" => Arg::Bool(items.get(1)?.as_bool()?),
        "i" => Arg::Int(items.get(1)?.as_i64()?),
        "f" => Arg::Float(text(1)?.parse().ok()?),
        "s" => Arg::Str(text(1)?.to_owned()),
        "y" => Arg::Bytes(
            items.get(1)?.as_u64()? as usize,
            text(2).and_then(|t| t.parse().ok()),
        ),
        _ => Arg::Other(text(1)?.to_owned()),
    })
}

/// Python `f"{value:g}"`: `fmt_g` with the sign of a negative zero.
fn g(value: f64) -> String {
    if value == 0.0 && value.is_sign_negative() {
        "-0".to_owned()
    } else {
        fmt_g(value)
    }
}

/// `_value_text`.
pub fn value_text(arg: &Arg) -> String {
    match arg {
        Arg::Bool(true) => "true".to_owned(),
        Arg::Bool(false) => "false".to_owned(),
        Arg::Int(n) => n.to_string(),
        Arg::Float(f) => g(*f),
        Arg::Bytes(len, _) => format!("<{len} bytes>"),
        Arg::Str(s) | Arg::Other(s) => s.clone(),
    }
}

/// `values_text`.
pub fn values_text(args: &[Arg]) -> String {
    args.iter().map(value_text).collect::<Vec<_>>().join(", ")
}

/// `time_text`: "HH:MM:SS.mmm" in local time (the offset is Python's own).
pub fn time_text(stamp: f64, utc_offset: i64) -> String {
    let whole = stamp.floor();
    let local = whole as i64 + utc_offset;
    let day = local.rem_euclid(86_400);
    // Python: `int((stamp % 1) * 1000)`; `%` keeps the sign of the divisor, so it is the
    // fraction above the floor.
    let millis = ((stamp - whole) * 1000.0) as i64;
    format!(
        "{:02}:{:02}:{:02}.{millis:03}",
        day / 3600,
        day % 3600 / 60,
        day % 60
    )
}

/// `is_blocked`: an incoming message refused by the sender allow-list (S160).
pub fn is_blocked(entry: &Entry) -> bool {
    !entry.outgoing && entry.matched.len() == 1 && entry.matched[0] == BLOCKED
}

/// `peer_host`: the sender's host from the peer text "host:port" ("" for outgoing).
pub fn peer_host(entry: &Entry) -> String {
    if entry.outgoing {
        return String::new();
    }
    match entry.peer.rsplit_once(':') {
        Some((host, _)) => host.to_owned(),
        None => entry.peer.clone(),
    }
}

/// `hover_text`: everything the columns may cut short, in full.
pub fn hover_text(entry: &Entry) -> String {
    let mut lines = vec![entry.address.clone()];
    let values = values_text(&entry.args);
    if !values.is_empty() {
        lines.push(format!("Values: {values}"));
    }
    if !entry.peer.is_empty() {
        let way = if entry.outgoing { "To" } else { "From" };
        lines.push(format!("{way}: {}", entry.peer));
    }
    if !entry.outgoing {
        lines.push(format!("Input: {}", matched_or(entry, NO_INPUT)));
    }
    lines.join("\n")
}

fn matched_or(entry: &Entry, none: &str) -> String {
    if entry.matched.is_empty() {
        none.to_owned()
    } else {
        entry.matched.join(", ")
    }
}

/// `add_settings`: the Add window's settings for a message no input matched, as the
/// `QVariantMap` QML gets.
pub fn add_settings(entry: &Entry) -> Value {
    let mut settings = json!({
        "address": entry.address,
        "mode": "button",
        "cmd_mode": "message",
        "data": [],
        "source": 0,
        "range_min": 0.0,
        "range_max": 1.0,
        "trigger": null,
        "delay_ms": null,
        "values": values_text(&entry.args),
    });
    let Some(first) = entry.args.first() else {
        return settings;
    };
    let value = match first {
        Arg::Str(_) => {
            settings["cmd_mode"] = json!("data");
            settings["data"] = Value::Array(
                entry
                    .args
                    .iter()
                    .filter_map(|a| match a {
                        Arg::Str(s) => Some(json!(s)),
                        _ => None,
                    })
                    .collect(),
            );
            return settings;
        }
        Arg::Bool(b) => f64::from(u8::from(*b)),
        Arg::Int(n) => *n as f64,
        Arg::Float(f) => *f,
        Arg::Bytes(_, Some(f)) => *f,
        Arg::Bytes(_, None) | Arg::Other(_) => return settings,
    };
    if value == 0.0 || value == 1.0 || value.abs() > 1.0 {
        return settings;
    }
    settings["mode"] = json!("axis");
    if value < 0.0 {
        settings["range_min"] = json!(-1.0);
    }
    settings
}

/// What the Monitor needs from its owners in Python.
pub trait MonitorBackend: Send + Sync {
    /// `osc_traffic.recent()`: the messages kept, oldest first.
    fn recent(&self) -> Vec<Entry>;
    /// Starts (true) or stops delivering each new message to the models.
    fn listen(&self, on: bool);
    /// `OscRuntime().hold_open(token)`: OSC's port stays open (a runtime that can't load is
    /// told once to the trace and the call does nothing).
    fn hold_open(&self, token: &str);
    /// `OscRuntime().release_open(token)`.
    fn release_open(&self, token: &str);
    /// A message dropped while paused: the rate-limited trace line.
    fn paused_note(&self, address: &str);
    /// `osc_traffic.clear()`.
    fn clear(&self);
    /// `osc_option.add_sender(host)`: "" when added or already there, else why.
    fn allow_sender(&self, host: &str) -> String;
}

static MONITOR_BACKEND: Mutex<Option<Arc<dyn MonitorBackend>>> = Mutex::new(None);

/// Installs the Monitor's backend (replaces an earlier one).
pub fn set_monitor_backend(backend: Arc<dyn MonitorBackend>) {
    *MONITOR_BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed Monitor backend, if any.
pub fn monitor_backend() -> Option<Arc<dyn MonitorBackend>> {
    MONITOR_BACKEND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// A cell of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Bool(bool),
}

/// One change to the shown rows after a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The oldest message was dropped and it was the first row.
    RemoveHead,
    /// The new message shows as the last row.
    Insert(Entry),
}

/// `OscMonitorModel`'s state: the messages held, the ones shown and the controls.
#[derive(Debug, Clone)]
pub struct Monitor {
    all: Vec<Entry>,
    shown: Vec<Entry>,
    paused: bool,
    filter: String,
    show_out: bool,
    active: bool,
    token: String,
}

impl Monitor {
    /// `token` names this model to OSC's port holder (`osc-monitor-<id>`).
    pub fn new(token: String) -> Monitor {
        Monitor {
            all: Vec::new(),
            shown: Vec::new(),
            paused: false,
            filter: String::new(),
            show_out: true,
            active: false,
            token,
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }
    pub fn row_count(&self) -> usize {
        self.shown.len()
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn filter_text(&self) -> &str {
        &self.filter
    }
    pub fn show_outgoing(&self) -> bool {
        self.show_out
    }
    pub fn count(&self) -> usize {
        self.shown.len()
    }

    /// `_role`.
    pub fn role(entry: &Entry, name: &str) -> Option<Cell> {
        let text = |s: String| Some(Cell::Text(s));
        match name {
            "time" => text(time_text(entry.time, entry.utc_offset)),
            "direction" => text(if entry.outgoing { "out" } else { "in" }.to_owned()),
            "address" => text(entry.address.clone()),
            "values" => text(values_text(&entry.args)),
            "peer" => text(entry.peer.clone()),
            "noInput" => Some(Cell::Bool(!entry.outgoing && entry.matched.is_empty())),
            "blocked" => Some(Cell::Bool(is_blocked(entry))),
            "senderHost" => text(peer_host(entry)),
            "hoverText" => text(hover_text(entry)),
            "matched" if entry.outgoing => text(String::new()),
            "matched" => text(matched_or(entry, NO_INPUT)),
            _ => None,
        }
    }

    /// `data`: a cell of a shown row.
    pub fn data(&self, row: usize, role: i32) -> Option<Cell> {
        let name = ROLES.get(usize::try_from(role - USER_ROLE - 1).ok()?)?;
        Self::role(self.shown.get(row)?, name)
    }

    /// `_wanted`: whether an entry shows under Show outgoing and the filter.
    pub fn wanted(&self, entry: &Entry) -> bool {
        if !self.show_out && entry.outgoing {
            return false;
        }
        let search = search_tags::split(&self.filter);
        if search.is_blank() {
            return true;
        }
        let hay = [
            entry.address.clone(),
            values_text(&entry.args),
            entry.peer.clone(),
            entry.matched.join(", "),
        ]
        .join(" ");
        search.tags_in(&hay) && casefold(&hay).contains(&casefold(strip(&search.text)))
    }

    /// `_rebuild`: the shown rows again from every message held.
    pub fn rebuild(&mut self) {
        self.shown = self
            .all
            .iter()
            .filter(|e| self.wanted(e))
            .cloned()
            .collect();
    }

    /// Switching on or off (`_set_active`): the change, `None` when nothing changes.
    /// On: the traffic log's messages become the held ones (the caller rebuilds).
    pub fn set_active(&mut self, on: bool, recent: impl FnOnce() -> Vec<Entry>) -> bool {
        if on == self.active {
            return false;
        }
        self.active = on;
        if on {
            self.all = recent();
        }
        true
    }

    /// `_set_paused`: whether it changed.
    pub fn set_paused(&mut self, on: bool) -> bool {
        let changed = on != self.paused;
        self.paused = on;
        changed
    }

    /// `_set_filter`: whether it changed (the caller rebuilds).
    pub fn set_filter(&mut self, text: &str) -> bool {
        let changed = text != self.filter;
        if changed {
            self.filter = text.to_owned();
        }
        changed
    }

    /// `_set_show_out`: whether it changed (the caller rebuilds).
    pub fn set_show_outgoing(&mut self, on: bool) -> bool {
        let changed = on != self.show_out;
        self.show_out = on;
        changed
    }

    /// `clear`: nothing held (the caller rebuilds).
    pub fn forget_all(&mut self) {
        self.all.clear();
    }

    /// `_on_note`: keeps a message and says what the shown rows must do, in order; `None`
    /// while paused (the message is dropped).
    pub fn note(&mut self, entry: Entry) -> Option<Vec<Step>> {
        if self.paused {
            return None;
        }
        self.all.push(entry.clone());
        let mut steps = Vec::new();
        if self.all.len() > LIMIT {
            let gone = self.all.remove(0);
            if self.shown.first().is_some_and(|e| e.seq == gone.seq) {
                steps.push(Step::RemoveHead);
            }
        }
        if self.wanted(&entry) {
            steps.push(Step::Insert(entry));
        }
        Some(steps)
    }

    /// Applies one step to the shown rows; the row it took.
    pub fn apply(&mut self, step: Step) -> usize {
        match step {
            Step::RemoveHead => {
                if !self.shown.is_empty() {
                    self.shown.remove(0);
                }
                0
            }
            Step::Insert(entry) => {
                self.shown.push(entry);
                self.shown.len() - 1
            }
        }
    }

    /// `addSettings(row)`: `{}` for any row that isn't a "no input" one.
    pub fn add_settings(&self, row: i32) -> Value {
        let Some(entry) = usize::try_from(row).ok().and_then(|r| self.shown.get(r)) else {
            return json!({});
        };
        if entry.outgoing || !entry.matched.is_empty() {
            return json!({});
        }
        add_settings(entry)
    }
}

// ---- the Home OSC card's line -----------------------------------------------------------

/// Back to "Listening on ..." this long after the last message (ms).
pub const BACK_MS: u64 = 3000;
/// During a flood the line changes at most this often (ms; the newest shows).
pub const THROTTLE_MS: u64 = 250;
/// A first value longer than this is cut with "…".
pub const VALUE_CHARS: usize = 40;
/// The host that means every address.
pub const ALL_ADDRESSES: &str = "0.0.0.0";
pub const CLOSED_OFF: &str = "Not listening (Listen for OSC messages is off)";
pub const CLOSED: &str = "Not listening yet";

/// `OscRuntime.listenInfo()` as the card reads it; the port and reason as their texts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListenInfo {
    pub state: Option<String>,
    pub host: String,
    pub port: String,
    pub reason: Option<String>,
}

impl ListenInfo {
    /// From the JSON the backend sends (`state`, `host`, `port`, `reason`; texts or null).
    pub fn from_json(text: &str) -> ListenInfo {
        let v: Value = gremlin_core::pyjson::parse(text).unwrap_or(Value::Null);
        let get = |k: &str| v[k].as_str().map(str::to_owned);
        ListenInfo {
            state: get("state"),
            host: get("host").unwrap_or_default(),
            port: get("port").unwrap_or_default(),
            reason: get("reason"),
        }
    }
}

/// `listen_text`: the line and whether it warns.
pub fn listen_text(info: &ListenInfo) -> (String, bool) {
    match info.state.as_deref() {
        Some("listening") => {
            if info.host.is_empty() || info.host == ALL_ADDRESSES {
                (
                    format!("Listening on all addresses, port {}", info.port),
                    false,
                )
            } else {
                (format!("Listening on {}:{}", info.host, info.port), false)
            }
        }
        Some("failed") => {
            let why = info
                .reason
                .as_deref()
                .filter(|r| !r.is_empty())
                .unwrap_or("unknown error");
            (format!("Server not started: {why}"), true)
        }
        _ if info.reason.as_deref() == Some("off") => (CLOSED_OFF.to_owned(), false),
        _ => (CLOSED.to_owned(), false),
    }
}

/// The first value of a message as the card shows it.
#[derive(Debug, Clone, PartialEq)]
pub enum First {
    Float(f64),
    Bytes(usize),
    /// `str(value)` of any other value.
    Text(String),
}

/// The first value from its tagged JSON (`osc_first_value_json`): `["f", "<repr>"]`,
/// `["y", length]` or `["t", text]`; `None` for "" (no value).
pub fn parse_first(text: &str) -> Option<First> {
    let v: Value = gremlin_core::pyjson::parse(text).ok()?;
    let items = v.as_array()?;
    match items.first()?.as_str()? {
        "f" => items.get(1)?.as_str()?.parse().ok().map(First::Float),
        "y" => Some(First::Bytes(items.get(1)?.as_u64()? as usize)),
        _ => Some(First::Text(items.get(1)?.as_str()?.to_owned())),
    }
}

/// `_first_value`; `None` is no value.
pub fn first_value(value: Option<&First>) -> String {
    let text = match value {
        None => return String::new(),
        Some(First::Float(f)) => g(*f),
        Some(First::Bytes(n)) => format!("<{n} bytes>"),
        Some(First::Text(t)) => t.clone(),
    };
    if text.chars().count() <= VALUE_CHARS {
        text
    } else {
        let cut: String = text.chars().take(VALUE_CHARS).collect();
        format!("{cut}…")
    }
}

/// `message_text`: "From <sender ip>: <address> <first value>" (the sender `None` is "?").
pub fn message_text(address: &str, value: Option<&First>, sender: Option<&str>) -> String {
    let line = format!(
        "From {}: {address} {}",
        sender.unwrap_or("?"),
        first_value(value)
    );
    line.trim_end_matches(is_space).to_owned()
}

/// What the card's model must do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Start (restart) the back-to-listening timer.
    StartBack,
    /// Start the throttle timer, in ms.
    StartThrottle(u64),
    /// Stop the throttle timer: the line just changed at once, so a timer already due (its
    /// call queued behind the messages) must not show a second line within 250 ms (S176).
    StopThrottle,
    /// Stop both timers.
    StopTimers,
}

/// `OscCardStatus`'s rules; times are monotonic seconds.
#[derive(Debug, Clone, Default)]
pub struct CardStatus {
    text: String,
    warn: bool,
    listen: (String, bool),
    showing_message: bool,
    pending: Option<String>,
    shown_at: Option<f64>,
    throttle_active: bool,
}

impl CardStatus {
    pub fn new() -> CardStatus {
        CardStatus::default()
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn warn(&self) -> bool {
        self.warn
    }

    /// `_set`: whether the shown line changed.
    fn set(&mut self, text: &str, warn: bool) -> bool {
        let changed = (text, warn) != (self.text.as_str(), self.warn);
        if changed {
            self.text = text.to_owned();
            self.warn = warn;
        }
        changed
    }

    fn stop_message(&mut self, out: &mut Vec<Effect>) {
        self.showing_message = false;
        self.pending = None;
        self.throttle_active = false;
        out.push(Effect::StopTimers);
    }

    /// `_on_listen`: the listen state changed (or the start). Returns whether the line
    /// changed and the timer effects.
    pub fn on_listen(&mut self, info: &ListenInfo) -> (bool, Vec<Effect>) {
        self.listen = listen_text(info);
        let mut out = Vec::new();
        if self.listen.0.starts_with("Listening") && self.showing_message {
            return (false, out);
        }
        // Not open: that shows at once, over any message.
        self.stop_message(&mut out);
        let (text, warn) = self.listen.clone();
        (self.set(&text, warn), out)
    }

    /// `_on_message`: a message arrived at `now` (monotonic seconds).
    pub fn on_message(&mut self, text: String, now: f64) -> (bool, Vec<Effect>) {
        self.pending = Some(text);
        self.showing_message = true;
        let mut out = vec![Effect::StartBack];
        let wait = self
            .shown_at
            .map_or(0.0, |at| at + THROTTLE_MS as f64 / 1000.0 - now);
        if wait <= 0.0 {
            if self.throttle_active {
                self.throttle_active = false;
                out.push(Effect::StopThrottle);
            }
            return (self.flush(now), out);
        }
        if !self.throttle_active {
            self.throttle_active = true;
            out.push(Effect::StartThrottle(((wait * 1000.0) as u64).max(1)));
        }
        (false, out)
    }

    /// `_flush`: the throttle timer ran out (or at once): the pending message shows.
    pub fn flush(&mut self, now: f64) -> bool {
        let Some(text) = self.pending.take() else {
            return false;
        };
        self.shown_at = Some(now);
        self.set(&text, false)
    }

    /// The throttle timer ran out.
    pub fn throttle_done(&mut self, now: f64) -> bool {
        self.throttle_active = false;
        self.flush(now)
    }

    /// `_back_to_listening`.
    pub fn back_to_listening(&mut self) -> (bool, Vec<Effect>) {
        let mut out = Vec::new();
        self.stop_message(&mut out);
        let (text, warn) = self.listen.clone();
        (self.set(&text, warn), out)
    }
}

/// What the card needs from the OSC runtime in Python.
pub trait CardBackend: Send + Sync {
    /// `OscRuntime().listenInfo()`.
    fn listen_info(&self) -> ListenInfo;
}

static CARD_BACKEND: Mutex<Option<Arc<dyn CardBackend>>> = Mutex::new(None);

/// Installs the card's backend (replaces an earlier one).
pub fn set_card_backend(backend: Arc<dyn CardBackend>) {
    *CARD_BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed card backend, if any.
pub fn card_backend() -> Option<Arc<dyn CardBackend>> {
    CARD_BACKEND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

// ---- the Add window's Listening text ----------------------------------------------------

pub const ALL_ADDRESSES_TEXT: &str = "All addresses on this PC";

/// The server settings and Targets list of OSC's file (`osc_device_file`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub host: String,
    pub enabled: bool,
    /// `str(server.get("port"))` ("None" when missing).
    pub port: String,
    pub output_enabled: bool,
    /// Each target as "name host:port".
    pub targets: Vec<String>,
}

impl Settings {
    /// From the JSON the backend sends (`host`, `enabled`, `port`, `output_enabled`,
    /// `targets`).
    pub fn from_json(text: &str) -> Settings {
        let v: Value = gremlin_core::pyjson::parse(text).unwrap_or(Value::Null);
        Settings {
            host: v["host"].as_str().unwrap_or("").to_owned(),
            enabled: v["enabled"].as_bool().unwrap_or(false),
            port: v["port"].as_str().unwrap_or("None").to_owned(),
            output_enabled: v["output_enabled"].as_bool().unwrap_or(false),
            targets: v["targets"]
                .as_array()
                .map(|t| {
                    t.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// `OscSettingsInfo.summary`.
pub fn summary(s: &Settings) -> String {
    let host = strip(&s.host);
    let host = if host.is_empty() {
        ALL_ADDRESSES_TEXT
    } else {
        host
    };
    let targets = s.targets.join(", ");
    format!(
        "OSC enabled: {}\nInput host: {host}\nInput port: {}\nOSC output: {}\nTargets: {}\n\nSend the OSC packet to the input host and port.",
        if s.enabled { "Yes" } else { "No" },
        s.port,
        if s.output_enabled { "On" } else { "Off" },
        if targets.is_empty() { "none" } else { &targets },
    )
}

/// What the Add window needs from OSC's file in Python.
pub trait InfoBackend: Send + Sync {
    /// `read_server()` and `read_targets()`.
    fn settings(&self) -> Settings;
}

static INFO_BACKEND: Mutex<Option<Arc<dyn InfoBackend>>> = Mutex::new(None);

/// Installs the Add window's backend (replaces an earlier one).
pub fn set_info_backend(backend: Arc<dyn InfoBackend>) {
    *INFO_BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed Add window backend, if any.
pub fn info_backend() -> Option<Arc<dyn InfoBackend>> {
    INFO_BACKEND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[cfg(test)]
mod tests;
