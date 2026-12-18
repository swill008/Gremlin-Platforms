// SPDX-License-Identifier: GPL-3.0-only

//! The tester window's data, without Qt (Python `gremlin/input_tester/model.py`,
//! `InputTesterModel`, D-02-INPUT-TESTER). The Qt object is a thin shell over
//! [`TesterCore`]: it forwards its slots and timers, reads its property values (JSON, turned
//! into QVariants) and emits the [`Signal`]s the core queued.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::compare::{self, Verdict};
use crate::devices::{
    axis_name, DeviceReader, HidDevice, HidSkip, Kind, LiveValues, OpenResult, SeenDevice,
    Signature, ACCESS_DENIED, XINPUT_AXES,
};
use crate::log::{log_path, TesterLog};
use crate::logfiles::{self, Follower, LogSource, Tail};
use crate::pytext;
use crate::result;
use crate::timefmt::{self, LocalMicros, NowFn};

/// The tester's own version (02 S149): raised by hand when the tester changes.
pub const TESTER_VERSION: &str = "1.0";
pub const POLL_MS: u64 = 16;
pub const FILE_POLL_S: f64 = 1.0;
pub const ACTIVE_S: f64 = 0.3;
/// Follow input (item 7): axis moves under this never switch; after a switch, hold this
/// long before switching to another device.
pub const FOLLOW_AXIS: f64 = 0.05;
pub const FOLLOW_HOLD_S: f64 = 1.0;

const DENIED_TEXT: &str = "access denied (5): refused, HidHide is hiding it from this program";
const PLAIN_LOG_NOTE: &str = "This log is kept in this window only, because the tester wasn't opened from Gremlin-Platforms.";
const TESTER_LOG_LIMIT: &str = "1 MB";
pub const SOURCE_NOTE: &str = "Running from source: HidHide sees python.exe, the same as Gremlin-Platforms — use the built tester (tools/build_input_tester.py) to test hiding.";

fn stale_text(what: &str, time: &str) -> String {
    format!(
        "HidHide changed after this tester started ({what}, {time}). HidHide only checks \
         devices when they're opened, so what you see may be out of date."
    )
}

fn stale_log(what: &str, time: &str) -> String {
    format!(
        "HidHide changed after this tester started ({what} {time}): restart to see the \
         current result"
    )
}

/// A Qt signal the model has to emit; the core queues them in the order Python emitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    RowsChanged,
    ActivityChanged,
    SelectedChanged,
    LiveChanged,
    VerdictChanged,
    LogSourcesChanged,
    LogChanged,
    LogFollowChanged,
    StaleChanged,
    FollowInputChanged,
    InputFollowed(String),
}

/// Starts a new tester with these arguments (program first).
pub type Starter = Box<dyn FnMut(&[String]) -> std::io::Result<()> + Send>;

/// Everything the core uses from outside, so tests run on fakes.
pub struct Deps {
    pub reader: Box<dyn DeviceReader>,
    /// Seconds that only go forward.
    pub clock: Box<dyn Fn() -> f64 + Send>,
    /// Local wall-clock time.
    pub now: NowFn,
    /// Seconds east of UTC at a UTC second (for times with an offset).
    pub offset_at_utc: Arc<dyn Fn(i64) -> i64 + Send + Sync>,
    /// Starts a new tester with these arguments (program first).
    pub starter: Starter,
    pub quit_app: Box<dyn FnMut() + Send>,
    pub open_folder: Box<dyn FnMut(&Path) -> bool + Send>,
    pub clipboard: Box<dyn FnMut(&str) + Send>,
    /// The program's own arguments, program path first.
    pub argv: Vec<String>,
    /// The program image HidHide matches.
    pub exe: String,
    pub exe_dir: PathBuf,
    pub cwd: PathBuf,
    /// Running from source (the Python tester); the Rust exe never is.
    pub from_source: bool,
}

/// `--gremlin-dir` when it names an existing folder by full path, else `None` (plain
/// tester: no comparison, and nothing is written anywhere).
pub fn valid_gremlin_dir(value: Option<&str>) -> Option<PathBuf> {
    let value = value.filter(|v| !v.is_empty())?;
    let path = PathBuf::from(value);
    (path.is_absolute() && path.is_dir()).then_some(path)
}

/// The program with the same arguments: the exe when built, the script after the
/// interpreter when from source.
pub fn restart_args(argv: &[String], exe: &str, from_source: bool) -> Vec<String> {
    let args = argv.get(1..).unwrap_or_default();
    let mut out = vec![exe.to_owned()];
    if from_source {
        out.push(argv.first().cloned().unwrap_or_default());
    }
    out.extend(args.iter().cloned());
    out
}

/// expected.json without its write time: what a change is compared on.
fn content(expected: Option<&Map<String, Value>>) -> Option<Map<String, Value>> {
    expected.map(|e| {
        e.iter()
            .filter(|(k, _)| k.as_str() != "written")
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    })
}

