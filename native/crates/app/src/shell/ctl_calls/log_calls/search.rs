// SPDX-License-Identifier: GPL-3.0-only

//! The search mode of `log.since` (13 S155, setting 29 a): without `after`, `log.since` searches
//! the program's log files and their older copies (`log_file::copies`, as many as are kept,
//! 01 S249), newest first, with no `next`. `pattern` is a
//! regular expression, `contains` stays plain text, `since` is a time (written like the logs'
//! own, local time) and `context` is the number of lines kept around each find.
//!
//! At most [`LINES_MAX`] lines come back and at most [`READ_MAX`] bytes (the end of the file)
//! are read per file; `capped` says either limit cut the answer short. When a file's start was
//! cut off, `line` is null (the true number would need the whole file read). Each file is read once,
//! oldest line first, so a line without a time of its own (a trace line holds only the time of
//! day, the date is on the `--- date ---` line before it; a continuation line holds none) takes
//! the time of the line before it.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use gremlin_core::control::{CallError, Code};
use regex::{Regex, RegexBuilder};
use serde_json::{json, Map, Value};

use super::{log_path, text_arg, READ_MAX};

/// The most lines one search answers.
pub(crate) const LINES_MAX: usize = 500;

/// The most lines kept around a find.
pub(crate) const CONTEXT_MAX: usize = 10;

/// The size a compiled pattern may take (a runaway pattern is a bad argument, not a stall).
const PATTERN_SIZE_MAX: usize = 1 << 20;

/// A log's name in `dir`, then its older copies' names on disk, newest first.
fn with_copies(dir: &Path, name: &str) -> Vec<String> {
    let copies = gremlin_core::log_file::copies(&dir.join(name))
        .into_iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    std::iter::once(name.to_owned()).chain(copies).collect()
}

/// The logs `which: "all"` searches, each with its older copies.
fn all_names(dir: &Path) -> Vec<String> {
    [
        "system.log",
        "user.log",
        "event.log",
        crate::shell::qt_log::NAME,
        gremlin_core::trace::FILE_NAME,
        gremlin_os_win::crash_dump::CRASH_LOG,
    ]
    .iter()
    .flat_map(|name| with_copies(dir, name))
    .collect()
}

/// The file names (in the logs folder `dir`) a `which` stands for.
fn names_of(dir: &Path, which: &str) -> Result<Vec<String>, CallError> {
    match which {
        "all" => Ok(all_names(dir)),
        "system" | "trace" => {
            let name = log_path(Path::new(""), which)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            // The oldest copy first, the log last.
            let mut names = with_copies(dir, &name);
            names.reverse();
            Ok(names)
        }
        other => Err(CallError::new(
            format!("which is all, system or trace, not {other}."),
            Code::BadArgs,
        )),
    }
}

/// What a search asks for, checked.
pub(crate) struct Query {
    regex: Option<Regex>,
    contains: String,
    /// `YYYY-MM-DD HH:MM:SS`: lines from this time on.
    since: Option<String>,
    context: usize,
    cap: usize,
}

/// `YYYY-MM-DD HH:MM:SS` from `YYYY-MM-DD` or `YYYY-MM-DD[T ]HH:MM[:SS[.fraction]]`.
fn parse_since(text: &str) -> Option<String> {
    let text = text.trim();
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let (date, time) = match text.split_once(['T', ' ']) {
        Some((date, time)) => (date, time),
        None => (text, "00:00:00"),
    };
    let mut d = date.split('-');
    let (y, m, day) = (d.next()?, d.next()?, d.next()?);
    if d.next().is_some() || !digits(y, 4) || !digits(m, 2) || !digits(day, 2) {
        return None;
    }
    let clock = time.split('.').next()?;
    let mut t = clock.split(':');
    let (h, min) = (t.next()?, t.next()?);
    let sec = t.next().unwrap_or("00");
    if t.next().is_some() || !digits(h, 2) || !digits(min, 2) || !digits(sec, 2) {
        return None;
    }
    let ok = |s: &str, max: u32| s.parse::<u32>().is_ok_and(|n| n <= max);
    let valid = (1..=12).contains(&m.parse::<u32>().ok()?)
        && (1..=31).contains(&day.parse::<u32>().ok()?)
        && ok(h, 23)
        && ok(min, 59)
        && ok(sec, 60);
    valid.then(|| format!("{y}-{m}-{day} {h}:{min}:{sec}"))
}

impl Query {
    /// The search's arguments; a pattern that does not compile, a time that does not read or
    /// a `context` over [`CONTEXT_MAX`] is `bad_args`.
    pub(crate) fn from_args(args: &Map<String, Value>) -> Result<Self, CallError> {
        let bad = |text: String| CallError::new(text, Code::BadArgs);
        let pattern = text_arg(args, "pattern");
        let regex = if pattern.is_empty() {
            None
        } else {
            Some(
                RegexBuilder::new(pattern)
                    .size_limit(PATTERN_SIZE_MAX)
                    .build()
                    .map_err(|e| bad(format!("pattern is not a regular expression: {e}")))?,
            )
        };
        let since = match text_arg(args, "since") {
            "" => None,
            text => Some(parse_since(text).ok_or_else(|| {
                bad(format!(
                    "since is a time like 2026-12-22 09:30 (the logs' own local time), not {text}."
                ))
            })?),
        };
        let context = args.get("context").and_then(Value::as_u64).unwrap_or(0) as usize;
        if context > CONTEXT_MAX {
            return Err(bad(format!("context is at most {CONTEXT_MAX}.")));
        }
        let cap = args
            .get("lines")
            .and_then(Value::as_u64)
            .map_or(LINES_MAX, |n| (n as usize).min(LINES_MAX));
        Ok(Self {
            regex,
            contains: text_arg(args, "contains").to_owned(),
            since,
            context,
            cap,
        })
    }

