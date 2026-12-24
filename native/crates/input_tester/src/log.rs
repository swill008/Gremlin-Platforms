// SPDX-License-Identifier: GPL-3.0-only

//! `tester.log`: the tester's own log
//! (D-02-INPUT-TESTER addendum 2026-10-10, item 2).
//!
//! Lines are `HH:MM:SS.mmm  <text>`, kept in a ring for the Logs tab. Opened from
//! Gremlin-Platforms they also go to `<data folder>\tester\tester.log` (the `--tester-root`
//! folder), which rotates while it is written at the size and number of older copies set on
//! Gremlin-Platforms' Options › Logs (02 S116, 01 S249), read from the user folder's
//! `configuration.json` (`--gremlin-dir`) again whenever it changes; when it can't be read, 1 MB
//! and one older copy. A refused rotation is tried again `log_file::RETRY` later, not at every
//! line. Plain mode keeps the lines in memory only.

use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::log_file::limits::{fixed, from_settings_file, SETTINGS_FILE};
use gremlin_core::log_file::{self, Limits, LimitsFn, RotateRetry};
use gremlin_core::pytext::splitlines;

use crate::timefmt::{stamp_ms, NowFn};

pub const FILE_NAME: &str = "tester.log";
pub const RING_LINES: usize = 5000;
pub const WARN_MARK: &str = "⚠ ";

/// `<tester root>\tester\tester.log`.
pub fn log_path(tester_root: &Path) -> PathBuf {
    tester_root.join("tester").join(FILE_NAME)
}

/// Ring of the last [`RING_LINES`] lines plus the optional rotating file.
pub struct TesterLog {
    path: Option<PathBuf>,
    limits: LimitsFn,
    retry: RotateRetry,
    /// What a refused rotation's wait is timed by (its `monotonic()`).
    clock: Arc<dyn Clock>,
    now: NowFn,
    lines: VecDeque<String>,
    ring: usize,
    /// Bumped on every line, for followers.
    pub version: u64,
}

impl TesterLog {
    /// The log at `path` (none: the window only), at 1 MB and one older copy until
    /// [`TesterLog::following`] names the user folder whose log settings it follows.
    pub fn new(path: Option<PathBuf>, now: NowFn) -> Self {
        Self::with_limits(path, now, fixed(Limits::DEFAULT), RING_LINES)
    }

    /// The same log rotating by the log settings in `user_folder`'s `configuration.json`
    /// (02 S116, 01 S249), read again whenever it changes; none: 1 MB and one older copy.
    pub fn following(mut self, user_folder: Option<&Path>) -> Self {
        if let Some(folder) = user_folder {
            self.limits = from_settings_file(folder.join(SETTINGS_FILE));
        }
        self
    }

    pub fn with_limits(path: Option<PathBuf>, now: NowFn, limits: LimitsFn, ring: usize) -> Self {
        Self {
            path,
            limits,
            retry: RotateRetry::default(),
            clock: Arc::new(SystemClock),
            now,
            lines: VecDeque::new(),
            ring,
            version: 0,
        }
    }