/// One row as the list shows it (Python `_row_dict`).
#[derive(Clone, Debug)]
struct RowView {
    key: String,
    section: &'static str,
    kind: &'static str,
    name: String,
    sub: String,
    icon: &'static str,
    icon_style: &'static str,
    tag: &'static str,
    tag_style: &'static str,
    hint: &'static str,
    detail: &'static str,
    verdict: &'static str,
    seen: bool,
    greyed: bool,
    live: bool,
    in_gremlin: String,
    windows_name: String,
    ids: String,
    expected: &'static str,
    axis_count: u32,
    button_count: u32,
    hat_count: u32,
}

fn icon_for(verdict: &str) -> (&'static str, &'static str) {
    match verdict {
        "ok" => ("✓", "ok"),
        "bad" | "missing" => ("✗", "no"),
        "unknown" => ("?", "q"),
        _ => ("", ""),
    }
}

fn row_view(row: &compare::Row) -> RowView {
    let (icon, icon_style) = icon_for(row.verdict);
    let mut tag_style = match row.verdict {
        "ok" => "ok",
        "bad" | "missing" => "bad",
        "unknown" => "q",
        _ => "",
    };
    if row.verdict == "ok" && !row.used {
        tag_style = "e";
    }
    let mut sub = row.in_gremlin.clone();
    if row.kind == "stick" {
        // Gremlin-Platforms' name is the row name; Windows' name and what it feeds below.
        sub = row.windows_name.clone();
        if !row.feeds.is_empty() {
            sub = if sub.is_empty() {
                format!("feeds {}", row.feeds)
            } else {
                format!("{sub} · feeds {}", row.feeds)
            };
        }
    } else if row.kind == "other" && !row.ids.is_empty() {
        sub = if row.in_gremlin.is_empty() {
            row.ids.clone()
        } else {
            format!("{} · {}", row.ids, row.in_gremlin)
        };
    } else if sub.is_empty() {
        sub = row.ids.clone();
    }
    let device = row.device.as_ref();
    RowView {
        key: row.key.clone(),
        section: row.section,
        kind: row.kind,
        name: row.name.clone(),
        sub,
        icon,
        icon_style,
        tag: row.tag(),
        tag_style,
        hint: row.hint(),
        detail: row.detail(),
        verdict: row.verdict,
        seen: row.seen,
        greyed: row.expect.as_deref() == Some("hidden") && !row.seen,
        live: device.is_some(),
        in_gremlin: row.in_gremlin.clone(),
        windows_name: row.windows_name.clone(),
        ids: row.ids.clone(),
        expected: row.should_be(),
        axis_count: device.map_or(0, |d| d.axes),
        button_count: device.map_or(0, |d| d.buttons),
        hat_count: device.map_or(0, |d| d.hats),
    }
}

/// One shown line of the Logs tab.
#[derive(Clone, Debug)]
struct ShownLine {
    n: usize,
    time: String,
    text: String,
    warn: bool,
    matched: bool,
}

type OpenKey = (String, String, bool, u32, String, String);

pub struct TesterCore {
    deps: Deps,
    gremlin_dir: Option<PathBuf>,
    signals: Vec<Signal>,
    hid: Vec<HidDevice>,
    hid_skips: Vec<HidSkip>,
    started_at: LocalMicros,
    stale: Option<(String, String)>,
    logged_opens: HashSet<OpenKey>,
    follow_input: bool,
    all_shown: bool,
    follow_base: HashMap<String, LiveValues>,
    follow_hold_until: f64,
    seen: Vec<SeenDevice>,
    expected: Option<Map<String, Value>>,
    expected_problem: String,
    expected_mtime: Option<std::time::SystemTime>,
    verdict: Verdict,
    last_result: Option<Value>,
    rows: Vec<RowView>,
    selected_key: String,
    values: HashMap<String, LiveValues>,
    signatures: HashMap<String, Signature>,
    changed_at: HashMap<String, f64>,
    activity: HashMap<String, bool>,
    exe: String,
    log: TesterLog,
    log_sources: Vec<LogSource>,
    log_source: &'static str,
    log_follow: bool,
    log_warn_only: bool,
    log_find: String,
    find_pos: i64,
    log_raw: Vec<String>,
    log_tail: Tail,
    log_shown: Vec<ShownLine>,
    follower: Follower,
    log_version: i64,
    first_refresh: bool,
}

