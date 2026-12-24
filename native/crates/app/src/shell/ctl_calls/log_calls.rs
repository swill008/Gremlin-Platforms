// SPDX-License-Identifier: GPL-3.0-only

//! `log.mark`, `log.since` and the errors view of the `log` call (13, control API batch 1;
//! decision 5a: errors are a view of the existing `log` call, `which: "errors"`, not a call of
//! their own).
//!
//! A marker is a byte offset into the log file: `log.mark` gives the file's length before it
//! writes its line, so `log.since {after: mark}` starts with that line. The program remembers
//! which file (by the file's identity, not its name) each marker it handed out was in
//! ([`Markers`], M12): when the log was rotated since (the old file renamed `<name>.1`, and
//! with more older copies kept moved on to `.2` and up, 01 S249), the answer gives that
//! file's lines after the marker, then each newer copy's and the new file's from their
//! beginning, and says `rotated: true`. A marker the program didn't hand out falls back to the
//! size: a file shorter than the marker was started again.
//!
//! Without `after`, `log.since` is the log search (13 S155, setting 29 a): `search`.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code};
use gremlin_core::sync::lock;

use serde_json::{json, Map, Value};

mod search;

/// The most bytes one `log.since` reads.
const READ_MAX: u64 = 4 * 1024 * 1024;

/// The most markers remembered with their file (the oldest are forgotten first).
const MARKERS_KEPT: usize = 512;

/// A file's identity (`st_ino`, `st_dev`): a rotated log keeps its identity under its new
/// name, the new file under the old name has another.
type Identity = (u128, u64);

fn identity(path: &Path) -> Option<Identity> {
    gremlin_os_win::file_identity::file_identity(path)
}

/// The file each marker handed out (by `log.mark` or a `log.since` answer's `next`) was in.
#[derive(Default)]
pub(crate) struct Markers(Mutex<VecDeque<(PathBuf, u64, Identity)>>);

impl Markers {
    fn note(&self, path: &Path, marker: u64, id: Option<Identity>) {
        let Some(id) = id else {
            return;
        };
        let mut kept = lock(&self.0);
        kept.push_back((path.to_path_buf(), marker, id));
        while kept.len() > MARKERS_KEPT {
            kept.pop_front();
        }
    }

    fn file_of(&self, path: &Path, marker: u64) -> Option<Identity> {
        lock(&self.0)
            .iter()
            .rev()
            .find(|(p, m, _)| p == path && *m == marker)
            .map(|(_, _, id)| *id)
    }
}

/// The system log's level names that count as errors.
const ERROR_LEVELS: [&str; 2] = ["ERROR", "CRITICAL"];

/// The file a log name stands for in the logs folder.
pub(crate) fn log_path(dir: &Path, which: &str) -> PathBuf {
    if which == "trace" {
        dir.join(gremlin_core::trace::FILE_NAME)
    } else {
        dir.join("system.log")
    }
}

/// A system-log line's level (`%(asctime)s %(levelname)10s %(message)s`: the third word).
pub(crate) fn level_of(line: &str) -> Option<&str> {
    line.split_whitespace().nth(2)
}

/// Whether a system-log line is an error (ERROR or CRITICAL).
pub(crate) fn is_error(line: &str) -> bool {
    level_of(line).is_some_and(|level| ERROR_LEVELS.contains(&level))
}

/// `log.mark {text?}`: one line in the system log, and the marker before it.
pub(crate) fn mark(dir: &Path, count: &AtomicU64, markers: &Markers, text: &str) -> Value {
    let path = log_path(dir, "system");
    let offset = std::fs::metadata(&path).map_or(0, |m| m.len());
    markers.note(&path, offset, identity(&path));
    let n = count.fetch_add(1, Ordering::SeqCst) + 1;
    if text.is_empty() {
        ::log::warn!(target: "system", "API: mark {n}");
    } else {
        ::log::warn!(target: "system", "API: mark {n}: {text}");
    }
    json!({"mark": offset, "n": n, "file": path.display().to_string()})
}

/// What one read of a log file gave.
struct Chunk {
    lines: Vec<Value>,
    /// The whole lines read (filtered or not).
    counted: usize,
    /// The marker after the last whole line read.
    next: u64,
    more: bool,
}

