// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader's Trace tab (D-01-TRACE):
//! the tracing switch, the tree of connected devices and their controls to tick, the trace
//! lines with their Points, Find and warnings filters, the notice and the status text.
//!
//! No Qt. The rules and the exact order of what the models tell Qt: the list model
//! changes of the tree ([`ModelOp`], row by row so the list keeps its place) and of the lines,
//! and the model's own signals, all returned as [`Event`]s for the model layer to deliver at
//! the end of the step.
//!
//! What the program's owners supply, behind [`TraceEnv`]: the trace owner (`gremlin_core::trace`), the
//! connected devices and where each control goes in the open profile
//! (the trace targets), and the opening of the trace file in the shell.

use gremlin_core::pytext;
use gremlin_core::search_tags;
use gremlin_core::trace::Row;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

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

/// The Max size choices for trace.log, in MB.
pub const MAX_MB_CHOICES: [i64; 6] = [5, 10, 25, 50, 100, 250];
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

/// A connected joystick device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub uid: String,
    pub name: String,
    /// Each axis with the name shown for it (02 S150).
    pub axes: Vec<(i32, String)>,
    pub buttons: i32,
    pub hats: i32,
}

/// What is ticked on one device.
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
    /// The trace file's path.
    fn file_path(&self) -> String;
    fn main_is_file(&self) -> bool;
    fn older_is_file(&self) -> bool;
    /// The size of `trace.log.1`; `None` when it can't be read.
    fn older_size(&self) -> Option<u64>;
    fn max_mb(&self) -> i64;
    fn axis_rate(&self) -> f64;
    fn version(&self) -> i64;
    fn lines(&self) -> Vec<Line>;
    fn keep_on(&self) -> bool;
    fn set_keep_on(&self, on: bool);
    fn connected_devices(&self) -> Vec<Device>;
    /// Where each control goes in the open profile: `(kind, index)` to the text.
    fn targets(&self, device: &str) -> HashMap<(String, i32), String>;
    fn device_ticks(&self, device: &str) -> Ticks;
    fn oos_ticked(&self, device: &str) -> bool;
    fn hidhide_ticked(&self) -> bool;
    fn screen_saver_ticked(&self) -> bool;
    fn window_ticked(&self) -> bool;
    fn timing_ticked(&self) -> bool;
    /// The ticked OSC areas, in `OSC_AREAS` order.
    fn osc_ticked(&self) -> Vec<String>;
    /// The ticked Response Times parts, in `RESPONSE_PARTS` order.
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
    /// The ticked Memory parts, in `MEMORY_PARTS` order.
    fn memory_ticked(&self) -> Vec<String>;
    fn set_memory(&self, part: &str, on: bool);
    fn set_memory_all(&self, on: bool);
    /// The ticked Qt categories, in `QT_CATEGORIES` order.
    fn qt_categories_ticked(&self) -> Vec<String>;
    fn set_qt_category(&self, category: &str, on: bool);
    fn set_qt_categories_all(&self, on: bool);
    /// True while `QT_LOGGING_RULES` is set outside the program (01 S219).
    fn qt_rules_outside(&self) -> bool;
    /// The ticked rows of 01 S225 by key (`Row::key`), in `Row::ALL` order.
    fn rows_ticked(&self) -> Vec<String>;
    /// Ticks or unticks the row with that key; an unknown key changes nothing.
    fn set_row(&self, row: &str, on: bool);
    fn clear_view(&self);
    /// Empties trace.log: "" when done, else why not.
    fn clear_file(&self) -> String;
    /// "" when saved, else why the value was refused.
    fn set_max_mb(&self, text: &str) -> String;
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

/// One row of the device tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    pub kind: String,
    pub text: String,
    pub target: String,
    pub check: i32,
    pub count: String,
    pub expanded: bool,
    pub device: String,
    pub control: String,
    pub index: i32,
}

impl TreeRow {
    fn new(kind: &str) -> TreeRow {
        TreeRow {
            kind: kind.into(),
            text: String::new(),
            target: String::new(),
            check: 0,
            count: String::new(),
            expanded: false,
            device: String::new(),
            control: String::new(),
            index: 0,
        }
    }

    fn same(&self, other: &TreeRow) -> bool {
        (
            &self.kind,
            &self.device,
            &self.control,
            self.index,
            &self.text,
        ) == (
            &other.kind,
            &other.device,
            &other.control,
            other.index,
            &other.text,
        )
    }
}

/// The left list: device rows, their Out-of-step check, and when opened their axes, buttons
/// and hats; the HidHide, Screen Saver Mode and Window rows, then the OSC row and its five
/// areas, then the Timing row and the Response Times row with its nine parts, the Memory and
/// Qt categories rows with theirs, and last the seven rows of 01 S225 (one tick each).
#[derive(Default)]
pub struct TraceTree {
    rows: Vec<TreeRow>,
    open: HashSet<String>,
    devices: i32,
    controls: i32,
}

