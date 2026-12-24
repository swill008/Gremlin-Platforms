// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader's Trace tab (D-01-TRACE):
//! the tracing switch, the list of devices and their controls to select (`tree`), the trace
//! lines with their Points, Find and warnings filters and the folded State block (`fold`), the
//! notice and the status text.
//!
//! No Qt. The rules and the exact order of what the models tell Qt: the list model
//! changes of the tree ([`ModelOp`], row by row so the list keeps its place) and of the lines,
//! and the model's own signals, all returned as [`Event`]s for the model layer to deliver at
//! the end of the step.
//!
//! What the program's owners supply, behind [`TraceEnv`]: the trace owner (`gremlin_core::trace`),
//! the devices (plugged in, and those not plugged in that still have trace settings) and where
//! each control goes in the open profile (the trace targets).

use gremlin_core::pytext;
use gremlin_core::search_tags;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

mod fold;
mod tree;

pub use fold::{Shown, FOLD_CLOSED, FOLD_NONE, FOLD_OPEN};
/// The one device count (01 S149 (2), S185 (3)): the trace owns it.
pub use gremlin_core::trace::DeviceCounts;
pub use tree::{short_name, TraceTree, TreeRow};

/// The Points filter: each choice and what it shows (Output takes Blocked too). The seven
/// rows of 01 S225 are named by their row's name (`Row::name`) and show its point
/// (`Row::point`), after Memory and before Out of step.
pub const POINTS: [(&str, &[&str]); 19] = [
    ("Raw", &["RAW"]),
    ("Wiring", &["WIRING"]),
    ("Output", &["OUTPUT", "BLOCKED"]),
    ("Event", &["EVENT"]),
    ("HidHide", &["HIDHIDE"]),
    ("Screen Saver Mode", &["SCREEN SAVER"]),
    ("Window", &["WINDOW"]),
    ("OSC", &["OSC"]),
    ("Timing", &["TIMING"]),
    ("Response Times", &["RESPONSE"]),
    ("Memory", &["MEMORY"]),
    ("API", &["API"]),
    ("Redraws", &["FRAMES"]),
    ("Path", &["PATH"]),
    ("User actions", &["USER"]),
    ("System", &["SYSTEM"]),
    ("Plugin activity", &["PLUGIN"]),
    ("Files", &["FILE"]),
    ("Out of step", &["OUT OF STEP"]),
];

/// The Response Times parts, in the order of the tree: key and name
/// (`gremlin_core::trace_response::Part`).
pub const RESPONSE_PARTS: [(&str, &str); 9] = [
    ("device-maps", "Device maps"),
    ("windows-pages", "Windows and pages"),
    ("profiles-files", "Profiles and files"),
    ("devices", "Devices"),
    ("device-answers", "Device answers per build"),
    ("lists-cards", "Lists and cards"),
    ("live-log", "Live Log (read and draw)"),
    ("calls-per-window-open", "Calls per window open"),
    ("startup", "Startup"),
];

/// The Memory parts, in the order of the tree: key and name
/// (`gremlin_core::trace_memory::MemoryPart`).
pub const MEMORY_PARTS: [(&str, &str); 4] = [
    ("process", "Process"),
    ("windows", "Windows"),
    ("breakdown", "Breakdown"),
    ("qml-objects", "QML objects"),
];

/// The Qt categories, in the order of the tree: key and name
/// (`gremlin_core::trace_memory::QtCategory`).
pub const QT_CATEGORIES: [(&str, &str); 2] = [("memory", "Memory"), ("speed", "Speed")];

/// The Axis lines choices, per second.
pub const AXIS_RATE_CHOICES: [i64; 7] = [10, 8, 6, 4, 3, 2, 1];
/// The trace file's name.
pub const FILE_NAME: &str = "trace.log";
/// The OSC areas, in the order of the tree, and their names.
pub const OSC_AREAS: [(&str, &str); 5] = [
    ("receive", "Receive"),
    ("inputs", "Inputs"),
    ("output", "Output"),
    ("feedback", "Feedback"),
    ("setup", "Setup and files"),
];

/// A trace line: time, control, point, detail, warning.
pub type Line = (String, String, String, String, bool);

/// A joystick device on the Trace tab: plugged in, or not plugged in with trace settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub uid: String,
    /// From the one naming rule (02 S151), never empty.
    pub name: String,
    /// Each axis with the name shown for it (02 S150).
    pub axes: Vec<(i32, String)>,
    pub buttons: i32,
    pub hats: i32,
    /// False: not plugged in; listed while it still has trace settings (01 S146 (3)).
    pub connected: bool,
    /// When a device not plugged in was last seen, "YYYY-MM-DD HH:MM".
    pub last_seen: Option<String>,
}

