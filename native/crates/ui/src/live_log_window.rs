// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader's Config and Debug tabs and its Input Monitor tab (01 S125):
//! `LiveLog`, `DebugLog`, `InputMonitor`.
//!
//! No Qt. The rules: reading the log files (the stamp check, the 512 KB tail, Load Whole
//! File), splitting them into entries and the Show/Find filters, All logs (every file read
//! again only when it changed, merged by time), the Live session (rows kept, 20,000 at most,
//! dividers, the source filter), and the HTML the view shows. What happens on the screen is
//! returned as [`Event`]s in order: the signals (`changed`,
//! `appended`, `countsChanged`, `textChanged`) and the two edits of the view's document
//! (`DocAppend`, `DocDrop`). The model layer delivers them at the end of the step, the way
//! slot emits run inside the slot.
//!
//! What the program's owners supply, behind [`LogEnv`] / [`MonitorEnv`]: the file system
//! reads (plain, but the golden tests replay the model over a fake), the settings,
//! the log feed, the Input Monitor capture, the activity log, the profile-running
//! check and the logging handlers `clear()` empties.

pub mod error;

use error::LiveLogError;
use gremlin_core::{pyfloat, pytext, search_tags};

pub use gremlin_core::pytext::splitlines;

/// A row of a log view: its rank and text. Ranks: 0 debug, 1 info, 2 warning, 3 error;
/// [`DIVIDER`] a session divider; below 0 a dimmed Input Monitor row.
pub type Entry = (i32, String);

/// A session divider ("── Live started … ──"): always shown, in its own color.
pub const DIVIDER: i32 = 99;
/// Most lines a Live session view keeps; older ones drop off the top.
pub const MAX_SESSION: usize = 20000;
/// Only the end of a big file is read; older lines are in the file itself.
pub const TAIL_BYTES: u64 = 512 * 1024;
/// The levels the Show list offers, lowest first.
pub const DEBUG_LEVELS: [&str; 4] = ["All", "Info", "Warning", "Error"];
/// The widest the Trace tab's list is kept (logical px at 100 % scale).
pub const TRACE_LIST_MAX: i32 = 4000;
/// The diagnostic log files by their Log dropdown key.
pub const DEBUG_FILES: [(&str, &str); 4] = [
    ("system", "system.log"),
    ("user", "user.log"),
    ("event", "event.log"),
    ("qt", "qt.log"),
];
/// The merged (All logs) names, in the file order of `DEBUG_FILES`.
pub const MERGED_NAMES: [(&str, &str); 4] = [
    ("system", "System"),
    ("user", "Scripts"),
    ("event", "Events"),
    ("qt", "Qt"),
];

fn file_name(key: &str) -> Option<&'static str> {
    DEBUG_FILES.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
}

fn source_of(key: &str) -> Option<&'static str> {
    match key {
        "system" => Some("System"),
        "user" => Some("Scripts"),
        "event" => Some("Events"),
        _ => None,
    }
}

fn rank_of(level: &str) -> i32 {
    match level {
        "DEBUG" => 0,
        "INFO" => 1,
        "WARNING" => 2,
        "ERROR" | "CRITICAL" => 3,
        _ => 1,
    }
}

fn min_rank(level: &str) -> i32 {
    match level {
        "Info" => 1,
        "Warning" => 2,
        "Error" => 3,
        _ => 0,
    }
}

fn is_word(c: char) -> bool {
    pytext::is_alnum(c) || c == '_'
}

fn is_digit(c: char) -> bool {
    pytext::decimal_digit(c).is_some()
}

/// The byte length of the time stamp (`dddd-dd-dd dd:dd:dd`, 19 characters) a text starts with.
fn stamp_end(text: &str) -> Option<usize> {
    const SHAPE: &str = "dddd-dd-dd dd:dd:dd";
    let mut chars = text.char_indices();
    let mut end = 0;
    for s in SHAPE.chars() {
        let (i, c) = chars.next()?;
        let ok = if s == 'd' { is_digit(c) } else { c == s };
        if !ok {
            return None;
        }
        end = i + c.len_utf8();
    }
    Some(end)
}

/// `^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d(?:\s+|,)(?:(DEBUG|INFO|WARNING|ERROR|CRITICAL))?`:
/// `None` when the line is not an entry start, else the level word if there is one.
fn entry_match(line: &str) -> Option<Option<&'static str>> {
    let rest = &line[stamp_end(line)?..];
    let rest = match rest.chars().next() {
        Some(',') => &rest[1..],
        Some(c) if pytext::is_space(c) => rest.trim_start_matches(pytext::is_space),
        _ => return None,
    };
    Some(level_at(rest))
}

fn level_at(rest: &str) -> Option<&'static str> {
    ["DEBUG", "INFO", "WARNING", "ERROR", "CRITICAL"]
        .into_iter()
        .find(|word| {
            rest.strip_prefix(*word)
                .is_some_and(|after| !after.chars().next().is_some_and(is_word))
        })
}

