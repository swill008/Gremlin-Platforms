// SPDX-License-Identifier: GPL-3.0-only

//! Control tracing: while it is on, each selected
//! control is followed from the driver (RAW) through the wiring (WIRING) to the output
//! (OUTPUT/BLOCKED), with EVENT, HIDHIDE, SCREEN SAVER, OSC, WINDOW, TIMING, RESPONSE, MEMORY
//! (`trace_memory`) and OUT OF STEP lines, and the seven rows of 01 S225 ([`Row`]: API, FRAMES,
//! PATH, USER, SYSTEM, PLUGIN and FILE lines, written by their owners). Lines go to a bounded
//! ring the Trace tab reads and to `trace.log`. The Qt categories row writes no line here: its
//! ticks pick Qt's logging rules.
//!
//! Tracing is always off at start and is never saved on; the ticks are saved by the
//! caller (see [`Tracer::ticks_json`]). Off, every tap costs one atomic load and no file
//! is opened. Nothing here panics into the caller. Axis lines are rate limited like the
//! Input Monitor: at most one per axis interval, the latest value in between kept and
//! written when the stick goes still. Time comes from the [`Clock`]; a device is its
//! UUID as a `u128`; control labels are built by the caller (only for a selected control,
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
use crate::trace_memory::{MemoryPart, QtCategory};
use crate::trace_response::{Part as ResponsePart, Response};

mod control;
mod file_io;
mod labels;
mod lines;
mod options;
mod rows;
mod state;
mod storage;
mod switches;
#[cfg(test)]
mod tests;

pub use file_io::FileFacts;
pub use labels::{DeviceCounts, PlainRow};
pub use options::register_options;
pub use rows::Row;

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
/// The Memory row's lines (01 S214-S218, `trace_memory`).
pub const MEMORY: &str = "MEMORY";
/// The points of the seven rows of 01 S225 ([`Row::point`]).
pub const API: &str = "API";
pub const FRAMES: &str = "FRAMES";
pub const PATH: &str = "PATH";
pub const USER: &str = "USER";
pub const SYSTEM: &str = "SYSTEM";
pub const PLUGIN: &str = "PLUGIN";
pub const FILE: &str = "FILE";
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
pub const AXIS_RATE_TEXT: &str = "Axis lines is 0.1 to 50 per second";
/// The same drop/refusal (or log line) is written at most this many times per Run.
pub const REPEAT_LIMIT: u32 = 10;
pub const OSC_REPEAT_NOTE: &str =
    "(repeated; further lines not shown until the profile is started again)";
pub const LOG_REPEAT_NOTE: &str =
    "(further lines like this not logged until the profile is started again)";
/// Counter tables are cleared when they reach this size (memory bound).
const MAX_KEYS: usize = 4096;
/// The OSC module's device id.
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

/// One switchable row.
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
    /// The input being handled on this thread.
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
#[cfg(test)]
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

/// The name used for an output's control when the UI name is not known.
pub fn output_name(kind: Kind, index: u32) -> String {
    match kind {
        Kind::Axis => format!("axis {index}"),
        other => format!("{} {index}", other.text()),
    }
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
    memory_parts: BTreeSet<MemoryPart>,
    qt_categories: BTreeSet<QtCategory>,
    /// The selected rows of 01 S225 (`rows`).
    rows: BTreeSet<Row>,
    /// `QT_LOGGING_RULES` is set outside the program and overrides the Qt categories ticks.
    qt_rules_outside: bool,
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

    /// trace.log's writer thread (started when tracing is first on).
    file: Option<file_io::Writer>,
    /// The numbers the Trace tab shows of trace.log and trace.log.1 (the writer's, and before
    /// it runs a metadata read's).
    facts: Arc<file_io::Facts>,
    /// The thread list the writer and the file reads are started on (the program's).
    threads: &'static crate::threads::Registry,
    /// Where the writer reads the size limit.
    config_slot: file_io::ConfigSlot,
    /// Saved rows that were not valid JSON at the load: never written back.
    unread: BTreeSet<&'static str>,
    /// The settings the ticks, sizes and rates are saved in (see [`Tracer::attach_config`]).
    config: Option<Arc<Config>>,

    hooks: Vec<Hook>,
    closing_hooks: Vec<Hook>,
    providers: Vec<(String, Provider)>,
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
const CFG_MEMORY: &str = "memory";
const CFG_QT_CATEGORIES: &str = "qt-categories";
const CFG_ROWS: &str = "rows";
const CFG_AXIS_RATE: &str = "axis-rate";
const CFG_KEEP_ON: &str = "keep-on";

/// Clears [`Tracer::run_hint`] when the snapshot is done.
struct RunHintReset<'a>(&'a AtomicU8);

impl Drop for RunHintReset<'_> {
    fn drop(&mut self) {
        self.0.store(0, Ordering::SeqCst);
    }
}

pub(crate) struct Inner {
    enabled: AtomicBool,
    /// Tracing on and Timing selected, for the timing hops' one atomic load.
    pub(crate) timing_flag: AtomicBool,
    pub(crate) timing: crate::trace_timing::Timing,
    /// The Response Times row (gripe 16): steps, freezes.
    response: Response,
    /// Tracing on and a Memory part that follows events selected: the events' one atomic load.
    pub(crate) memory_flag: AtomicBool,
    /// The Memory row's sources, sampler and kept lines (`trace_memory`).
    pub(crate) memory: crate::trace_memory::Memory,
    /// Tracing on and each selected [`Row`], one bit each: a row hook's one atomic load.
    rows_flag: AtomicU8,
    /// 0 none, 1 stopped, 2 started; set while the Program section of the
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

/// The crate's tests that switch the program's tracer on or off, or select its rows, take
/// turns with this one lock (one per test file let one file's test turn tracing off while
/// another's was reading its lines).
#[cfg(test)]
pub(crate) static GLOBAL_TEST_TURN: Mutex<()> = Mutex::new(());

/// Gives the program's tracer its logs folder; false if it already has one. The tracer may be
/// in use before that (the start-up steps of Response Times run first).
pub fn init_global(dir: PathBuf) -> bool {
    global().take_folder(dir)
}