/// The whole lines of `path` from byte `start` on, at most `max_lines` (counted whether
/// `contains` keeps them or not); None when the file can't be read.
fn read_from(path: &Path, start: u64, contains: &str, max_lines: usize) -> Option<Chunk> {
    let mut handle = std::fs::File::open(path).ok()?;
    handle.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    handle.take(READ_MAX).read_to_end(&mut bytes).ok()?;
    let mut lines = Vec::new();
    let mut used = 0usize;
    let mut more = false;
    let mut counted = 0usize;
    while let Some(end) = bytes[used..].iter().position(|b| *b == b'\n') {
        if counted >= max_lines {
            more = true;
            break;
        }
        let raw = &bytes[used..used + end];
        used += end + 1;
        counted += 1;
        let line = String::from_utf8_lossy(raw);
        let line = line.trim_end_matches('\r');
        if contains.is_empty() || line.contains(contains) {
            lines.push(Value::String(line.to_owned()));
        }
    }
    if !more && (bytes.len() as u64) >= READ_MAX && used < bytes.len() {
        more = true;
    }
    Some(Chunk {
        lines,
        counted,
        next: start + used as u64,
        more,
    })
}

/// `log.since`: the whole lines written after byte `after` (at most `max_lines`), those
/// holding `contains` when given; `next` is the marker after the last line read. A log
/// rotated since the marker was handed out gives the old file's last lines first (M12).
pub(crate) fn since(
    markers: &Markers,
    path: &Path,
    after: u64,
    contains: &str,
    max_lines: usize,
) -> Value {
    let file = path.display().to_string();
    let empty = |next: u64, rotated: bool| json!({"file": file, "lines": [], "next": next, "rotated": rotated, "more": false});
    let now = identity(path);
    let size = match std::fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(_) => return empty(0, false),
    };
    let was = markers.file_of(path, after);
    let rotated = match (was, now) {
        // Another file, or the same file started again (shorter than the marker).
        (Some(was), Some(now)) => was != now || size < after,
        _ => size < after,
    };
    let mut lines = Vec::new();
    let mut left = max_lines;
    let mut more = false;
    // The older copy the marker was in (found by its identity): its lines after the marker,
    // then every newer copy's whole lines, oldest first.
    if rotated && was.is_some() {
        let copies = gremlin_core::log_file::copies(path);
        if let Some(at) = copies.iter().position(|copy| identity(copy) == was) {
            for (n, copy) in copies[..=at].iter().rev().enumerate() {
                let start = if n == 0 { after } else { 0 };
                if let Some(read) = read_from(copy, start, contains, left) {
                    left -= read.counted;
                    more |= read.more;
                    lines.extend(read.lines);
                }
            }
        }
    }
    let start = if rotated { 0 } else { after };
    let Some(read) = read_from(path, start, contains, left) else {
        return empty(start, rotated);
    };
    lines.extend(read.lines);
    let next = read.next;
    markers.note(path, next, now);
    json!({
        "file": file,
        "lines": lines,
        "next": next,
        "rotated": rotated,
        "more": more || read.more,
    })
}

/// `log.since`'s description and arguments: marker mode with `after`, the search without it
/// (13 S155).
pub(crate) fn since_spec() -> CallSpec {
    CallSpec::new(
        "The log lines after a marker {after, which?, contains?, lines?}: lines, next, rotated, \
         more; or, without after, a search {which?, pattern?, contains?, since?, context?, \
         lines?} newest first: lines (file, line, text, before?, after?), capped, searched; \
         line is null when the file's start was not read.",
    )
    .reads()
    .arg(
        "after",
        Arg::new(ArgType::Int)
            .min(0.0)
            .help("A marker: log.mark's mark or an earlier answer's next. Not given: search."),
    )
    .arg(
        "which",
        Arg::new(ArgType::Str)
            .help("The system or trace log; all (search only: every log and its older copies).")
            .choices(vec![json!("all"), json!("system"), json!("trace")]),
    )
    .arg(
        "contains",
        Arg::new(ArgType::Str).help("Only the lines holding this text."),
    )
    .arg(
        "lines",
        Arg::new(ArgType::Int)
            .min(1.0)
            .max(gremlin_core::control::LOG_LINES_MAX as f64)
            .help("The most lines (2000 if not given; a search gives at most 500)."),
    )
    .arg(
        "pattern",
        Arg::new(ArgType::Str).help("Search: only the lines this regular expression finds."),
    )
    .arg(
        "since",
        Arg::new(ArgType::Str)
            .help("Search: only lines from this time on, like 2026-12-22 09:30 (local time)."),
    )
    .arg(
        "context",
        Arg::new(ArgType::Int)
            .min(0.0)
            .max(search::CONTEXT_MAX as f64)
            .help("Search: the lines kept before and after each find."),
    )
}