/// `(rank, text)` for each entry. A line without a time stamp (a traceback) belongs to the
/// entry above it; an entry without a level (user scripts) counts as Info.
pub fn debug_entries(text: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in splitlines(text) {
        let found = entry_match(line);
        if found.is_some() || entries.is_empty() {
            let level = found.flatten();
            entries.push((rank_of(level.unwrap_or("INFO")), line.to_string()));
        } else if let Some(last) = entries.last_mut() {
            last.1.push('\n');
            last.1.push_str(line);
        }
    }
    entries
}

/// The entries at or above the Show level that contain the Find text.
pub fn filter_entries(entries: &[Entry], level: &str, find: &str) -> Vec<Entry> {
    let least = min_rank(level);
    entries
        .iter()
        .filter(|(rank, body)| *rank >= least && search_tags::finds(find, body))
        .cloned()
        .collect()
}

/// Entries with their log's name after the time stamp ("... [Qt] ...").
pub fn tagged(entries: &[Entry], name: &str) -> Vec<Entry> {
    entries
        .iter()
        .map(|(rank, text)| {
            let text = match stamp_end(text) {
                Some(end) => format!("{} [{name}]{}", &text[..end], &text[end..]),
                None => format!("[{name}] {text}"),
            };
            (*rank, text)
        })
        .collect()
}

/// The log an All logs entry came from, by its tag ("System" if none).
pub fn tag_source(text: &str) -> String {
    let rest = match stamp_end(text) {
        Some(end) if text[end..].starts_with(' ') => &text[end + 1..],
        _ => text,
    };
    if let Some(inner) = rest.strip_prefix('[') {
        let word: String = inner.chars().take_while(|c| is_word(*c)).collect();
        if !word.is_empty() && inner[word.len()..].starts_with(']') {
            return word;
        }
    }
    "System".to_string()
}

/// Every file's entries (name, its text), tagged, in time order; the same second keeps each
/// file's own order.
pub fn merged_entries(files: &[(String, String)]) -> Vec<Entry> {
    let mut rows: Vec<(String, usize, i32, String)> = Vec::new();
    for (name, text) in files {
        for (index, (rank, body)) in tagged(&debug_entries(text), name).into_iter().enumerate() {
            let head: Vec<char> = body.chars().take(4).collect();
            let stamp = if !head.is_empty() && head.iter().all(|c| pytext::is_digit(*c)) {
                body.chars().take(19).collect()
            } else {
                String::new()
            };
            rows.push((stamp, index, rank, body));
        }
    }
    rows.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    rows.into_iter()
        .map(|(_, _, rank, body)| (rank, body))
        .collect()
}

/// The colors the rows use.
#[derive(Debug, Clone)]
pub struct Colors {
    pub warn: String,
    pub error: String,
    pub divider: String,
    pub muted: String,
}

/// `html.escape(text)` (quotes too).
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

/// Rows as rich text: warnings and errors in color, dividers and dimmed rows in theirs.
/// Each row is its own paragraph, so rows can be added at the end and dropped from the top
/// without laying the whole view out again.
pub fn html_rows(rows: &[Entry], colors: &Colors) -> String {
    let mut out = String::new();
    for (rank, body) in rows {
        let text = html_escape(body).replace('\n', "<br>");
        let color = if *rank == DIVIDER {
            colors.divider.as_str()
        } else if *rank >= 3 {
            colors.error.as_str()
        } else if *rank == 2 {
            colors.warn.as_str()
        } else if *rank < 0 {
            colors.muted.as_str()
        } else {
            ""
        };
        let text = if color.is_empty() {
            text
        } else {
            format!("<span style=\"color:{color}\">{text}</span>")
        };
        out.push_str(&format!("<p style=\"margin:0;white-space:pre\">{text}</p>"));
    }
    out
}

/// How `after` follows from `before` by rows dropped from the top and rows added at the
/// end: `(dropped, kept)`, the first `kept` rows of `after` being the last ones of
/// `before`. `None` when it doesn't (a row changed or moved, the file was cut or replaced)
/// or when either side is empty; at least one row is always kept.
pub fn rows_moved_on(before: &[Entry], after: &[Entry]) -> Option<(usize, usize)> {
    if after.is_empty() {
        return None;
    }
    (0..before.len()).find_map(|drop| {
        let kept = before.len() - drop;
        let fits = kept <= after.len()
            && after[kept - 1] == before[before.len() - 1]
            && before[drop..] == after[..kept];
        fits.then_some((drop, kept))
    })
}

/// What the model layer has to do after a step, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Changed,
    Appended,
    CountsChanged,
    TextChanged,
    /// Add these rows (HTML paragraphs) at the end of the view's document, after a new
    /// block when `had` rows were already there.
    DocAppend {
        had: bool,
        html: String,
    },
    /// Remove the first `n` blocks of the view's document.
    DocDrop(usize),
}