/// What is selected on one device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ticks {
    pub all: bool,
    pub axis: HashSet<i32>,
    pub button: HashSet<i32>,
    pub hat: HashSet<i32>,
}

impl Ticks {
    fn of(&self, kind: &str) -> &HashSet<i32> {
        match kind {
            "axis" => &self.axis,
            "button" => &self.button,
            _ => &self.hat,
        }
    }
}

/// What the Trace tab needs from the program (the trace and its targets).
pub trait TraceEnv: Send + Sync {
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    /// When tracing started (seconds since the epoch).
    fn since(&self) -> Option<f64>;
    /// `time.time()`.
    fn now(&self) -> f64;
    /// The local `HH:MM:SS` of a time (`datetime.fromtimestamp(t).strftime("%H:%M:%S")`).
    fn local_hms(&self, t: f64) -> String;
    fn notice(&self) -> String;
    fn clear_notice(&self);
    fn file_size(&self) -> u64;
    fn main_is_file(&self) -> bool;
    fn older_is_file(&self) -> bool;
    /// The size of `trace.log.1`; `None` when it can't be read.
    fn older_size(&self) -> Option<u64>;
    /// trace.log's size before it rotates, in MB (set on Options › Logs, 01 S248).
    fn max_mb(&self) -> i64;
    fn axis_rate(&self) -> f64;
    fn version(&self) -> i64;
    fn lines(&self) -> Vec<Line>;
    fn keep_on(&self) -> bool;
    fn set_keep_on(&self, on: bool);
    /// The devices plugged in, and those not plugged in that still have trace settings.
    fn connected_devices(&self) -> Vec<Device>;
    /// The one device count (01 S149 (2), S185 (3)): the devices with trace settings, those
    /// in `plugged` (their uids) and the rest. The trace counts them
    /// (`Tracer::device_counts`), so the status bar and the state snapshot agree.
    fn device_counts(&self, plugged: &[String]) -> DeviceCounts;
    /// Where each control goes in the open profile: `(kind, index)` to the text.
    fn targets(&self, device: &str) -> HashMap<(String, i32), String>;
    fn device_ticks(&self, device: &str) -> Ticks;
    fn oos_ticked(&self, device: &str) -> bool;
    fn hidhide_ticked(&self) -> bool;
    fn screen_saver_ticked(&self) -> bool;
    fn window_ticked(&self) -> bool;
    fn timing_ticked(&self) -> bool;
    /// The selected OSC areas, in `OSC_AREAS` order.
    fn osc_ticked(&self) -> Vec<String>;
    /// The selected Response Times parts, in `RESPONSE_PARTS` order.
    fn response_ticked(&self) -> Vec<String>;
    fn set_device(&self, device: &str, on: bool);
    fn set_tick(&self, device: &str, kind: &str, index: i32, on: bool);
    fn set_oos(&self, device: &str, on: bool);
    fn set_hidhide(&self, on: bool);
    fn set_screen_saver(&self, on: bool);
    fn set_window(&self, on: bool);
    fn set_timing(&self, on: bool);
    fn set_osc(&self, area: &str, on: bool);
    fn set_osc_all(&self, on: bool);
    fn set_response(&self, part: &str, on: bool);
    fn set_response_all(&self, on: bool);
    /// The selected Memory parts, in `MEMORY_PARTS` order.
    fn memory_ticked(&self) -> Vec<String>;
    fn set_memory(&self, part: &str, on: bool);
    fn set_memory_all(&self, on: bool);
    /// The selected Qt categories, in `QT_CATEGORIES` order.
    fn qt_categories_ticked(&self) -> Vec<String>;
    fn set_qt_category(&self, category: &str, on: bool);
    fn set_qt_categories_all(&self, on: bool);
    /// True while `QT_LOGGING_RULES` is set outside the program (01 S219).
    fn qt_rules_outside(&self) -> bool;
    /// The selected rows of 01 S225 by key (`Row::key`), in `Row::ALL` order.
    fn rows_ticked(&self) -> Vec<String>;
    /// Selects or clears the row with that key; an unknown key changes nothing.
    fn set_row(&self, row: &str, on: bool);
    fn clear_view(&self);
    /// Clear Log: starts emptying trace.log in place (every older copy stays) and returns at once,
    /// on the window's thread too; the result comes through `take_clear_result`.
    fn clear_file(&self);
    /// The last Clear Log's result once it is done, given once: "" when emptied, else why not.
    fn take_clear_result(&self) -> Option<String>;
    /// "" when saved, else why the value was refused.
    fn set_axis_rate(&self, text: &str) -> String;
}

/// A change of a list model, as the Qt signals told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelOp {
    DataChanged { first: usize, last: usize },
    Remove { first: usize, last: usize },
    Insert { first: usize, last: usize },
    Reset,
}

