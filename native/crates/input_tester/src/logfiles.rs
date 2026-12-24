// SPDX-License-Identifier: GPL-3.0-only

//! The Logs tab's sources (D-02-INPUT-TESTER
//! addendum 2026-10-10, item 1). Read only: the tester log (`<tester root>\tester\tester.log`),
//! Gremlin-Platforms' `trace.log` and `system.log` from `<gremlin-dir>\logs` (the user
//! folder's), and `dill_debug.log` from the tester's own
//! folder (the working folder when it isn't there). Files over [`TAIL_BYTES`] show their
//! last [`TAIL_BYTES`]; Follow polls by modification time and size.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gremlin_core::pytext::splitlines;

use crate::log::log_path;

pub const TAIL_BYTES: u64 = 512 * 1024;
/// Follow polls this often (seconds).
pub const FOLLOW_S: f64 = 0.5;

pub const TESTER: &str = "tester";
pub const TRACE: &str = "trace";
pub const SYSTEM: &str = "system";
pub const DILL: &str = "dill";
pub const DILL_FILE: &str = "dill_debug.log";

pub fn label(id: &str) -> &'static str {
    match id {
        TESTER => "Tester log (tester.log)",
        TRACE => "Gremlin-Platforms trace.log",
        SYSTEM => "Gremlin-Platforms system.log",
        _ => "DirectInput reader (dill_debug.log)",
    }
}

/// One choice of the Log picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogSource {
    pub id: &'static str,
    pub label: &'static str,
    /// `None`: the tester log kept in memory (plain mode).
    pub path: Option<PathBuf>,
}

impl LogSource {
    pub fn exists(&self) -> bool {
        self.path.as_ref().is_none_or(|p| p.is_file())
    }
}

/// The Log picker's choices, in order: the tester log (a file under `tester_root`), the
/// program's two logs (with a user folder) and the DirectInput reader's. Plain mode: tester +
/// dill only.
pub fn sources(
    user_folder: Option<&Path>,
    tester_root: Option<&Path>,
    exe_dir: &Path,
    cwd: Option<&Path>,
) -> Vec<LogSource> {
    let mut out = vec![LogSource {
        id: TESTER,
        label: label(TESTER),
        path: tester_root.map(log_path),
    }];
    if let Some(dir) = user_folder {
        let logs = dir.join("logs");
        out.push(LogSource {
            id: TRACE,
            label: label(TRACE),
            path: Some(logs.join("trace.log")),
        });
        out.push(LogSource {
            id: SYSTEM,
            label: label(SYSTEM),
            path: Some(logs.join("system.log")),
        });
    }
    let mut dill_path = exe_dir.join(DILL_FILE);
    if !dill_path.is_file() {
        if let Some(cwd) = cwd {
            let other = cwd.join(DILL_FILE);
            if other.is_file() {
                dill_path = other;
            }
        }
    }
    out.push(LogSource {
        id: DILL,
        label: label(DILL),
        path: Some(dill_path),
    });
    out
}

/// A file's last lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail {
    pub lines: Vec<String>,
    /// The whole file, in bytes.
    pub size: u64,
    /// Only the last [`TAIL_BYTES`] were read.
    pub truncated: bool,
    pub exists: bool,
}

impl Tail {
    pub fn new(lines: Vec<String>, size: u64, truncated: bool, exists: bool) -> Self {
        Self {
            lines,
            size,
            truncated,
            exists,
        }
    }
}

/// The file's last `limit` bytes as lines (a cut first line is dropped).
pub fn read_tail(path: &Path, limit: u64) -> Tail {
    let read = || -> std::io::Result<(u64, u64, u8, Vec<u8>)> {
        let mut file = std::fs::File::open(path)?;
        let size = file.seek(SeekFrom::End(0))?;
        let start = size.saturating_sub(limit);
        file.seek(SeekFrom::Start(start.saturating_sub(1)))?;
        let mut before = *b"\n";
        if start > 0 {
            file.read_exact(&mut before)?;
        }
        let mut data = Vec::new();
        file.take(size - start).read_to_end(&mut data)?;
        Ok((size, start, before[0], data))
    };
    let Ok((size, start, before, data)) = read() else {
        return Tail::new(Vec::new(), 0, false, false);
    };
    let text = String::from_utf8_lossy(&data);
    let mut lines: Vec<String> = splitlines(&text).into_iter().map(str::to_owned).collect();
    if before != b'\n' && !lines.is_empty() {
        lines.remove(0); // part of a line was cut
    }
    Tail::new(lines, size, start > 0, true)
}