impl TraceTree {
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    pub fn toggle_open(&mut self, device: &str, env: &dyn TraceEnv, ops: &mut Vec<ModelOp>) {
        if !self.open.remove(device) {
            self.open.insert(device.to_string());
        }
        self.rebuild(env, ops);
    }

    fn build(&mut self, env: &dyn TraceEnv) -> Vec<TreeRow> {
        let mut rows: Vec<TreeRow> = Vec::new();
        let (mut devices, mut controls) = (0, 0);
        for dev in env.connected_devices() {
            let ticks = env.device_ticks(&dev.uid);
            let total = dev.axes.len() as i64 + i64::from(dev.buttons) + i64::from(dev.hats);
            let n = if ticks.all {
                total
            } else {
                dev.axes
                    .iter()
                    .filter(|a| ticks.axis.contains(&a.0))
                    .count() as i64
                    + ticks
                        .button
                        .iter()
                        .filter(|b| (1..=dev.buttons).contains(b))
                        .count() as i64
                    + ticks
                        .hat
                        .iter()
                        .filter(|h| (1..=dev.hats).contains(h))
                        .count() as i64
            };
            let empty = total == 0;
            if ticks.all || n > 0 {
                devices += 1;
                controls += n as i32;
            }
            let opened = self.open.contains(&dev.uid) && !empty;
            let mut row = TreeRow::new("device");
            row.text = dev.name.clone();
            row.device = dev.uid.clone();
            row.expanded = opened;
            row.check = if empty {
                if ticks.all {
                    2
                } else {
                    0
                }
            } else {
                check(n, total)
            };
            row.count = if empty {
                String::new()
            } else {
                format!("{n} of {total}")
            };
            rows.push(row);
            if empty {
                continue;
            }
            let mut oos = TreeRow::new("oos");
            oos.device = dev.uid.clone();
            oos.check = if env.oos_ticked(&dev.uid) { 2 } else { 0 };
            oos.text = "Out-of-step check (stick vs vJoy, every 1 s)".into();
            rows.push(oos);
            if !opened {
                continue;
            }
            let goes = env.targets(&dev.uid);
            let control = |kind: &str, index: i32, text: String| -> TreeRow {
                let mut row = TreeRow::new("control");
                row.device = dev.uid.clone();
                row.control = kind.into();
                row.index = index;
                row.text = text;
                row.target = goes
                    .get(&(kind.to_string(), index))
                    .cloned()
                    .unwrap_or_default();
                row.check = if ticks.all || ticks.of(kind).contains(&index) {
                    2
                } else {
                    0
                };
                row
            };
            let header = |text: &str| -> TreeRow {
                let mut row = TreeRow::new("header");
                row.text = text.into();
                row.device = dev.uid.clone();
                row
            };
            if !dev.axes.is_empty() {
                rows.push(header("Axes"));
                rows.extend(dev.axes.iter().map(|a| control("axis", a.0, a.1.clone())));
            }
            if dev.buttons > 0 || dev.hats > 0 {
                rows.push(header("Buttons and hats"));
                rows.extend((1..=dev.buttons).map(|b| control("button", b, format!("Button {b}"))));
                rows.extend((1..=dev.hats).map(|h| control("hat", h, format!("Hat {h}"))));
            }
        }
        rows.push(TreeRow::new("sep"));
        let flag = |kind: &str, text: &str, on: bool| -> TreeRow {
            let mut row = TreeRow::new(kind);
            row.text = text.into();
            row.check = if on { 2 } else { 0 };
            row
        };
        rows.push(flag(
            "hidhide",
            "HidHide (calls, changes, sticks not hidden)",
            env.hidhide_ticked(),
        ));
        rows.push(flag(
            "screen-saver",
            "Screen Saver Mode (listening, countdown, holds, scans)",
            env.screen_saver_ticked(),
        ));
        rows.push(flag(
            "window",
            "Window (shown, hidden, tray, pages, display and sleep)",
            env.window_ticked(),
        ));
        let areas = env.osc_ticked();
        let total = OSC_AREAS.len() as i64;
        let mut osc = TreeRow::new("osc");
        osc.text = "OSC".into();
        osc.check = check(areas.len() as i64, total);
        osc.count = format!("{} of {total}", areas.len());
        rows.push(osc);
        for (area, name) in OSC_AREAS {
            let mut row = TreeRow::new("osc-area");
            row.control = area.into();
            row.text = name.into();
            row.check = if areas.iter().any(|a| a == area) {
                2
            } else {
                0
            };
            rows.push(row);
        }
        rows.push(flag(
            "timing",
            "Timing (waits, actions, end to end, stalls)",
            env.timing_ticked(),
        ));
        let parts = env.response_ticked();
        let total = RESPONSE_PARTS.len() as i64;
        let mut response = TreeRow::new("response");
        response.text = "Response Times".into();
        response.check = check(parts.len() as i64, total);
        response.count = format!("{} of {total}", parts.len());
        rows.push(response);
        for (part, name) in RESPONSE_PARTS {
            let mut row = TreeRow::new("response-part");
            row.control = part.into();
            row.text = name.into();
            row.check = if parts.iter().any(|p| p == part) {
                2
            } else {
                0
            };
            rows.push(row);
        }
        Self::counted_group(
            &mut rows,
            ("memory", "Memory", "memory-part"),
            &MEMORY_PARTS,
            &env.memory_ticked(),
        );
        Self::counted_group(
            &mut rows,
            ("qt-categories", "Qt categories", "qt-category"),
            &QT_CATEGORIES,
            &env.qt_categories_ticked(),
        );
        let ticked = env.rows_ticked();
        for row in Row::ALL {
            let mut tick = flag(
                "trace-row",
                row.name(),
                ticked.iter().any(|key| key == row.key()),
            );
            tick.control = row.key().into();
            rows.push(tick);
        }
        self.devices = devices;
        self.controls = controls;
        rows
    }