/// What the model layer delivers after a step, in the rules' order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Changed,
    LinesAdded,
    Tree(ModelOp),
    Lines(ModelOp),
}

/// "5 bytes", "12 KB", "3.2 MB".
pub fn size_text(size: u64) -> String {
    if size >= 1024 * 1024 {
        format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
    } else if size >= 1024 {
        format!("{} KB", size / 1024)
    } else {
        format!("{size} bytes")
    }
}

/// "0:47" or "1:02:03".
pub fn running_text(seconds: f64) -> String {
    let seconds = if seconds.is_nan() {
        0
    } else {
        (seconds.trunc().max(0.0)) as i64
    };
    let (hours, rest) = (seconds / 3600, seconds % 3600);
    let (minutes, secs) = (rest / 60, rest % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// "since 17:24:31 · 0:47 running" while tracing, else "".
pub fn since_text(env: &dyn TraceEnv) -> String {
    let start = env.since();
    let Some(start) = start.filter(|_| env.enabled()) else {
        return String::new();
    };
    format!(
        "since {} · {} running",
        env.local_hms(start),
        running_text(env.now() - start)
    )
}

/// 0 off, 1 partly, 2 all (`Qt.CheckState`).
pub fn check(n: i64, total: i64) -> i32 {
    if total <= 0 || n <= 0 {
        0
    } else if n >= total {
        2
    } else {
        1
    }
}

/// `f"{x:g}"`.
pub fn format_g(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".into()
        } else if x > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    let sci = format!("{x:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exp.abs())
    } else {
        trim(&format!("{:.*}", (5 - exp) as usize, x))
    }
}

/// The lines shown.
#[derive(Default)]
pub struct TraceLines {
    pub rows: Vec<Shown>,
}

impl TraceLines {
    /// Shows `rows`, telling the list what changed. The ring (5000 lines) drops its oldest
    /// line for each new one once full, so the old rows are matched against the new ones
    /// from the front: the lines that fell off are removed there and the new ones appended,
    /// never a reset (a reset sends the view back to the top and stops it following).
    pub fn show(&mut self, rows: Vec<Shown>, ops: &mut Vec<ModelOp>, slid: bool) {
        let old = self.rows.len();
        if let Some(dropped) = Self::dropped(&self.rows, &rows, slid) {
            if dropped > 0 {
                ops.push(ModelOp::Remove {
                    first: 0,
                    last: dropped - 1,
                });
            }
            if rows.len() > old - dropped {
                ops.push(ModelOp::Insert {
                    first: old - dropped,
                    last: rows.len() - 1,
                });
            }
            if dropped > 0 || rows.len() > old {
                self.rows = rows;
            }
            return;
        }
        ops.push(ModelOp::Reset);
        self.rows = rows;
    }

    /// How many of `old`'s first rows are gone from `new` when `new` is `old` without them and
    /// with rows added at the end; none when it is anything else.
    fn dropped(old: &[Shown], new: &[Shown], slid: bool) -> Option<usize> {
        if old.is_empty() {
            return Some(0);
        }
        if !slid {
            let kept = new.len() >= old.len() && new[..old.len()] == *old;
            return kept.then_some(0);
        }
        // The new rows start at the first old row that is still there.
        let start = if new.is_empty() {
            return None;
        } else {
            old.iter().position(|row| *row == new[0])?
        };
        let kept = &old[start..];
        (new.len() >= kept.len() && new[..kept.len()] == *kept).then_some(start)
    }
}

/// The tracing switch (`TraceSwitch`): the Debug menu's Tracing item and the tab's switch.
pub struct TraceSwitch {
    env: Arc<dyn TraceEnv>,
}

impl TraceSwitch {
    pub fn new(env: Arc<dyn TraceEnv>) -> TraceSwitch {
        TraceSwitch { env }
    }
    pub fn on(&self) -> bool {
        self.env.enabled()
    }
    pub fn set_on(&self, on: bool) {
        self.env.set_enabled(on);
    }
    pub fn toggle(&self) {
        self.env.set_enabled(!self.env.enabled());
    }
}

/// "2 per second" picked from the list: the number.
fn typed(text: &str, unit: &str) -> String {
    let text = pytext::strip(text);
    match text.strip_suffix(unit) {
        Some(rest) => pytext::strip(rest).to_string(),
        None => text.to_string(),
    }
}

/// The Trace tab (`TraceView`); `refresh` is polled while the tab shows.
pub struct TraceView {
    env: Arc<dyn TraceEnv>,
    events: Vec<Event>,
    tree: TraceTree,
    lines: TraceLines,
    version: i64,
    find: String,
    warnings_only: bool,
    points: HashSet<String>,
    all: Vec<Line>,
    /// The State blocks opened by a click, by their [`fold::block_id`].
    open_states: HashSet<String>,
    since: String,
    notice: String,
    file: String,
    /// trace.log has something to clear (Clear Log empties trace.log only; S149 (5)).
    can_clear: bool,
    file_detail: String,
    clear_error: String,
    axis_rate: f64,
    axis_rate_error: String,
}

impl TraceView {
    pub fn new(env: Arc<dyn TraceEnv>) -> TraceView {
        let mut view = TraceView {
            axis_rate: env.axis_rate(),
            env,
            events: Vec::new(),
            tree: TraceTree::default(),
            lines: TraceLines::default(),
            version: -1,
            find: String::new(),
            warnings_only: false,
            points: POINTS.iter().map(|(n, _)| n.to_string()).collect(),
            all: Vec::new(),
            open_states: HashSet::new(),
            since: String::new(),
            notice: String::new(),
            file: String::new(),
            can_clear: false,
            file_detail: String::new(),
            clear_error: String::new(),
            axis_rate_error: String::new(),
        };
        let mut ops = Vec::new();
        view.tree.rebuild(view.env.as_ref(), &mut ops);
        view.events.extend(ops.into_iter().map(Event::Tree));
        view
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The trace owner told that tracing or a setting changed (`trace.on_change`, which
    /// fires for every setting, whoever changes it): the lines, the numbers and the list
    /// show it at once (01 S146 (2)).
    pub fn switched(&mut self) {
        self.version = -1;
        self.refresh();
        let mut ops = Vec::new();
        self.tree.rebuild_if_changed(self.env.as_ref(), &mut ops);
        self.events.extend(ops.into_iter().map(Event::Tree));
        self.events.push(Event::Changed);
    }

    /// Ends a step of this tab during which the change hook fired (a click's own setter fires
    /// it, [`TraceSlot`]): a step that built the list again already shows the change, so only
    /// the numbers and new lines are read and a click builds the list once; any other step
    /// (Tracing, Keep tracing on, Axis lines) takes the whole [`switched`](Self::switched).
    pub fn hooked(&mut self) {
        if self.events.iter().any(|e| matches!(e, Event::Tree(_))) {
            self.refresh();
        } else {
            self.switched();
        }
    }

    // --- the properties --------------------------------------------------------

    pub fn tracing(&self) -> bool {
        self.env.enabled()
    }
    pub fn set_tracing(&mut self, on: bool) {
        self.env.set_enabled(on);
    }
    pub fn keep_on(&self) -> bool {
        self.env.keep_on()
    }
    pub fn set_keep_on(&mut self, on: bool) {
        self.env.set_keep_on(on);
        self.events.push(Event::Changed);
    }
    pub fn tree(&self) -> &TraceTree {
        &self.tree
    }
    pub fn lines(&self) -> &TraceLines {
        &self.lines
    }
    pub fn since_text(&self) -> &str {
        &self.since
    }
    pub fn notice(&self) -> &str {
        &self.notice
    }
    pub fn hidhide(&self) -> bool {
        self.env.hidhide_ticked()
    }
    pub fn control_count(&self) -> i32 {
        self.tree.controls()
    }
    /// The status bar's first part: "<b>1</b> plugged in · <b>0</b> not plugged in ·
    /// <b>3</b> controls selected", the device count the state snapshot writes (S149 (2)).
    pub fn selected_text(&self) -> String {
        format!(
            "{} · <b>{}</b> controls selected",
            self.tree.counts().words(&|n| format!("<b>{n}</b>")),
            self.control_count()
        )
    }
    pub fn line_count(&self) -> i32 {
        self.all.len() as i32
    }
    pub fn shown_count(&self) -> i32 {
        self.lines.rows.len() as i32
    }
    pub fn file_text(&self) -> &str {
        &self.file
    }
    pub fn file_detail(&self) -> &str {
        &self.file_detail
    }
    /// Clear Log is on only while trace.log has content: it empties trace.log and leaves
    /// trace.log.1 (01 S149 (5)), so an older copy alone gives it nothing to clear.
    pub fn can_clear(&self) -> bool {
        self.can_clear
    }
    pub fn clear_error(&self) -> &str {
        &self.clear_error
    }
    pub fn axis_rate_choices(&self) -> Vec<String> {
        AXIS_RATE_CHOICES.iter().map(|r| r.to_string()).collect()
    }
    pub fn axis_rate_text(&self) -> String {
        format_g(self.axis_rate)
    }
    pub fn axis_rate_error(&self) -> &str {
        &self.axis_rate_error
    }
    pub fn point_names(&self) -> Vec<String> {
        POINTS.iter().map(|(n, _)| n.to_string()).collect()
    }
    pub fn points(&self) -> Vec<String> {
        POINTS
            .iter()
            .filter(|(n, _)| self.points.contains(*n))
            .map(|(n, _)| n.to_string())
            .collect()
    }
    /// "All", or how many points show: "18 of 19" (one size, never a list, 09 S196).
    pub fn points_text(&self) -> String {
        if self.points.len() == POINTS.len() {
            "All".into()
        } else {
            format!("{} of {}", self.points.len(), POINTS.len())
        }
    }
    /// The Points button's tool tip: the hidden points by name ("" when none is hidden).
    pub fn hidden_points_text(&self) -> String {
        let hidden: Vec<&str> = POINTS
            .iter()
            .filter(|(n, _)| !self.points.contains(*n))
            .map(|(n, _)| *n)
            .collect();
        if hidden.is_empty() {
            String::new()
        } else {
            format!("Hidden: {}", hidden.join(", "))
        }
    }
    pub fn find(&self) -> &str {
        &self.find
    }
    pub fn set_find(&mut self, value: &str) {
        if self.find != value {
            self.find = value.to_string();
            self.apply(false);
            self.events.push(Event::Changed);
        }
    }
    pub fn warnings_only(&self) -> bool {
        self.warnings_only
    }
    pub fn set_warnings_only(&mut self, value: bool) {
        if self.warnings_only != value {
            self.warnings_only = value;
            self.apply(false);
            self.events.push(Event::Changed);
        }
    }

    /// Shows the lines again; `slid` is true only when the ring itself moved on (a refresh
    /// with the same filters), the one case where lines leave the front without a reset.
    fn apply(&mut self, slid: bool) {
        let shown_points: HashSet<&str> = POINTS
            .iter()
            .filter(|(n, _)| self.points.contains(*n))
            .flat_map(|(_, ps)| ps.iter().copied())
            .collect();
        let search = search_tags::split(&self.find);
        let needle = pytext::casefold(pytext::strip(&search.text));
        let rows: Vec<Line> = self
            .all
            .iter()
            .filter(|line| {
                if !shown_points.contains(line.2.as_str()) || (self.warnings_only && !line.4) {
                    return false;
                }
                if search.is_blank() {
                    return true;
                }
                let hay = [&line.0[..], &line.1, &line.2, &line.3].join(" ");
                search.tags_in(&hay) && pytext::casefold(&hay).contains(&needle)
            })
            .cloned()
            .collect();
        let rows = fold::fold(rows, &self.open_states, search.is_blank());
        let (before, count) = (self.lines.rows.len(), rows.len());
        let mut ops = Vec::new();
        self.lines.show(rows, &mut ops, slid);
        // New lines at the end: the view follows them (also when the full ring dropped as many
        // lines from the front as were added, so the count did not grow).
        let added = ops.iter().any(|op| matches!(op, ModelOp::Insert { .. }));
        self.events.extend(ops.into_iter().map(Event::Lines));
        if added || count > before {
            self.events.push(Event::LinesAdded);
        }
    }

    // --- the slots -------------------------------------------------------------

    pub fn refresh(&mut self) {
        let env = self.env.clone();
        let mut notify = false;
        // A Clear Log done since: its failure shows, and the lines are read again.
        if let Some(result) = env.take_clear_result() {
            self.clear_error = result;
            self.version = -1;
            notify = true;
        }
        let since = since_text(env.as_ref());
        let notice = env.notice();
        let size = env.file_size();
        let older = env.older_is_file();
        let file_text = format!("{FILE_NAME} {} of {} MB", size_text(size), env.max_mb());
        let has_file = older || env.main_is_file();
        let older_size = if older {
            env.older_size().map_or("—".to_string(), size_text)
        } else {
            "—".to_string()
        };
        let detail = format!(
            "{FILE_NAME} {} · {FILE_NAME}.1 {older_size}",
            if has_file {
                size_text(size)
            } else {
                "—".to_string()
            }
        );
        let axis_rate = env.axis_rate();
        if self.since != since {
            self.since = since;
            notify = true;
        }
        if self.notice != notice {
            self.notice = notice;
            notify = true;
        }
        if self.file != file_text {
            self.file = file_text;
            notify = true;
        }
        if self.file_detail != detail {
            self.file_detail = detail;
            notify = true;
        }
        // Only trace.log is emptied: nothing to clear while it is missing or empty, an
        // older copy alone included (S149 (5)).
        let can_clear = env.main_is_file() && size > 0;
        if self.can_clear != can_clear {
            self.can_clear = can_clear;
            notify = true;
        }
        if self.axis_rate != axis_rate {
            self.axis_rate = axis_rate;
            notify = true;
        }
        let current = env.version();
        if current != self.version {
            self.version = current;
            self.all = env.lines();
            self.apply(true);
            notify = true;
        }
        if notify {
            self.events.push(Event::Changed);
        }
    }

    /// Devices plugged or the profile changed: the list again.
    pub fn reload_tree(&mut self) {
        let mut ops = Vec::new();
        self.tree.rebuild(self.env.as_ref(), &mut ops);
        self.events.extend(ops.into_iter().map(Event::Tree));
        self.events.push(Event::Changed);
    }

    pub fn toggle_open(&mut self, device: &str) {
        let mut ops = Vec::new();
        self.tree.toggle_open(device, self.env.as_ref(), &mut ops);
        self.events.extend(ops.into_iter().map(Event::Tree));
    }

    /// Every row a click or an action can name: `(key, name)` (13 S124; the shared lookup
    /// in `qml/row_lookup.js` matches either).
    pub fn tree_rows(&self) -> Vec<(String, String)> {
        self.tree
            .rows()
            .iter()
            .filter(|r| !r.key.is_empty())
            .map(|r| (r.key.clone(), r.name.clone()))
            .collect()
    }

    /// Selects or clears the row with that key, through the row's own setter (a click and
    /// `liveLog.trace.select` take this one path); an unknown key changes nothing.
    pub fn tick_row(&mut self, key: &str, on: bool) {
        let Some(row) = self.tree.row(key).cloned() else {
            return;
        };
        let (device, part) = (row.device.as_str(), row.control.as_str());
        match row.kind.as_str() {
            "device" => self.set_device(device, on),
            "oos" => self.set_out_of_step(device, on),
            "control" => self.set_tick(device, part, row.index, on),
            "hidhide" => self.set_hidhide(on),
            "screen-saver" => self.set_screen_saver(on),
            "window" => self.set_window(on),
            "timing" => self.set_timing(on),
            "osc" => self.set_osc_all(on),
            "osc-area" => self.set_osc(part, on),
            "response" => self.set_response_all(on),
            "response-part" => self.set_response(part, on),
            "memory" => self.set_memory_all(on),
            "memory-part" => self.set_memory(part, on),
            "qt-categories" => self.set_qt_categories_all(on),
            "qt-category" => self.set_qt_category(part, on),
            "trace-row" => self.set_row(part, on),
            _ => {}
        }
    }

    /// Opens or closes the device row with that key; any other row changes nothing.
    pub fn toggle_row(&mut self, key: &str) {
        let device = match self.tree.row(key) {
            Some(row) if row.kind == "device" && row.expandable => row.device.clone(),
            _ => return,
        };
        self.toggle_open(&device);
    }

    /// Opens or closes the State block a shown line stands for (01 S185 (1)).
    pub fn toggle_fold(&mut self, line: i32) {
        let Some(id) = usize::try_from(line)
            .ok()
            .and_then(|at| fold::shown_block_id(&self.lines.rows, at))
        else {
            return;
        };
        if !self.open_states.remove(&id) {
            self.open_states.insert(id);
        }
        self.apply(false);
        self.events.push(Event::Changed);
    }

    pub fn set_device(&mut self, device: &str, on: bool) {
        self.env.set_device(device, on);
        self.reload_tree();
    }
    pub fn set_tick(&mut self, device: &str, kind: &str, index: i32, on: bool) {
        self.env.set_tick(device, kind, index, on);
        self.reload_tree();
    }
    pub fn set_out_of_step(&mut self, device: &str, on: bool) {
        self.env.set_oos(device, on);
        self.reload_tree();
    }
    pub fn set_hidhide(&mut self, on: bool) {
        self.env.set_hidhide(on);
        self.reload_tree();
    }
    pub fn set_screen_saver(&mut self, on: bool) {
        self.env.set_screen_saver(on);
        self.reload_tree();
    }
    pub fn set_window(&mut self, on: bool) {
        self.env.set_window(on);
        self.reload_tree();
    }
    pub fn set_timing(&mut self, on: bool) {
        self.env.set_timing(on);
        self.reload_tree();
    }
    pub fn set_osc(&mut self, area: &str, on: bool) {
        self.env.set_osc(area, on);
        self.reload_tree();
    }
    pub fn set_osc_all(&mut self, on: bool) {
        self.env.set_osc_all(on);
        self.reload_tree();
    }
    pub fn set_response(&mut self, part: &str, on: bool) {
        self.env.set_response(part, on);
        self.reload_tree();
    }
    pub fn set_response_all(&mut self, on: bool) {
        self.env.set_response_all(on);
        self.reload_tree();
    }

    pub fn set_memory(&mut self, part: &str, on: bool) {
        self.env.set_memory(part, on);
        self.reload_tree();
    }
    pub fn set_memory_all(&mut self, on: bool) {
        self.env.set_memory_all(on);
        self.reload_tree();
    }
    pub fn set_qt_category(&mut self, category: &str, on: bool) {
        self.env.set_qt_category(category, on);
        self.reload_tree();
    }
    pub fn set_qt_categories_all(&mut self, on: bool) {
        self.env.set_qt_categories_all(on);
        self.reload_tree();
    }
    /// True while the Qt categories row's ticks are overridden from outside (its tip says so).
    pub fn qt_rules_outside(&self) -> bool {
        self.env.qt_rules_outside()
    }
    /// One of the seven rows of 01 S225, by its key (`Row::key`).
    pub fn set_row(&mut self, row: &str, on: bool) {
        self.env.set_row(row, on);
        self.reload_tree();
    }

    pub fn set_point(&mut self, name: &str, on: bool) {
        if !POINTS.iter().any(|(n, _)| *n == name) {
            return;
        }
        if on {
            self.points.insert(name.to_string());
        } else {
            self.points.remove(name);
        }
        self.apply(false);
        self.events.push(Event::Changed);
    }

    /// The shown row of the latest warning (-1 when none is shown).
    pub fn notice_line(&self) -> i32 {
        self.lines
            .rows
            .iter()
            .rposition(|row| row.4)
            .map_or(-1, |i| i as i32)
    }

    pub fn dismiss_notice(&mut self) {
        self.env.clear_notice();
        self.refresh();
    }

    /// The view only; trace.log keeps every line.
    pub fn clear_view(&mut self) {
        self.env.clear_view();
        self.refresh();
    }

    /// Clear Log: empties trace.log in place (every older copy stays, S149 (5)) and clears the
    /// view. Never waits for the disk: the trace's writer does it, and the result shows when it
    /// is done (now, or at a later refresh). A failure shows in the tab.
    pub fn clear_file(&mut self) {
        self.env.clear_file();
        if let Some(result) = self.env.take_clear_result() {
            self.clear_error = result;
            self.version = -1;
            self.refresh();
            self.events.push(Event::Changed);
        }
    }

    pub fn dismiss_clear_error(&mut self) {
        self.clear_error.clear();
        self.events.push(Event::Changed);
    }

    /// Picked or typed (0.1 to 50 per second); refused: the reason shows and the value stays.
    pub fn set_axis_rate_text(&mut self, text: &str) {
        self.axis_rate_error = self.env.set_axis_rate(&typed(text, "per second"));
        self.refresh();
        self.events.push(Event::Changed);
    }

    /// What Copy puts on the clipboard: the shown lines, columns two spaces apart.
    pub fn shown_text(&self) -> String {
        self.lines
            .rows
            .iter()
            .map(|r| format!("{}  {}  {}  {}", r.0, r.1, r.2, r.3))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// One step of the Trace tab: a change made to its rules (a click, a property set, a slot).
pub type Step = Box<dyn FnOnce(&mut TraceView) + Send>;

/// The most steps that can be asked for while one step runs, counted whether they still wait or
/// already ran. A step asked for past that is dropped with a warning: a handler that asks again
/// each time a step runs would otherwise never let the step end.
pub const QUEUED_STEPS_MAX: usize = 32;

/// The Trace tab between its Qt model (`trace_model.rs`) and its rules, one step at a time.
/// Every Tracer setter fires the change hook, and the hook reaches the model's `_switched` at
/// once on the window's thread, so a click's own setter calls back into the model while its
/// step runs. The rules are taken out of the slot for the step and no borrow of the model is
/// held: a hook that arrives then finds the step running and is only noted, and the step ends
/// with one [`TraceView::hooked`]. A step asked for meanwhile (a QML handler of a signal the
/// hook emitted, setting a property or calling a slot) is queued and runs on the same rules
/// after the running one, before the step ends. So the rules are never entered twice, a click
/// builds the list once, and no step is lost.
#[derive(Default)]
pub struct TraceSlot {
    view: Option<TraceView>,
    busy: bool,
    hooked: bool,
    queued: VecDeque<Step>,
    /// Steps asked for since the running one began (the bound of [`QUEUED_STEPS_MAX`]).
    asked: usize,
}

impl TraceSlot {
    /// The slot holding the tab's rules (none without a trace backend).
    pub fn new(view: Option<TraceView>) -> TraceSlot {
        TraceSlot {
            view,
            ..TraceSlot::default()
        }
    }

    /// The rules between steps (none during one).
    pub fn view(&self) -> Option<&TraceView> {
        self.view.as_ref()
    }

    pub fn view_mut(&mut self) -> Option<&mut TraceView> {
        self.view.as_mut()
    }

    /// Starts `step`: the rules, taken out of the slot, for the caller to run
    /// [`next_step`](Self::next_step) on until it answers none, then hand back to
    /// [`end`](Self::end). None without a backend (the step is dropped), and none while another
    /// step runs: `step` is then queued, and the running step's caller runs it next.
    pub fn begin(&mut self, step: Step) -> Option<TraceView> {
        if self.busy {
            if self.asked < QUEUED_STEPS_MAX {
                self.asked += 1;
                self.queued.push_back(step);
            } else {
                log::warn!(
                    target: "system",
                    "Trace tab: a step was dropped ({QUEUED_STEPS_MAX} were already asked for during the running one)"
                );
            }
            return None;
        }
        let view = self.view.take()?;
        self.busy = true;
        self.hooked = false;
        self.asked = 0;
        self.queued.push_back(step);
        Some(view)
    }

    /// The next step to run on the rules [`begin`](Self::begin) took out: the one it was given,
    /// then each asked for while they ran, in order.
    pub fn next_step(&mut self) -> Option<Step> {
        self.queued.pop_front()
    }

    /// Ends the step [`begin`](Self::begin) started: the rules go back, after one
    /// [`TraceView::hooked`] when the change hook fired during the step.
    pub fn end(&mut self, mut view: TraceView) {
        if std::mem::take(&mut self.hooked) {
            view.hooked();
        }
        self.view = Some(view);
        self.busy = false;
    }

    /// The trace's change hook (`_switched`): only noted while a step runs, else the rules show
    /// the change at once ([`TraceView::switched`]).
    pub fn switched(&mut self) {
        if self.busy {
            self.hooked = true;
        } else if let Some(view) = self.view.as_mut() {
            view.switched();
        }
    }
}

/// What the "Program" section of the state snapshot reads (01 S146-S150).
#[derive(Debug, Clone, Default)]
pub struct ProgramInfo {
    pub version: String,
    /// The build's commit from version.json ("" when there is none).
    pub build: String,
    /// The open profile's file path ("" = never saved); `None` when no profile is open.
    pub profile_path: Option<String>,
    /// Whether the trace's run hint says a profile runs; `None` when it says nothing.
    pub run_hint: Option<bool>,
    pub profile_running: bool,
    /// Log When Not Responding is `True`.
    pub log_when_not_responding: bool,
    /// The Diagnostic logs setting; `None` when it can't be read.
    pub log_level: Option<String>,
    /// The devices with trace settings, counted the one way the status bar counts them
    /// (`Tracer::device_counts`, S185 (3)).
    pub devices: DeviceCounts,
    /// Each selected Trace row's own label, in the tab's order (the rows declare
    /// themselves, S185 (2)).
    pub selected: Vec<String>,
    pub keep_on: bool,
}

/// `pathlib.Path(path).name` (Windows rules: both separators).
pub(crate) fn path_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or("");
    if name == "." {
        return String::new();
    }
    let mut chars = name.chars();
    if let (Some(a), Some(':'), None) = (chars.next(), chars.next(), chars.next()) {
        if a.is_ascii_alphabetic() {
            return String::new();
        }
    }
    name.to_string()
}

/// The Program section of the state snapshot.
pub fn program_snapshot(info: &ProgramInfo) -> Vec<String> {
    let mut lines = vec![format!(
        "Program: version {}{}",
        info.version,
        if info.build.is_empty() {
            String::new()
        } else {
            format!(", build {}", info.build)
        }
    )];
    let name = match &info.profile_path {
        None => String::new(),
        Some(path) if path.is_empty() => "Untitled.xml".to_string(),
        Some(path) => path_name(path),
    };
    let running = info.run_hint.unwrap_or(info.profile_running);
    lines.push(format!(
        "Profile: {}, {}",
        if name.is_empty() { "none open" } else { &name },
        if running { "running" } else { "not running" }
    ));
    lines.push(format!(
        "Log When Not Responding: {}",
        if info.log_when_not_responding {
            "on"
        } else {
            "off"
        }
    ));
    lines.push(format!(
        "Diagnostic logs: {}",
        info.log_level.as_deref().unwrap_or("not available")
    ));
    let mut selected = vec![info.devices.text()];
    selected.extend(info.selected.iter().cloned());
    lines.push(format!(
        "Selected on the Trace tab: {}",
        selected.join(", ")
    ));
    lines.push(format!(
        "Keep tracing on: {}",
        if info.keep_on { "on" } else { "off" }
    ));
    lines
}

/// A stick came or went: every live Trace tab is told to list the devices again. `post` hands
/// one tab the reload (on its own thread) and says false once that tab is gone, which drops its
/// handle (the Qt side is `trace_model::devices_changed`).
pub fn reload_all<H>(live: &mut Vec<H>, post: impl Fn(&H) -> bool) {
    live.retain(|handle| post(handle));
}

#[cfg(test)]
mod tests;
