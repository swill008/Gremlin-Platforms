// SPDX-License-Identifier: GPL-3.0-only

//! Control tracing (Python `gremlin/trace.py`, D-01-TRACE): while it is on, each ticked
//! control is followed from the driver (RAW) through the wiring (WIRING) to the output
//! (OUTPUT/BLOCKED), with EVENT, HIDHIDE, SCREEN SAVER, OSC, WINDOW, TIMING, RESPONSE and OUT OF
//! STEP lines. Lines go to a bounded ring the Trace tab reads and to `trace.log`.
//!
//! Tracing is always off at start and is never saved on; the ticks are saved by the
//! caller (see [`Tracer::ticks_json`]). Off, every tap costs one atomic load and no file
//! is opened. Nothing here panics into the caller. Axis lines are rate limited like the
//! Input Monitor: at most one per axis interval, the latest value in between kept and
//! written when the stick goes still. Time comes from the [`Clock`]; a device is its
//! UUID as a `u128`; control labels are built by the caller (only for a ticked control,
//! so a closure is taken). No Windows calls.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value as Json};
use time::{OffsetDateTime, UtcOffset};

use crate::clock::{Clock, SystemClock};
use crate::config::{Config, PropertyType, Value as Setting};
use crate::fingerprint::python_json_dumps_sorted;
use crate::sync::lock;
use crate::threads::TimerHandle;
use crate::trace_response::{Part as ResponsePart, Response};

// Points.
pub const RAW: &str = "RAW";
pub const WIRING: &str = "WIRING";
pub const OUTPUT: &str = "OUTPUT";
pub const BLOCKED: &str = "BLOCKED";
pub const EVENT: &str = "EVENT";
pub const HIDHIDE: &str = "HIDHIDE";
pub const SCREEN_SAVER: &str = "SCREEN SAVER";
pub const OSC: &str = "OSC";
pub const WINDOW: &str = "WINDOW";
pub const TIMING: &str = "TIMING";
pub const RESPONSE: &str = "RESPONSE";
pub const OUT_OF_STEP: &str = "OUT OF STEP";
/// The control column of the state snapshot lines.
pub const STATE: &str = "State";

/// Lines kept for the Trace tab.
pub const MAX_LINES: usize = 5000;
/// The recent-lines ring kept even with Tracing off (01 S179).
pub const RECENT_MAX: usize = 200;
/// Default seconds between axis lines (10 a second).
pub const AXIS_INTERVAL: Duration = Duration::from_millis(100);
/// What an axis rate may be: lines per second.
pub const AXIS_RATE_RANGE: (f64, f64) = (0.1, 50.0);
pub const AXIS_RATE_DEFAULT: f64 = 10.0;
pub const FILE_NAME: &str = "trace.log";
/// The Max size choices for trace.log, in MB (the first is the default).
pub const MAX_MB_CHOICES: [u32; 6] = [5, 10, 25, 50, 100, 250];
pub const MAX_MB_RANGE: (u32, u32) = (1, 1000);
pub const MAX_MB_TEXT: &str = "Max size is 1 to 1000 MB";
pub const AXIS_RATE_TEXT: &str = "Axis lines is 0.1 to 50 per second";
/// The same drop/refusal (or log line) is written at most this many times per Run.
pub const REPEAT_LIMIT: u32 = 10;
pub const OSC_REPEAT_NOTE: &str = "(repeated; further lines not shown until the next Run)";
pub const LOG_REPEAT_NOTE: &str = "(further lines like this not logged until the next Run)";
/// Counter tables are cleared when they reach this size (memory bound).
const MAX_KEYS: usize = 4096;
/// The OSC module's device id (`gremlin/modules/ids.py` `OSC`).
pub const OSC_DEVICE: u128 = 0xa7c3_e91b_4d2f_4e18_9b06_2f8c_1d5a_6e70;

/// A device: its UUID.
pub type DeviceKey = u128;

/// What kind of control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Axis,
    Button,
    Hat,
}

impl Kind {
    /// The name in the saved ticks ("axis", "button", "hat").
    pub fn key(self) -> &'static str {
        match self {
            Self::Axis => "axis",
            Self::Button => "button",
            Self::Hat => "hat",
        }
    }

    /// The word in a line ("axis", "Button", "Hat").
    pub fn text(self) -> &'static str {
        match self {
            Self::Axis => "axis",
            Self::Button => "Button",
            Self::Hat => "Hat",
        }
    }
}

/// A value a driver reports.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Axis(f64),
    Button(bool),
    /// Anything else, as the line shows it (a hat's text).
    Text(String),
}

/// The OSC areas (D-09-OSC-TRACE) in the Trace tab's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OscArea {
    Receive,
    Inputs,
    Output,
    Feedback,
    Setup,
}

impl OscArea {
    pub const ALL: [OscArea; 5] = [
        Self::Receive,
        Self::Inputs,
        Self::Output,
        Self::Feedback,
        Self::Setup,
    ];

    /// The saved name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Receive => "receive",
            Self::Inputs => "inputs",
            Self::Output => "output",
            Self::Feedback => "feedback",
            Self::Setup => "setup",
        }
    }

    /// The Trace tab's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Receive => "Receive",
            Self::Inputs => "Inputs",
            Self::Output => "Output",
            Self::Feedback => "Feedback",
            Self::Setup => "Setup and files",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key() == key)
    }
}

/// One line of the view: the ring's tuple `(stamp, control, point, detail, warning)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub stamp: String,
    pub control: String,
    pub point: String,
    pub detail: String,
    pub warning: bool,
}

/// One switchable row (Python `Category`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub ticked: bool,
}

/// The ticks of one device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ticks {
    pub axis: BTreeSet<u32>,
    pub button: BTreeSet<u32>,
    pub hat: BTreeSet<u32>,
    pub all: bool,
}

impl Ticks {
    fn set(&self, kind: Kind) -> &BTreeSet<u32> {
        match kind {
            Kind::Axis => &self.axis,
            Kind::Button => &self.button,
            Kind::Hat => &self.hat,
        }
    }

    fn set_mut(&mut self, kind: Kind) -> &mut BTreeSet<u32> {
        match kind {
            Kind::Axis => &mut self.axis,
            Kind::Button => &mut self.button,
            Kind::Hat => &mut self.hat,
        }
    }

    fn any(&self) -> bool {
        self.all || !self.axis.is_empty() || !self.button.is_empty() || !self.hat.is_empty()
    }
}

type Hook = Arc<dyn Fn() + Send + Sync>;
type Provider = Arc<dyn Fn() -> Vec<String> + Send + Sync>;
type InputKey = (DeviceKey, Kind, u32);
/// (control, point, detail, arrival, count)
type Pending = (String, String, String, Duration, u32);

thread_local! {
    /// The input being handled on this thread (Python `begin_input`).
    static CURRENT: Cell<Option<InputKey>> = const { Cell::new(None) };
}

/// Marks the input this thread is handling, so output lines can follow it.
pub fn begin_input(device: DeviceKey, kind: Kind, index: u32) {
    CURRENT.with(|c| c.set(Some((device, kind, index))));
}

pub fn end_input() {
    CURRENT.with(|c| c.set(None));
}

pub fn current_input() -> Option<(DeviceKey, Kind, u32)> {
    CURRENT.with(Cell::get)
}

/// The date line, e.g. `--- 2026-11-23 ---`.
pub fn date_line(day: &str) -> String {
    format!("--- {day} ---")
}