    /// A parent row "N of M" followed by its part rows (the Memory and Qt categories rows).
    fn counted_group(
        rows: &mut Vec<TreeRow>,
        (kind, text, part_kind): (&str, &str, &str),
        parts: &[(&str, &str)],
        ticked: &[String],
    ) {
        let total = parts.len() as i64;
        let mut parent = TreeRow::new(kind);
        parent.text = text.into();
        parent.check = check(ticked.len() as i64, total);
        parent.count = format!("{} of {total}", ticked.len());
        rows.push(parent);
        for (key, name) in parts {
            let mut row = TreeRow::new(part_kind);
            row.control = (*key).into();
            row.text = (*name).into();
            row.check = if ticked.iter().any(|t| t == key) {
                2
            } else {
                0
            };
            rows.push(row);
        }
    }

    /// Builds the rows again and tells the list what changed: rows the same at both ends
    /// stay, the middle is replaced.
    pub fn rebuild(&mut self, env: &dyn TraceEnv, ops: &mut Vec<ModelOp>) {
        let new = self.build(env);
        let old = std::mem::take(&mut self.rows);
        let shorter = old.len().min(new.len());
        let mut head = 0;
        while head < shorter && old[head].same(&new[head]) {
            head += 1;
        }
        let mut tail = 0;
        while tail < shorter - head && old[old.len() - 1 - tail].same(&new[new.len() - 1 - tail]) {
            tail += 1;
        }
        let old_mid = old.len() - head - tail;
        let new_mid = new.len() - head - tail;
        if old_mid == new_mid {
            // Same rows, other ticks.
            let last = new.len().checked_sub(1);
            self.rows = new;
            if let Some(last) = last {
                ops.push(ModelOp::DataChanged { first: 0, last });
            }
            return;
        }
        if old_mid > 0 {
            ops.push(ModelOp::Remove {
                first: head,
                last: head + old_mid - 1,
            });
        }
        if new_mid > 0 {
            ops.push(ModelOp::Insert {
                first: head,
                last: head + new_mid - 1,
            });
        }
        let last = new.len().saturating_sub(1);
        self.rows = new;
        ops.push(ModelOp::DataChanged { first: 0, last });
    }
}

/// The lines shown.
#[derive(Default)]
pub struct TraceLines {
    pub rows: Vec<Line>,
}