impl TesterCore {
    /// Starts the tester: logs the start line, reads devices and expected.json, compares,
    /// loads the tester log.
    pub fn new(gremlin_dir: Option<&str>, deps: Deps) -> Self {
        let gremlin_dir = valid_gremlin_dir(gremlin_dir);
        let started_at = (deps.now)();
        let log = TesterLog::new(gremlin_dir.as_deref().map(log_path), Arc::clone(&deps.now));
        let log_sources = logfiles::sources(gremlin_dir.as_deref(), &deps.exe_dir, Some(&deps.cwd));
        let exe = deps.exe.clone();
        let mut core = Self {
            deps,
            gremlin_dir,
            signals: Vec::new(),
            hid: Vec::new(),
            hid_skips: Vec::new(),
            started_at,
            stale: None,
            logged_opens: HashSet::new(),
            follow_input: true,
            all_shown: false,
            follow_base: HashMap::new(),
            follow_hold_until: -1e9,
            seen: Vec::new(),
            expected: None,
            expected_problem: String::new(),
            expected_mtime: None,
            verdict: Verdict::none(),
            last_result: None,
            rows: Vec::new(),
            selected_key: String::new(),
            values: HashMap::new(),
            signatures: HashMap::new(),
            changed_at: HashMap::new(),
            activity: HashMap::new(),
            exe,
            log,
            log_sources,
            log_source: logfiles::TESTER,
            log_follow: true,
            log_warn_only: false,
            log_find: String::new(),
            find_pos: -1,
            log_raw: Vec::new(),
            log_tail: Tail::new(Vec::new(), 0, false, true),
            log_shown: Vec::new(),
            follower: Follower::new(None),
            log_version: -1,
            first_refresh: true,
        };
        core.log_start();
        core.refresh();
        core.load_log();
        core
    }

    /// The signals queued since the last call, in order.
    pub fn take_signals(&mut self) -> Vec<Signal> {
        std::mem::take(&mut self.signals)
    }

    fn emit(&mut self, signal: Signal) {
        self.signals.push(signal);
    }

    fn offset(&self) -> Arc<dyn Fn(i64) -> i64 + Send + Sync> {
        Arc::clone(&self.deps.offset_at_utc)
    }

    // tester.log lines (item 2) ----------------------------------------------------

    fn log_line(&mut self, text: &str, warn: bool) {
        self.log.add(text, warn);
        // The tester log shown and followed: reload at once.
        if self.log_source == logfiles::TESTER && self.log_follow {
            self.poll_log();
        }
    }

    fn log_start(&mut self) {
        let mode = if self.gremlin_dir.is_some() {
            "compared with Gremlin-Platforms"
        } else {
            "not opened from Gremlin-Platforms (this log is kept in the window only)"
        };
        let line = format!("Started · {} · {mode}", self.exe);
        self.log_line(&line, false);
    }

    fn log_expected(&mut self, first: bool) {
        if self.gremlin_dir.is_none() {
            return;
        }
        let Some(expected) = self.expected.clone() else {
            if self.expected_problem.is_empty() {
                self.log_line(
                    "Gremlin-Platforms' expected devices file (expected.json) wasn't found, so the devices are shown without a verdict.",
                    true,
                );
            } else {
                let line = format!(
                    "Gremlin-Platforms' expected devices file (expected.json) can't be read ({}), so the devices are shown without a verdict.",
                    self.expected_problem
                );
                self.log_line(&line, true);
            }
            return;
        };
        let written_raw = expected
            .get("written")
            .map_or_else(String::new, pytext::py_str);
        let offset = self.offset();
        let written = match timefmt::parse_iso(&written_raw, offset.as_ref()) {
            Some(t) => timefmt::hms(t),
            None => written_raw,
        };
        let head = if first {
            "Gremlin-Platforms' expected devices"
        } else {
            "Gremlin-Platforms' expected devices changed"
        };
        let shown = if written.is_empty() {
            "unknown"
        } else {
            written.as_str()
        };
        let line = format!("{head} (written {shown})");
        self.log_line(&line, false);
        let hidhide = expected
            .get("hidhide")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let truthy = |k: &str| hidhide.get(k).is_some_and(pytext::truthy);
        let state = if !truthy("present") {
            "not installed".to_owned()
        } else {
            let mode = pytext::casefold(
                &hidhide
                    .get("mode")
                    .map_or_else(|| "block".to_owned(), pytext::py_str),
            );
            [
                if truthy("cloak") {
                    "cloak on"
                } else {
                    "cloak off"
                },
                if mode == "allow" {
                    "Allow list"
                } else {
                    "Block list"
                },
                if truthy("tester_on_list") {
                    "this tester is on the list"
                } else {
                    "this tester isn't on the list"
                },
            ]
            .join(" · ")
        };
        self.log_line(&format!("HidHide (from Gremlin-Platforms): {state}"), false);
    }