/// A step's events with each signal sent once: a signal that comes again later in the
/// step, with no document edit between, is left out. The view reads the model again on
/// each signal, so a repeat drew the same rows again; a big log took most of a second for
/// each draw. Document edits and the order of what is kept stay as they were.
pub fn signals_once(events: Vec<Event>) -> Vec<Event> {
    let mut seen: Vec<Event> = Vec::new();
    let mut kept: Vec<Event> = Vec::with_capacity(events.len());
    for event in events.into_iter().rev() {
        if matches!(event, Event::DocAppend { .. } | Event::DocDrop(_)) {
            seen.clear();
            kept.push(event);
        } else if !seen.contains(&event) {
            seen.push(event.clone());
            kept.push(event);
        }
    }
    kept.reverse();
    kept
}

/// A line the log feed caught.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedEntry {
    pub rank: i32,
    pub source: String,
    pub text: String,
    pub seq: u64,
}

/// A file's `(size, mtime in ns)`.
pub type Stamp = (u64, i64);

/// What the Live Log Reader needs from the program (the logs folder, the configuration,
/// the log feed, the activity log, the event handler, the logging module).
pub trait LogEnv: Send + Sync {
    /// The logs folder, asked once.
    fn logs_dir(&self) -> String;
    /// The activity log file, asked once.
    fn activity_path(&self) -> String;
    fn stat(&self, path: &str) -> Option<Stamp>;
    fn is_file(&self, path: &str) -> bool;
    /// The bytes of the file from `offset` to its end; `None` when it can't be read.
    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>>;
    /// Writes the file (UTF-8); false when it can't be written.
    fn write_text(&self, path: &str, text: &str) -> bool;
    /// `QUrl(url).toLocalFile()` ("" when `url` is not a file URL).
    fn local_file(&self, url: &str) -> String;
    /// The last choice kept for "tab", "file", "level", "traceWidth" or "traceFolded" ("" when
    /// none).
    fn load_choice(&self, name: &str) -> String;
    fn save_choice(&self, name: &str, value: &str);
    fn start_empty(&self) -> bool;
    fn set_start_empty(&self, value: bool);
    /// Diagnostic logs is not Off.
    fn logging_on(&self) -> bool;
    fn profile_running(&self) -> bool;
    /// `time.strftime("%H:%M:%S")` now.
    fn hms(&self) -> String;
    fn feed_last_seq(&self) -> u64;
    fn feed_start(&self);
    fn feed_stop(&self);
    fn feed_entries_after(&self, seq: u64) -> Vec<FeedEntry>;
    fn feed_clear(&self);
    /// `clear()`: empties the file through the program's own log handler for `key`
    /// (`logging.getLogger(key)`) when it has it open; false when none did.
    fn truncate_through_handler(&self, key: &str, path: &str) -> bool;
    /// Empties the file (the fallback of `clear()`); the result is ignored.
    fn write_empty(&self, path: &str);
    /// `activity_log.flush()`.
    fn activity_flush(&self);
    /// `activity_log.empty(path)`; false when the file can't be written (OSError).
    fn activity_empty(&self, path: &str) -> bool;
    /// A slot that failed: the Rust slot logs this and carries on (RUST-H8-SLOT-RAISE).
    fn log_error(&self, text: &str);
}