/// The `log.since` call: marker mode with `after` (today's answer), the search without it.
pub(crate) fn since_call(
    markers: &Markers,
    logs: &Path,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let which = args.get("which").and_then(Value::as_str);
    let Some(after) = args.get("after").and_then(Value::as_u64) else {
        let query = search::Query::from_args(args)?;
        return search::search(logs, which.unwrap_or("all"), &query);
    };
    let which = which.unwrap_or("system");
    if which == "all" {
        return Err(CallError::new(
            "which all searches every log; give no after for a search.",
            Code::BadArgs,
        ));
    }
    let max = args
        .get("lines")
        .and_then(Value::as_u64)
        .map_or(gremlin_core::control::LOG_LINES_MAX as usize, |n| {
            usize::try_from(n).unwrap_or(usize::MAX)
        });
    Ok(since(
        markers,
        &log_path(logs, which),
        after,
        text_arg(args, "contains"),
        max,
    ))
}

/// `log {which: "errors"}` (13 S65): the last `count` error lines of the system log, from
/// its last `scan` lines; Qt's own last messages (QML warnings and errors, `qt.log`) with the
/// `qt.log` marker after them (`next`, for `qt.log {after}`); and the Health count (S3; null
/// before Health is up).
pub(crate) fn errors(
    system_tail: Vec<String>,
    qt_lines: Vec<String>,
    qt_next: usize,
    health: Option<i32>,
    count: usize,
) -> Value {
    let mut found: Vec<String> = system_tail.into_iter().filter(|l| is_error(l)).collect();
    let skip = found.len().saturating_sub(count);
    let found = found.split_off(skip);
    let skip_qt = qt_lines.len().saturating_sub(count);
    json!({
        "lines": found,
        "qt": qt_lines[skip_qt..].to_vec(),
        "next": qt_next,
        "health": health,
    })
}