/// `(mtime, size)` for Follow, `None` when missing.
pub fn file_state(path: Option<&Path>) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path?).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Says when a file changed since the last check (mtime or size).
#[derive(Clone, Debug)]
pub struct Follower {
    pub path: Option<PathBuf>,
    state: Option<(SystemTime, u64)>,
}

impl Follower {
    pub fn new(path: Option<PathBuf>) -> Self {
        let state = file_state(path.as_deref());
        Self { path, state }
    }

    pub fn changed(&mut self) -> bool {
        let state = file_state(self.path.as_deref());
        if state != self.state {
            self.state = state;
            return true;
        }
        false
    }
}

/// `(time "HH:MM:SS[.ffffff]" or "", rest)`:
/// `^(?:\d{4}-\d{2}-\d{2}[ T])?(\d{2}:\d{2}:\d{2}(?:[.,]\d{1,6})?)\s+(.*)$`.
pub fn split_line(line: &str) -> (String, String) {
    let b = line.as_bytes();
    let digits =
        |at: usize, n: usize| (at..at + n).all(|i| b.get(i).is_some_and(u8::is_ascii_digit));
    let at = |i: usize, c: u8| b.get(i) == Some(&c);
    let mut i = 0;
    if digits(0, 4)
        && at(4, b'-')
        && digits(5, 2)
        && at(7, b'-')
        && digits(8, 2)
        && (at(10, b' ') || at(10, b'T'))
    {
        i = 11;
    }
    if !(digits(i, 2) && at(i + 2, b':') && digits(i + 3, 2) && at(i + 5, b':') && digits(i + 6, 2))
    {
        return (String::new(), line.to_owned());
    }
    let mut end = i + 8;
    if at(end, b'.') || at(end, b',') {
        let n = b[end + 1..]
            .iter()
            .take(6)
            .take_while(|c| c.is_ascii_digit())
            .count();
        if n >= 1 {
            end += 1 + n;
        }
    }
    let rest = &line[end..];
    let trimmed = rest.trim_start_matches(char::is_whitespace);
    if trimmed.len() == rest.len() {
        return (String::new(), line.to_owned());
    }
    (line[i..end].to_owned(), trimmed.to_owned())
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A whole word in already lower-cased text.
fn has_word(lower: &str, word: &str) -> bool {
    let mut from = 0;
    while let Some(at) = lower[from..].find(word) {
        let start = from + at;
        let end = start + word.len();
        let before = lower[..start].chars().next_back();
        let after = lower[end..].chars().next();
        if !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char) {
            return true;
        }
        from = start + lower[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Warning lines: WARNING, WARN, ERROR, CRITICAL, Traceback as words, the warning sign,
/// "access denied", and the words error, failed and invalid (any case).
pub fn is_warning(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains('⚠')
        || lower.contains("access denied")
        || [
            "warning",
            "warn",
            "error",
            "critical",
            "traceback",
            "failed",
            "invalid",
        ]
        .iter()
        .any(|w| has_word(&lower, w))
}

/// `1.5 MB`, `12 KB`, `300 bytes`.
pub fn size_text(size: u64) -> String {
    if size >= 1024 * 1024 {
        format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
    } else if size >= 1024 {
        format!("{} KB", python_round(size as f64 / 1024.0))
    } else {
        format!("{size} bytes")
    }
}

/// Rounds as `round()` does: halves go to the even number.
fn python_round(x: f64) -> u64 {
    let floor = x.floor();
    let diff = x - floor;
    let rounded = if (diff - 0.5).abs() < f64::EPSILON {
        if floor % 2.0 == 0.0 {
            floor
        } else {
            floor + 1.0
        }
    } else {
        x.round()
    };
    rounded as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tester-logfiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        dir
    }

    #[test]
    fn sources_by_mode() {
        let dir = temp("sources");
        let plain = sources(None, None, &dir, None);
        let ids: Vec<&str> = plain.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["tester", "dill"]);
        assert!(plain[0].path.is_none() && plain[0].exists());
        let full = sources(Some(&dir), Some(&dir), &dir, None);
        let ids: Vec<&str> = full.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["tester", "trace", "system", "dill"]);
        assert_eq!(full[1].path, Some(dir.join("logs").join("trace.log")));
        assert!(!full[1].exists());
        // A moved data folder: the tester log is under it, the program's logs under the user
        // folder (question 14 a).
        let moved = dir.join("moved data");
        let split = sources(Some(&dir), Some(&moved), &dir, None);
        assert_eq!(split[0].path, Some(log_path(&moved)));
        assert_eq!(split[2].path, Some(dir.join("logs").join("system.log")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dill_log_falls_back_to_the_working_folder() {
        let exe = temp("exe");
        let cwd = temp("cwd");
        std::fs::write(cwd.join(DILL_FILE), b"x").unwrap_or_default();
        let found = sources(None, None, &exe, Some(&cwd));
        assert_eq!(found[1].path, Some(cwd.join(DILL_FILE)));
        std::fs::write(exe.join(DILL_FILE), b"x").unwrap_or_default();
        let found = sources(None, None, &exe, Some(&cwd));
        assert_eq!(found[1].path, Some(exe.join(DILL_FILE)));
        let _ = std::fs::remove_dir_all(&exe);
        let _ = std::fs::remove_dir_all(&cwd);
    }

    #[test]
    fn tail_reads_a_whole_small_file() {
        let dir = temp("tail");
        let path = dir.join("a.log");
        std::fs::write(&path, "one\ntwo\r\nthree").unwrap_or_default();
        let tail = read_tail(&path, TAIL_BYTES);
        assert_eq!(
            tail,
            Tail::new(
                vec!["one".into(), "two".into(), "three".into()],
                14,
                false,
                true
            )
        );
        assert_eq!(
            read_tail(&dir.join("none.log"), 10),
            Tail::new(vec![], 0, false, false)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tail_drops_a_cut_first_line() {
        let dir = temp("cut");
        let path = dir.join("a.log");
        std::fs::write(&path, "alpha\nbravo\ncharlie\n").unwrap_or_default();
        // Last 10 bytes: "arlie\n" is after the cut; "charlie\n" is 8 bytes, so 10 bytes
        // start inside "bravo".
        let tail = read_tail(&path, 10);
        assert!(tail.truncated);
        assert_eq!(tail.lines, ["charlie"]);
        // A cut that lands exactly on a line start keeps that line.
        let tail = read_tail(&path, 8);
        assert_eq!(tail.lines, ["charlie"]);
        assert_eq!(tail.size, 20);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn follower_sees_a_change() {
        let dir = temp("follow");
        let path = dir.join("a.log");
        std::fs::write(&path, "x").unwrap_or_default();
        let mut follower = Follower::new(Some(path.clone()));
        assert!(!follower.changed());
        std::fs::write(&path, "xy").unwrap_or_default();
        assert!(follower.changed());
        assert!(!follower.changed());
        std::fs::remove_file(&path).unwrap_or_default();
        assert!(follower.changed());
        let mut none = Follower::new(None);
        assert!(!none.changed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lines_split_into_time_and_text() {
        let s = |l: &str| split_line(l);
        assert_eq!(
            s("09:05:07.123  Started"),
            ("09:05:07.123".into(), "Started".into())
        );
        assert_eq!(
            s("2026-12-11 09:05:07    WARNING x y"),
            ("09:05:07".into(), "WARNING x y".into())
        );
        assert_eq!(
            s("2026-12-11T09:05:07,5 text"),
            ("09:05:07,5".into(), "text".into())
        );
        assert_eq!(s("09:05:07"), ("".into(), "09:05:07".into()));
        assert_eq!(s("09:05:07 "), ("09:05:07".into(), "".into()));
        assert_eq!(s("no time here"), ("".into(), "no time here".into()));
        assert_eq!(
            s("09:05:07.1234567 x"),
            ("".into(), "09:05:07.1234567 x".into())
        );
        assert_eq!(s("09:05:07.x x"), ("".into(), "09:05:07.x x".into()));
    }

    #[test]
    fn warnings_follow_the_python_pattern() {
        for yes in [
            "2026 WARNING something",
            "Traceback (most recent call last):",
            "⚠ careful",
            "HID x · open → access denied (5)",
            "an Error occurred",
            "it FAILED",
            "invalid value",
            "[ERROR] x",
        ] {
            assert!(is_warning(yes), "{yes}");
        }
        for no in [
            "errors are fine",
            "warnings",
            "no problem",
            "terrorist",
            "invalidate",
        ] {
            assert!(!is_warning(no), "{no}");
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(size_text(5), "5 bytes");
        assert_eq!(size_text(1024), "1 KB");
        assert_eq!(size_text(1536), "2 KB");
        assert_eq!(size_text(2560), "2 KB");
        assert_eq!(size_text(1024 * 1024), "1.0 MB");
        assert_eq!(size_text(512 * 1024), "512 KB");
    }
}
