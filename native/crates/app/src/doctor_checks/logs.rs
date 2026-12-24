// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's log check (01 S236, setting 19): errors in system.log since this start that
//! are not on the short allowed list.
//!
//! Some errors are logged at every start today and would hide new ones, so [`ALLOWED`] lists
//! them, each with the to-do that fixes it; any other ERROR or CRITICAL line since this start
//! is a warning. "Since this start" is by the line's time (`YYYY-MM-DD HH:MM:SS`, local, as
//! the system log writes it) from the start's time on; the older copies (`log_file::copies`,
//! oldest first) are read before `system.log`, so errors from before a rotation during this run
//! still count.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};

pub(super) const AREA: &str = "logs";
pub(super) const CHECK: &str = "Errors in the logs since this start";
const SOURCE: &str = "system.log and its older copies since this start";
pub(super) const ERROR_FIX: &str = "Look the line up in system.log; when it comes back, send a \
                                    Save Diagnostics zip with the report.";

/// Errors that are logged at every start today: (a part of the message, the to-do that
/// fixes it). Each one found is counted, not warned about.
pub(crate) const ALLOWED: &[(&str /* text */, &str /* to-do */)] = &[];

/// The most different errors written as lines of their own; the rest are counted.
pub(super) const SHOWN: usize = 10;
/// The most bytes read of each file (the files rotate at 1 MB).
const READ_MAX: u64 = 2 * 1024 * 1024;
/// The levels that count as errors.
const ERROR_LEVELS: [&str; 2] = ["ERROR", "CRITICAL"];
/// `YYYY-MM-DD HH:MM:SS`.
const STAMP_LEN: usize = 19;

pub(super) fn checks(logs_dir: PathBuf, started: SystemTime) -> Vec<DoctorCheck> {
    let since = gremlin_core::log::stamp(started);
    vec![DoctorCheck {
        page: "01",
        area: AREA,
        name: CHECK,
        run: Arc::new(move |_: &Scope| lines(&read_system_log(&logs_dir), &since, ALLOWED)),
    }]
}

/// The lines of system.log's older copies, oldest first, then of `system.log` (the last
/// [`READ_MAX`] bytes of each).
pub(super) fn read_system_log(dir: &Path) -> Vec<String> {
    let log = dir.join("system.log");
    let mut files = gremlin_core::log_file::copies(&log);
    files.reverse();
    files.push(log);
    files.iter().flat_map(|path| read_tail(path)).collect()
}

/// The whole lines in the last [`READ_MAX`] bytes of `path` (none when it can't be read).
fn read_tail(path: &Path) -> Vec<String> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let size = file.metadata().map_or(0, |m| m.len());
    let start = size.saturating_sub(READ_MAX);
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(READ_MAX).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| l.trim_end_matches('\r').to_owned())
        .collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0); // cut at the start of the read
    }
    lines
}

/// A line's time and the rest, when it starts with one.
fn split_stamp(line: &str) -> Option<(&str, &str)> {
    let stamp = line.get(..STAMP_LEN)?;
    let b = stamp.as_bytes();
    let shaped = b.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        10 => *c == b' ',
        13 | 16 => *c == b':',
        _ => c.is_ascii_digit(),
    });
    if !shaped {
        return None;
    }
    Some((stamp, line.get(STAMP_LEN..)?))
}

/// An error line's time and message (`<time> <level padded to 10> <message>`).
fn error_of(line: &str) -> Option<(&str, &str)> {
    let (stamp, rest) = split_stamp(line)?;
    let (level, message) = rest.trim_start().split_once(' ')?;
    if !ERROR_LEVELS.contains(&level) {
        return None;
    }
    Some((stamp, message.trim()))
}

/// The lines for the system log's `log_lines`: one warning per different error since `since`
/// (at most [`SHOWN`], then one that counts the rest), or one ok line that counts the allowed
/// ones and names their to-dos.
pub(super) fn lines(
    log_lines: &[String],
    since: &str,
    allowed: &[(&str, &str)],
) -> Vec<CheckResult> {
    // (message, times, last time), in the order first seen.
    let mut errors: Vec<(String, u32, String)> = Vec::new();
    let mut known = 0u32;
    let mut todos: Vec<&str> = Vec::new();
    for line in log_lines {
        let Some((stamp, message)) = error_of(line) else {
            continue;
        };
        if stamp < since {
            continue;
        }
        if let Some((_, todo)) = allowed.iter().find(|(text, _)| message.contains(text)) {
            known = known.saturating_add(1);
            if !todos.contains(todo) {
                todos.push(*todo);
            }
            continue;
        }
        match errors.iter_mut().find(|(m, _, _)| m == message) {
            Some((_, times, last)) => {
                *times = times.saturating_add(1);
                stamp.clone_into(last);
            }
            None => errors.push((message.to_owned(), 1, stamp.to_owned())),
        }
    }
    if errors.is_empty() {
        let detail = if known == 0 {
            "No errors in system.log since this start.".to_owned()
        } else {
            format!(
                "No errors in system.log since this start other than {known} on the allowed \
                 list (to-do {}).",
                todos.join(", ")
            )
        };
        return vec![CheckResult::new(
            AREA,
            CHECK,
            Outcome::Ok,
            detail,
            "",
            SOURCE,
        )];
    }
    let mut out: Vec<CheckResult> = errors
        .iter()
        .take(SHOWN)
        .map(|(message, times, last)| {
            // The time; with the date when it is not the day of this start.
            let at = if last.get(..10) == since.get(..10) {
                last.get(11..).unwrap_or(last)
            } else {
                last.as_str()
            };
            let seen = if *times == 1 {
                format!("at {at}")
            } else {
                format!("{times} times, last at {at}")
            };
            CheckResult::new(
                AREA,
                CHECK,
                Outcome::Warning,
                format!("\"{message}\" ({seen})."),
                ERROR_FIX,
                SOURCE,
            )
        })
        .collect();
    let more = errors.len().saturating_sub(SHOWN);
    if more > 0 {
        out.push(CheckResult::new(
            AREA,
            CHECK,
            Outcome::Warning,
            format!(
                "{more} more different {} since this start.",
                if more == 1 { "error" } else { "errors" }
            ),
            ERROR_FIX,
            SOURCE,
        ));
    }
    out
}

#[cfg(test)]
mod tests;
