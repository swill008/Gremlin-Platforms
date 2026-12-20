// SPDX-License-Identifier: GPL-3.0-only

//! `log.mark`, `log.since` and the errors view of the `log` call (13, control API batch 1;
//! decision 5a: errors are a view of the existing `log` call, `which: "errors"`, not a call of
//! their own).
//!
//! A marker is a byte offset into the log file: `log.mark` gives the file's length before it
//! writes its line, so `log.since {after: mark}` starts with that line. A file shorter than
//! the marker was started again (rotated): reading starts at its beginning and the answer says
//! `rotated: true`.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Map, Value};

/// The most bytes one `log.since` reads.
const READ_MAX: u64 = 4 * 1024 * 1024;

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
pub(crate) fn mark(dir: &Path, count: &AtomicU64, text: &str) -> Value {
    let path = log_path(dir, "system");
    let offset = std::fs::metadata(&path).map_or(0, |m| m.len());
    let n = count.fetch_add(1, Ordering::SeqCst) + 1;
    if text.is_empty() {
        ::log::warn!(target: "system", "API: mark {n}");
    } else {
        ::log::warn!(target: "system", "API: mark {n}: {text}");
    }
    json!({"mark": offset, "n": n, "file": path.display().to_string()})
}

/// `log.since`: the whole lines written after byte `after` (at most `max_lines`), those
/// holding `contains` when given; `next` is the marker after the last line read.
pub(crate) fn since(path: &Path, after: u64, contains: &str, max_lines: usize) -> Value {
    let file = path.display().to_string();
    let empty = |next: u64, rotated: bool| json!({"file": file, "lines": [], "next": next, "rotated": rotated, "more": false});
    let Ok(mut handle) = std::fs::File::open(path) else {
        return empty(0, false);
    };
    let size = handle.metadata().map_or(0, |m| m.len());
    let rotated = size < after;
    let start = if rotated { 0 } else { after };
    if handle.seek(SeekFrom::Start(start)).is_err() {
        return empty(start, rotated);
    }
    let mut bytes = Vec::new();
    if handle.take(READ_MAX).read_to_end(&mut bytes).is_err() {
        return empty(start, rotated);
    }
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
    json!({
        "file": file,
        "lines": lines,
        "next": start + used as u64,
        "rotated": rotated,
        "more": more,
    })
}

/// `log {which: "errors"}`: the last `count` error lines of the system log, from its last
/// `scan` lines, and Qt's own last messages (QML warnings and errors, `qt.log`).
pub(crate) fn errors(system_tail: Vec<String>, qt_lines: Vec<String>, count: usize) -> Value {
    let mut found: Vec<String> = system_tail.into_iter().filter(|l| is_error(l)).collect();
    let skip = found.len().saturating_sub(count);
    let found = found.split_off(skip);
    let skip_qt = qt_lines.len().saturating_sub(count);
    json!({"lines": found, "qt": qt_lines[skip_qt..].to_vec()})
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
        let got = errors(tail, vec!["q1".into(), "q2".into()], 1);
        assert_eq!(
            got["lines"],
            json!(["2026-12-19 20:10:00,004   CRITICAL worse"])
        );
        assert_eq!(got["qt"], json!(["q2"]));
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
        let got = mark(&dir, &count, "here");
        assert_eq!(got["mark"], 4);
        assert_eq!(got["n"], 1);
        assert_eq!(mark(&dir, &count, "")["n"], 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