    fn matches(&self, line: &str) -> bool {
        (self.contains.is_empty() || line.contains(&self.contains))
            && self.regex.as_ref().is_none_or(|r| r.is_match(line))
    }
}

/// One find, before the answer is built.
struct Hit {
    /// The line's time (its own or the line before's), `YYYY-MM-DD HH:MM:SS`; "" when unknown.
    stamp: String,
    file: String,
    /// The line's number in the file; None when the file's start was cut off.
    line: Option<usize>,
    text: String,
    before: Vec<String>,
    after: Vec<String>,
}

/// The part of a file read: whole lines, and whether the file's start was left out (then the
/// lines' file numbers are unknown: counting them would read the whole file).
struct Window {
    lines: Vec<String>,
    cut: bool,
}

/// The end of `path` (at most [`READ_MAX`] bytes) as whole lines; None when it can't be read.
fn read_window(path: &Path) -> Option<Window> {
    let mut handle = std::fs::File::open(path).ok()?;
    let len = handle.metadata().ok()?.len();
    let start = len.saturating_sub(READ_MAX);
    // One byte early: when the window starts on a line start, that byte is the newline before.
    let from = start.saturating_sub(1);
    handle.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    handle.take(READ_MAX + 1).read_to_end(&mut bytes).ok()?;
    let body = if start > 0 {
        let skip = bytes
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |i| i + 1);
        &bytes[skip..]
    } else {
        &bytes[..]
    };
    let text = String::from_utf8_lossy(body);
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|l| l.trim_end_matches('\r').to_owned())
        .collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    Some(Window {
        lines,
        cut: start > 0,
    })
}

/// A line's own time as `YYYY-MM-DD HH:MM:SS`: a system-log stamp, or a trace line's time of
/// day with the date from the last `--- date ---` line (`date`, updated here).
fn stamp_of(line: &str, date: &mut String) -> Option<String> {
    let b = line.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let at = |i: usize, c: u8| b.get(i) == Some(&c);
    let is_time = |o: usize| {
        [0, 1, 3, 4, 6, 7].iter().all(|i| digit(o + i)) && at(o + 2, b':') && at(o + 5, b':')
    };
    let is_date = |o: usize| {
        [0, 1, 2, 3, 5, 6, 8, 9].iter().all(|i| digit(o + i)) && at(o + 4, b'-') && at(o + 7, b'-')
    };
    if is_date(0) && at(10, b' ') && is_time(11) {
        return line.get(..19).map(str::to_owned);
    }
    if line.starts_with("--- ") && is_date(4) {
        *date = line[4..14].to_owned();
        return None;
    }
    if is_time(0) && !date.is_empty() {
        return Some(format!("{date} {}", &line[..8]));
    }
    None
}

/// The finds in one file, newest first, at most `cap` of them; `more` when it had more.
fn search_file(
    path: &Path,
    name: &str,
    query: &Query,
    cap: usize,
) -> Option<(Vec<Hit>, bool, bool)> {
    let window = read_window(path)?;
    let mut date = String::new();
    let mut stamp = String::new();
    let mut found = Vec::new();
    for (i, line) in window.lines.iter().enumerate() {
        if let Some(own) = stamp_of(line, &mut date) {
            stamp = own;
        }
        if query
            .since
            .as_ref()
            .is_some_and(|s| stamp.as_str() < s.as_str())
        {
            continue;
        }
        if !query.matches(line) {
            continue;
        }
        found.push((i, stamp.clone()));
    }
    let more = found.len() > cap;
    let skip = found.len().saturating_sub(cap);
    let hits = found
        .split_off(skip)
        .into_iter()
        .rev()
        .map(|(i, stamp)| Hit {
            stamp,
            file: name.to_owned(),
            line: (!window.cut).then_some(i + 1),
            text: window.lines[i].clone(),
            before: window.lines[i.saturating_sub(query.context)..i].to_vec(),
            after: window.lines[(i + 1)..window.lines.len().min(i + 1 + query.context)].to_vec(),
        })
        .collect();
    Some((hits, more, window.cut))
}

fn hit_json(hit: Hit, context: usize) -> Value {
    let mut row = Map::new();
    row.insert("file".into(), json!(hit.file));
    row.insert("line".into(), json!(hit.line));
    row.insert("text".into(), json!(hit.text));
    if context > 0 {
        row.insert("before".into(), json!(hit.before));
        row.insert("after".into(), json!(hit.after));
    }
    Value::Object(row)
}

/// `log.since` without `after`: the finds in `which`'s files in `dir`, newest first.
pub(crate) fn search(dir: &Path, which: &str, query: &Query) -> Result<Value, CallError> {
    let names = names_of(dir, which)?;
    let mut hits: Vec<Hit> = Vec::new();
    let mut searched = Vec::new();
    let mut capped = false;
    for name in names {
        let Some((found, more, cut)) = search_file(&dir.join(&name), &name, query, query.cap)
        else {
            continue;
        };
        capped |= more || cut;
        searched.push(name);
        hits.extend(found);
    }
    // Newest first across the files; equal times keep the file order and, in a file, the
    // newest line first.
    hits.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    if hits.len() > query.cap {
        hits.truncate(query.cap);
        capped = true;
    }
    let lines: Vec<Value> = hits
        .into_iter()
        .map(|h| hit_json(h, query.context))
        .collect();
    Ok(json!({"lines": lines, "capped": capped, "searched": searched}))
}

#[cfg(test)]
mod tests;