    fn log_open_results(&mut self) {
        let results: Vec<OpenResult> = self.deps.reader.open_results();
        for res in results {
            let key = (
                res.kind.clone(),
                res.instance.clone(),
                res.ok,
                res.code,
                res.text.clone(),
                res.left_out.clone(),
            );
            if !self.logged_opens.insert(key) {
                continue;
            }
            if res.kind == "directinput" {
                let mut line = format!("DirectInput {} · listed", res.name);
                if !res.text.is_empty() && res.text != "listed" && res.text != "ok" {
                    line.push_str(&format!(" · {}", res.text));
                }
                self.log_line(&line, !res.ok);
                continue;
            }
            let answer = if res.ok {
                "ok".to_owned()
            } else if res.code == ACCESS_DENIED {
                DENIED_TEXT.to_owned()
            } else if !res.text.is_empty() {
                res.text.clone()
            } else {
                format!("error {}", res.code)
            };
            let label = [res.name.as_str(), res.instance.as_str()]
                .iter()
                .filter(|p| !p.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            let mut line = format!("HID {label} · open → {answer}");
            if !res.left_out.is_empty() {
                line.push_str(&format!(" · left out: {}", res.left_out));
            }
            self.log_line(&line, !res.ok && res.code != ACCESS_DENIED);
        }
    }

    // Work -------------------------------------------------------------------------

    fn expected_file(&self) -> Option<PathBuf> {
        self.gremlin_dir.as_deref().map(compare::expected_path)
    }

    fn read_expected(&mut self) {
        let path = self.expected_file();
        let (expected, problem) = match &path {
            Some(p) => compare::read_expected(p),
            None => (None, String::new()),
        };
        self.expected = expected;
        self.expected_problem = problem;
        self.expected_mtime = path
            .as_deref()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok());
        self.check_stale();
    }

    /// The file read now differs from before (an unreadable file is named once, not at
    /// every poll).
    fn expected_differs(&self, before: &Option<Map<String, Value>>, problem: &str) -> bool {
        content(before.as_ref()) != content(self.expected.as_ref())
            || problem != self.expected_problem
    }

    fn check_stale(&mut self) {
        let offset = self.offset();
        let stale = compare::stale_since(self.expected.as_ref(), self.started_at, offset.as_ref());
        if stale == self.stale {
            return;
        }
        self.stale = stale.clone();
        if let Some((what, time)) = stale {
            self.log_line(&stale_log(&what, &time), true);
        }
        self.emit(Signal::StaleChanged);
    }

    fn safe_snapshot(&mut self) -> Vec<SeenDevice> {
        match self.deps.reader.snapshot() {
            Ok(seen) => seen,
            Err(error) => {
                // A driver failure shows as "nothing seen".
                log::error!(target: "input_tester", "Device list failed: {error}");
                Vec::new()
            }
        }
    }

    /// Re-enumerates devices, re-reads expected.json and compares.
    pub fn refresh(&mut self) {
        self.seen = self.safe_snapshot();
        let (kept, skipped) = self.deps.reader.hid_scan();
        self.hid = kept;
        self.hid_skips = skipped;
        let before = (self.expected.clone(), self.expected_problem.clone());
        self.read_expected();
        // Refresh re-reads the file; it says "changed" only when it did.
        if self.first_refresh || self.expected_differs(&before.0, &before.1) {
            let first = self.first_refresh;
            self.log_expected(first);
        }
        self.first_refresh = false;
        self.recompare(false);
        self.log_open_results();
    }