/// True for a date line (a line's detail, or a trace.log line).
pub fn is_date_line(text: &str) -> bool {
    let b = text.trim().as_bytes();
    b.len() == 18
        && b.starts_with(b"--- ")
        && b.ends_with(b" ---")
        && b[4..14].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// A device UUID as text (`8-4-4-4-12` lower-case hex), the key of the saved ticks.
pub fn uuid_text(id: DeviceKey) -> String {
    let h = format!("{id:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// The reverse of [`uuid_text`]; also takes braces and no dashes.
pub fn parse_uuid(text: &str) -> Option<DeviceKey> {
    let hex: String = text
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .chars()
        .filter(|c| *c != '-')
        .collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok())?
}

fn value_text(kind: Kind, value: &Value, raw_value: Option<&str>) -> String {
    match (kind, value) {
        (Kind::Axis, Value::Axis(v)) => {
            let text = format!("{v:+.3}");
            match raw_value {
                Some(raw) => format!("raw {raw}  calibrated {text}"),
                None => text,
            }
        }
        (Kind::Button, Value::Button(on)) => if *on { "pressed" } else { "released" }.to_owned(),
        (Kind::Button, Value::Axis(v)) => if *v != 0.0 { "pressed" } else { "released" }.to_owned(),
        (_, Value::Axis(v)) => v.to_string(),
        (_, Value::Button(on)) => if *on { "True" } else { "False" }.to_owned(),
        (_, Value::Text(t)) => t.clone(),
    }
}

fn between(n: u32) -> String {
    if n == 1 {
        "(1 message between)".to_owned()
    } else {
        format!("({n} messages between)")
    }
}

/// The name Python gives an output's control when the UI name is not known.
pub fn output_name(kind: Kind, index: u32) -> String {
    match kind {
        Kind::Axis => format!("axis {index}"),
        other => format!("{} {index}", other.text()),
    }
}

struct FileState {
    path: PathBuf,
    file: Option<File>,
    size: u64,
}

struct State {
    clock: Arc<dyn Clock>,
    offset: Option<UtcOffset>,
    me: Weak<Inner>,
    dir: Option<PathBuf>,
    since: Option<SystemTime>,

    ticks: HashMap<DeviceKey, Ticks>,
    oos: HashSet<DeviceKey>,
    hidhide_on: bool,
    screen_saver_on: bool,
    window_on: bool,
    timing_on: bool,
    response_parts: BTreeSet<ResponsePart>,
    osc_areas: BTreeSet<OscArea>,
    osc_device: DeviceKey,

    lines: VecDeque<Line>,
    version: u64,
    /// Lines ever added: the running number `trace.read` follows (a Clear View keeps it).
    added: u64,
    notice: String,
    recent: VecDeque<String>,
    /// Response Times lines, one entry per step with its parts (gripe 16); its own ring so it
    /// can't push window and Screen Saver Mode events out of `recent`.
    last_date: Option<String>,

    axis_rate: f64,
    axis_interval: Duration,
    axis_last: HashMap<InputKey, Duration>,
    axis_pending: HashMap<InputKey, Pending>,
    flush_timer: Option<TimerHandle>,
    osc_last: HashMap<(String, String), Duration>,
    osc_pending: HashMap<(String, String), Pending>,
    osc_repeat: HashMap<(String, String, String), u32>,
    log_counts: HashMap<(String, String), u32>,
    last_raw: HashMap<InputKey, (f64, SystemTime)>,
    last_written: HashMap<(u32, Kind, u32), (f64, SystemTime)>,

    max_bytes: u64,
    file: Option<FileState>,
    /// The settings the ticks, sizes and rates are saved in (see [`Tracer::attach_config`]).
    config: Option<Arc<Config>>,

    hooks: Vec<Hook>,
    closing_hooks: Vec<Hook>,
    providers: Vec<(String, Provider)>,
}

impl State {
    fn local(&self, t: SystemTime) -> OffsetDateTime {
        let utc = OffsetDateTime::from(t);
        match self.offset {
            Some(offset) => utc.to_offset(offset),
            None => UtcOffset::local_offset_at(utc).map_or(utc, |o| utc.to_offset(o)),
        }
    }

    /// `HH:MM:SS.mmm` in local time.
    fn stamp(&self, t: SystemTime) -> String {
        let local = self.local(t);
        let ms = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() % 1000;
        format!(
            "{:02}:{:02}:{:02}.{ms:03}",
            local.hour(),
            local.minute(),
            local.second()
        )
    }

    fn day(&self, t: SystemTime) -> String {
        let d = self.local(t).date();
        format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
    }

    fn push_line(&mut self, line: Line) {
        if self.lines.len() == MAX_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
        self.version += 1;
        self.added += 1;
    }

    /// Appends one line (Python `_add`): a date line first on a new day.
    fn add(
        &mut self,
        point: &str,
        control: &str,
        detail: &str,
        warning: bool,
        t: Option<SystemTime>,
    ) {
        let t = t.unwrap_or_else(|| self.clock.now());
        let stamp = self.stamp(t);
        let day = self.day(t);
        // Only forward: a held line stamped before midnight writes none.
        if self
            .last_date
            .as_deref()
            .is_none_or(|last| day.as_str() > last)
        {
            let text = date_line(&day);
            self.push_line(Line {
                stamp: stamp.clone(),
                control: String::new(),
                point: EVENT.to_owned(),
                detail: text.clone(),
                warning: false,
            });
            self.write_file(&text);
            self.last_date = Some(day);
        }
        let shown = if control.is_empty() { "-" } else { control };
        self.write_file(&format!("{stamp}  {shown}  {point}  {detail}"));
        self.push_line(Line {
            stamp,
            control: control.to_owned(),
            point: point.to_owned(),
            detail: detail.to_owned(),
            warning,
        });
    }

    /// The lines of a RESPONSE entry (the caller holds the state).
    fn response_texts(
        &mut self,
        part: Option<ResponsePart>,
        texts: &[String],
        places: &[String],
        warning: bool,
    ) {
        if part.map_or(!self.response_parts.is_empty(), |p| {
            self.response_parts.contains(&p)
        }) {
            for text in texts {
                self.add(RESPONSE, "Response Times", text, warning, None);
            }
            if !places.is_empty() {
                let stamp = self.stamp(self.clock.now());
                for place in places {
                    self.write_file(&format!("{stamp}  Response Times  {RESPONSE}  {place}"));
                }
                self.push_line(Line {
                    stamp,
                    control: "Response Times".to_owned(),
                    point: RESPONSE.to_owned(),
                    detail: "    Where it was stuck is in trace.log and in Save Diagnostics."
                        .to_owned(),
                    warning,
                });
            }
        }
    }

    fn event(&mut self, text: &str) {
        self.add(EVENT, "", text, false, None);
    }

    // --- the file (Python's RotatingFileHandler, one backup) ---

    fn open_file(&mut self) {
        if self.file.is_some() {
            return;
        }
        let Some(dir) = self.dir.clone() else { return };
        let path = dir.join(FILE_NAME);
        if std::fs::create_dir_all(&dir).is_err() {
            log::error!(target: "system", "Could not open the trace file");
            return;
        }
        match open_append(&path) {
            Ok((file, size)) => {
                self.file = Some(FileState {
                    path,
                    file: Some(file),
                    size,
                });
            }
            Err(error) => {
                log::error!(target: "system", "Could not open the trace file: {error}");
            }
        }
    }

    fn write_file(&mut self, text: &str) {
        let max = self.max_bytes;
        let Some(state) = self.file.as_mut() else {
            return;
        };
        // Python's rotation check adds the line's length in characters (and its newline) to
        // the file's size; its text mode writes the newline as CR LF on Windows.
        let bytes = text.chars().count() as u64 + 1;
        let written = if cfg!(windows) {
            format!("{text}\r\n")
        } else {
            format!("{text}\n")
        };
        if state.file.is_none() {
            // Reopened (append) after a clear.
            if let Ok((file, size)) = open_append(&state.path) {
                state.file = Some(file);
                state.size = size;
            }
        }
        if max > 0 && state.file.is_some() && state.size + bytes >= max {
            state.file = None;
            let older = older_path(&state.path);
            let _ = std::fs::remove_file(&older);
            let _ = std::fs::rename(&state.path, &older);
            if let Ok((file, size)) = open_append(&state.path) {
                state.file = Some(file);
                state.size = size;
            }
        }
        if let Some(file) = state.file.as_mut() {
            if file.write_all(written.as_bytes()).is_ok() {
                state.size += written.len() as u64;
            }
        }
    }

    // --- tick checks ---

    fn ticked(&self, device: DeviceKey, kind: Kind, index: u32) -> bool {
        self.ticks
            .get(&device)
            .is_some_and(|row| row.all || row.set(kind).contains(&index))
    }

    fn osc_on(&self, area: OscArea) -> bool {
        self.osc_areas.contains(&area)
    }

    // --- axis and OSC rate limits ---

    fn schedule_flush(&mut self) {
        if self.flush_timer.as_ref().is_some_and(TimerHandle::is_alive) {
            return;
        }
        let me = self.me.clone();
        self.flush_timer = Some(self.clock.call_after(
            "trace axis flush",
            AXIS_INTERVAL,
            Box::new(move || {
                if let Some(inner) = me.upgrade() {
                    inner.on_flush();
                }
            }),
        ));
    }

    fn cancel_flush(&mut self) {
        if let Some(timer) = self.flush_timer.take() {
            timer.cancel();
        }
    }

    /// Writes pending axis values: when the stick has been still for an interval (or
    /// `still` is true) and the interval since the last line passed.
    fn flush_pending(&mut self, still: bool) {
        let now = self.clock.monotonic();
        let interval = self.axis_interval;
        let keys: Vec<InputKey> = self.axis_pending.keys().copied().collect();
        for key in keys {
            let Some((control, _, detail, arrived, count)) = self.axis_pending.get(&key).cloned()
            else {
                continue;
            };
            let quiet = still || now.saturating_sub(arrived) >= AXIS_INTERVAL;
            let last = self.axis_last.get(&key).copied().unwrap_or_default();
            let mut text = if quiet {
                format!("{detail}  (last value; stick still)")
            } else if now.saturating_sub(last) >= interval {
                detail
            } else {
                continue;
            };
            if count > 1 {
                text.push_str(&format!("  ({} values between)", count - 1));
            }
            self.axis_pending.remove(&key);
            self.axis_last.insert(key, now);
            self.add(RAW, &control, &text, false, None);
        }
        let okeys: Vec<(String, String)> = self.osc_pending.keys().cloned().collect();
        for okey in okeys {
            let last = self.osc_last.get(&okey).copied().unwrap_or_default();
            if !(still || now.saturating_sub(last) >= interval) {
                continue;
            }
            let Some((control, point, mut detail, _, count)) = self.osc_pending.remove(&okey)
            else {
                continue;
            };
            if count > 1 {
                detail.push_str(&format!("  {}", between(count - 1)));
            }
            self.osc_last.insert(okey, now);
            self.add(&point, &control, &detail, false, None);
        }
    }

    /// The per-key rate (Python `_rate_limited`): None when the line is held back
    /// (counted; the next line or the flush writes it), else the text to write.
    fn rate_limited(
        &mut self,
        okey: (String, String),
        point: &str,
        control: &str,
        detail: &str,
    ) -> Option<String> {
        let now = self.clock.monotonic();
        let recent = self
            .osc_last
            .get(&okey)
            .is_some_and(|last| now.saturating_sub(*last) < self.axis_interval);
        if recent {
            let pending = self.osc_pending.get(&okey);
            if pending.is_none() && self.osc_pending.len() >= MAX_KEYS {
                return None;
            }
            let count = pending.map_or(1, |p| p.4 + 1);
            self.osc_pending.insert(
                okey,
                (
                    control.to_owned(),
                    point.to_owned(),
                    detail.to_owned(),
                    now,
                    count,
                ),
            );
            self.schedule_flush();
            return None;
        }
        let pending = self.osc_pending.remove(&okey);
        if self.osc_last.len() >= MAX_KEYS && !self.osc_last.contains_key(&okey) {
            self.osc_last.clear();
        }
        self.osc_last.insert(okey, now);
        let mut text = detail.to_owned();
        if let Some(p) = pending {
            text.push_str(&format!("  {}", between(p.4)));
        }
        Some(text)
    }

    fn osc_reset(&mut self) {
        self.osc_last.clear();
        self.osc_pending.clear();
        self.osc_repeat.clear();
        self.log_counts.clear();
    }

    /// The providers of `sections`, cloned so they are called after the lock is let go.
    fn providers_of(&self, sections: &[String]) -> Vec<(String, Option<Provider>)> {
        sections
            .iter()
            .map(|section| {
                let provider = self.providers.iter().find(|(s, _)| s == section);
                (section.clone(), provider.map(|(_, p)| p.clone()))
            })
            .collect()
    }

    /// `control` is the ticked current input's label (built by the caller with the lock
    /// free, see [`Tracer::input_label`]); none: the OSC input path.
    fn input_add(
        &mut self,
        cur: InputKey,
        point: &str,
        key: &str,
        detail: &str,
        control: Option<String>,
    ) {
        if let Some(control) = control {
            self.add(point, &control, detail, false, None);
        } else if cur.0 == self.osc_device && self.osc_on(OscArea::Inputs) {
            let control = format!(
                "OSC {} {}",
                if cur.1 == Kind::Axis {
                    "Axis"
                } else {
                    "Button"
                },
                cur.2
            );
            let okey = ("osc-out".to_owned(), key.to_owned());
            if let Some(text) = self.rate_limited(okey, point, &control, detail) {
                self.add(point, &control, &text, false, None);
            }
        }
    }
}

const CFG_SECTION: &str = "debug";
const CFG_GROUP: &str = "trace";
const CFG_TICKS: &str = "ticks";
const CFG_OOS: &str = "out-of-step";
const CFG_HIDHIDE: &str = "hidhide";
const CFG_SCREEN_SAVER: &str = "screen-saver-mode";
const CFG_OSC: &str = "osc";
const CFG_WINDOW: &str = "window";
const CFG_TIMING: &str = "timing";
const CFG_RESPONSE: &str = "response-times";
const CFG_MAX_MB: &str = "max-mb";
const CFG_AXIS_RATE: &str = "axis-rate";
const CFG_KEEP_ON: &str = "keep-on";

/// Clears [`Tracer::run_hint`] when the snapshot is done (Python's `finally`).
struct RunHintReset<'a>(&'a AtomicU8);

impl Drop for RunHintReset<'_> {
    fn drop(&mut self) {
        self.0.store(0, Ordering::SeqCst);
    }
}

fn register_keep_on(config: &Config) -> crate::Result<()> {
    config.register(
        "global",
        "trace",
        CFG_KEEP_ON,
        PropertyType::Bool,
        Setting::Bool(false),
        "Keep tracing on after a restart.",
        serde_json::Map::new(),
        false,
    )
}

/// Registers every trace setting (Python `register_options`, at start, before `purge_unused`):
/// always, a saved value too, as `purge_unused` drops what isn't registered.
pub fn register_options(config: &Config) -> crate::Result<()> {
    let none = serde_json::Map::new;
    let range = |low: Json, high: Json| {
        let mut map = serde_json::Map::new();
        map.insert("min".to_owned(), low);
        map.insert("max".to_owned(), high);
        map
    };
    let text = |name: &str, initial: &str, description: &str| {
        config.register(
            CFG_SECTION,
            CFG_GROUP,
            name,
            PropertyType::String,
            Setting::Text(initial.to_owned()),
            description,
            none(),
            false,
        )
    };
    text(CFG_TICKS, "{}", "Trace: ticked controls per device.")?;
    text(CFG_OOS, "[]", "Trace: devices with the out-of-step check.")?;
    text(CFG_HIDHIDE, "", "Trace: HidHide row ticked (on or empty).")?;
    text(
        CFG_SCREEN_SAVER,
        "",
        "Trace: Screen Saver Mode row ticked (on or empty).",
    )?;
    text(CFG_OSC, "[]", "Trace: ticked OSC areas.")?;
    text(CFG_WINDOW, "", "Trace: Window row ticked (on or empty).")?;
    text(CFG_TIMING, "", "Trace: Timing row ticked (on or empty).")?;
    text(CFG_RESPONSE, "[]", "Trace: ticked Response Times parts.")?;
    config.register(
        CFG_SECTION,
        CFG_GROUP,
        CFG_MAX_MB,
        PropertyType::Int,
        Setting::Int(i64::from(MAX_MB_CHOICES[0])),
        "Trace: trace.log max size in MB.",
        range(json!(MAX_MB_RANGE.0), json!(MAX_MB_RANGE.1)),
        false,
    )?;
    config.register(
        CFG_SECTION,
        CFG_GROUP,
        CFG_AXIS_RATE,
        PropertyType::Float,
        Setting::Float(AXIS_RATE_DEFAULT),
        "Trace: axis lines per second.",
        range(json!(AXIS_RATE_RANGE.0), json!(AXIS_RATE_RANGE.1)),
        false,
    )?;
    register_keep_on(config)
}

fn older_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".1");
    path.with_file_name(name)
}

fn open_append(path: &Path) -> std::io::Result<(File, u64)> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let size = file.metadata().map_or(0, |m| m.len());
    Ok((file, size))
}

pub(crate) struct Inner {
    enabled: AtomicBool,
    /// Tracing on and Timing ticked, for the timing hops' one atomic load.
    pub(crate) timing_flag: AtomicBool,
    pub(crate) timing: crate::trace_timing::Timing,
    /// The Response Times row (gripe 16): steps, freezes.
    response: Response,
    /// Python `run_hint`: 0 none, 1 stopped, 2 started; set while the Program section of the
    /// snapshot is written after a Profile started/stopped line. Outside the state lock: a
    /// section provider reads it.
    run_hint: AtomicU8,
    state: Mutex<State>,
}

impl Inner {
    fn on_flush(&self) {
        let mut s = lock(&self.state);
        s.flush_timer = None;
        if !self.enabled.load(Ordering::Acquire) {
            s.axis_pending.clear();
            s.osc_pending.clear();
            return;
        }
        s.flush_pending(false);
        if !s.axis_pending.is_empty() || !s.osc_pending.is_empty() {
            s.schedule_flush();
        }
    }
}

/// The tracer: one per program (see [`global`]); tests make their own with a
/// [`VirtualClock`](crate::clock::VirtualClock). Clones share the same state.
#[derive(Clone)]
pub struct Tracer {
    pub(crate) inner: Arc<Inner>,
}

impl Tracer {
    /// A tracer whose file is `dir/trace.log` (none: memory only).
    pub fn new(clock: Arc<dyn Clock>, dir: Option<PathBuf>) -> Self {
        let inner = Arc::new_cyclic(|me| Inner {
            enabled: AtomicBool::new(false),
            timing_flag: AtomicBool::new(false),
            timing: crate::trace_timing::Timing::default(),
            response: Response::new(Arc::clone(&clock)),
            run_hint: AtomicU8::new(0),
            state: Mutex::new(State {
                clock,
                offset: None,
                me: me.clone(),
                dir,
                since: None,
                ticks: HashMap::new(),
                oos: HashSet::new(),
                hidhide_on: false,
                screen_saver_on: false,
                window_on: false,
                timing_on: false,
                response_parts: BTreeSet::new(),
                osc_areas: BTreeSet::new(),
                osc_device: OSC_DEVICE,
                lines: VecDeque::new(),
                version: 0,
                added: 0,
                notice: String::new(),
                recent: VecDeque::new(),
                last_date: None,
                axis_rate: AXIS_RATE_DEFAULT,
                axis_interval: AXIS_INTERVAL,
                axis_last: HashMap::new(),
                axis_pending: HashMap::new(),
                flush_timer: None,
                osc_last: HashMap::new(),
                osc_pending: HashMap::new(),
                osc_repeat: HashMap::new(),
                log_counts: HashMap::new(),
                last_raw: HashMap::new(),
                last_written: HashMap::new(),
                max_bytes: u64::from(MAX_MB_CHOICES[0]) * 1024 * 1024,
                file: None,
                config: None,
                hooks: Vec::new(),
                closing_hooks: Vec::new(),
                providers: Vec::new(),
            }),
        });
        Self { inner }
    }

    /// Stamps in this fixed offset instead of local time (tests, or a caller that read it).
    #[must_use]
    pub fn with_offset(self, offset: UtcOffset) -> Self {
        self.state().offset = Some(offset);
        self
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        lock(&self.inner.state)
    }