/// The checked arguments' text value, "" when not given.
pub(crate) fn text_arg<'a>(args: &'a Map<String, Value>, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gremlin-logcalls-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // Fails on the old code: there was no `log.since` (only the file's last lines).
    #[test]
    fn since_reads_whole_lines_after_a_marker_and_follows_a_restart() {
        let dir = temp("since");
        let path = dir.join("system.log");
        std::fs::write(&path, "one\r\ntwo\nthr").unwrap();
        let markers = Markers::default();
        let since = |path: &Path, after, contains, max| since(&markers, path, after, contains, max);
        let got = since(&path, 0, "", 100);
        assert_eq!(got["lines"], json!(["one", "two"]));
        let next = got["next"].as_u64().unwrap();
        assert_eq!(next, 9);
        std::fs::write(&path, "one\r\ntwo\nthree\nfour\n").unwrap();
        let got = since(&path, next, "", 100);
        assert_eq!(got["lines"], json!(["three", "four"]));
        assert_eq!(got["rotated"], false);
        // `contains` filters, the marker still moves past every line read.
        let got = since(&path, 0, "o", 100);
        assert_eq!(got["lines"], json!(["one", "two", "four"]));
        // A cap gives `more` and a marker that continues.
        let got = since(&path, 0, "", 1);
        assert_eq!(got["lines"], json!(["one"]));
        assert_eq!(got["more"], true);
        assert_eq!(
            since(&path, got["next"].as_u64().unwrap(), "", 1)["lines"],
            json!(["two"])
        );
        // A shorter file was started again.
        std::fs::write(&path, "new\n").unwrap();
        let got = since(&path, next, "", 100);
        assert_eq!(got["rotated"], true);
        assert_eq!(got["lines"], json!(["new"]));
        assert_eq!(since(&dir.join("none.log"), 5, "", 10)["lines"], json!([]));
        let _ = std::fs::remove_dir_all(dir);
    }

    // Fails on the old code: the `log` call had no errors view.
    #[test]
    fn the_errors_view_keeps_error_lines_and_qt_messages() {
        let tail = vec![
            "2026-12-19 20:10:00,001       INFO started".to_owned(),
            "2026-12-19 20:10:00,002      ERROR it broke".to_owned(),
            "2026-12-19 20:10:00,003    WARNING API: state -> ok".to_owned(),
            "2026-12-19 20:10:00,004   CRITICAL worse".to_owned(),
        ];
        let got = errors(tail, vec!["q1".into(), "q2".into()], 2, Some(3), 1);
        assert_eq!(
            got["lines"],
            json!(["2026-12-19 20:10:00,004   CRITICAL worse"])
        );
        assert_eq!(got["qt"], json!(["q2"]));
        // S65: the qt.log marker and the Health count (old code: neither key).
        assert_eq!(got["next"], 2);
        assert_eq!(got["health"], 3);
        assert_eq!(
            errors(Vec::new(), Vec::new(), 0, None, 1)["health"],
            Value::Null
        );
        assert_eq!(
            level_of("2026-12-19 20:10:00,002      ERROR x"),
            Some("ERROR")
        );
    }

    // Fails on the old code: there was no `log.mark`.
    #[test]
    fn a_mark_is_the_length_before_its_line() {
        let dir = temp("mark");
        std::fs::write(dir.join("system.log"), "abc\n").unwrap();
        let count = AtomicU64::new(0);
        let markers = Markers::default();
        let got = mark(&dir, &count, &markers, "here");
        assert_eq!(got["mark"], 4);
        assert_eq!(got["n"], 1);
        assert_eq!(mark(&dir, &count, &markers, "")["n"], 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    // Fails on the old code (M12): rotation was found by size only, so a new file that had
    // already grown past the marker was read from the marker on (a cut line, the start of
    // the new file and the old file's tail all lost) and `rotated` said false.
    #[test]
    fn a_rotation_is_found_by_the_file_and_the_old_tail_comes_first() {
        let dir = temp("rotate");
        let path = dir.join("system.log");
        std::fs::write(&path, "a1\na2\n").unwrap();
        let markers = Markers::default();
        let first = since(&markers, &path, 0, "", 100);
        let next = first["next"].as_u64().unwrap();
        assert_eq!(next, 6);
        // More lines, then the log rotates and the new file grows past the marker.
        std::fs::write(&path, "a1\na2\na3\n").unwrap();
        std::fs::rename(&path, gremlin_core::log_file::numbered(&path, 1)).unwrap();
        std::fs::write(&path, "b1-long-line\nb2\n").unwrap();
        let got = since(&markers, &path, next, "", 100);
        assert_eq!(got["rotated"], true, "{got}");
        assert_eq!(got["lines"], json!(["a3", "b1-long-line", "b2"]));
        assert_eq!(got["next"], 16);
        // The marker it gave continues in the new file.
        let got = since(&markers, &path, 16, "", 100);
        assert_eq!(got["rotated"], false);
        assert_eq!(got["lines"], json!([]));
        let _ = std::fs::remove_dir_all(dir);
    }

    // 01 S249: with more older copies kept, a log that rotated twice since the marker gives
    // the marker's file (now `.2`) after the marker, then `.1` and the new file. Fails on the
    // old code, which looked only at `<name>.1` (the lines in `.2` and `.1` were lost).
    #[test]
    fn a_log_rotated_twice_since_the_marker_gives_every_copys_lines() {
        use gremlin_core::log_file::numbered;
        let dir = temp("rotate-twice");
        let path = dir.join("system.log");
        std::fs::write(&path, "a1\n").unwrap();
        let markers = Markers::default();
        let next = since(&markers, &path, 0, "", 100)["next"].as_u64().unwrap();
        std::fs::write(&path, "a1\na2\n").unwrap();
        // Two rotations, as the writer makes them.
        gremlin_core::log_file::rotate(&path, 3).unwrap();
        std::fs::write(&path, "b1\n").unwrap();
        gremlin_core::log_file::rotate(&path, 3).unwrap();
        std::fs::write(&path, "c1-longer\nc2\n").unwrap();
        assert!(numbered(&path, 2).exists());
        let got = since(&markers, &path, next, "", 100);
        assert_eq!(got["rotated"], true, "{got}");
        assert_eq!(got["lines"], json!(["a2", "b1", "c1-longer", "c2"]));
        // A cap stops in the copies and says there is more.
        let got = since(&markers, &path, next, "", 2);
        assert_eq!(got["lines"], json!(["a2", "b1"]));
        assert_eq!(got["more"], true);
        let _ = std::fs::remove_dir_all(dir);
    }
}
