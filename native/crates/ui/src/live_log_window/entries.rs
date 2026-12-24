// SPDX-License-Identifier: GPL-3.0-only

//! The log entries (01 S125): the rows a log file splits into, the Show and Find filters, the
//! merged All logs view and the HTML the view shows. Split out of `live_log_window.rs` for the
//! file size limit; a pure move.

use gremlin_core::pytext::splitlines;
use gremlin_core::{pytext, search_tags};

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

pub(super) fn file_name(key: &str) -> Option<&'static str> {
    DEBUG_FILES.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
}

pub(super) fn source_of(key: &str) -> Option<&'static str> {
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

pub(super) fn min_rank(level: &str) -> i32 {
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