impl TraceLines {
    pub fn show(&mut self, rows: Vec<Line>, ops: &mut Vec<ModelOp>) {
        let old = self.rows.len();
        if rows.len() >= old && rows[..old] == self.rows[..] {
            if rows.len() > old {
                ops.push(ModelOp::Insert {
                    first: old,
                    last: rows.len() - 1,
                });
                self.rows = rows;
            }
            return;
        }
        ops.push(ModelOp::Reset);
        self.rows = rows;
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

/// "25 MB" or "2 per second" picked from the list: the number.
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
    since: String,
    notice: String,
    file: String,
    has_file: bool,
    file_detail: String,
    clear_error: String,
    max_mb: i64,
    max_mb_error: String,
    axis_rate: f64,
    axis_rate_error: String,
}

impl TraceView {
    pub fn new(env: Arc<dyn TraceEnv>) -> TraceView {
        let mut view = TraceView {
            max_mb: env.max_mb(),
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
            since: String::new(),
            notice: String::new(),
            file: String::new(),
            has_file: false,
            file_detail: String::new(),
            clear_error: String::new(),
            max_mb_error: String::new(),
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

    /// The trace owner told that tracing or a setting changed (`trace.on_change`).
    pub fn switched(&mut self) {
        self.version = -1;
        self.refresh();
        self.events.push(Event::Changed);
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
    pub fn device_count(&self) -> i32 {
        self.tree.devices
    }
    pub fn control_count(&self) -> i32 {
        self.tree.controls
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
    pub fn has_file(&self) -> bool {
        self.has_file
    }
    pub fn clear_error(&self) -> &str {
        &self.clear_error
    }
    pub fn max_mb_choices(&self) -> Vec<String> {
        MAX_MB_CHOICES.iter().map(|mb| mb.to_string()).collect()
    }
    pub fn max_mb_text(&self) -> String {
        self.max_mb.to_string()
    }
    pub fn max_mb(&self) -> i64 {
        self.max_mb
    }
    pub fn max_mb_error(&self) -> &str {
        &self.max_mb_error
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
    pub fn points_text(&self) -> String {
        if self.points.len() == POINTS.len() {
            "All".into()
        } else if self.points.is_empty() {
            "None".into()
        } else {
            self.points().join(" · ")
        }
    }
    pub fn find(&self) -> &str {
        &self.find
    }
    pub fn set_find(&mut self, value: &str) {
        if self.find != value {
            self.find = value.to_string();
            self.apply();
            self.events.push(Event::Changed);
        }
    }
    pub fn warnings_only(&self) -> bool {
        self.warnings_only
    }
    pub fn set_warnings_only(&mut self, value: bool) {
        if self.warnings_only != value {
            self.warnings_only = value;
            self.apply();
            self.events.push(Event::Changed);
        }
    }

    fn apply(&mut self) {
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
        let before = self.lines.rows.len();
        let mut ops = Vec::new();
        let count = rows.len();
        self.lines.show(rows, &mut ops);
        self.events.extend(ops.into_iter().map(Event::Lines));
        if count > before {
            self.events.push(Event::LinesAdded);
        }
    }

    // --- the slots -------------------------------------------------------------

    pub fn refresh(&mut self) {
        let env = self.env.clone();
        let mut notify = false;
        let since = since_text(env.as_ref());
        let notice = env.notice();
        let size = env.file_size();
        let older = env.older_is_file();
        let file_text = format!(
            "{FILE_NAME} {} of {} MB{}",
            size_text(size),
            env.max_mb(),
            if older { " (one older copy kept)" } else { "" }
        );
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
        let (max_mb, axis_rate) = (env.max_mb(), env.axis_rate());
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
        if self.has_file != has_file {
            self.has_file = has_file;
            notify = true;
        }
        if self.max_mb != max_mb {
            self.max_mb = max_mb;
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
            self.apply();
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
        self.apply();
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

    /// Empties trace.log, deletes trace.log.1 and clears the view. A failure shows in the tab.
    pub fn clear_file(&mut self) {
        self.clear_error = self.env.clear_file();
        self.version = -1;
        self.refresh();
        self.events.push(Event::Changed);
    }

    pub fn dismiss_clear_error(&mut self) {
        self.clear_error.clear();
        self.events.push(Event::Changed);
    }

    /// Picked or typed (1 to 1000 MB); refused: the reason shows and the value stays.
    pub fn set_max_mb_text(&mut self, text: &str) {
        self.max_mb_error = self.env.set_max_mb(&typed(text, "MB"));
        self.refresh();
        self.events.push(Event::Changed);
    }

    /// Picked or typed (0.1 to 50 per second); refused: the reason shows and the value stays.
    pub fn set_axis_rate_text(&mut self, text: &str) {
        self.axis_rate_error = self.env.set_axis_rate(&typed(text, "per second"));
        self.refresh();
        self.events.push(Event::Changed);
    }

    /// What Show File opens: the trace file, or its folder when there is none yet.
    pub fn show_file_target(&self) -> String {
        let path = self.env.file_path();
        if self.env.main_is_file() {
            return path;
        }
        std::path::Path::new(&path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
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
    pub ticked_devices: usize,
    pub hidhide: bool,
    pub screen_saver: bool,
    pub window: bool,
    pub timing: bool,
    pub osc: Vec<String>,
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
    let mut rows = vec![format!("{} device(s)", info.ticked_devices)];
    for (label, on) in [
        ("HidHide", info.hidhide),
        ("Screen Saver Mode", info.screen_saver),
        ("Window", info.window),
        ("Timing", info.timing),
    ] {
        if on {
            rows.push(label.to_string());
        }
    }
    rows.extend(info.osc.iter().map(|area| format!("OSC {area}")));
    lines.push(format!("Trace rows ticked: {}", rows.join(", ")));
    lines.push(format!(
        "Keep tracing on: {}",
        if info.keep_on { "on" } else { "off" }
    ));
    lines
}

#[cfg(test)]
mod tests;