    /// 1 s poll: expected.json mtime and the device list.
    pub fn check_changes(&mut self) {
        let mtime = self
            .expected_file()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok());
        let seen = self.safe_snapshot();
        let mut file_changed = mtime != self.expected_mtime;
        // The whole entry, not only the id: a device can come back under the same id with
        // another layout (an Xbox pad switched to DirectInput), and the rows and the axes
        // read follow it (02 S146).
        let devices_changed = seen != self.seen;
        if file_changed {
            let before = (self.expected.clone(), self.expected_problem.clone());
            self.read_expected();
            // Rewritten with the same devices and settings: not a change.
            file_changed = self.expected_differs(&before.0, &before.1);
            if file_changed {
                self.log_expected(false);
            }
        }
        if devices_changed {
            self.seen = seen;
        }
        if file_changed || devices_changed {
            self.recompare(false);
            self.log_open_results();
        } else {
            // Steam may start or stop at any time.
            self.recompare(true);
        }
    }

    fn recompare(&mut self, only_if_changed: bool) {
        let steam_on = self.deps.reader.steam_running();
        let offset = self.offset();
        let verdict = compare::compare(
            self.expected.as_ref(),
            &self.seen,
            steam_on,
            offset.as_ref(),
        );
        let data = result::result_data(&verdict);
        if only_if_changed && self.last_result.as_ref() == Some(&data) {
            return;
        }
        self.rows = verdict.rows.iter().map(row_view).collect();
        self.verdict = verdict;
        if !self.rows.iter().any(|r| r.key == self.selected_key) {
            self.selected_key = self
                .rows
                .iter()
                .filter(|r| r.live)
                .map(|r| r.key.clone())
                .min()
                .unwrap_or_default();
            if self.selected_key.is_empty() {
                if let Some(first) = self.rows.first() {
                    self.selected_key = first.key.clone();
                }
            }
        }
        if self.last_result.as_ref() != Some(&data) {
            self.last_result = Some(data);
            let top = compare::top_line(&self.verdict);
            let head = if top.is_empty() {
                format!("no comparison · {} devices", self.verdict.rows.len())
            } else {
                top
            };
            let warn = self.verdict.verdict == "fail";
            self.log_line(&format!("Result: {head}"), warn);
            if let Some(dir) = self.gremlin_dir.clone() {
                let written = timefmt::iso_seconds((self.deps.now)());
                if let Err(error) =
                    result::write_result(&dir.join("tester"), &self.verdict, &written)
                {
                    log::error!(target: "input_tester", "Writing result.json failed: {error}");
                }
            }
        }
        self.emit(Signal::RowsChanged);
        self.emit(Signal::VerdictChanged);
        self.emit(Signal::SelectedChanged);
        self.tick();
    }

    /// ~60 a second: live values and activity of every seen device.
    pub fn tick(&mut self) {
        let now = (self.deps.clock)();
        let mut live_changed = false;
        let seen = self.seen.clone();
        for device in &seen {
            let values = self.deps.reader.poll(device).unwrap_or_default();
            let signature = values.signature();
            let old = self.signatures.get(&device.key);
            if old != Some(&signature) {
                if old.is_some() {
                    self.changed_at.insert(device.key.clone(), now);
                }
                self.signatures.insert(device.key.clone(), signature);
                live_changed = true;
            }
            self.values.insert(device.key.clone(), values);
        }
        self.follow(now);
        let activity: HashMap<String, bool> = seen
            .iter()
            .map(|d| {
                let changed = self.changed_at.get(&d.key).copied().unwrap_or(-1e9);
                (d.key.clone(), now - changed < ACTIVE_S)
            })
            .collect();
        if activity != self.activity {
            self.activity = activity;
            self.emit(Signal::ActivityChanged);
        }
        if live_changed {
            self.emit(Signal::LiveChanged);
        }
    }

    fn moved(&mut self, key: &str, values: &LiveValues) -> bool {
        let Some(base) = self.follow_base.get(key) else {
            self.follow_base.insert(key.to_owned(), values.clone());
            return false;
        };
        if base.buttons != values.buttons || base.hats != values.hats {
            return true;
        }
        if base.axes.len() != values.axes.len() {
            return true;
        }
        base.axes
            .iter()
            .zip(&values.axes)
            .any(|(a, b)| (a - b).abs() > FOLLOW_AXIS)
    }

    /// Item 7: selects the device the user moves (noise guard, 1 s hold); never while the
    /// All devices view is shown.
    fn follow(&mut self, now: f64) {
        let live: Vec<String> = self
            .rows
            .iter()
            .filter(|r| r.live)
            .map(|r| r.key.clone())
            .collect();
        let mut moved = Vec::new();
        for key in live {
            if let Some(values) = self.values.get(&key).cloned() {
                if self.moved(&key, &values) {
                    moved.push(key);
                }
            }
        }
        for key in &moved {
            if let Some(values) = self.values.get(key).cloned() {
                self.follow_base.insert(key.clone(), values);
            }
        }
        if moved.is_empty() || !self.follow_input || self.all_shown {
            return;
        }
        if moved.contains(&self.selected_key) || now < self.follow_hold_until {
            return;
        }
        let target = moved[0].clone();
        self.follow_hold_until = now + FOLLOW_HOLD_S;
        self.selected_key = target.clone();
        self.emit(Signal::SelectedChanged);
        self.emit(Signal::LiveChanged);
        self.emit(Signal::InputFollowed(target));
    }

    // Logs tab (item 1) ------------------------------------------------------------

    fn source(&self) -> &LogSource {
        self.log_sources
            .iter()
            .find(|s| s.id == self.log_source)
            .unwrap_or(&self.log_sources[0])
    }

    fn source_path(&self) -> Option<PathBuf> {
        let source = self.source();
        if source.id == logfiles::TESTER {
            // None: window only (plain mode or not writable).
            return self.log.path().map(Path::to_path_buf);
        }
        source.path.clone()
    }

    /// Reads the selected source again and rebuilds the shown lines.
    fn load_log(&mut self) {
        let path = self.source_path();
        match &path {
            None => {
                self.log_raw = self.log.lines();
                self.log_tail = Tail::new(self.log_raw.clone(), 0, false, true);
                self.log_version = self.log.version as i64;
            }
            Some(p) => {
                self.log_tail = logfiles::read_tail(p, logfiles::TAIL_BYTES);
                self.log_raw = self.log_tail.lines.clone();
            }
        }
        if self.follower.path != path {
            self.follower = Follower::new(path);
        }
        self.rebuild_shown();
    }

    fn rebuild_shown(&mut self) {
        let find = pytext::casefold(&self.log_find);
        let mut shown = Vec::new();
        for (n, line) in self.log_raw.iter().enumerate() {
            let warn = logfiles::is_warning(line);
            if self.log_warn_only && !warn {
                continue;
            }
            let (stamp, text) = logfiles::split_line(line);
            shown.push(ShownLine {
                n,
                time: stamp,
                text,
                warn,
                matched: !find.is_empty() && pytext::casefold(line).contains(&find),
            });
        }
        self.log_shown = shown;
        let matches = self.matches();
        if matches.is_empty() {
            self.find_pos = -1;
        } else if !matches.contains(&self.find_pos) {
            self.find_pos = matches[0];
        }
        self.emit(Signal::LogChanged);
    }

    fn matches(&self) -> Vec<i64> {
        self.log_shown
            .iter()
            .enumerate()
            .filter(|(_, l)| l.matched)
            .map(|(i, _)| i as i64)
            .collect()
    }

    /// Every 0.5 s while Follow is on: reloads when the source changed.
    pub fn poll_log(&mut self) {
        if !self.log_follow {
            return;
        }
        if self.source_path().is_none() {
            if self.log.version as i64 != self.log_version {
                self.load_log();
            }
        } else if self.follower.changed() {
            self.load_log();
        }
    }

    pub fn log_source(&self) -> &'static str {
        self.log_source
    }

    pub fn set_log_source(&mut self, value: &str) {
        let Some(source) = self.log_sources.iter().find(|s| s.id == value) else {
            return;
        };
        let id = source.id;
        if id == self.log_source {
            return;
        }
        self.log_source = id;
        self.find_pos = -1;
        self.load_log();
        self.emit(Signal::LogSourcesChanged);
    }

    pub fn log_follow(&self) -> bool {
        self.log_follow
    }

    pub fn set_log_follow(&mut self, value: bool) {
        if value == self.log_follow {
            return;
        }
        self.log_follow = value;
        self.emit(Signal::LogFollowChanged);
        if self.log_follow {
            self.load_log();
        }
    }

    pub fn log_warnings_only(&self) -> bool {
        self.log_warn_only
    }

    pub fn set_log_warnings_only(&mut self, value: bool) {
        if value != self.log_warn_only {
            self.log_warn_only = value;
            self.find_pos = -1;
            self.rebuild_shown();
        }
    }

    pub fn log_find(&self) -> &str {
        &self.log_find
    }

    pub fn set_log_find(&mut self, value: &str) {
        if value != self.log_find {
            self.log_find = value.to_owned();
            self.find_pos = -1;
            self.rebuild_shown();
        }
    }

    pub fn log_find_count(&self) -> i64 {
        self.matches().len() as i64
    }

    pub fn log_find_pos(&self) -> i64 {
        self.find_pos
    }

    pub fn log_folder(&self) -> String {
        self.source_path()
            .and_then(|p| p.parent().map(|d| d.display().to_string()))
            .unwrap_or_default()
    }

    fn step_find(&mut self, step: i64) -> i64 {
        let matches = self.matches();
        if matches.is_empty() {
            self.find_pos = -1;
        } else if let Some(at) = matches.iter().position(|m| *m == self.find_pos) {
            let n = matches.len() as i64;
            self.find_pos = matches[(at as i64 + step).rem_euclid(n) as usize];
        } else {
            self.find_pos = if step > 0 {
                matches[0]
            } else {
                matches[matches.len() - 1]
            };
        }
        self.emit(Signal::LogChanged);
        self.find_pos
    }

    pub fn find_next(&mut self) -> i64 {
        self.step_find(1)
    }

    pub fn find_previous(&mut self) -> i64 {
        self.step_find(-1)
    }

    pub fn copy_log(&mut self) -> String {
        let text: String = self
            .log_shown
            .iter()
            .map(|l| {
                if l.time.is_empty() {
                    format!("{}\n", l.text)
                } else {
                    format!("{}  {}\n", l.time, l.text)
                }
            })
            .collect();
        (self.deps.clipboard)(&text);
        text
    }

    pub fn open_log_folder(&mut self) -> bool {
        let folder = self
            .source_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        if folder.as_os_str().is_empty() || !folder.is_dir() {
            return false;
        }
        (self.deps.open_folder)(&folder)
    }

    // Restart banner (item 3) -------------------------------------------------------

    pub fn stale_banner(&self) -> String {
        match &self.stale {
            Some((what, time)) => stale_text(what, time),
            None => String::new(),
        }
    }

    /// Starts the same program with the same arguments, then quits.
    pub fn restart_tester(&mut self) {
        let args = restart_args(&self.deps.argv, &self.deps.exe, self.deps.from_source);
        self.log_line(&format!("Restarting: {}", args.join(" ")), false);
        if let Err(error) = (self.deps.starter)(&args) {
            self.log_line(&format!("The tester couldn't restart: {error}"), true);
            return;
        }
        (self.deps.quit_app)();
    }

    // Follow input (item 7) ---------------------------------------------------------

    pub fn follow_input(&self) -> bool {
        self.follow_input
    }

    pub fn set_follow_input(&mut self, value: bool) {
        if value != self.follow_input {
            self.follow_input = value;
            self.emit(Signal::FollowInputChanged);
        }
    }

    pub fn all_devices_shown(&self) -> bool {
        self.all_shown
    }

    pub fn set_all_devices_shown(&mut self, value: bool) {
        if value != self.all_shown {
            self.all_shown = value;
            self.emit(Signal::FollowInputChanged);
        }
    }

    pub fn hid_skipped(&self) -> Value {
        Value::Array(
            self.hid_skips
                .iter()
                .map(|skip| {
                    let hex = |n: u32| {
                        if n != 0 {
                            format!("{n:04X}")
                        } else {
                            String::new()
                        }
                    };
                    let label = if skip.denied() {
                        "left out: access denied (hidden from this program)".to_owned()
                    } else {
                        format!("left out: {}", skip.reason)
                    };
                    json!({
                        "path": skip.path,
                        "name": skip.name,
                        "vid": hex(skip.vid),
                        "pid": hex(skip.pid),
                        "reason": skip.reason,
                        "denied": skip.denied(),
                        "label": label,
                    })
                })
                .collect(),
        )
    }

    // Properties --------------------------------------------------------------------

    pub fn compare_mode(&self) -> bool {
        self.expected.is_some()
    }

    pub fn verdict(&self) -> &'static str {
        self.verdict.verdict
    }

    pub fn verdict_text(&self) -> &'static str {
        match self.verdict.verdict {
            "pass" => compare::PASS_HEAD,
            "fail" => compare::FAIL_HEAD,
            _ => "",
        }
    }

    /// After verdictText on the top line: the counts in brackets on a pass (TW1), what's
    /// wrong on a fail (TW2).
    pub fn summary(&self) -> String {
        if self.verdict.verdict == "pass" {
            format!("({})", self.verdict.summary)
        } else {
            self.verdict.summary.clone()
        }
    }

    fn context(&self) -> String {
        if self.deps.from_source {
            format!("{} {SOURCE_NOTE}", self.verdict.context)
        } else {
            self.verdict.context.clone()
        }
    }

    pub fn context_line(&self) -> String {
        self.context()
    }

    pub fn steam_warning(&self) -> &'static str {
        self.verdict.steam_warning
    }

    pub fn version(&self) -> &'static str {
        TESTER_VERSION
    }

    pub fn exe_path(&self) -> &str {
        &self.exe
    }

    pub fn rows(&self) -> Value {
        Value::Array(
            self.rows
                .iter()
                .map(|r| {
                    json!({
                        "key": r.key,
                        "section": r.section,
                        "kind": r.kind,
                        "name": r.name,
                        "sub": r.sub,
                        "icon": r.icon,
                        "iconStyle": r.icon_style,
                        "tag": r.tag,
                        "tagStyle": r.tag_style,
                        "hint": r.hint,
                        "verdict": r.verdict,
                        "seen": r.seen,
                        "greyed": r.greyed,
                        "live": r.live,
                    })
                })
                .collect(),
        )
    }

    pub fn activity(&self) -> Value {
        Value::Object(
            self.activity
                .iter()
                .map(|(k, v)| (k.clone(), Value::Bool(*v)))
                .collect(),
        )
    }

    pub fn selected_key(&self) -> &str {
        &self.selected_key
    }

    pub fn set_selected_key(&mut self, key: &str) {
        if key != self.selected_key {
            self.selected_key = key.to_owned();
            self.emit(Signal::SelectedChanged);
            self.emit(Signal::LiveChanged);
        }
    }

    pub fn selected(&self) -> Value {
        let Some(r) = self.rows.iter().find(|r| r.key == self.selected_key) else {
            return json!({});
        };
        json!({
            "key": r.key,
            "name": r.name,
            "kind": r.kind,
            "tag": r.tag,
            "tagStyle": r.tag_style,
            "inGremlin": r.in_gremlin,
            "windowsName": r.windows_name,
            "ids": r.ids,
            "expected": r.expected,
            "detail": r.detail,
            "axisCount": r.axis_count,
            "buttonCount": r.button_count,
            "hatCount": r.hat_count,
            "seen": r.seen,
        })
    }

    fn selected_device(&self) -> Option<&SeenDevice> {
        self.seen.iter().find(|d| d.key == self.selected_key)
    }

    fn selected_values(&self) -> Option<&LiveValues> {
        self.selected_device().and_then(|d| self.values.get(&d.key))
    }

    fn axis_labels(device: &SeenDevice) -> Vec<String> {
        if device.kind == Kind::XInput {
            XINPUT_AXES.iter().map(|s| (*s).to_owned()).collect()
        } else {
            device.axis_ids.iter().map(|i| axis_name(*i)).collect()
        }
    }

    pub fn axes(&self) -> Value {
        let (Some(device), Some(values)) = (self.selected_device(), self.selected_values()) else {
            return json!([]);
        };
        Value::Array(
            Self::axis_labels(device)
                .into_iter()
                .zip(&values.axes)
                .map(|(label, value)| json!({"label": label, "value": value}))
                .collect(),
        )
    }

    pub fn buttons(&self) -> Value {
        self.selected_values()
            .map_or_else(|| json!([]), |v| json!(v.buttons))
    }

    pub fn hats(&self) -> Value {
        self.selected_values()
            .map_or_else(|| json!([]), |v| json!(v.hats))
    }

    pub fn all_devices(&self) -> Value {
        let section: HashMap<&str, &str> = self
            .rows
            .iter()
            .map(|r| (r.key.as_str(), r.section))
            .collect();
        let empty = LiveValues::default();
        Value::Array(
            self.seen
                .iter()
                .map(|d| {
                    let values = self.values.get(&d.key).unwrap_or(&empty);
                    json!({
                        "key": d.key,
                        "name": d.name,
                        "section": section.get(d.key.as_str()).copied().unwrap_or(""),
                        "axes": values.axes,
                        "buttons": values.buttons,
                        "hats": values.hats,
                    })
                })
                .collect(),
        )
    }

    pub fn hid_devices(&self) -> Value {
        Value::Array(
            self.hid
                .iter()
                .map(|h| {
                    json!({
                        "path": h.path,
                        "vid": format!("{:04X}", h.vid),
                        "pid": format!("{:04X}", h.pid),
                        "name": h.name,
                    })
                })
                .collect(),
        )
    }

    pub fn status_line(&self) -> String {
        let di = self
            .seen
            .iter()
            .filter(|d| d.kind == Kind::DirectInput)
            .count();
        let xi = self.seen.iter().filter(|d| d.kind == Kind::XInput).count();
        format!(
            "This window sees {} · {} · {} · updating {} times a second",
            plural(di, "joystick"),
            plural(xi, "Xbox controller"),
            plural(self.hid.len(), "game device"),
            // Python round(1000 / 16): 62.5 goes to the even 62.
            62
        )
    }

    pub fn result_text(&self) -> String {
        compare::result_text(&self.verdict, Some(&self.context()))
    }

    pub fn copy_result(&mut self) -> String {
        let text = self.result_text();
        (self.deps.clipboard)(&text);
        text
    }

    pub fn copy_path(&mut self) {
        let exe = self.exe.clone();
        (self.deps.clipboard)(&exe);
    }

    pub fn log_sources(&self) -> Value {
        Value::Array(
            self.log_sources
                .iter()
                .map(|s| {
                    json!({
                        "id": s.id,
                        "label": s.label,
                        "path": s.path.as_ref().map_or_else(String::new, |p| p.display().to_string()),
                        "exists": s.exists(),
                    })
                })
                .collect(),
        )
    }

    pub fn log_lines(&self) -> Value {
        Value::Array(
            self.log_shown
                .iter()
                .map(|l| {
                    json!({
                        "n": l.n,
                        "time": l.time,
                        "text": l.text,
                        "warn": l.warn,
                        "match": l.matched,
                    })
                })
                .collect(),
        )
    }

    pub fn log_note(&self) -> String {
        let Some(path) = self.source_path() else {
            return PLAIN_LOG_NOTE.to_owned();
        };
        if !self.log_tail.exists {
            return format!("{} wasn't found.", path.display());
        }
        if self.log_tail.truncated {
            return format!(
                "Showing the last {} of {}",
                logfiles::size_text(logfiles::TAIL_BYTES),
                logfiles::size_text(self.log_tail.size)
            );
        }
        String::new()
    }

    pub fn log_status(&self) -> String {
        let count = format!("{} lines", self.log_shown.len());
        let Some(path) = self.source_path() else {
            return format!("Tester log (in this window) · {count}");
        };
        let size = logfiles::size_text(self.log_tail.size);
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if self.log_source == logfiles::TESTER {
            return format!("{name} {size} of {TESTER_LOG_LIMIT} (one older copy kept) · {count}");
        }
        format!("{name} {size} · {count}")
    }
}

fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

#[cfg(test)]
mod tests;