    /// The clock the tracer stamps with (timers of the probes and the watch run on it).
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.state().clock.clone()
    }

    /// `HH:MM:SS.mmm` of `t` in the tracer's time zone.
    pub fn stamp_text(&self, t: SystemTime) -> String {
        self.state().stamp(t)
    }

    /// Today's date, `YYYY-MM-DD`, in the tracer's time zone.
    pub fn day_text(&self) -> String {
        let s = self.state();
        s.day(s.clock.now())
    }

    /// Tracing is on (one atomic load: the fast path of every tap).
    pub fn enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Acquire)
    }

    pub fn since(&self) -> Option<SystemTime> {
        self.state().since
    }

    fn run_hooks(&self) {
        let hooks = self.state().hooks.clone();
        for hook in hooks {
            hook();
        }
    }

    /// `callback()` runs after tracing turns on or off, or the Window or Timing row changes.
    pub fn on_change(&self, callback: impl Fn() + Send + Sync + 'static) {
        self.state().hooks.push(Arc::new(callback));
    }

    /// A hook run just before Tracing goes off, while it is still on (a last line can be
    /// written, e.g. the closing TIMING summary).
    pub fn on_closing(&self, callback: impl Fn() + Send + Sync + 'static) {
        self.state().closing_hooks.push(Arc::new(callback));
    }

    /// Turns tracing on or off (never saved). Writes an EVENT line, the state snapshot on
    /// turning on, and runs the on_change hooks.
    pub fn set_enabled(&self, on: bool) {
        if !on && self.enabled() {
            self.timing_flush();
            let hooks = self.state().closing_hooks.clone();
            for hook in hooks {
                hook();
            }
        }
        {
            let mut s = self.state();
            if on == self.enabled() {
                return;
            }
            if on {
                s.open_file();
                s.osc_reset();
                s.since = Some(s.clock.now());
                self.inner.enabled.store(true, Ordering::Release);
                s.last_date = None; // "Tracing on" starts with a date line
                s.event("Tracing on");
            } else {
                s.flush_pending(true);
                s.event("Tracing off");
                self.inner.enabled.store(false, Ordering::Release);
                s.since = None;
                s.cancel_flush();
            }
        }
        if on {
            self.write_snapshot("tracing on");
        }
        self.timing_sync();
        self.response_sync();
        self.run_hooks();
    }

    // --- state snapshot (01 S146-S150) ---

    /// A section of the state snapshot: `provider()` returns its lines. A section
    /// registered again replaces the earlier provider.
    pub fn register_snapshot(
        &self,
        section: &str,
        provider: impl Fn() -> Vec<String> + Send + Sync + 'static,
    ) {
        let mut s = self.state();
        let provider: Provider = Arc::new(provider);
        match s.providers.iter_mut().find(|(name, _)| name == section) {
            Some(slot) => slot.1 = provider,
            None => s.providers.push((section.to_owned(), provider)),
        }
    }

    /// One section's lines; a missing or panicking provider reads `<section>: not available`.
    /// Called with the state lock free: a provider may take its owner's lock or call the
    /// tracer (the Screen Saver Mode provider did both: a self-deadlock, 2026-12-13).
    fn section_lines(section: &str, provider: Option<&Provider>) -> Vec<String> {
        let Some(provider) = provider else {
            return vec![format!("{section}: not available")];
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| provider()))
            .unwrap_or_else(|_| vec![format!("{section}: not available")])
    }

    /// Python `_write_section_lines`: the `State (<reason>)` line, then each section's
    /// provider is called (lock free) and its lines are written.
    fn write_section_lines(&self, reason: &str, sections: &[String]) {
        if !self.enabled() {
            return;
        }
        let providers = {
            let mut s = self.state();
            s.add(EVENT, STATE, &format!("State ({reason})"), false, None);
            s.providers_of(sections)
        };
        for (section, provider) in providers {
            let lines = Self::section_lines(&section, provider.as_ref());
            let mut s = self.state();
            for line in lines {
                s.add(EVENT, STATE, &line, false, None);
            }
        }
    }

    /// `State (<reason>)` and every section's lines (only while tracing is on).
    pub fn write_snapshot(&self, reason: &str) {
        let sections: Vec<String> = {
            let s = self.state();
            s.providers.iter().map(|(n, _)| n.clone()).collect()
        };
        self.write_section_lines(reason, &sections);
    }

    /// A section's state changed: its lines are written again.
    pub fn snapshot_changed(&self, section: &str) {
        let known = self.state().providers.iter().any(|(n, _)| n == section);
        if known {
            self.write_section_lines(&format!("{section} changed"), &[section.to_owned()]);
        }
    }

    /// Every section's lines, one per line (Save Diagnostics' state.txt).
    pub fn snapshot_text(&self) -> String {
        let providers = {
            let s = self.state();
            let sections: Vec<String> = s.providers.iter().map(|(n, _)| n.clone()).collect();
            s.providers_of(&sections)
        };
        let mut out = String::new();
        for (section, provider) in providers {
            for line in Self::section_lines(&section, provider.as_ref()) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }

    // --- ticks ---

    pub fn ticked(&self, device: DeviceKey, kind: Kind, index: u32) -> bool {
        self.state().ticked(device, kind, index)
    }

    pub fn device_ticks(&self, device: DeviceKey) -> Ticks {
        self.state().ticks.get(&device).cloned().unwrap_or_default()
    }

    pub fn set_tick(&self, device: DeviceKey, kind: Kind, index: u32, on: bool) {
        {
            let mut s = self.state();
            let row = s.ticks.entry(device).or_default();
            if on {
                row.set_mut(kind).insert(index);
            } else {
                row.set_mut(kind).remove(&index);
                row.all = false;
            }
        }
        self.persist();
    }

    /// A device tick: all its controls on, or every tick of it off.
    pub fn set_device(&self, device: DeviceKey, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.ticks.entry(device).or_default().all = true;
            } else {
                s.ticks.remove(&device);
            }
        }
        self.persist();
    }

    pub fn ticked_devices(&self) -> Vec<DeviceKey> {
        let mut out: Vec<DeviceKey> = self
            .state()
            .ticks
            .iter()
            .filter(|(_, row)| row.any())
            .map(|(id, _)| *id)
            .collect();
        out.sort_unstable();
        out
    }

    pub fn oos_ticked(&self, device: DeviceKey) -> bool {
        self.state().oos.contains(&device)
    }

    pub fn set_oos(&self, device: DeviceKey, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.oos.insert(device);
            } else {
                s.oos.remove(&device);
            }
        }
        self.persist();
    }

    /// The ticks as the saved JSON (`debug/trace/ticks`): device UUID to
    /// `{"axis": [...], "button": [...], "hat": [...], "all": bool}`, only devices with a tick.
    pub fn ticks_json(&self) -> String {
        let s = self.state();
        let mut map = serde_json::Map::new();
        let mut ids: Vec<&DeviceKey> = s.ticks.keys().collect();
        ids.sort_unstable();
        for id in ids {
            let row = &s.ticks[id];
            if row.any() {
                map.insert(
                    uuid_text(*id),
                    json!({
                        "axis": row.axis, "button": row.button, "hat": row.hat, "all": row.all,
                    }),
                );
            }
        }
        python_json_dumps_sorted(&Json::Object(map))
    }

    /// The out-of-step devices as the saved JSON (`debug/trace/out-of-step`).
    pub fn oos_json(&self) -> String {
        let s = self.state();
        let mut ids: Vec<&DeviceKey> = s.oos.iter().collect();
        ids.sort_unstable();
        python_json_dumps_sorted(&Json::Array(
            ids.into_iter().map(|id| json!(uuid_text(*id))).collect(),
        ))
    }

    /// Reads the saved ticks (bad entries are skipped, like Python).
    pub fn load_ticks_json(&self, text: &str) {
        let mut ticks = HashMap::new();
        if let Ok(Json::Object(data)) = crate::pyjson::parse(text) {
            for (dev, row) in data {
                let (Some(id), Some(row)) = (parse_uuid(&dev), row.as_object()) else {
                    continue;
                };
                let mut entry = Ticks::default();
                for kind in [Kind::Axis, Kind::Button, Kind::Hat] {
                    if let Some(items) = row.get(kind.key()).and_then(Json::as_array) {
                        entry.set_mut(kind).extend(
                            items
                                .iter()
                                .filter_map(Json::as_u64)
                                .filter_map(|i| u32::try_from(i).ok()),
                        );
                    }
                }
                entry.all = row.get("all").and_then(Json::as_bool).unwrap_or(false);
                ticks.insert(id, entry);
            }
        }
        self.state().ticks = ticks;
    }

    /// Reads the saved out-of-step devices.
    pub fn load_oos_json(&self, text: &str) {
        let mut oos = HashSet::new();
        if let Ok(Json::Array(rows)) = crate::pyjson::parse(text) {
            oos.extend(rows.iter().filter_map(Json::as_str).filter_map(parse_uuid));
        }
        self.state().oos = oos;
    }

    // --- the switchable rows ---

    pub fn hidhide_ticked(&self) -> bool {
        self.state().hidhide_on
    }

    pub fn set_hidhide(&self, on: bool) {
        self.state().hidhide_on = on;
        self.persist();
    }

    pub fn screen_saver_ticked(&self) -> bool {
        self.state().screen_saver_on
    }

    pub fn set_screen_saver(&self, on: bool) {
        self.state().screen_saver_on = on;
        self.persist();
    }

    pub fn window_ticked(&self) -> bool {
        self.state().window_on
    }

    /// Ticks or unticks the Window row; on_change hooks run.
    pub fn set_window(&self, on: bool) {
        self.state().window_on = on;
        self.persist();
        self.run_hooks();
    }

    pub fn timing_ticked(&self) -> bool {
        self.state().timing_on
    }

    /// Ticks or unticks the Timing row; on_change hooks run.
    pub fn set_timing(&self, on: bool) {
        self.state().timing_on = on;
        self.persist();
        self.timing_sync();
        self.run_hooks();
    }

    /// The ticked Response Times parts, in order.
    pub fn response_ticked(&self) -> Vec<ResponsePart> {
        self.state().response_parts.iter().copied().collect()
    }

    pub fn set_response(&self, part: ResponsePart, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.response_parts.insert(part);
            } else {
                s.response_parts.remove(&part);
            }
        }
        self.response_sync();
        self.persist();
    }

    /// The Response Times row's tick: every part on, or all off.
    pub fn set_response_all(&self, on: bool) {
        self.state().response_parts = if on {
            ResponsePart::ALL.into_iter().collect()
        } else {
            BTreeSet::new()
        };
        self.response_sync();
        self.persist();
    }

    /// Tells the Response Times row what to measure: the ticked parts while Tracing is on,
    /// else nothing.
    fn response_sync(&self) {
        let s = self.state();
        let parts = s.response_parts.iter().copied();
        self.inner
            .response
            .watch(parts.take(if self.enabled() { usize::MAX } else { 0 }));
    }

    /// The Response Times state (steps and freezes), see `trace_response`.
    pub(crate) fn response(&self) -> &Response {
        &self.inner.response
    }

    /// One RESPONSE line (a freeze), see [`Tracer::response_group`].
    pub fn response_line(&self, part: Option<ResponsePart>, text: &str, warning: bool) {
        self.response_group(part, &[text.to_owned()], warning);
    }

    /// A step's lines (the step, then its parts), written while Tracing is on and the step's
    /// part is ticked (a freeze, `None`: any part).
    pub fn response_group(&self, part: Option<ResponsePart>, texts: &[String], warning: bool) {
        self.response_entry(part, texts, &[], warning);
    }

    /// An entry with places in the code after it (a freeze's samples): they go to
    /// trace.log only; the Trace tab says that they are there, one line instead of dozens.
    pub(crate) fn response_entry(
        &self,
        part: Option<ResponsePart>,
        texts: &[String],
        places: &[String],
        warning: bool,
    ) {
        if !self.enabled() {
            return;
        }
        self.state().response_texts(part, texts, places, warning);
    }

    /// Runs `f` while this thread holds the state, as a stuck window thread might.
    #[cfg(test)]
    pub(crate) fn with_state_held<R>(&self, f: impl FnOnce() -> R) -> R {
        let _held = self.state();
        f()
    }

    /// [`Self::response_entry`] for a thread that must never wait on the window thread (the beat
    /// poster, 01 S205): the state is only tried. False: it was busy, nothing is written, try
    /// again later. True: written, or nothing to write (Tracing off, part not ticked).
    pub(crate) fn try_response_entry(
        &self,
        part: Option<ResponsePart>,
        texts: &[String],
        places: &[String],
        warning: bool,
    ) -> bool {
        if !self.enabled() {
            return true;
        }
        let mut s = match self.inner.state.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return false,
        };
        s.response_texts(part, texts, places, warning);
        true
    }

    /// The ticked OSC areas, in order.
    pub fn osc_ticked(&self) -> Vec<OscArea> {
        self.state().osc_areas.iter().copied().collect()
    }

    pub fn set_osc(&self, area: OscArea, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.osc_areas.insert(area);
            } else {
                s.osc_areas.remove(&area);
            }
        }
        self.persist();
    }

    /// The OSC row's tick: every area on, or all off.
    pub fn set_osc_all(&self, on: bool) {
        self.state().osc_areas = if on {
            OscArea::ALL.into_iter().collect()
        } else {
            BTreeSet::new()
        };
        self.persist();
    }

    /// Tracing is on and the OSC area is ticked.
    pub fn osc_on(&self, area: OscArea) -> bool {
        self.enabled() && self.state().osc_on(area)
    }

    /// Tracing is on, the OSC Inputs area is ticked and `device` is the OSC device
    /// (`trace.osc_input_on`).
    pub fn osc_input_on(&self, device: DeviceKey) -> bool {
        self.enabled() && {
            let s = self.state();
            s.osc_device == device && s.osc_on(OscArea::Inputs)
        }
    }

    /// Tracing is on and the Screen Saver Mode row is ticked.
    pub fn screen_saver_on(&self) -> bool {
        self.enabled() && self.state().screen_saver_on
    }

    pub fn window_on(&self) -> bool {
        self.enabled() && self.state().window_on
    }

    pub fn timing_on(&self) -> bool {
        self.enabled() && self.state().timing_on
    }

    /// The rows in the Trace tab's order (`hidhide`, `screen-saver-mode`, `window`,
    /// `timing`, `osc`, `osc/<area>`, `response-times`, then `response-times/<part>`), each with whether it is ticked.
    pub fn categories(&self) -> Vec<Category> {
        let s = self.state();
        let mut out = vec![
            Category {
                name: "hidhide".into(),
                ticked: s.hidhide_on,
            },
            Category {
                name: "screen-saver-mode".into(),
                ticked: s.screen_saver_on,
            },
            Category {
                name: "window".into(),
                ticked: s.window_on,
            },
            Category {
                name: "timing".into(),
                ticked: s.timing_on,
            },
            Category {
                name: "osc".into(),
                ticked: s.osc_areas.len() == OscArea::ALL.len(),
            },
        ];
        out.extend(OscArea::ALL.iter().map(|a| Category {
            name: format!("osc/{}", a.key()),
            ticked: s.osc_areas.contains(a),
        }));
        out.push(Category {
            name: "response-times".into(),
            ticked: s.response_parts.len() == ResponsePart::ALL.len(),
        });
        out.extend(ResponsePart::ALL.iter().map(|p| Category {
            name: format!("response-times/{}", p.key()),
            ticked: s.response_parts.contains(p),
        }));
        out
    }

    /// Switches one row by its [`categories`](Self::categories) name; false: no such row.
    pub fn set_category(&self, name: &str, on: bool) -> bool {
        match name {
            "hidhide" => self.set_hidhide(on),
            "screen-saver-mode" => self.set_screen_saver(on),
            "window" => self.set_window(on),
            "timing" => self.set_timing(on),
            "response-times" => self.set_response_all(on),
            "osc" => self.set_osc_all(on),
            other if other.starts_with("response-times/") => {
                match other
                    .strip_prefix("response-times/")
                    .and_then(ResponsePart::from_key)
                {
                    Some(part) => self.set_response(part, on),
                    None => return false,
                }
            }
            other => match other.strip_prefix("osc/").and_then(OscArea::from_key) {
                Some(area) => self.set_osc(area, on),
                None => return false,
            },
        }
        true
    }

    // --- lines ---

    /// A line of the trace for an event ("Profile started", ...).
    pub fn event(&self, text: &str) {
        if !self.enabled() {
            return;
        }
        self.state().event(text);
        if text == "Profile stopped"
            || text.starts_with("Profile started")
            || text.starts_with("Profile restarted")
        {
            // Run state is part of the Program section; the hint says which while the line is
            // followed by the snapshot (the Stop line is written before the Run has let go).
            self.inner.run_hint.store(
                if text == "Profile stopped" { 1 } else { 2 },
                Ordering::SeqCst,
            );
            let _reset = RunHintReset(&self.inner.run_hint);
            self.snapshot_changed("Program");
        }
    }

    /// Python `run_hint[0]`: `Some(true)` while a Profile started/restarted line is followed by
    /// the snapshot, `Some(false)` after Profile stopped, else none. For the Program section's
    /// provider (the Run has not let go yet when the Stop line is written).
    pub fn run_hint(&self) -> Option<bool> {
        match self.inner.run_hint.load(Ordering::SeqCst) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }

    /// The value as received from the driver; axes rate limited. `raw_value` is the
    /// uncalibrated value, shown as `raw R  calibrated V`. `label` builds the control
    /// column and runs only for a ticked control.
    pub fn raw(
        &self,
        device: DeviceKey,
        kind: Kind,
        index: u32,
        value: &Value,
        raw_value: Option<&str>,
        label: impl FnOnce() -> String,
    ) {
        if !self.enabled() {
            return;
        }
        let key = (device, kind, index);
        let now = {
            let mut s = self.state();
            if !s.ticked(device, kind, index) {
                return;
            }
            if let Value::Axis(v) = value {
                let t = s.clock.now();
                s.last_raw.insert(key, (*v, t));
            }
            s.clock.monotonic()
        };
        // The label is the caller's code: called with the state lock free.
        let control = label();
        let mut s = self.state();
        let mut detail = value_text(kind, value, raw_value);
        if kind == Kind::Axis {
            let last = s.axis_last.get(&key).copied().unwrap_or_default();
            if now.saturating_sub(last) < s.axis_interval {
                let count = s.axis_pending.get(&key).map_or(1, |p| p.4 + 1);
                s.axis_pending
                    .insert(key, (control, RAW.to_owned(), detail, now, count));
                s.schedule_flush();
                return;
            }
            let pending = s.axis_pending.remove(&key);
            s.axis_last.insert(key, now);
            if let Some(p) = pending.filter(|p| p.4 > 1) {
                detail.push_str(&format!("  ({} values between)", p.4 - 1));
            }
        }
        s.add(RAW, &control, &detail, false, None);
    }

    /// A WIRING line for a ticked control.
    pub fn wiring(
        &self,
        device: DeviceKey,
        kind: Kind,
        index: u32,
        text: &str,
        label: impl FnOnce() -> String,
    ) {
        if !self.enabled() {
            return;
        }
        if self.ticked(device, kind, index) {
            // The label is the caller's code: called with the state lock free.
            let control = label();
            self.state().add(WIRING, &control, text, false, None);
        }
    }

    /// An output write and its result; logged only for a ticked current input (or an OSC
    /// input with the Inputs area ticked). `"written"` also records the value for the
    /// out-of-step watch. `name` is the output's name (see [`output_name`]); `label` is the
    /// current input's control column.
    pub fn output(&self, w: &OutputWrite<'_>, label: impl FnOnce() -> String) {
        let OutputWrite {
            vjoy_id,
            kind,
            index,
            value,
            name,
            result,
        } = *w;
        if !self.enabled() {
            return;
        }
        if result == "written" {
            // Python records any int or float, a button's bool included; a hat's
            // direction is neither.
            let number = match value {
                Value::Axis(v) => Some(*v),
                Value::Button(on) => Some(f64::from(u8::from(*on))),
                Value::Text(_) => None,
            };
            if let Some(v) = number {
                let mut s = self.state();
                let t = s.clock.now();
                s.last_written.insert((vjoy_id, kind, index), (v, t));
            }
        }
        let Some(cur) = current_input() else { return };
        let head = result.split(' ').next().unwrap_or("").trim_end_matches(':');
        let point = if matches!(head, "blocked" | "missing") {
            BLOCKED
        } else {
            OUTPUT
        };
        let shown = match (kind, value) {
            (Kind::Axis, Value::Axis(v)) => format!("{v:+.3}"),
            (_, Value::Axis(v)) => v.to_string(),
            (_, Value::Button(b)) => if *b { "True" } else { "False" }.to_owned(),
            (_, Value::Text(t)) => t.clone(),
        };
        let key = format!("vjoy {vjoy_id} {} {index}", kind.key());
        let detail = format!("vJoy {vjoy_id} {name} = {shown} · {result}");
        let control = self.input_label(cur, label);
        self.state().input_add(cur, point, &key, &detail, control);
    }

    /// An OUTPUT line for a write that is not a vJoy one (the mouse): logged only for a ticked
    /// current input (or an OSC input with the Inputs area ticked), like [`Tracer::output`].
    /// `key` names the output for the OSC rate limit; `label` builds the current input's
    /// control column.
    pub fn output_text(&self, key: &str, detail: &str, label: impl FnOnce() -> String) {
        if !self.enabled() {
            return;
        }
        let Some(cur) = current_input() else { return };
        let control = self.input_label(cur, label);
        self.state().input_add(cur, OUTPUT, key, detail, control);
    }

    /// The current input's control column when it is ticked: `label()` is the caller's code,
    /// so it runs with the state lock free.
    fn input_label(&self, cur: InputKey, label: impl FnOnce() -> String) -> Option<String> {
        self.ticked(cur.0, cur.1, cur.2).then(label)
    }

    /// A held vJoy reset by the keep-alive (06 S54): one OUTPUT line.
    pub fn vjoy_keep_alive(&self, vjoy_id: u32, idle_s: f64) {
        if !self.enabled() {
            return;
        }
        self.state().add(
            OUTPUT,
            &format!("vjoy {vjoy_id}"),
            &format!(
                "vJoy {vjoy_id} keep-alive reset (idle {} s)",
                idle_s.round()
            ),
            false,
            None,
        );
    }

    /// A Map to Mouse output (06 S86): one line per change, for a ticked current input.
    pub fn mouse(&self, text: &str, label: impl FnOnce() -> String) {
        self.current_output("mouse", text, label);
    }

    /// A change an action reports (a Condition's branch, 05 S160), for a ticked current input.
    pub fn action(&self, text: &str, label: impl FnOnce() -> String) {
        self.current_output("action", text, label);
    }

    fn current_output(&self, key: &str, text: &str, label: impl FnOnce() -> String) {
        if !self.enabled() {
            return;
        }
        let Some(cur) = current_input() else { return };
        let control = self.input_label(cur, label);
        self.state().input_add(cur, OUTPUT, key, text, control);
    }

    pub fn last_written(&self, vjoy_id: u32, kind: Kind, index: u32) -> Option<(f64, SystemTime)> {
        self.state()
            .last_written
            .get(&(vjoy_id, kind, index))
            .copied()
    }

    pub fn last_raw(&self, device: DeviceKey, kind: Kind, index: u32) -> Option<(f64, SystemTime)> {
        self.state().last_raw.get(&(device, kind, index)).copied()
    }

    /// These vJoy devices were put at rest when released (06 S17): rest is what was last
    /// written, so the out-of-step watch compares with it.
    pub fn rested(&self, vjoy_ids: &[u32]) {
        let mut s = self.state();
        let now = s.clock.now();
        for (key, value) in &mut s.last_written {
            if vjoy_ids.contains(&key.0) {
                *value = (0.0, now);
            }
        }
    }

    /// A HIDHIDE line (control "HidHide"); a warning raises the notice.
    pub fn hidhide(&self, text: &str, warning: bool) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        s.add(HIDHIDE, "HidHide", text, warning, None);
        if warning {
            s.notice = format!("HidHide: {text}");
        }
    }

    /// One OSC line for an area; nothing unless tracing is on and the area is ticked.
    /// `rate`: a per-message line, limited per key with "(N messages between)". `blocked`
    /// (an expected refusal or drop) with a key: never capped, rate-limited per key and
    /// text. `warning` (an error) with a key: the same (area, key, text) at most
    /// [`REPEAT_LIMIT`] times, then one note.
    pub fn osc(&self, area: OscArea, text: &str, opts: OscOpts<'_>) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if !s.osc_on(area) {
            return;
        }
        let point = if opts.blocked { BLOCKED } else { OSC };
        let control = format!("OSC {}", area.name());
        let mut detail = text.to_owned();
        if let (true, Some(key)) = (opts.warning, opts.key) {
            let rkey = (area.key().to_owned(), key.to_owned(), detail.clone());
            if s.osc_repeat.len() >= MAX_KEYS && !s.osc_repeat.contains_key(&rkey) {
                s.osc_repeat.clear();
            }
            let count = s.osc_repeat.get(&rkey).copied().unwrap_or(0) + 1;
            if count > REPEAT_LIMIT + 1 {
                return;
            }
            s.osc_repeat.insert(rkey, count);
            if count == REPEAT_LIMIT + 1 {
                s.add(
                    point,
                    &control,
                    &format!("{detail}  {OSC_REPEAT_NOTE}"),
                    true,
                    None,
                );
                return;
            }
        } else if opts.rate || (opts.blocked && opts.key.is_some()) {
            // A refusal: per key and reason (another reason shows at once).
            let name = match (opts.blocked, opts.key) {
                (true, key) => format!("blocked:{}:{detail}", key.unwrap_or("None")),
                (false, None) => String::new(),
                (false, Some(key)) => key.to_owned(),
            };
            let okey = (area.key().to_owned(), name);
            match s.rate_limited(okey, point, &control, &detail) {
                Some(limited) => detail = limited,
                None => return,
            }
        }
        s.add(point, &control, &detail, opts.warning, None);
        if opts.warning {
            s.notice = format!("{control}: {text}");
        }
    }

    /// Clears the OSC rate, repeat and limited-log counts (Run start; tracing on).
    pub fn osc_reset(&self) {
        self.state().osc_reset();
    }

    /// The text to log for a repeated system/user log line, at most [`REPEAT_LIMIT`] times
    /// per (logger, key) per Run, then once with a note; None: do not log it. Counts are
    /// cleared by [`osc_reset`](Self::osc_reset).
    pub fn log_limited(&self, logger: &str, key: &str, text: &str) -> Option<String> {
        let mut s = self.state();
        let ckey = (logger.to_owned(), key.to_owned());
        if s.log_counts.len() >= MAX_KEYS && !s.log_counts.contains_key(&ckey) {
            s.log_counts.clear();
        }
        let count = s.log_counts.get(&ckey).copied().unwrap_or(0) + 1;
        if count > REPEAT_LIMIT + 1 {
            return None;
        }
        s.log_counts.insert(ckey, count);
        Some(if count == REPEAT_LIMIT + 1 {
            format!("{text}  {LOG_REPEAT_NOTE}")
        } else {
            text.to_owned()
        })
    }

    /// One SCREEN SAVER line (control "Screen Saver Mode") while tracing is on and the row
    /// is ticked. With `ring` the line also goes to the recent ring, whatever the tick.
    pub fn screen_saver(&self, text: &str, ring: bool, t: Option<SystemTime>) {
        if ring {
            self.recent("Screen Saver Mode", text, t);
        }
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if s.screen_saver_on {
            s.add(SCREEN_SAVER, "Screen Saver Mode", text, false, t);
        }
    }

    /// One WINDOW line while tracing is on and Window is ticked.
    pub fn window(&self, control: &str, text: &str) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if s.window_on {
            s.add(WINDOW, control, text, false, None);
        }
    }

    /// One TIMING line while tracing is on and Timing is ticked.
    pub fn timing(&self, text: &str, warning: bool) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if s.timing_on {
            s.add(TIMING, "Timing", text, warning, None);
        }
    }

    /// Keeps one line in the recent ring (last [`RECENT_MAX`]), always, whatever Tracing
    /// says; writes no file. `t` is when the line happened, when written later.
    pub fn recent(&self, control: &str, text: &str, t: Option<SystemTime>) {
        let mut s = self.state();
        let t = t.unwrap_or_else(|| s.clock.now());
        let line = format!(
            "{}  {}  {text}",
            s.stamp(t),
            if control.is_empty() { "-" } else { control }
        );
        if s.recent.len() == RECENT_MAX {
            s.recent.pop_front();
        }
        s.recent.push_back(line);
    }

    /// The recent ring, oldest first, as `HH:MM:SS.mmm  control  text`.
    pub fn recent_lines(&self) -> Vec<String> {
        self.state().recent.iter().cloned().collect()
    }

    /// A warning line; it raises the notice at the top of the tab.
    pub fn warn(&self, point: &str, control: &str, text: &str) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        s.add(point, control, text, true, None);
        s.notice = if control.is_empty() {
            text.to_owned()
        } else {
            format!("{control}: {text}")
        };
    }

    pub fn notice(&self) -> String {
        self.state().notice.clone()
    }

    pub fn clear_notice(&self) {
        let mut s = self.state();
        s.notice.clear();
        s.version += 1;
    }

    // --- view ---

    /// The ring the Trace tab reads, oldest first (at most [`MAX_LINES`]).
    pub fn lines(&self) -> Vec<Line> {
        self.state().lines.iter().cloned().collect()
    }

    /// The ring's lines numbered after `after` (control API `trace.read`), oldest first, at
    /// most `limit` of them. Each is `(n, line)` with `n` the running number (the first line
    /// ever added is 1; a Clear View does not renumber). Returns `(lines, next, first)`: `next`
    /// is the number to pass as `after` to read on, `first` the oldest number still in the ring
    /// (0 when it is empty); `first > after + 1` means lines were lost to the ring or a clear.
    pub fn lines_since(&self, after: u64, limit: usize) -> (Vec<(u64, Line)>, u64, u64) {
        self.lines_since_where(after, limit, &|_| true)
    }

    /// [`lines_since`](Self::lines_since) keeping only the lines `keep` says yes to (the Trace
    /// tab's Show and Find filters). `limit` counts the kept lines; `next` moves past every
    /// line looked at, so a quiet filter does not look at the same lines again.
    pub fn lines_since_where(
        &self,
        after: u64,
        limit: usize,
        keep: &dyn Fn(&Line) -> bool,
    ) -> (Vec<(u64, Line)>, u64, u64) {
        let s = self.state();
        let held = s.lines.len() as u64;
        let first_n = s.added - held + 1;
        let skip = after.saturating_add(1).saturating_sub(first_n).min(held);
        let mut rows: Vec<(u64, Line)> = Vec::new();
        let mut next = None;
        for (i, line) in s
            .lines
            .iter()
            .enumerate()
            .skip(usize::try_from(skip).unwrap_or(usize::MAX))
        {
            let n = first_n + i as u64;
            if keep(line) {
                if rows.len() >= limit {
                    break;
                }
                rows.push((n, line.clone()));
            }
            next = Some(n);
        }
        // Nothing looked at: everything up to `added` is read or gone.
        let next = next.unwrap_or(s.added);
        (rows, next, if held == 0 { 0 } else { first_n })
    }

    /// The running number of the last line ever added (0: none yet).
    pub fn added(&self) -> u64 {
        self.state().added
    }

    /// Changes whenever a line is added or the view is cleared.
    pub fn version(&self) -> u64 {
        self.state().version
    }

    /// Empties the ring only; the file is untouched.
    pub fn clear_view(&self) {
        let mut s = self.state();
        s.lines.clear();
        s.version += 1;
    }

    // --- the file ---

    /// The folder of trace.log, for a tracer made without one; false if it has one.
    fn take_folder(&self, dir: PathBuf) -> bool {
        let mut state = self.state();
        if state.dir.is_some() {
            return false;
        }
        state.dir = Some(dir);
        if self.enabled() {
            state.open_file();
        }
        true
    }

    pub fn file_path(&self) -> Option<PathBuf> {
        self.state().dir.as_ref().map(|d| d.join(FILE_NAME))
    }

    pub fn file_size(&self) -> u64 {
        self.file_path()
            .and_then(|p| std::fs::metadata(p).ok())
            .map_or(0, |m| m.len())
    }

    pub fn max_mb(&self) -> u32 {
        u32::try_from(self.state().max_bytes / (1024 * 1024)).unwrap_or(MAX_MB_CHOICES[0])
    }

    /// Sets the max size (1 to 1000 MB, whole numbers), applied at once: a file already
    /// over it rolls over at the next line. Returns "" or why it was refused.
    pub fn set_max_mb(&self, mb: f64) -> &'static str {
        let (low, high) = MAX_MB_RANGE;
        if !mb.is_finite() || mb.fract() != 0.0 || mb < f64::from(low) || mb > f64::from(high) {
            return MAX_MB_TEXT;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bytes = mb as u64 * 1024 * 1024;
        #[allow(clippy::cast_possible_truncation)]
        self.save_value(CFG_MAX_MB, Setting::Int(mb as i64));
        self.state().max_bytes = bytes;
        ""
    }

    /// Axis lines per second per axis.
    pub fn axis_rate(&self) -> f64 {
        self.state().axis_rate
    }

    /// Sets the Axis lines rate (0.1 to 50 per second, decimals too), applied at once.
    /// Returns "" or why it was refused.
    pub fn set_axis_rate(&self, rate: f64) -> &'static str {
        let (low, high) = AXIS_RATE_RANGE;
        if !rate.is_finite() || rate < low || rate > high {
            return AXIS_RATE_TEXT;
        }
        let rate = (rate * 1000.0).round() / 1000.0;
        self.save_value(CFG_AXIS_RATE, Setting::Float(rate));
        let mut s = self.state();
        s.axis_rate = rate;
        s.axis_interval = Duration::from_secs_f64(1.0 / rate);
        ""
    }

    // --- the settings (Python `register_options`, `_load`, `_save`, `keep_on`) ---

    /// Hands the tracer the settings it keeps its ticks in: registers the `debug/trace/*`
    /// options (and `global/trace/keep-on`), then reads the saved ticks, out-of-step devices,
    /// rows, max size and axis rate (Python `_load`, `max_mb`, `axis_rate`). From now on every
    /// tick, row, size and rate change is saved (Python `_save`). Call it after the settings are
    /// loaded and before `purge_unused`.
    pub fn attach_config(&self, config: Arc<Config>) {
        if let Err(e) = register_options(&config) {
            log::error!(target: "system", "Could not read the trace ticks: {e}");
        }
        let text = |name: &str| match config.value(CFG_SECTION, CFG_GROUP, name) {
            Ok(Setting::Text(t)) => t,
            _ => String::new(),
        };
        let or = |t: String, empty: &str| if t.is_empty() { empty.to_owned() } else { t };
        let valid = |t: &str| serde_json::from_str::<Json>(t).is_ok();
        // A saved text that is not JSON stops the read there; what came before stays (Python
        // `_load` gives up at the first exception and keeps what it had gathered).
        'read: {
            let ticks = or(text(CFG_TICKS), "{}");
            if !valid(&ticks) {
                log::error!(target: "system", "Could not read the trace ticks");
                break 'read;
            }
            self.load_ticks_json(&ticks);
            let oos = or(text(CFG_OOS), "[]");
            if !valid(&oos) {
                log::error!(target: "system", "Could not read the trace ticks");
                break 'read;
            }
            self.load_oos_json(&oos);
            {
                let mut s = self.state();
                s.hidhide_on = text(CFG_HIDHIDE) == "on";
                s.screen_saver_on = text(CFG_SCREEN_SAVER) == "on";
                s.window_on = text(CFG_WINDOW) == "on";
                s.timing_on = text(CFG_TIMING) == "on";
            }
            let response = or(text(CFG_RESPONSE), "[]");
            self.state().response_parts = match serde_json::from_str::<Json>(&response) {
                Ok(Json::Array(rows)) => rows
                    .iter()
                    .filter_map(Json::as_str)
                    .filter_map(ResponsePart::from_key)
                    .collect(),
                _ => BTreeSet::new(),
            };
            self.response_sync();
            let osc = or(text(CFG_OSC), "[]");
            match serde_json::from_str::<Json>(&osc) {
                Ok(Json::Array(rows)) => {
                    self.state().osc_areas = rows
                        .iter()
                        .filter_map(Json::as_str)
                        .filter_map(OscArea::from_key)
                        .collect();
                }
                Ok(_) => self.state().osc_areas = BTreeSet::new(),
                Err(_) => log::error!(target: "system", "Could not read the trace ticks"),
            }
        }
        // The max size and the axis rate: a saved value out of range is the first choice.
        let number = |name: &str| match config.value(CFG_SECTION, CFG_GROUP, name) {
            Ok(Setting::Int(i)) => Some(i as f64),
            Ok(Setting::Float(f)) if f.is_finite() => Some(f),
            _ => None,
        };
        {
            let mut s = self.state();
            let (low, high) = MAX_MB_RANGE;
            let mb = number(CFG_MAX_MB)
                .filter(|v| v.fract() == 0.0 && *v >= f64::from(low) && *v <= f64::from(high))
                .map_or(MAX_MB_CHOICES[0], |v| v as u32);
            s.max_bytes = u64::from(mb) * 1024 * 1024;
            let (low, high) = AXIS_RATE_RANGE;
            let rate = number(CFG_AXIS_RATE)
                .filter(|v| *v >= low && *v <= high)
                .unwrap_or(AXIS_RATE_DEFAULT);
            s.axis_rate = rate;
            s.axis_interval = Duration::from_secs_f64(1.0 / rate);
            s.config = Some(config);
        }
    }

    /// Python `_save`: the ticks, the out-of-step devices and the rows go to the settings.
    fn persist(&self) {
        let Some(config) = self.state().config.clone() else {
            return;
        };
        let (hidhide, saver, window, timing, response, osc) = {
            let s = self.state();
            let on = |b: bool| if b { "on" } else { "" }.to_owned();
            (
                on(s.hidhide_on),
                on(s.screen_saver_on),
                on(s.window_on),
                on(s.timing_on),
                python_json_dumps_sorted(&Json::Array(
                    ResponsePart::ALL
                        .iter()
                        .filter(|p| s.response_parts.contains(p))
                        .map(|p| json!(p.key()))
                        .collect(),
                )),
                python_json_dumps_sorted(&Json::Array(
                    OscArea::ALL
                        .iter()
                        .filter(|a| s.osc_areas.contains(a))
                        .map(|a| json!(a.key()))
                        .collect(),
                )),
            )
        };
        let result = [
            (CFG_TICKS, self.ticks_json()),
            (CFG_OOS, self.oos_json()),
            (CFG_HIDHIDE, hidhide),
            (CFG_SCREEN_SAVER, saver),
            (CFG_WINDOW, window),
            (CFG_TIMING, timing),
            (CFG_RESPONSE, response),
            (CFG_OSC, osc),
        ]
        .into_iter()
        .try_for_each(|(name, text)| config.set(CFG_SECTION, CFG_GROUP, name, Setting::Text(text)));
        if let Err(e) = result {
            log::error!(target: "system", "Could not save the trace ticks: {e}");
        }
    }

    /// Python `_save_value`: one setting, a failure is logged.
    fn save_value(&self, name: &str, value: Setting) {
        let Some(config) = self.state().config.clone() else {
            return;
        };
        if let Err(e) = config.set(CFG_SECTION, CFG_GROUP, name, value) {
            log::error!(target: "system", "Could not save the trace {name}: {e}");
        }
    }

    /// Keep tracing on after a restart (`global/trace/keep-on`, off at first; Python `keep_on`).
    pub fn keep_on(&self) -> bool {
        let Some(config) = self.state().config.clone() else {
            return false;
        };
        register_keep_on(&config).is_ok()
            && matches!(
                config.value("global", "trace", CFG_KEEP_ON),
                Ok(Setting::Bool(true))
            )
    }

    /// Saves Keep tracing on and writes the Program section again (Python `set_keep_on`).
    pub fn set_keep_on(&self, on: bool) {
        // Own statement: an `if let` head would keep the Tracer lock for the whole body
        // (edition 2021), and `config.set` runs the `on_change` hook (LOCK-AUDIT item 2).
        let config = self.state().config.clone();
        if let Some(config) = config {
            let result = register_keep_on(&config)
                .and_then(|()| config.set("global", "trace", CFG_KEEP_ON, Setting::Bool(on)));
            if let Err(e) = result {
                log::error!(target: "system", "Could not save Keep tracing on: {e}");
            }
        }
        self.snapshot_changed("Program");
    }

    /// At start: with Keep tracing on, tracing and the ticked rows come back (the rows are
    /// saved); tracing turning on writes the snapshot. With tracing already on, the snapshot is
    /// written (reason "start") (Python `restore_at_start`).
    pub fn restore_at_start(&self) {
        if self.enabled() {
            self.write_snapshot("start");
        } else if self.keep_on() {
            self.set_enabled(true);
        }
    }

    /// Empties trace.log, deletes trace.log.1 and clears the view. Works while tracing is
    /// on (the next line starts at the top of the empty file). Err: the file and why
    /// (nothing else changes then).
    pub fn clear_file(&self) -> Result<(), String> {
        {
            let mut s = self.state();
            let Some(dir) = s.dir.clone() else {
                return Ok(());
            };
            let path = dir.join(FILE_NAME);
            let older = older_path(&path);
            if let Some(state) = s.file.as_mut() {
                state.file = None;
                state.size = 0;
            }
            if path.exists() {
                File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            match std::fs::remove_file(&older) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", older.display())),
            }
            s.lines.clear();
            s.version += 1;
        }
        self.event("Trace file cleared");
        Ok(())
    }

    /// Writes the pending axis and OSC lines now (the flush timer's job; for tests and Stop).
    pub fn flush(&self, still: bool) {
        self.state().flush_pending(still);
    }
}

