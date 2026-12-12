// SPDX-License-Identifier: GPL-3.0-only

//! `tester.log`: the tester's own log (Python `gremlin/input_tester/log.py`,
//! D-02-INPUT-TESTER addendum 2026-10-10, item 2).
//!
//! Lines are `HH:MM:SS.mmm  <text>`, kept in a ring for the Logs tab. With a valid
//! `--gremlin-dir` they also go to `<gremlin-dir>\tester\tester.log`: 1 MB, then it
//! becomes `tester.log.1` (one older copy) and a new file starts. Plain mode keeps the
//! lines in memory only.

use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::pytext::splitlines;
use crate::timefmt::{stamp_ms, NowFn};

pub const FILE_NAME: &str = "tester.log";
pub const MAX_BYTES: u64 = 1024 * 1024;
pub const RING_LINES: usize = 5000;
pub const WARN_MARK: &str = "⚠ ";

/// `<gremlin-dir>\tester\tester.log`.
pub fn log_path(gremlin_dir: &Path) -> PathBuf {
    gremlin_dir.join("tester").join(FILE_NAME)
}

/// Ring of the last [`RING_LINES`] lines plus the optional rotating file.
pub struct TesterLog {
    path: Option<PathBuf>,
    max_bytes: u64,
    now: NowFn,
    lines: VecDeque<String>,
    ring: usize,
    /// Bumped on every line, for followers.
    pub version: u64,
}

impl TesterLog {
    pub fn new(path: Option<PathBuf>, now: NowFn) -> Self {
        Self::with_limits(path, now, MAX_BYTES, RING_LINES)
    }

    pub fn with_limits(path: Option<PathBuf>, now: NowFn, max_bytes: u64, ring: usize) -> Self {
        Self {
            path,
            max_bytes,
            now,
            lines: VecDeque::new(),
            ring,
            version: 0,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    /// Adds one line (each embedded newline starts a new line); returns the last one.
    pub fn add(&mut self, text: &str, warn: bool) -> String {
        let when = stamp_ms((self.now)());
        let prefix = if warn { WARN_MARK } else { "" };
        let mut parts = splitlines(text);
        if parts.is_empty() {
            parts.push(String::new());
        }
        let mut written = Vec::new();
        for part in parts {
            let line = format!("{when}  {prefix}{part}");
            if self.lines.len() >= self.ring {
                self.lines.pop_front();
            }
            self.lines.push_back(line.clone());
            written.push(line);
        }
        let data: String = written.iter().map(|l| format!("{l}\n")).collect();
        self.write(data.as_bytes());
        self.version += 1;
        written.pop().unwrap_or_default()
    }

    pub fn warn(&mut self, text: &str) -> String {
        self.add(text, true)
    }

    fn write(&mut self, data: &[u8]) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let result = (|| -> std::io::Result<()> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            if size > 0 && size + data.len() as u64 > self.max_bytes {
                let mut older = path.clone().into_os_string();
                older.push(".1");
                match std::fs::rename(&path, PathBuf::from(older)) {
                    Ok(()) => {}
                    // Windows refuses the rename while another program has the file open
                    // (a log viewer); retried on the next line.
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {}
                    Err(e) => return Err(e),
                }
            }
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)?;
            file.write_all(data)
        })();
        if result.is_err() {
            // A file we can't write stays a window-only log.
            self.path = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timefmt::from_parts;
    use std::sync::Arc;

    fn fixed() -> NowFn {
        Arc::new(|| from_parts(2026, 12, 11, 9, 5, 7, 123_456))
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tester-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn lines_are_stamped_and_warnings_marked() {
        let mut log = TesterLog::new(None, fixed());
        assert_eq!(log.add("hello", false), "09:05:07.123  hello");
        assert_eq!(log.warn("careful"), "09:05:07.123  ⚠ careful");
        assert_eq!(log.add("a\nb", false), "09:05:07.123  b");
        assert_eq!(log.add("", false), "09:05:07.123  ");
        assert_eq!(log.lines().len(), 5);
        assert_eq!(log.version, 4);
    }

    #[test]
    fn the_ring_keeps_the_last_lines() {
        let mut log = TesterLog::with_limits(None, fixed(), MAX_BYTES, 3);
        for n in 0..5 {
            log.add(&format!("l{n}"), false);
        }
        let lines = log.lines();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].ends_with("l2"));
    }

    #[test]
    fn a_file_is_written_and_rotated_once() {
        let dir = temp("rotate");
        let path = log_path(&dir);
        let mut log = TesterLog::with_limits(Some(path.clone()), fixed(), 100, RING_LINES);
        for n in 0..6 {
            log.add(&format!("line number {n:>20}"), false);
        }
        let mut older = path.clone().into_os_string();
        older.push(".1");
        assert!(path.is_file());
        assert!(PathBuf::from(older).is_file());
        assert!(std::fs::metadata(&path).map_or(u64::MAX, |m| m.len()) <= 100);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unwritable_file_stays_window_only() {
        let dir = temp("blocked");
        std::fs::create_dir_all(&dir).unwrap_or_default();
        // The log's parent is a file, so the folder can't be made.
        let blocker = dir.join("tester");
        std::fs::write(&blocker, b"x").unwrap_or_default();
        let mut log = TesterLog::new(Some(log_path(&dir)), fixed());
        log.add("one", false);
        assert!(log.path().is_none());
        assert_eq!(log.lines().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