    /// The same log with a refused rotation's wait timed by `clock` (the real clock by default).
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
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
            parts.push("");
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
            let limits = (self.limits)();
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            let now = self.clock.monotonic();
            if log_file::due(size, data.len() as u64, limits.max_bytes) && self.retry.may_try(now) {
                // A rotation that is refused (Windows refuses the move while a log viewer has
                // the file open, the Log Files window moved a copy meanwhile) changes nothing
                // and is tried again `log_file::RETRY` later, not at every line; the line is
                // still written.
                let outcome = log_file::rotate(&path, limits.copies);
                self.retry.tried(&outcome, now);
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

    fn fixed_now() -> NowFn {
        Arc::new(|| from_parts(2026, 12, 11, 9, 5, 7, 123_456))
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tester-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn lines_are_stamped_and_warnings_marked() {
        let mut log = TesterLog::new(None, fixed_now());
        assert_eq!(log.add("hello", false), "09:05:07.123  hello");
        assert_eq!(log.warn("careful"), "09:05:07.123  ⚠ careful");
        assert_eq!(log.add("a\nb", false), "09:05:07.123  b");
        assert_eq!(log.add("", false), "09:05:07.123  ");
        assert_eq!(log.lines().len(), 5);
        assert_eq!(log.version, 4);
    }

    #[test]
    fn the_ring_keeps_the_last_lines() {
        let mut log = TesterLog::with_limits(None, fixed_now(), fixed(Limits::DEFAULT), 3);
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
        let tiny = fixed(Limits {
            max_bytes: 100,
            copies: 1,
        });
        let mut log = TesterLog::with_limits(Some(path.clone()), fixed_now(), tiny, RING_LINES);
        for n in 0..6 {
            log.add(&format!("line number {n:>20}"), false);
        }
        assert!(path.is_file());
        assert_eq!(log_file::copies(&path), [log_file::numbered(&path, 1)]);
        assert!(std::fs::metadata(&path).map_or(u64::MAX, |m| m.len()) <= 100);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 02 S116, 01 S249: tester.log follows Gremlin-Platforms' Options › Logs, read from the
    // user folder's settings file at each line. The size is 2 MB, not the default 1 MB, so a
    // reader that ignored `max-mb` fails. Fails on the old code: 1 MB and one older copy, fixed
    // (`MAX_BYTES`), and no settings were read.
    #[test]
    fn the_file_follows_the_gremlin_folders_log_settings() {
        const MB: u64 = 1024 * 1024;
        let dir = temp("settings");
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let entry = |value: &str| serde_json::json!({"data_type": "int", "expose": true, "properties": {}, "value": value});
        let settings = serde_json::json!({"global": {"logs": {
            "max-mb": entry("2"),
            "copies": entry("3"),
        }}});
        std::fs::write(dir.join(SETTINGS_FILE), settings.to_string()).unwrap_or_default();
        let path = log_path(&dir);
        let mut log = TesterLog::new(Some(path.clone()), fixed_now()).following(Some(&dir));
        let size = |file: &Path| std::fs::metadata(file).map_or(0, |m| m.len());
        // Each line is 1015 bytes: about 2066 lines fill 2 MB.
        let text = "z".repeat(1000);
        // About 1.5 MB: past the default 1 MB and still one file.
        for _ in 0..1500 {
            log.add(&text, false);
        }
        assert!(log_file::copies(&path).is_empty(), "rotated before 2 MB");
        assert!(size(&path) > MB, "{} bytes", size(&path));
        // About 9.1 MB in all at 2 MB a log: four rotations, three older copies kept.
        for _ in 1500..9000 {
            log.add(&text, false);
        }
        let older = [
            log_file::numbered(&path, 1),
            log_file::numbered(&path, 2),
            log_file::numbered(&path, 3),
        ];
        assert_eq!(log_file::copies(&path), older);
        assert!(size(&path) <= 2 * MB, "{} bytes", size(&path));
        for copy in &older {
            let len = size(copy);
            assert!(
                len > MB && len <= 2 * MB,
                "{} is {len} bytes",
                copy.display()
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 02 S116 (question 14 a, D-TESTERLOG): with a moved data folder tester.log is written in
    // `<tester root>\tester` and rotates by the user folder's Options › Logs; a settings file in
    // the data folder is not the program's and is not read, and nothing goes to the user
    // folder's `tester\`. Fails on the old code: the settings were the log's own Gremlin folder's
    // (here the data folder's 7 MB and two copies) and there was no `following`.
    #[test]
    fn the_log_follows_the_tester_root() {
        const MB: u64 = 1024 * 1024;
        let dir = temp("root");
        let (user, root) = (dir.join("user"), dir.join("moved data"));
        let entry = |value: &str| serde_json::json!({"data_type": "int", "expose": true, "properties": {}, "value": value});
        let settings = |max_mb: &str, copies: &str| {
            serde_json::json!({"global": {"logs": {
                "max-mb": entry(max_mb),
                "copies": entry(copies),
            }}})
            .to_string()
        };
        for (folder, max_mb, copies) in [(&user, "3", "4"), (&root, "7", "2")] {
            std::fs::create_dir_all(folder).unwrap_or_default();
            std::fs::write(folder.join(SETTINGS_FILE), settings(max_mb, copies))
                .unwrap_or_default();
        }
        let mut log = TesterLog::new(Some(log_path(&root)), fixed_now()).following(Some(&user));
        log.add("one", false);
        let file = root.join("tester").join(FILE_NAME);
        assert_eq!(log.path(), Some(file.as_path()));
        assert!(file.is_file(), "tester.log is in the data folder");
        assert!(!user.join("tester").exists(), "nothing in the user folder");
        assert_eq!(
            (log.limits)(),
            Limits {
                max_bytes: 3 * MB,
                copies: 4
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 02 S116, 01 S249: a rotation Windows refuses (a viewer holds tester.log) keeps writing
    // the file and is tried again `RETRY` later, not at every line. Fails on the old code: only
    // "permission denied" was let through, so the refused move (a sharing violation) made
    // tester.log window-only for the rest of the run; and each line tried the rotation again,
    // so the line after the viewer let go rotated at once.
    #[cfg(windows)]
    #[test]
    fn a_refused_rotation_keeps_writing_the_file() {
        use gremlin_core::clock::VirtualClock;
        use gremlin_core::log_file::RETRY;
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::{Duration, SystemTime};
        const FILE_SHARE_READ: u32 = 1;
        const FILE_SHARE_WRITE: u32 = 2;
        let dir = temp("held");
        let path = log_path(&dir);
        let tiny = fixed(Limits {
            max_bytes: 100,
            copies: 1,
        });
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let mut log = TesterLog::with_limits(Some(path.clone()), fixed_now(), tiny, RING_LINES)
            .with_clock(Arc::new(clock.clone()));
        log.add("the first line, before the viewer opens it", false);
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&path);
        assert!(held.is_ok(), "the log could be held open");
        for n in 0..4 {
            log.add(&format!("line number {n:>30}"), false);
        }
        assert_eq!(
            log.path(),
            Some(path.as_path()),
            "still written to the file"
        );
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            text.contains("line number                              3"),
            "{text}"
        );
        drop(held);
        // The viewer let go, but within `RETRY` of the refusal no line tries again.
        clock.step(RETRY - Duration::from_secs(1));
        log.add("after the viewer let go", false);
        assert!(
            log_file::copies(&path).is_empty(),
            "tried again before RETRY"
        );
        // `RETRY` after the refusal: the next line rotates.
        clock.step(Duration::from_secs(1));
        log.add("after the wait", false);
        assert_eq!(log_file::copies(&path), [log_file::numbered(&path, 1)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unwritable_file_stays_window_only() {
        let dir = temp("blocked");
        std::fs::create_dir_all(&dir).unwrap_or_default();
        // The log's parent is a file, so the folder can't be made.
        let blocker = dir.join("tester");
        std::fs::write(&blocker, b"x").unwrap_or_default();
        let mut log = TesterLog::new(Some(log_path(&dir)), fixed_now());
        log.add("one", false);
        assert!(log.path().is_none());
        assert_eq!(log.lines().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