/// One output write for [`Tracer::output`]: the vJoy device, the control written, its
/// value, the output's name (see [`output_name`]) and the result text.
#[derive(Clone, Copy, Debug)]
pub struct OutputWrite<'a> {
    pub vjoy_id: u32,
    pub kind: Kind,
    pub index: u32,
    pub value: &'a Value,
    pub name: &'a str,
    pub result: &'a str,
}

/// The options of [`Tracer::osc`].
#[derive(Clone, Copy, Debug, Default)]
pub struct OscOpts<'a> {
    pub blocked: bool,
    pub warning: bool,
    pub key: Option<&'a str>,
    pub rate: bool,
}

/// The program's tracer: real time, the file where [`init_global`] says (none before).
pub fn global() -> &'static Tracer {
    GLOBAL.get_or_init(|| Tracer::new(Arc::new(SystemClock), None))
}

static GLOBAL: OnceLock<Tracer> = OnceLock::new();

/// Gives the program's tracer its logs folder; false if it already has one. The tracer may be
/// in use before that (the start-up steps of Response Times run first).
pub fn init_global(dir: PathBuf) -> bool {
    global().take_folder(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::VirtualClock;
    use std::sync::atomic::AtomicUsize;

    /// Response Times measures the program's start, so the tracer is in use before the program
    /// knows its logs folder: trace.log must be written all the same.
    #[test]
    fn a_tracer_used_before_it_knows_its_folder_writes_its_file() {
        let dir = temp_dir("late_folder");
        let t = Tracer::new(Arc::new(SystemClock), None);
        t.timed("start.services", || {});
        assert!(t.file_path().is_none());
        assert!(t.take_folder(dir.clone()));
        assert!(!t.take_folder(dir.join("other")), "only once");
        t.set_enabled(true);
        t.event("after the folder");
        let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
        assert!(text.contains("after the folder"), "{text}");
        assert!(t.file_size() > 0);
        // A tracer that was on before it got its folder writes from then on.
        let late = temp_dir("late_folder_on");
        let t = Tracer::new(Arc::new(SystemClock), None);
        t.set_enabled(true);
        assert!(t.take_folder(late.clone()));
        t.event("second");
        let text = std::fs::read_to_string(late.join(FILE_NAME)).unwrap();
        assert!(text.contains("second"), "{text}");
    }

    const T0: Duration = Duration::from_millis(1_700_000_000_123);
    const DEV: DeviceKey = 7;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gremlin_trace_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn make(name: &str) -> (Tracer, VirtualClock, PathBuf) {
        let dir = temp_dir(name);
        let clock = VirtualClock::new(UNIX_EPOCH + T0, Duration::from_secs(1000));
        let tracer =
            Tracer::new(Arc::new(clock.clone()), Some(dir.clone())).with_offset(UtcOffset::UTC);
        (tracer, clock, dir)
    }

    fn tuple(l: &Line) -> (&str, &str, &str, &str, bool) {
        (&l.stamp, &l.control, &l.point, &l.detail, l.warning)
    }

    /// Lines made by Python's gremlin/trace.py with the same steps (TZ=UTC, a fixed clock).
    #[test]
    fn lines_match_the_python_module() {
        let (t, clock, dir) = make("golden");
        t.set_tick(DEV, Kind::Axis, 1, true);
        t.set_tick(DEV, Kind::Button, 2, true);
        t.set_hidhide(true);
        t.set_osc(OscArea::Inputs, true);
        t.register_snapshot("Program", Vec::new);
        t.set_enabled(true);
        let step = |ms: u64| {
            clock.step(Duration::from_millis(ms));
        };
        step(500);
        t.raw(DEV, Kind::Button, 2, &Value::Button(true), None, || {
            "Stick Button 2".into()
        });
        step(10);
        let axis = |v: f64, raw: Option<&str>| {
            t.raw(DEV, Kind::Axis, 1, &Value::Axis(v), raw, || {
                "Stick Axis 1".into()
            });
        };
        axis(0.25, Some("16384"));
        step(10);
        axis(0.5, None);
        step(10);
        axis(0.75, None);
        step(200); // the flush timer fires: the stick is still
        t.wiring(DEV, Kind::Button, 2, "claimed by map", || {
            "Stick Button 2".into()
        });
        t.event("Profile started");
        t.hidhide("hidden", false);
        t.hidhide("failed", true);
        t.osc(OscArea::Inputs, "got /x 1", OscOpts::default());
        t.osc(OscArea::Receive, "ignored", OscOpts::default());
        step(100);
        t.warn(OUT_OF_STEP, "Stick", "out of step");
        step(86_400_000);
        t.event("next day");
        t.set_enabled(false);

        let lines = t.lines();
        let shown: Vec<_> = lines
            .iter()
            .filter(|l| l.control != STATE)
            .map(tuple)
            .collect();
        assert_eq!(
            shown,
            vec![
                ("22:13:20.123", "", "EVENT", "--- 2023-11-14 ---", false),
                ("22:13:20.123", "", "EVENT", "Tracing on", false),
                ("22:13:20.623", "Stick Button 2", "RAW", "pressed", false),
                (
                    "22:13:20.633",
                    "Stick Axis 1",
                    "RAW",
                    "raw 16384  calibrated +0.250",
                    false
                ),
                (
                    "22:13:20.743",
                    "Stick Axis 1",
                    "RAW",
                    "+0.750  (1 values between)",
                    false
                ),
                (
                    "22:13:20.853",
                    "Stick Button 2",
                    "WIRING",
                    "claimed by map",
                    false
                ),
                ("22:13:20.853", "", "EVENT", "Profile started", false),
                ("22:13:20.853", "HidHide", "HIDHIDE", "hidden", false),
                ("22:13:20.853", "HidHide", "HIDHIDE", "failed", true),
                ("22:13:20.853", "OSC Inputs", "OSC", "got /x 1", false),
                ("22:13:20.953", "Stick", "OUT OF STEP", "out of step", true),
                ("22:13:20.953", "", "EVENT", "--- 2023-11-15 ---", false),
                ("22:13:20.953", "", "EVENT", "next day", false),
                ("22:13:20.953", "", "EVENT", "Tracing off", false),
            ]
        );
        let file = std::fs::read_to_string(dir.join("trace.log")).unwrap();
        let file: Vec<&str> = file.lines().filter(|l| !l.contains("  State  ")).collect();
        assert_eq!(
            file,
            vec![
                "--- 2023-11-14 ---",
                "22:13:20.123  -  EVENT  Tracing on",
                "22:13:20.623  Stick Button 2  RAW  pressed",
                "22:13:20.633  Stick Axis 1  RAW  raw 16384  calibrated +0.250",
                "22:13:20.743  Stick Axis 1  RAW  +0.750  (1 values between)",
                "22:13:20.853  Stick Button 2  WIRING  claimed by map",
                "22:13:20.853  -  EVENT  Profile started",
                "22:13:20.853  HidHide  HIDHIDE  hidden",
                "22:13:20.853  HidHide  HIDHIDE  failed",
                "22:13:20.853  OSC Inputs  OSC  got /x 1",
                "22:13:20.953  Stick  OUT OF STEP  out of step",
                "--- 2023-11-15 ---",
                "22:13:20.953  -  EVENT  next day",
                "22:13:20.953  -  EVENT  Tracing off",
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn off_by_default_writes_nothing_and_opens_no_file() {
        let (t, _clock, dir) = make("off");
        t.set_device(DEV, true);
        t.set_hidhide(true);
        t.raw(DEV, Kind::Button, 1, &Value::Button(true), None, || {
            "x".into()
        });
        t.wiring(DEV, Kind::Button, 1, "claimed", || "x".into());
        t.event("Profile Start");
        t.warn(OUT_OF_STEP, "x", "y");
        t.hidhide("h", true);
        assert!(t.lines().is_empty());
        assert_eq!(t.notice(), "");
        assert!(!dir.join("trace.log").exists());
        assert!(!t.enabled());
        // The recent ring is kept whatever Tracing says, and writes no file.
        t.recent("Screen Saver Mode", "hello", None);
        assert_eq!(
            t.recent_lines(),
            vec!["22:13:20.123  Screen Saver Mode  hello"]
        );
        assert!(!dir.join("trace.log").exists());
    }

    #[test]
    fn categories_switch_and_read_back() {
        let (t, _c, _d) = make("cats");
        let names: Vec<String> = t.categories().into_iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "hidhide",
                "screen-saver-mode",
                "window",
                "timing",
                "osc",
                "osc/receive",
                "osc/inputs",
                "osc/output",
                "osc/feedback",
                "osc/setup",
                "response-times",
                "response-times/device-maps",
                "response-times/windows-pages",
                "response-times/profiles-files",
                "response-times/devices"
            ]
        );
        assert!(t.categories().iter().all(|c| !c.ticked));
        let changes = Arc::new(AtomicUsize::new(0));
        let seen = changes.clone();
        t.on_change(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        assert!(t.set_category("window", true));
        assert!(t.set_category("timing", true));
        assert_eq!(changes.load(Ordering::SeqCst), 2);
        assert!(t.set_category("osc/inputs", true));
        let ticked = |name: &str| {
            t.categories()
                .into_iter()
                .find(|c| c.name == name)
                .unwrap()
                .ticked
        };
        assert!(ticked("window") && ticked("timing") && ticked("osc/inputs"));
        assert!(!ticked("osc") && !ticked("osc/receive"));
        assert!(t.set_category("osc", true));
        assert!(ticked("osc") && ticked("osc/setup"));
        assert!(t.set_category("osc", false));
        assert!(!ticked("osc/inputs"));
        assert!(!t.set_category("nonsense", true));
        assert!(!t.set_category("osc/nonsense", true));
        // The rows only write while Tracing is on.
        t.window("Main", "opened");
        t.timing("slow", true);
        t.screen_saver("on", false, None);
        assert!(t.lines().is_empty());
        t.set_category("screen-saver-mode", true);
        t.set_enabled(true);
        t.window("Main", "opened");
        t.timing("slow", true);
        t.screen_saver("on", true, None);
        let lines = t.lines();
        let points: Vec<&str> = lines.iter().map(|l| l.point.as_str()).collect();
        assert_eq!(
            points[points.len() - 3..],
            ["WINDOW", "TIMING", "SCREEN SAVER"]
        );
        assert!(lines[lines.len() - 2].warning);
        assert_eq!(lines[lines.len() - 1].control, "Screen Saver Mode");
        assert_eq!(t.recent_lines().len(), 1);
    }

    #[test]
    fn ticks_round_trip_in_the_saved_json() {
        let (t, _c, _d) = make("ticks");
        let other: DeviceKey = 0xa7c3_e91b_4d2f_4e18_9b06_2f8c_1d5a_6e70;
        t.set_tick(DEV, Kind::Axis, 3, true);
        t.set_device(other, true);
        t.set_oos(DEV, true);
        let json = t.ticks_json();
        assert!(json.contains("00000000-0000-0000-0000-000000000007"));
        assert!(json.contains("a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70"));
        let oos = t.oos_json();
        let (u, _c2, _d2) = make("ticks2");
        u.load_ticks_json(&json);
        u.load_oos_json(&oos);
        assert!(u.ticked(DEV, Kind::Axis, 3));
        assert!(!u.ticked(DEV, Kind::Axis, 4));
        assert!(u.ticked(other, Kind::Hat, 1));
        assert!(u.oos_ticked(DEV));
        assert_eq!(u.ticked_devices(), vec![DEV, other]);
        // Unticking the last control drops the device from the list.
        u.set_tick(DEV, Kind::Axis, 3, false);
        assert_eq!(u.ticked_devices(), vec![other]);
        // Bad entries are skipped.
        u.load_ticks_json(
            r#"{"nope": {}, "00000000-0000-0000-0000-000000000009": {"axis": [1, "x", -2]}}"#,
        );
        assert!(u.ticked(9, Kind::Axis, 1));
        u.load_ticks_json("not json");
        assert!(u.ticked_devices().is_empty());
    }

    #[test]
    fn a_mouse_write_is_an_output_line_for_a_ticked_current_input() {
        let (t, _c, _d) = make("mouse-output");
        t.set_tick(DEV, Kind::Button, 1, true);
        t.set_enabled(true);
        let before = t.lines().len();
        // No current input, and an input that is not ticked: nothing.
        t.output_text(
            "mouse Left button",
            "Mouse Left button = pressed · written",
            || "L Button 1".into(),
        );
        begin_input(DEV, Kind::Button, 2);
        t.output_text("mouse Left button", "unticked", || "L Button 2".into());
        assert_eq!(t.lines().len(), before);
        begin_input(DEV, Kind::Button, 1);
        t.output_text(
            "mouse Left button",
            "Mouse Left button = pressed · written",
            || "L Button 1".into(),
        );
        end_input();
        let line = t.lines().pop().unwrap();
        assert_eq!(line.point, OUTPUT);
        assert_eq!(line.control, "L Button 1");
        assert_eq!(line.detail, "Mouse Left button = pressed · written");
    }

    #[test]
    fn output_follows_a_ticked_current_input() {
        let (t, _c, _d) = make("output");
        t.set_tick(DEV, Kind::Button, 1, true);
        t.set_enabled(true);
        let before = t.lines().len();
        // No current input: only the out-of-step value is recorded.
        t.output(
            &OutputWrite {
                vjoy_id: 1,
                kind: Kind::Axis,
                index: 2,
                value: &Value::Axis(0.5),
                name: "axis X",
                result: "written",
            },
            || "In".into(),
        );
        assert_eq!(t.lines().len(), before);
        assert_eq!(t.last_written(1, Kind::Axis, 2).unwrap().0, 0.5);
        begin_input(DEV, Kind::Button, 1);
        t.output(
            &OutputWrite {
                vjoy_id: 1,
                kind: Kind::Axis,
                index: 2,
                value: &Value::Axis(0.5),
                name: "axis X",
                result: "written",
            },
            || "Stick Button 1".into(),
        );
        t.output(
            &OutputWrite {
                vjoy_id: 1,
                kind: Kind::Button,
                index: 4,
                value: &Value::Button(true),
                name: "Button 4",
                result: "blocked: not claimed",
            },
            || "Stick Button 1".into(),
        );
        t.mouse("mouse motion set", || "Stick Button 1".into());
        t.action("Condition: true", || "Stick Button 1".into());
        end_input();
        t.output(
            &OutputWrite {
                vjoy_id: 1,
                kind: Kind::Axis,
                index: 2,
                value: &Value::Axis(0.1),
                name: "axis X",
                result: "written",
            },
            || "In".into(),
        );
        let lines = t.lines();
        let got: Vec<_> = lines[before..]
            .iter()
            .map(|l| (l.point.as_str(), l.detail.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("OUTPUT", "vJoy 1 axis X = +0.500 · written"),
                ("BLOCKED", "vJoy 1 Button 4 = True · blocked: not claimed"),
                ("OUTPUT", "mouse motion set"),
                ("OUTPUT", "Condition: true"),
            ]
        );
        assert_eq!(lines[before].control, "Stick Button 1");
        t.rested(&[1]);
        assert_eq!(t.last_written(1, Kind::Axis, 2).unwrap().0, 0.0);
        t.vjoy_keep_alive(2, 4.6);
        assert_eq!(
            t.lines().last().unwrap().detail,
            "vJoy 2 keep-alive reset (idle 5 s)"
        );
        assert_eq!(output_name(Kind::Axis, 3), "axis 3");
        assert_eq!(output_name(Kind::Hat, 1), "Hat 1");
    }

    #[test]
    fn osc_input_outputs_are_traced_under_the_inputs_area() {
        let (t, clock, _d) = make("oscout");
        t.set_osc(OscArea::Inputs, true);
        t.set_enabled(true);
        begin_input(OSC_DEVICE, Kind::Button, 3);
        t.action("sent /a", || "unused".into());
        t.action("sent /a again", || "unused".into()); // inside the interval: held back
        clock.step(Duration::from_millis(300));
        t.action("sent /a third", || "unused".into());
        end_input();
        let lines = t.lines();
        let got: Vec<(&str, &str)> = lines
            .iter()
            .filter(|l| l.point == "OUTPUT")
            .map(|l| (l.control.as_str(), l.detail.as_str()))
            .collect();
        assert_eq!(got[0], ("OSC Button 3", "sent /a"));
        assert!(got
            .iter()
            .any(|(c, d)| *c == "OSC Button 3" && d.contains("sent /a third")));
    }

    #[test]
    fn osc_rate_repeat_and_blocked_rules() {
        let (t, clock, _d) = make("osc");
        t.set_osc_all(true);
        t.set_enabled(true);
        let n = |t: &Tracer| t.lines().len();
        // A rate line: the second inside the interval is held and written by the flush.
        let rate = OscOpts {
            rate: true,
            key: Some("/x"),
            ..OscOpts::default()
        };
        t.osc(OscArea::Receive, "msg 1", rate);
        let after_first = n(&t);
        t.osc(OscArea::Receive, "msg 2", rate);
        t.osc(OscArea::Receive, "msg 3", rate);
        assert_eq!(n(&t), after_first);
        clock.step(Duration::from_millis(250));
        let last = t.lines().pop().unwrap();
        assert_eq!(last.detail, "msg 3  (1 message between)");
        assert_eq!(last.control, "OSC Receive");
        // A warning with a key: REPEAT_LIMIT lines, then one note, then nothing.
        let warn = OscOpts {
            warning: true,
            key: Some("k"),
            ..OscOpts::default()
        };
        let base = n(&t);
        for _ in 0..30 {
            t.osc(OscArea::Setup, "bad", warn);
        }
        let lines = t.lines();
        assert_eq!(lines.len() - base, 11);
        assert!(lines.last().unwrap().detail.ends_with(OSC_REPEAT_NOTE));
        assert!(lines.last().unwrap().warning);
        assert!(t.notice().starts_with("OSC Setup and files: bad"));
        t.osc_reset();
        t.osc(OscArea::Setup, "bad", warn);
        assert_eq!(t.lines().len() - base, 12);
        // A blocked line with a key is rate limited per key and reason, point BLOCKED.
        let blocked = OscOpts {
            blocked: true,
            key: Some("k"),
            ..OscOpts::default()
        };
        t.osc(OscArea::Output, "dropped", blocked);
        t.osc(OscArea::Output, "dropped", blocked);
        t.osc(OscArea::Output, "other reason", blocked);
        let tail: Vec<Line> = t.lines().into_iter().rev().take(2).collect();
        assert_eq!(tail[0].detail, "other reason");
        assert_eq!(tail[1].point, "BLOCKED");
        // An area that is not ticked writes nothing.
        t.set_osc(OscArea::Feedback, false);
        let count = n(&t);
        t.osc(OscArea::Feedback, "nope", OscOpts::default());
        assert_eq!(n(&t), count);
    }

    #[test]
    fn log_limited_stops_after_the_repeat_limit() {
        let (t, _c, _d) = make("limited");
        let mut shown = Vec::new();
        for _ in 0..15 {
            if let Some(text) = t.log_limited("system", "k", "same") {
                shown.push(text);
            }
        }
        assert_eq!(shown.len(), 11);
        assert_eq!(shown[10], format!("same  {LOG_REPEAT_NOTE}"));
        t.osc_reset();
        assert!(t.log_limited("system", "k", "same").is_some());
        assert!(t.log_limited("other", "k", "same").is_some());
    }

    #[test]
    fn the_axis_rate_limit_and_setting() {
        let (t, clock, _d) = make("rate");
        t.set_tick(DEV, Kind::Axis, 1, true);
        assert_eq!(t.set_axis_rate(0.05), AXIS_RATE_TEXT);
        assert_eq!(t.set_axis_rate(51.0), AXIS_RATE_TEXT);
        assert_eq!(t.set_axis_rate(f64::NAN), AXIS_RATE_TEXT);
        assert_eq!(t.axis_rate(), 10.0);
        assert_eq!(t.set_axis_rate(2.0), "");
        assert_eq!(t.axis_rate(), 2.0);
        t.set_enabled(true);
        let axis = |v: f64| t.raw(DEV, Kind::Axis, 1, &Value::Axis(v), None, || "A".into());
        let raws = |t: &Tracer| t.lines().iter().filter(|l| l.point == "RAW").count();
        axis(0.1);
        clock.step(Duration::from_millis(300)); // inside the 0.5 s interval
        axis(0.2);
        let raw_lines = |t: &Tracer| -> Vec<String> {
            t.lines()
                .into_iter()
                .filter(|l| l.point == "RAW")
                .map(|l| l.detail)
                .collect()
        };
        assert_eq!(raw_lines(&t), ["+0.100"]);
        // The stick goes still for 100 ms: the held value is written once.
        clock.step(Duration::from_millis(100));
        assert_eq!(
            raw_lines(&t),
            ["+0.100", "+0.200  (last value; stick still)"]
        );
        assert_eq!(raws(&t), 2);
        // Past the interval a value is written at once, nothing held.
        clock.step(Duration::from_millis(600));
        axis(0.3);
        assert_eq!(raw_lines(&t).last().unwrap(), "+0.300");
        assert_eq!(t.last_raw(DEV, Kind::Axis, 1).unwrap().0, 0.3);
    }
    // Fails on the old code: the ring had no running line number, so a reader could not
    // follow it (`trace.read` after/next).
    #[test]
    fn lines_have_a_running_number_that_survives_a_clear_view() {
        let (t, _c, _d) = make("numbers");
        t.set_enabled(true);
        let base = t.added();
        t.event("one");
        t.event("two");
        t.event("three");
        let (rows, next, first) = t.lines_since(base, 10);
        let details: Vec<&str> = rows.iter().map(|(_, l)| l.detail.as_str()).collect();
        assert!(details.ends_with(&["one", "two", "three"]), "{details:?}");
        assert_eq!(next, t.added());
        assert!(first >= 1);
        // A limit stops early and `next` continues from the last returned number.
        let (one, next_one, _) = t.lines_since(base, 1);
        assert_eq!(one.len(), 1);
        assert_eq!(next_one, one[0].0);
        // The cursor survives a Clear View: only the lines after it come back.
        t.clear_view();
        t.event("four");
        let (after_clear, next, first) = t.lines_since(next_one, 10);
        assert_eq!(after_clear.len(), 1);
        assert_eq!(after_clear[0].1.detail, "four");
        assert_eq!(after_clear[0].0, t.added());
        assert_eq!(next, t.added());
        assert!(first > next_one + 1, "lines were lost to the clear");
        // Nothing new: the same cursor and no lines.
        let (none, again, _) = t.lines_since(next, 10);
        assert!(none.is_empty() && again == next);
    }

    #[test]
    fn the_ring_is_bounded_and_the_version_moves() {
        let (t, _c, _d) = make("ring");
        t.set_enabled(true);
        let v = t.version();
        for i in 0..(MAX_LINES + 50) {
            t.event(&format!("line {i}"));
        }
        let lines = t.lines();
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!(
            lines.last().unwrap().detail,
            format!("line {}", MAX_LINES + 49)
        );
        assert!(t.version() > v);
        let v = t.version();
        t.clear_view();
        assert!(t.lines().is_empty() && t.version() > v);
        for i in 0..(RECENT_MAX + 5) {
            t.recent("c", &format!("r{i}"), None);
        }
        let recent = t.recent_lines();
        assert_eq!(recent.len(), RECENT_MAX);
        assert!(recent[0].ends_with("r5"));
    }

    #[test]
    fn the_file_appends_rolls_over_and_clears() {
        let (t, _c, dir) = make("file");
        let path = dir.join("trace.log");
        assert_eq!(t.file_path().unwrap(), path);
        assert_eq!(t.set_max_mb(0.0), MAX_MB_TEXT);
        assert_eq!(t.set_max_mb(1.5), MAX_MB_TEXT);
        assert_eq!(t.set_max_mb(1001.0), MAX_MB_TEXT);
        assert_eq!(t.set_max_mb(5.0), "");
        assert_eq!(t.max_mb(), 5);
        t.set_enabled(true);
        t.event("first");
        t.set_enabled(false);
        let size = t.file_size();
        assert!(size > 0);
        // A second run appends to the same file.
        t.set_enabled(true);
        t.event("second");
        assert!(t.file_size() > size);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("first") && text.contains("second"));
        // A tiny limit rolls over into trace.log.1 (one backup).
        t.state().max_bytes = 300;
        for i in 0..40 {
            t.event(&format!("filler line number {i}"));
        }
        let older = dir.join("trace.log.1");
        assert!(older.exists());
        assert!(t.file_size() < 300);
        assert!(!dir.join("trace.log.2").exists());
        // Clear: empties the file, deletes the backup, empties the view; later lines start at the top.
        assert_eq!(t.clear_file(), Ok(()));
        assert!(!older.exists());
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("Trace file cleared"));
        assert!(!after.contains("filler"));
        assert!(t
            .lines()
            .iter()
            .all(|l| l.detail == "Trace file cleared" || is_date_line(&l.detail)));
        t.event("again");
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            // Python's text mode wrote CR LF on Windows (J2-W5: the Trace tab's golden).
            .ends_with(if cfg!(windows) {
                "EVENT  again\r\n"
            } else {
                "EVENT  again\n"
            }));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn snapshots_hooks_and_closing_lines() {
        let (t, _c, dir) = make("snap");
        t.register_snapshot("Program", || vec!["Profile: none".to_owned()]);
        t.register_snapshot("Broken", || panic!("provider failed"));
        t.set_enabled(true);
        let details: Vec<String> = t
            .lines()
            .iter()
            .filter(|l| l.control == STATE)
            .map(|l| l.detail.clone())
            .collect();
        assert_eq!(
            details,
            [
                "State (tracing on)",
                "Profile: none",
                "Broken: not available"
            ]
        );
        assert_eq!(
            t.snapshot_text(),
            "Profile: none
Broken: not available\n"
        );
        t.register_snapshot("Program", || vec!["Profile: x".to_owned()]);
        t.event("Profile started");
        let last = t.lines().pop().unwrap();
        assert_eq!(
            (last.control.as_str(), last.detail.as_str()),
            (STATE, "Profile: x")
        );
        // A closing hook runs while Tracing is still on.
        let tracer = t.clone();
        t.on_closing(move || tracer.timing_summary_for_test());
        t.set_timing(true);
        t.set_enabled(false);
        assert!(t.lines().iter().any(|l| l.detail == "closing summary"));
        assert!(!t.enabled());
        let _ = std::fs::remove_dir_all(dir);
    }

    impl Tracer {
        fn timing_summary_for_test(&self) {
            self.timing("closing summary", false);
        }
    }

    #[test]
    fn uuid_text_and_date_lines() {
        assert_eq!(uuid_text(1), "00000000-0000-0000-0000-000000000001");
        assert_eq!(
            parse_uuid("{00000000-0000-0000-0000-000000000001}"),
            Some(1)
        );
        assert_eq!(parse_uuid("zz"), None);
        assert!(is_date_line("--- 2026-11-23 ---"));
        assert!(!is_date_line("--- 2026-1-23 ---"));
        assert!(!is_date_line("22:13:20.123  -  EVENT  x"));
        assert_eq!(date_line("2026-11-23"), "--- 2026-11-23 ---");
    }

    // --- the settings (gremlin/trace.py register_options, _load, _save, keep_on) ---

    fn config_in(dir: &Path, clock: &VirtualClock) -> Arc<Config> {
        std::fs::create_dir_all(dir).unwrap();
        Arc::new(Config::open(
            dir.join("configuration.json"),
            Arc::new(clock.clone()),
        ))
    }

    fn saved(config: &Config, name: &str) -> Setting {
        config.value("debug", "trace", name).unwrap()
    }

    fn text(config: &Config, name: &str) -> String {
        match saved(config, name) {
            Setting::Text(t) => t,
            other => panic!("{other:?}"),
        }
    }

    /// `register_options`: every trace setting, with Python's types, initial values and ranges.
    #[test]
    fn every_trace_setting_is_registered_as_python_does() {
        let (t, clock, dir) = make("opts");
        let config = config_in(&dir, &clock);
        t.attach_config(Arc::clone(&config));
        for (name, initial) in [
            ("ticks", "{}"),
            ("out-of-step", "[]"),
            ("hidhide", ""),
            ("screen-saver-mode", ""),
            ("osc", "[]"),
            ("window", ""),
            ("timing", ""),
        ] {
            assert_eq!(
                config.data_type("debug", "trace", name).unwrap(),
                PropertyType::String
            );
            assert_eq!(
                saved(&config, name),
                Setting::Text(initial.into()),
                "{name}"
            );
            assert!(!config.expose("debug", "trace", name).unwrap());
        }
        assert_eq!(saved(&config, "max-mb"), Setting::Int(5));
        assert_eq!(
            config.properties("debug", "trace", "max-mb").unwrap(),
            json!({"min": 1, "max": 1000}).as_object().cloned().unwrap()
        );
        assert_eq!(saved(&config, "axis-rate"), Setting::Float(10.0));
        let props = config.properties("debug", "trace", "axis-rate").unwrap();
        assert_eq!(
            (props["min"].as_f64(), props["max"].as_f64()),
            (Some(0.1), Some(50.0))
        );
        assert_eq!(
            config.value("global", "trace", "keep-on").unwrap(),
            Setting::Bool(false)
        );
        assert_eq!(
            config.description("debug", "trace", "ticks").unwrap(),
            "Trace: ticked controls per device."
        );
        assert_eq!(
            config.description("global", "trace", "keep-on").unwrap(),
            "Keep tracing on after a restart."
        );
    }

    /// test_trace_core.py `test_ticks_persist_in_config`: every change is saved, in Python's
    /// `json.dumps(sort_keys=True)` text, and a fresh start reads it back.
    #[test]
    fn ticks_persist_in_config() {
        let (t, clock, dir) = make("persist");
        let config = config_in(&dir, &clock);
        t.attach_config(Arc::clone(&config));
        let other: DeviceKey = 0xa7c3_e91b_4d2f_4e18_9b06_2f8c_1d5a_6e70;
        t.set_tick(DEV, Kind::Axis, 3, true);
        t.set_device(other, true);
        t.set_oos(DEV, true);
        t.set_hidhide(true);
        t.set_screen_saver(true);
        t.set_window(true);
        t.set_timing(true);
        t.set_osc(OscArea::Output, true);
        t.set_osc(OscArea::Receive, true);
        t.set_response(ResponsePart::Devices, true);
        t.set_response(ResponsePart::DeviceMaps, true);
        assert_eq!(
            text(&config, "response-times"),
            "[\"device-maps\", \"devices\"]"
        );
        assert_eq!(
            text(&config, "ticks"),
            "{\"00000000-0000-0000-0000-000000000007\": {\"all\": false, \"axis\": [3], \
             \"button\": [], \"hat\": []}, \"a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70\": \
             {\"all\": true, \"axis\": [], \"button\": [], \"hat\": []}}"
        );
        assert_eq!(
            text(&config, "out-of-step"),
            "[\"00000000-0000-0000-0000-000000000007\"]"
        );
        assert_eq!(text(&config, "hidhide"), "on");
        assert_eq!(text(&config, "osc"), "[\"receive\", \"output\"]");
        // A fresh start reads them back.
        let (u, _c, _d) = make("persist2");
        u.attach_config(Arc::clone(&config));
        assert!(u.ticked(DEV, Kind::Axis, 3));
        assert!(!u.ticked(DEV, Kind::Axis, 4));
        assert!(u.ticked(other, Kind::Hat, 1));
        assert!(u.oos_ticked(DEV));
        assert!(
            u.hidhide_ticked() && u.screen_saver_ticked() && u.window_ticked() && u.timing_ticked()
        );
        assert_eq!(u.osc_ticked(), vec![OscArea::Receive, OscArea::Output]);
        assert_eq!(
            u.response_ticked(),
            vec![ResponsePart::DeviceMaps, ResponsePart::Devices]
        );
        assert_eq!(u.device_ticks(DEV).axis, BTreeSet::from([3]));
        u.set_device(other, false);
        assert!(!u.ticked(other, Kind::Hat, 1));
        assert!(!u.enabled(), "never saved on");
        assert!(!text(&config, "ticks").contains("a7c3e91b"));
        // The rows by name, and OSC all-on / all-off.
        u.set_category("osc", true);
        assert_eq!(
            text(&config, "osc"),
            "[\"receive\", \"inputs\", \"output\", \"feedback\", \"setup\"]"
        );
        u.set_category("osc/inputs", false);
        u.set_category("hidhide", false);
        assert_eq!(text(&config, "hidhide"), "");
    }

    /// A saved text that is not JSON stops the read there (Python `_load` gives up at the first
    /// exception); a saved size or rate out of range is the first choice.
    #[test]
    fn a_bad_saved_text_stops_the_read_and_a_bad_number_is_the_default() {
        let (t, clock, dir) = make("bad");
        let config = config_in(&dir, &clock);
        register_options(&config).unwrap();
        let set = |name: &str, v: Setting| config.set("debug", "trace", name, v).unwrap();
        set(
            "ticks",
            Setting::Text(r#"{"00000000-0000-0000-0000-000000000009": {"axis": [1]}}"#.into()),
        );
        set("out-of-step", Setting::Text("not json".into()));
        set("hidhide", Setting::Text("on".into()));
        set("max-mb", Setting::Int(5000));
        set("axis-rate", Setting::Float(75.0));
        t.attach_config(Arc::clone(&config));
        assert!(t.ticked(9, Kind::Axis, 1), "read before the bad text");
        assert!(!t.hidhide_ticked(), "not read after it");
        assert_eq!(t.max_mb(), 5);
        assert!((t.axis_rate() - 10.0).abs() < f64::EPSILON);
        // Good values are used.
        set("max-mb", Setting::Int(50));
        set("axis-rate", Setting::Float(2.5));
        let (u, _c, _d) = make("bad2");
        u.attach_config(config);
        assert_eq!(u.max_mb(), 50);
        assert!((u.axis_rate() - 2.5).abs() < f64::EPSILON);
    }

    /// `set_max_mb` / `set_axis_rate`: saved and applied; a refusal changes nothing.
    #[test]
    fn the_max_size_and_the_axis_rate_are_saved() {
        let (t, clock, dir) = make("sizes");
        let config = config_in(&dir, &clock);
        t.attach_config(Arc::clone(&config));
        assert_eq!(t.set_max_mb(25.0), "");
        assert_eq!(saved(&config, "max-mb"), Setting::Int(25));
        assert_eq!(t.max_mb(), 25);
        assert_eq!(t.set_max_mb(5000.0), MAX_MB_TEXT);
        assert_eq!(t.set_max_mb(2.5), MAX_MB_TEXT);
        assert_eq!(saved(&config, "max-mb"), Setting::Int(25));
        assert_eq!(t.set_axis_rate(0.12345), "");
        assert_eq!(saved(&config, "axis-rate"), Setting::Float(0.123));
        assert!((t.axis_rate() - 0.123).abs() < f64::EPSILON);
        assert_eq!(t.set_axis_rate(60.0), AXIS_RATE_TEXT);
        assert_eq!(saved(&config, "axis-rate"), Setting::Float(0.123));
    }

    /// LOCK-FIX (LOCK-AUDIT item 2): `set_keep_on` saves with the Tracer lock let go. The old
    /// `if let Some(config) = self.state().config.clone()` kept the lock for the whole body
    /// (edition 2021), so the settings' change hook writing a trace line waited on it on the
    /// same thread: the thread never ended and the 5 s wait failed.
    #[test]
    fn set_keep_on_with_a_tracing_change_hook_does_not_deadlock() {
        let (t, clock, dir) = make("keep_hook");
        let config = config_in(&dir, &clock);
        t.attach_config(Arc::clone(&config));
        t.set_screen_saver(true);
        t.set_enabled(true);
        let hooked = t.clone();
        config.use_on_change(Some(Arc::new(move || {
            hooked.screen_saver("settings changed", false, None);
        })));
        let worker = t.clone();
        let handle =
            crate::threads::start("keep-on-lock-test", move || worker.set_keep_on(true), None)
                .expect("the test thread starts");
        assert!(
            handle.wait(Duration::from_secs(5)),
            "set_keep_on ran the change hook under the Tracer lock (deadlock)"
        );
        config.use_on_change(None);
        assert!(t.keep_on());
        assert!(t.lines().iter().any(|l| l.detail == "settings changed"));
    }

    /// test_trace_snapshot.py `test_keep_on_restores_tracing_at_start`, and the keep-on setting
    /// is never recorded in History (`test_keep_on_is_not_in_history`).
    #[test]
    fn keep_on_restores_tracing_at_start() {
        let (t, clock, dir) = make("keep");
        let config = config_in(&dir, &clock);
        t.attach_config(Arc::clone(&config));
        t.register_snapshot("Demo", || vec!["Demo: a".to_owned()]);
        t.restore_at_start();
        assert!(!t.enabled());
        t.set_keep_on(true);
        assert!(t.keep_on());
        assert_eq!(
            config.value("global", "trace", "keep-on").unwrap(),
            Setting::Bool(true)
        );
        t.restore_at_start();
        assert!(t.enabled());
        assert!(t.lines().iter().any(|l| l.detail == "State (tracing on)"));
        // Already on: the snapshot is written again, reason "start".
        t.restore_at_start();
        assert!(t.lines().iter().any(|l| l.detail == "State (start)"));
        // A tracer without settings has no Keep tracing on.
        let (u, _c, _d) = make("keep2");
        assert!(!u.keep_on());
        // Not in History: the setting is exposed nowhere and `keep-on` is on its blocklist, so
        // a change of it is no History entry (config.rs `history_leaves_out_...`).
        assert!(!config.expose("global", "trace", "keep-on").unwrap());
    }

    /// test_trace_snapshot.py (Program section) and trace_model.py: while a Profile started or
    /// stopped line is followed by the snapshot, `run_hint` says which; after it, none.
    #[test]
    fn run_hint_is_set_while_the_program_section_is_written() {
        let (t, _clock, _dir) = make("hint");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (probe, log) = (t.clone(), Arc::clone(&seen));
        t.register_snapshot("Program", move || {
            lock(&log).push(probe.run_hint());
            vec![format!("Program: {:?}", probe.run_hint())]
        });
        assert_eq!(t.run_hint(), None);
        t.set_enabled(true); // the snapshot at turning on: no hint
        t.event("Profile started (mode Default)");
        t.event("Profile stopped");
        t.event("Profile restarted");
        t.event("Some other line");
        assert_eq!(
            *lock(&seen),
            vec![None, Some(true), Some(false), Some(true)]
        );
        assert_eq!(t.run_hint(), None);
        let details: Vec<String> = t.lines().iter().map(|l| l.detail.clone()).collect();
        assert!(details.contains(&"Program: Some(false)".to_owned()));
        // Off: nothing is written and no hint is left behind.
        t.set_enabled(false);
        t.event("Profile started");
        assert_eq!(t.run_hint(), None);
    }

    /// Runs `f` on a thread (core threads.rs) and waits at most 5 s for it to end.
    fn ends_within_5_s(name: &str, f: impl FnOnce() + Send + 'static) -> bool {
        let handle = crate::threads::start(name, f, None).expect("the test thread starts");
        handle.wait(Duration::from_secs(5))
    }

    /// SSM-DEADLOCK (2026-12-13 freeze): the tracer calls snapshot providers with its state
    /// lock free, so a provider may call the tracer back (`recent`, `clock`). The old code
    /// called them under the lock: the provider's `recent` waited on the lock its own thread
    /// held, the thread never ended and the 5 s wait failed.
    #[test]
    fn snapshot_providers_run_with_the_tracer_lock_free() {
        let (t, _clock, _dir) = make("provider-lock");
        let probe = t.clone();
        t.register_snapshot("Probe", move || {
            let _ = probe.clock();
            probe.recent("Probe", "provider called back", None);
            vec!["Probe: read".to_owned()]
        });
        let worker = t.clone();
        let ended = ends_within_5_s("trace-provider-lock-test", move || {
            worker.set_enabled(true); // write_snapshot
            worker.snapshot_changed("Probe");
            let _ = worker.snapshot_text();
        });
        assert!(
            ended,
            "a snapshot provider ran under the tracer's lock (deadlock)"
        );
        let details: Vec<String> = t.lines().iter().map(|l| l.detail.clone()).collect();
        // Python's order: the State line, then the section's lines.
        let at = |text: &str| details.iter().position(|d| d == text);
        let head = at("State (Probe changed)").expect("the State line");
        assert_eq!(
            details.get(head + 1).map(String::as_str),
            Some("Probe: read")
        );
        assert_eq!(t.recent_lines().len(), 3);
    }

    /// The control-column label is the caller's code: it runs with the state lock free (the
    /// same rule). The old code called it under the lock: the label's `recent_lines` waited on
    /// the lock its own thread held and the 5 s wait failed.
    #[test]
    fn labels_run_with_the_tracer_lock_free() {
        let (t, _clock, _dir) = make("label-lock");
        t.set_tick(DEV, Kind::Button, 2, true);
        t.set_enabled(true);
        let worker = t.clone();
        let ended = ends_within_5_s("trace-label-lock-test", move || {
            let probe = worker.clone();
            let label = move || format!("Button 2 ({})", probe.recent_lines().len());
            worker.wiring(DEV, Kind::Button, 2, "pressed", label.clone());
            worker.raw(
                DEV,
                Kind::Button,
                2,
                &Value::Button(true),
                None,
                label.clone(),
            );
            begin_input(DEV, Kind::Button, 2);
            worker.action("branch taken", label);
            end_input();
        });
        assert!(ended, "a label ran under the tracer's lock (deadlock)");
        let wiring = t
            .lines()
            .into_iter()
            .filter(|l| l.control.starts_with("Button 2 ("));
        assert_eq!(wiring.count(), 3);
    }
}