fn join(dir: &str, name: &str) -> String {
    std::path::Path::new(dir)
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum StampState {
    None,
    One(Stamp),
    Many(Vec<Option<Stamp>>),
}

type Cached = (Option<Stamp>, String, bool);

/// The Config tab's file log (`LiveLog`).
pub struct LiveLog {
    env: std::sync::Arc<dyn LogEnv>,
    text: String,
    stamp: Option<Option<Stamp>>,
    path: Option<String>,
    events: Vec<Event>,
}

impl LiveLog {
    pub fn new(env: std::sync::Arc<dyn LogEnv>) -> LiveLog {
        LiveLog {
            env,
            text: String::new(),
            stamp: None,
            path: None,
            events: Vec::new(),
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn path(&mut self) -> String {
        if self.path.is_none() {
            self.path = Some(self.env.activity_path());
        }
        self.path.clone().unwrap_or_default()
    }

    pub fn refresh(&mut self) {
        self.env.activity_flush(); // lines still waiting in memory are shown too
        let path = self.path();
        let stamp = self.env.stat(&path);
        if self.stamp == Some(stamp) {
            return; // nothing new: no re-read
        }
        self.stamp = Some(stamp);
        let data = match stamp {
            None => String::new(),
            Some(_) => match self.env.read_from(&path, 0) {
                None => String::new(),
                Some(bytes) => match String::from_utf8(bytes) {
                    // `read_text` reads in text mode: "\r\n" and "\r" end lines as "\n".
                    Ok(text) => text.replace("\r\n", "\n").replace('\r', "\n"),
                    Err(err) => {
                        // The file's bytes are not valid text.
                        let at = err.utf8_error().valid_up_to();
                        let error = LiveLogError::BadValue(format!(
                            "the log file is not valid text (byte {at} can't be read)"
                        ));
                        self.env.log_error(&format!("refresh raised: {error}"));
                        return;
                    }
                },
            },
        };
        if data == self.text {
            return;
        }
        self.text = data;
        self.events.push(Event::TextChanged);
    }

    pub fn clear(&mut self) {
        let dest = self.path();
        if !self.env.activity_empty(&dest) {
            return;
        }
        self.text.clear();
        self.stamp = None;
        self.events.push(Event::TextChanged);
    }
}

/// The Debug tab (`DebugLog`).
pub struct DebugLog {
    env: std::sync::Arc<dyn LogEnv>,
    events: Vec<Event>,
    view: bool,
    view_deleted: bool,
    /// The view holds its redraws (text selected, or its tab not shown): its document is
    /// not edited in place.
    view_held: bool,
    drawn: bool,
    file: String,
    level: String,
    find: String,
    raw: Option<String>,
    /// `raw` split into entries, once per read (a Show or Find change filters these again).
    parsed: Option<Vec<Entry>>,
    shown: Vec<Entry>,
    total: usize,
    warn: String,
    error: String,
    divider: String,
    muted: String,
    on: bool,
    running: bool,
    whole: bool,
    cut: bool,
    stamp: StampState,
    live: bool,
    session: Option<Vec<(i32, String, String)>>,
    seq: u64,
    merged: Option<Vec<Entry>>,
    texts: Vec<(String, Cached)>,
    logs: Option<String>,
}

impl DebugLog {
    pub fn new(env: std::sync::Arc<dyn LogEnv>) -> DebugLog {
        DebugLog {
            env,
            events: Vec::new(),
            view: false,
            view_deleted: false,
            view_held: false,
            drawn: false,
            file: "system".into(),
            level: "All".into(),
            find: String::new(),
            raw: None,
            parsed: None,
            shown: Vec::new(),
            total: 0,
            warn: "#F0A30A".into(),
            error: "#F87171".into(),
            divider: "#F87171".into(),
            muted: "#9CA3AF".into(),
            on: true,
            running: false,
            whole: false,
            cut: false,
            stamp: StampState::None,
            live: false,
            session: None,
            seq: 0,
            merged: None,
            texts: Vec::new(),
            logs: None,
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn logs_dir(&mut self) -> String {
        if self.logs.is_none() {
            self.logs = Some(self.env.logs_dir());
        }
        self.logs.clone().unwrap_or_default()
    }

    /// The shown file's path, or the logs folder for All logs.
    pub fn path(&mut self) -> String {
        let dir = self.logs_dir();
        if self.file == "all" {
            return dir;
        }
        join(&dir, file_name(&self.file).unwrap_or("system.log"))
    }

    fn colors(&self) -> Colors {
        Colors {
            warn: self.warn.clone(),
            error: self.error.clone(),
            divider: self.divider.clone(),
            muted: self.muted.clone(),
        }
    }

    // --- the properties --------------------------------------------------------

    pub fn file(&self) -> &str {
        &self.file
    }
    pub fn level(&self) -> &str {
        &self.level
    }
    pub fn find(&self) -> &str {
        &self.find
    }
    pub fn warning_color(&self) -> &str {
        &self.warn
    }
    pub fn error_color(&self) -> &str {
        &self.error
    }
    pub fn divider_color(&self) -> &str {
        &self.divider
    }
    pub fn live(&self) -> bool {
        self.live
    }
    pub fn session(&self) -> bool {
        self.session.is_some()
    }
    pub fn truncated(&self) -> bool {
        self.cut
    }
    pub fn tail_kilobytes(&self) -> i32 {
        (TAIL_BYTES / 1024) as i32
    }
    pub fn logging_on(&self) -> bool {
        self.on
    }
    pub fn running(&self) -> bool {
        self.running
    }
    pub fn total_count(&self) -> i32 {
        self.total as i32
    }
    pub fn shown_count(&self) -> i32 {
        self.shown
            .iter()
            .filter(|(rank, _)| *rank != DIVIDER)
            .count() as i32
    }
    pub fn html(&self) -> String {
        html_rows(&self.shown, &self.colors())
    }
    pub fn start_empty(&self) -> bool {
        self.env.start_empty()
    }
    pub fn exists(&mut self) -> bool {
        if self.file == "all" {
            let dir = self.logs_dir();
            return MERGED_NAMES
                .iter()
                .any(|(k, _)| self.env.is_file(&join(&dir, file_name(k).unwrap_or(""))));
        }
        let path = self.path();
        self.env.is_file(&path)
    }

    // --- the setters -----------------------------------------------------------

    /// `set`: a changed text property redraws.
    fn set_text(&mut self, which: &str, value: &str) {
        let slot = match which {
            "level" => &mut self.level,
            "find" => &mut self.find,
            "warn" => &mut self.warn,
            "error" => &mut self.error,
            _ => &mut self.divider,
        };
        if slot != value {
            *slot = value.to_string();
            self.apply();
        }
    }

    pub fn set_level(&mut self, value: &str) {
        if DEBUG_LEVELS.contains(&value) {
            self.env.save_choice("level", value);
        }
        self.set_text("level", value);
    }
    pub fn set_find(&mut self, value: &str) {
        self.set_text("find", value);
    }
    pub fn set_warning_color(&mut self, value: &str) {
        self.set_text("warn", value);
    }
    pub fn set_error_color(&mut self, value: &str) {
        self.set_text("error", value);
    }
    pub fn set_divider_color(&mut self, value: &str) {
        self.set_text("divider", value);
    }

    pub fn set_start_empty(&mut self, value: bool) {
        self.env.set_start_empty(value);
        self.events.push(Event::Changed);
    }

    pub fn set_file(&mut self, value: &str) {
        if value == self.file {
            return;
        }
        self.file = value.to_string();
        if !self.live {
            self.env.save_choice("file", value);
        }
        if self.session.is_some() {
            if self.live {
                self.apply(); // a session is only filtered by its source
                return;
            }
            // Live stopped: picking a log leaves the session for that log.
            self.session = None;
        }
        self.whole = false;
        self.reload();
        self.apply();
    }

    pub fn set_live(&mut self, on: bool) {
        if on == self.live {
            return;
        }
        self.live = on;
        if on {
            let empty = self.env.start_empty();
            if self.session.is_none() || empty {
                // Keep what the file view showed (unless Start empty): one file, or All
                // logs (each entry's log from its tag).
                if empty {
                    self.session = Some(Vec::new());
                } else if self.file == "all" {
                    self.session = Some(
                        self.merged
                            .clone()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(rank, text)| (rank, tag_source(&text), text))
                            .collect(),
                    );
                } else {
                    let source = source_of(&self.file).unwrap_or("System").to_string();
                    self.session = Some(
                        debug_entries(self.raw.as_deref().unwrap_or(""))
                            .into_iter()
                            .map(|(rank, text)| (rank, source.clone(), text))
                            .collect(),
                    );
                }
            }
            self.seq = self.env.feed_last_seq();
            self.file = "all".into();
            self.divide("started");
            self.env.feed_start();
        } else {
            self.env.feed_stop();
            self.take_new();
            self.divide("stopped");
        }
        self.apply();
    }

    // --- the view ------------------------------------------------------------

    /// The Debug view's document, so Live can add rows to it.
    pub fn attach_view(&mut self, available: bool) {
        self.view = available;
    }

    /// The attached Debug view's document was deleted (the window's view went while the
    /// model stayed): a `textDocument()` on it raised out of the slot.
    pub fn set_view_deleted(&mut self, deleted: bool) {
        self.view_deleted = deleted;
    }

    /// The Debug view holds its redraws (text selected, or its tab not shown), so a file's
    /// new rows redraw it through `changed` (held there) instead of editing its document.
    pub fn set_view_held(&mut self, held: bool) {
        self.view_held = held;
    }

    fn session_rows(&self, entries: &[(i32, String, String)]) -> Vec<Entry> {
        let source = source_of(&self.file).unwrap_or("");
        let least = min_rank(&self.level);
        entries
            .iter()
            .filter(|(rank, src, text)| {
                *rank == DIVIDER
                    || ((source.is_empty() || src == source)
                        && *rank >= least
                        && search_tags::finds(&self.find, text))
            })
            .map(|(rank, _, text)| (*rank, text.clone()))
            .collect()
    }

    fn apply(&mut self) {
        self.fill_rows();
        self.drawn = true;
        self.events.push(Event::Changed);
        self.events.push(Event::CountsChanged);
    }

    /// The view's document can take rows in place this step: it shows what was last drawn
    /// (no selection holding a redraw, its tab shown) and nothing in the step redraws it.
    fn can_edit_view(&self) -> bool {
        self.view
            && self.drawn
            && !self.view_deleted
            && !self.view_held
            && !self.events.contains(&Event::Changed)
    }

    /// A file step: when the rows only moved on (new rows at the end, the oldest gone from
    /// the top), the view's document takes just those edits, the way Live's rows go in;
    /// anything else draws the whole view again. The rows end up the same either way.
    fn apply_file(&mut self, in_place: bool) {
        if !in_place || !self.can_edit_view() {
            self.apply();
            return;
        }
        let before = std::mem::take(&mut self.shown);
        self.fill_rows();
        let Some((drop, kept)) = rows_moved_on(&before, &self.shown) else {
            // The rows are already the new ones: the whole view is drawn from them.
            self.events.push(Event::Changed);
            self.events.push(Event::CountsChanged);
            return;
        };
        if kept == self.shown.len() && drop == 0 {
            self.events.push(Event::CountsChanged);
            return;
        }
        if kept < self.shown.len() {
            let html = html_rows(&self.shown[kept..], &self.colors());
            self.events.push(Event::DocAppend { had: true, html });
        }
        if drop > 0 {
            self.events.push(Event::DocDrop(drop));
        }
        self.events.push(Event::Appended);
        self.events.push(Event::CountsChanged);
    }

    /// `total` and `shown` from the session or the file(s).
    fn fill_rows(&mut self) {
        if let Some(session) = &self.session {
            self.total = session
                .iter()
                .filter(|(rank, _, _)| *rank != DIVIDER)
                .count();
            let mut rows = self.session_rows(session);
            if rows.len() > MAX_SESSION {
                rows.drain(..rows.len() - MAX_SESSION);
            }
            self.shown = rows;
        } else {
            if self.file != "all" && self.parsed.is_none() {
                self.parsed = Some(debug_entries(self.raw.as_deref().unwrap_or("")));
            }
            let entries: &[Entry] = if self.file == "all" {
                self.merged.as_deref().unwrap_or(&[])
            } else {
                self.parsed.as_deref().unwrap_or(&[])
            };
            self.total = entries.len();
            self.shown = filter_entries(entries, &self.level, &self.find);
        }
    }

    /// Live's new lines: added at the end of the view and the oldest dropped from the top,
    /// instead of drawing the whole view again.
    fn extend(&mut self, new: &[(i32, String, String)]) {
        let rows = self.session_rows(new);
        self.total = self.session.as_ref().map_or(0, |s| {
            s.iter().filter(|(rank, _, _)| *rank != DIVIDER).count()
        });
        let had = self.shown.len();
        self.shown.extend(rows.iter().cloned());
        let cut = self.shown.len().saturating_sub(MAX_SESSION);
        if cut > 0 {
            self.shown.drain(..cut);
        }
        if self.view_deleted {
            // `refresh` raised out here: nothing else of the step followed.
            let error = LiveLogError::Gone("the log view was already deleted".into());
            self.env.log_error(&format!("refresh raised: {error}"));
            return;
        }
        // A `changed` already in this step (the Run started or stopped, logging went on or
        // off) draws the whole view from rows that hold these: no document edits too.
        if !self.view || !self.drawn || self.events.contains(&Event::Changed) {
            self.apply();
            return;
        }
        if rows.is_empty() && cut == 0 {
            self.events.push(Event::CountsChanged);
            return;
        }
        if !rows.is_empty() {
            let html = html_rows(&rows, &self.colors());
            self.events.push(Event::DocAppend { had: had > 0, html });
        }
        if cut > 0 {
            self.events.push(Event::DocDrop(cut));
        }
        self.events.push(Event::Appended);
        self.events.push(Event::CountsChanged);
    }

    fn divide(&mut self, what: &str) {
        if self.session.is_some() {
            let stamp = self.env.hms();
            let session = self.session.get_or_insert_with(Vec::new);
            session.push((DIVIDER, String::new(), format!("── Live {what} {stamp} ──")));
        }
    }

    /// Adds the feed's new lines to the session and returns them.
    fn take_new(&mut self) -> Vec<(i32, String, String)> {
        if self.session.is_none() {
            return Vec::new();
        }
        let new = self.env.feed_entries_after(self.seq);
        let Some(last) = new.last() else {
            return Vec::new();
        };
        self.seq = last.seq;
        let added: Vec<(i32, String, String)> = new
            .into_iter()
            .map(|e| (e.rank, e.source, e.text))
            .collect();
        if let Some(session) = &mut self.session {
            session.extend(added.iter().cloned());
            if session.len() > MAX_SESSION {
                let over = session.len() - MAX_SESSION;
                session.drain(..over);
            }
        }
        added
    }

    // --- the slots -------------------------------------------------------------

    /// The window's last tab, Log and Show choices; returns the tab index.
    pub fn restore_choices(&mut self) -> i32 {
        let file = self.env.load_choice("file");
        if (file_name(&file).is_some() || file == "all") && self.session.is_none() {
            self.file = file;
            self.whole = false;
            self.reload();
        }
        let level = self.env.load_choice("level");
        if DEBUG_LEVELS.contains(&level.as_str()) {
            self.level = level;
        }
        self.apply();
        let tab = pyfloat::python_int(&self.env.load_choice("tab")).unwrap_or_default();
        if (0..=3).contains(&tab) {
            tab as i32
        } else {
            0
        }
    }

    pub fn save_tab(&mut self, index: i32) {
        if (0..=3).contains(&index) {
            self.env.save_choice("tab", &index.to_string());
        }
    }

    /// The Trace tab's list as last left: its width (0 = the default) and whether it is
    /// folded away to its tab (01 S146 (4)).
    pub fn trace_list(&self) -> (i32, bool) {
        let width = pyfloat::python_int(&self.env.load_choice("traceWidth"))
            .and_then(|w| i32::try_from(w).ok())
            .filter(|w| (0..=TRACE_LIST_MAX).contains(w))
            .unwrap_or(0);
        (width, self.env.load_choice("traceFolded") == "1")
    }

    /// Keeps the Trace tab's list width (logical px at 100 % scale) and whether it is folded.
    pub fn save_trace_list(&mut self, width: i32, folded: bool) {
        if (0..=TRACE_LIST_MAX).contains(&width) {
            self.env.save_choice("traceWidth", &width.to_string());
        }
        self.env
            .save_choice("traceFolded", if folded { "1" } else { "0" });
    }

    pub fn refresh(&mut self) {
        let on = self.env.logging_on();
        let running = self.env.profile_running();
        if (on, running) != (self.on, self.running) {
            self.on = on;
            self.running = running;
            self.events.push(Event::Changed);
        }
        if self.session.is_some() {
            if self.live {
                let new = self.take_new();
                if !new.is_empty() {
                    self.extend(&new);
                }
            }
            return;
        }
        if self.file == "all" {
            self.refresh_all();
            return;
        }
        let path = self.path();
        let stamp = match self.env.stat(&path) {
            Some(stamp) => StampState::One(stamp),
            None => StampState::None,
        };
        if stamp == self.stamp && self.raw.is_some() {
            return;
        }
        let was = std::mem::replace(&mut self.stamp, stamp.clone());
        let one = match stamp {
            StampState::One(s) => Some(s),
            _ => None,
        };
        gremlin_core::trace_response::timed("list.live_log_load", || {
            let (data, cut) = self.read(&path, one);
            if Some(&data) == self.raw.as_ref() && cut == self.cut {
                return;
            }
            // The same file read again (it was there and still is, cut the same way): its
            // rows may just have moved on.
            let in_place = self.raw.is_some()
                && cut == self.cut
                && matches!((&was, one), (StampState::One(_), Some(_)));
            self.raw = Some(data);
            self.parsed = None;
            self.cut = cut;
            self.apply_file(in_place);
        });
    }

    /// The file's text (its end only when big, unless Load Whole File), and whether it was cut.
    fn read(&self, path: &str, stamp: Option<Stamp>) -> (String, bool) {
        let Some((size, _)) = stamp else {
            return (String::new(), false);
        };
        let mut cut = false;
        let offset = if size > TAIL_BYTES && !self.whole {
            cut = true;
            size - TAIL_BYTES
        } else {
            0
        };
        let Some(bytes) = self.env.read_from(path, offset) else {
            return (String::new(), false);
        };
        let bytes = if cut {
            // Drop the cut-off line.
            match bytes.iter().position(|b| *b == b'\n') {
                Some(i) => &bytes[i + 1..],
                None => &bytes[bytes.len()..],
            }
        } else {
            &bytes[..]
        };
        (String::from_utf8_lossy(bytes).into_owned(), cut)
    }

    /// All logs: every file read again when one changed, merged.
    fn refresh_all(&mut self) {
        let folder = self.path();
        let paths: Vec<(&str, String)> = MERGED_NAMES
            .iter()
            .map(|(k, name)| (*name, join(&folder, file_name(k).unwrap_or(""))))
            .collect();
        let stamps: Vec<Option<Stamp>> = paths.iter().map(|(_, p)| self.env.stat(p)).collect();
        let state = StampState::Many(stamps.clone());
        if state == self.stamp && self.merged.is_some() {
            return;
        }
        // The same files there as before (none came or went): the rows may just have moved on.
        let same_files = match &self.stamp {
            StampState::Many(was) => {
                was.len() == stamps.len()
                    && was
                        .iter()
                        .zip(&stamps)
                        .all(|(a, b)| a.is_some() == b.is_some())
            }
            _ => false,
        };
        self.stamp = state;
        gremlin_core::trace_response::timed("list.live_log_load", || {
            self.read_all(&paths, stamps, same_files);
        });
    }

    /// All logs: the files whose stamp changed read again, every file merged and drawn.
    fn read_all(&mut self, paths: &[(&str, String)], stamps: Vec<Option<Stamp>>, same_files: bool) {
        let mut texts: Vec<(String, String)> = Vec::new();
        let mut cut = false;
        for ((name, path), stamp) in paths.iter().zip(stamps) {
            let kept = self
                .texts
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, c)| c.clone());
            let (text, was_cut) = match kept {
                Some((s, text, was_cut)) if s == stamp => (text, was_cut),
                _ => {
                    let (text, was_cut) = self.read(path, stamp);
                    let entry = (stamp, text.clone(), was_cut);
                    match self.texts.iter_mut().find(|(n, _)| n == name) {
                        Some(slot) => slot.1 = entry,
                        None => self.texts.push((name.to_string(), entry)),
                    }
                    (text, was_cut)
                }
            };
            texts.push((name.to_string(), text));
            cut = cut || was_cut;
        }
        let in_place = same_files && self.merged.is_some() && cut == self.cut;
        self.merged = Some(merged_entries(&texts));
        self.cut = cut;
        self.apply_file(in_place);
    }

    fn reload(&mut self) {
        self.raw = None;
        self.parsed = None;
        self.merged = None;
        self.stamp = StampState::None;
        self.texts.clear();
        self.refresh();
    }

    /// Read all of the file this time (until another log is chosen).
    pub fn load_whole(&mut self) {
        self.whole = true;
        self.reload();
    }

    /// Leave a stopped Live session and show the log file again.
    pub fn show_file(&mut self) {
        if self.live {
            return;
        }
        self.session = None;
        if file_name(&self.file).is_none() && self.file != "all" {
            self.file = "system".into();
        }
        self.reload();
        self.apply();
    }

    /// Live session: empty the view (never a file). Live keeps going; a stopped session goes
    /// back to the log file.
    pub fn clear_view(&mut self) {
        self.env.feed_clear();
        if self.live {
            self.session = Some(Vec::new());
            self.seq = self.env.feed_last_seq();
            self.apply();
        } else {
            self.show_file();
        }
    }

    /// Empty the shown file. The program's own log handler has it open, so it is emptied
    /// through that handler; otherwise directly.
    pub fn clear(&mut self) {
        if self.session.is_some() {
            self.clear_view();
            return;
        }
        let path = self.path();
        let key = self.file.clone();
        if !self.env.truncate_through_handler(&key, &path) && self.env.is_file(&path) {
            self.env.write_empty(&path);
        }
        self.whole = false;
        self.reload();
    }

    /// What the shown rows say, one row per line.
    pub fn shown_text(&self) -> String {
        self.shown
            .iter()
            .map(|(_, body)| body.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Save Feed…: write what is shown to a text file.
    pub fn save_to(&mut self, url: &str) -> bool {
        let local = self.env.local_file(url);
        let path = if local.is_empty() { url } else { &local };
        self.env
            .write_text(path, &format!("{}\n", self.shown_text()))
    }
}

/// What the Input Monitor tab needs from the program (the Input Monitor feed, the profile check).
pub trait MonitorEnv: Send + Sync {
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    fn version(&self) -> i64;
    /// `(ran, text)` oldest first; `ran` is false for an input with no bindings.
    fn entries(&self) -> Vec<(bool, String)>;
    fn clear(&self);
    fn profile_running(&self) -> bool;
}

/// The Input Monitor tab (`InputMonitor`).
pub struct InputMonitor {
    env: std::sync::Arc<dyn MonitorEnv>,
    events: Vec<Event>,
    find: String,
    unbound: bool,
    muted: String,
    rows: Vec<Entry>,
    shown: Vec<Entry>,
    version: i64,
    running: bool,
}

impl InputMonitor {
    pub fn new(env: std::sync::Arc<dyn MonitorEnv>) -> InputMonitor {
        InputMonitor {
            env,
            events: Vec::new(),
            find: String::new(),
            unbound: true,
            muted: "#9CA3AF".into(),
            rows: Vec::new(),
            shown: Vec::new(),
            version: -1,
            running: false,
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn monitoring(&self) -> bool {
        self.env.enabled()
    }
    pub fn find(&self) -> &str {
        &self.find
    }
    pub fn show_unbound(&self) -> bool {
        self.unbound
    }
    pub fn muted_color(&self) -> &str {
        &self.muted
    }
    pub fn running(&self) -> bool {
        self.running
    }
    pub fn shown_count(&self) -> i32 {
        self.shown.len() as i32
    }
    pub fn total_count(&self) -> i32 {
        self.rows.len() as i32
    }
    pub fn html(&self) -> String {
        html_rows(
            &self.shown,
            &Colors {
                warn: String::new(),
                error: String::new(),
                divider: String::new(),
                muted: self.muted.clone(),
            },
        )
    }
    pub fn shown_text(&self) -> String {
        self.shown
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn apply(&mut self) {
        self.shown = self
            .rows
            .iter()
            .filter(|(rank, text)| {
                (self.unbound || *rank >= 0) && search_tags::finds(&self.find, text)
            })
            .cloned()
            .collect();
        self.events.push(Event::Changed);
    }

    pub fn set_monitoring(&mut self, on: bool) {
        if on != self.env.enabled() {
            self.env.set_enabled(on);
            self.version = -1;
            self.refresh();
            self.events.push(Event::Changed);
        }
    }
    pub fn set_find(&mut self, value: &str) {
        if self.find != value {
            self.find = value.to_string();
            self.apply();
        }
    }
    pub fn set_show_unbound(&mut self, value: bool) {
        if self.unbound != value {
            self.unbound = value;
            self.apply();
        }
    }
    pub fn set_muted_color(&mut self, value: &str) {
        if self.muted != value {
            self.muted = value.to_string();
            self.apply();
        }
    }

    pub fn refresh(&mut self) {
        let running = self.env.profile_running();
        if running != self.running {
            self.running = running;
            self.events.push(Event::Changed);
        }
        if self.env.version() == self.version {
            return;
        }
        let rows = self.env.entries();
        self.version = self.env.version();
        self.rows = rows
            .into_iter()
            .map(|(ran, text)| (if ran { 1 } else { -1 }, text))
            .collect();
        self.apply();
    }

    pub fn clear(&mut self) {
        self.env.clear();
        self.version = -1;
        self.refresh();
    }
}

#[cfg(test)]
mod tests;
