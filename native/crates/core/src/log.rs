// SPDX-License-Identifier: GPL-3.0-only

//! The system log: every `log` record as one line in a file and a ring buffer of recent
//! lines, in the old system log's format (`%(asctime)s %(levelname)10s %(message)s`). A file
//! given limits ([`SystemLog::rotating`]: the Device Helper's log) rotates while it is written,
//! by `log_file`'s rule (01 S249). Also the panic hook, which logs a panic with its thread,
//! place and backtrace.

use std::any::Any;
use std::backtrace::Backtrace;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::SystemTime;

use ::log::{Level, LevelFilter, Log, Metadata, Record};
use time::format_description::FormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

use crate::clock::{Clock, SystemClock};
use crate::error::{GremlinError, Result};
use crate::log_file::{self, LimitsFn, RotateRetry};
use crate::sync::lock;

/// The level's name as the system log writes it.
pub fn level_name(level: Level) -> &'static str {
    match level {
        Level::Error => "ERROR",
        Level::Warn => "WARNING",
        Level::Info => "INFO",
        Level::Debug => "DEBUG",
        Level::Trace => "TRACE",
    }
}

/// One log line: `2026-12-11 13:09:00    WARNING message` (local time, level right-aligned in 10).
pub fn format_line(time: SystemTime, level: Level, message: &str) -> String {
    format!("{} {:>10} {message}", stamp(time), level_name(level))
}

/// How a line is written: the system log's own format, or the default
/// `%(asctime)s %(levelname)s %(message)s` (what the device helper's logger writes:
/// `2026-12-11 13:09:00,123 WARNING message`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStyle {
    System,
    HelperPlain,
}

/// One line in the default logging format: milliseconds after a comma, the level
/// not padded.
pub fn format_line_plain(time: SystemTime, level: Level, message: &str) -> String {
    let millis = OffsetDateTime::from(time).millisecond();
    format!(
        "{},{millis:03} {} {message}",
        stamp(time),
        level_name(level)
    )
}

const STAMP_FORMAT: &[FormatItem<'static>] =
    format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");

/// `YYYY-MM-DD HH:MM:SS` in local time. `time` can fail to read the local offset (it
/// refuses in some multithreaded processes); then the stamp falls back to UTC. Same as
/// `%(asctime)s` with the program's `"%Y-%m-%d %H:%M:%S"`.
pub fn stamp(time: SystemTime) -> String {
    let utc = OffsetDateTime::from(time);
    let local = UtcOffset::local_offset_at(utc).map_or(utc, |offset| utc.to_offset(offset));
    local.format(STAMP_FORMAT).unwrap_or_default()
}

/// `HH:MM:SS` in local time, with the same UTC
/// fallback as the stamp.
pub(crate) fn time_of_day(time: SystemTime) -> String {
    let utc = OffsetDateTime::from(time);
    let local = UtcOffset::local_offset_at(utc).map_or(utc, |offset| utc.to_offset(offset));
    local.format(CLOCK_FORMAT).unwrap_or_default()
}

const CLOCK_FORMAT: &[FormatItem<'static>] = format_description!("[hour]:[minute]:[second]");

/// The text of a panic's payload.
pub fn panic_text(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "(no message)".to_owned()
    }
}

/// The system log: a file (optional) and the last `capacity` lines in memory.
pub struct SystemLog {
    path: Option<PathBuf>,
    file: Mutex<Open>,
    /// The size and number of older copies the file rotates at; none: it only grows.
    limits: Option<LimitsFn>,
    ring: Mutex<VecDeque<String>>,
    capacity: usize,
    level: LevelFilter,
    clock: Arc<dyn Clock>,
    style: LineStyle,
}

/// The file and its rotation's wait, under one lock.
struct Open {
    file: Option<File>,
    retry: RotateRetry,
}

fn open_append(path: &Path) -> Result<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|source| GremlinError::Io {
            context: format!("Could not open {}", path.display()),
            source,
        })
}

impl SystemLog {
    /// A log that appends to `path` (none: memory only), keeps `capacity` lines and drops
    /// records below `level`. Lines carry real time.
    pub fn new(path: Option<&Path>, capacity: usize, level: LevelFilter) -> Result<Self> {
        let file = path.map(open_append).transpose()?;
        Ok(Self {
            path: path.map(Path::to_path_buf),
            file: Mutex::new(Open {
                file,
                retry: RotateRetry::default(),
            }),
            limits: None,
            ring: Mutex::new(VecDeque::with_capacity(capacity.min(4096))),
            capacity,
            level,
            clock: Arc::new(SystemClock),
            style: LineStyle::System,
        })
    }

    /// The same log writing its lines in `style`.
    pub fn with_style(mut self, style: LineStyle) -> Self {
        self.style = style;
        self
    }

    /// The same log with its file rotating by what `limits` gives at each line.
    pub fn rotating(mut self, limits: LimitsFn) -> Self {
        self.limits = Some(limits);
        self
    }

    /// The same log with its time read from `clock`.
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The lines in memory, oldest first.
    pub fn lines(&self) -> Vec<String> {
        lock(&self.ring).iter().cloned().collect()
    }

    /// Writes one line (to the file and the ring).
    pub fn write(&self, level: Level, message: &str) {
        let line = match self.style {
            LineStyle::System => format_line(self.clock.now(), level, message),
            LineStyle::HelperPlain => format_line_plain(self.clock.now(), level, message),
        };
        // Asked before the file's lock: the settings and the clock have locks of their own.
        let limits = self
            .limits
            .as_ref()
            .map(|limits| (limits(), self.clock.monotonic()));
        let mut open = lock(&self.file);
        if let (Some((limits, now)), Some(path)) = (limits, &self.path) {
            if open.file.is_none() {
                // The file couldn't be opened again after a rotation: tried at every line, so
                // one refused open doesn't end the file log for the rest of the run.
                open.file = open_append(path).ok();
            }
            let size = open
                .file
                .as_ref()
                .and_then(|f| f.metadata().ok())
                .map_or(0, |m| m.len());
            if open.file.is_some()
                && log_file::due(size, line.len() as u64 + 1, limits.max_bytes)
                && open.retry.may_try(now)
            {
                open.file = None;
                // A rotation that is refused (a viewer holds the file) is tried again
                // `log_file::RETRY` later, not at every line; this line is still written.
                let outcome = log_file::rotate(path, limits.copies);
                open.retry.tried(&outcome, now);
                open.file = open_append(path).ok();
            }
        }
        if let Some(file) = open.file.as_mut() {
            // A failed log write has nowhere to be reported.
            let _ = writeln!(file, "{line}");
        }
        drop(open);
        let mut ring = lock(&self.ring);
        if self.capacity > 0 {
            if ring.len() == self.capacity {
                ring.pop_front();
            }
            ring.push_back(line);
        }
    }
}

impl Log for SystemLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            self.write(record.level(), &record.args().to_string());
        }
    }

    fn flush(&self) {
        if let Some(file) = lock(&self.file).file.as_mut() {
            let _ = file.flush();
        }
    }
}

/// Makes `log` the process's logger (once per process).
pub fn init(log: SystemLog) -> Result<&'static SystemLog> {
    let level = log.level;
    let log: &'static SystemLog = Box::leak(Box::new(log));
    ::log::set_logger(log).map_err(|_| GremlinError::LoggerInstalled)?;
    ::log::set_max_level(level);
    Ok(log)
}

thread_local! {
    /// Set while [`without_open_lines`] runs on this thread.
    static OPEN_LINES_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A line the profile's Open writes to the system log as it reads a file (a mode list mended, a
/// Startup Mode read as Last Active): written as a warning, unless this thread is only checking
/// whether a text opens ([`without_open_lines`]).
pub fn open_line(line: impl std::fmt::Display) {
    if !OPEN_LINES_OFF.with(std::cell::Cell::get) {
        ::log::warn!(target: "system", "{line}");
    }
}

/// Runs `check` with the Open's own log lines ([`open_line`]) left out on this thread (V3b,
/// rv4-N7): History's whole-profile Restore reads a copy to see whether it opens, and the copy
/// is only written, not opened, so the log doesn't say it was. What `check` returns is not
/// changed.
pub fn without_open_lines<T>(check: impl FnOnce() -> T) -> T {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            OPEN_LINES_OFF.with(|off| off.set(self.0));
        }
    }
    let _back = Back(OPEN_LINES_OFF.with(|off| off.replace(true)));
    check()
}

/// Logs every panic (thread name, message, place, backtrace) to the system log and, when
/// given, appends it to `crash_log`; then runs the hook that was there before.
/// Installed first in `main`.
pub fn install_panic_hook(crash_log: Option<PathBuf>) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let current = thread::current();
        let name = current.name().unwrap_or("(unnamed thread)");
        let place = info.location().map_or_else(
            || "an unknown place".to_owned(),
            |l| format!("{}:{}:{}", l.file(), l.line(), l.column()),
        );
        let text = format!(
            "Panic on {name} at {place}: {}\n{}",
            panic_text(info.payload()),
            Backtrace::force_capture()
        );
        ::log::error!(target: "system", "{text}");
        if let Some(path) = &crash_log {
            if let Ok(mut file) = open_append(path) {
                let line = format_line(SystemClock.now(), Level::Error, &text);
                let _ = writeln!(file, "{line}");
            }
        }
        previous(info);
    }));
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::clock::VirtualClock;
    use crate::threads;
    use std::sync::OnceLock;
    use std::time::Duration;

    /// The process logger for tests (installed once; tests look for their own lines).
    pub(crate) fn test_log() -> &'static SystemLog {
        static LOG: OnceLock<&'static SystemLog> = OnceLock::new();
        LOG.get_or_init(|| {
            let log = SystemLog::new(None, 10_000, LevelFilter::Debug).unwrap();
            init(log).unwrap()
        })
    }

    fn temp_path(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("gremlin_core_{}_{name}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn a_line_has_the_python_format() {
        let line = format_line(SystemTime::UNIX_EPOCH, Level::Warn, "hello there");
        let stamp = stamp(SystemTime::UNIX_EPOCH);
        assert_eq!(line, format!("{stamp}    WARNING hello there"));
        assert_eq!(stamp.len(), 19);
        assert!(format_line(SystemTime::UNIX_EPOCH, Level::Info, "x").ends_with("       INFO x"));
    }

    #[test]
    fn the_plain_style_is_pythons_default_logging_format() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_millis(1_234);
        assert_eq!(
            format_line_plain(time, Level::Warn, "hi"),
            format!("{},234 WARNING hi", stamp(time))
        );
        assert!(format_line_plain(time, Level::Info, "x").ends_with(",234 INFO x"));
    }

    #[test]
    fn records_go_to_the_file_and_the_ring() {
        let path = temp_path("file.log");
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let log = SystemLog::new(Some(&path), 2, LevelFilter::Info)
            .unwrap()
            .with_clock(Arc::new(clock.clone()));
        log.write(Level::Info, "one");
        clock.step(Duration::from_secs(61));
        log.write(Level::Error, "two");
        log.write(Level::Info, "three");
        let lines = log.lines();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("      ERROR two"));
        assert!(lines[1].ends_with("       INFO three"));
        let file = std::fs::read_to_string(&path).unwrap();
        let file_lines: Vec<&str> = file.lines().collect();
        assert_eq!(file_lines.len(), 3);
        assert_eq!(
            file_lines[0],
            format_line(SystemTime::UNIX_EPOCH, Level::Info, "one")
        );
        assert_eq!(
            file_lines[1],
            format_line(
                SystemTime::UNIX_EPOCH + Duration::from_secs(61),
                Level::Error,
                "two"
            )
        );
        drop(log);
        let _ = std::fs::remove_file(&path);
    }

    // 01 S249: a rotating system log (the Device Helper's) keeps the size and number of older
    // copies it is given, asked at each line. Fails on the old code: the file was only ever
    // appended to (no `rotating`).
    #[test]
    fn a_rotating_file_keeps_its_size_and_copies() {
        use crate::log_file::{copies, limits, numbered, Limits};
        let path = temp_path("rotating.log");
        for copy in copies(&path) {
            let _ = std::fs::remove_file(copy);
        }
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let log = SystemLog::new(Some(&path), 0, LevelFilter::Info)
            .unwrap()
            .with_clock(Arc::new(clock))
            .rotating(limits::fixed(Limits {
                max_bytes: 200,
                copies: 2,
            }));
        for n in 0..20 {
            log.write(Level::Info, &format!("line {n:02}"));
        }
        assert_eq!(copies(&path), [numbered(&path, 1), numbered(&path, 2)]);
        for file in [path.clone(), numbered(&path, 1), numbered(&path, 2)] {
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.len() <= 200, "{}", file.display());
            assert!(text.lines().all(|l| l.contains("       INFO line ")));
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.trim_end().ends_with("INFO line 19"), "{text}");
        drop(log);
        for file in [path.clone(), numbered(&path, 1), numbered(&path, 2)] {
            let _ = std::fs::remove_file(file);
        }
    }

    // Fails on the old code: when the file couldn't be opened again after a rotation, the
    // Device Helper's log stayed closed and no later line reached it.
    #[test]
    fn a_log_that_couldnt_be_opened_after_a_rotation_is_opened_at_the_next_line() {
        use crate::log_file::{limits, Limits};
        let dir = temp_path("reopen");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("device_helper.log");
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let log = SystemLog::new(Some(&path), 0, LevelFilter::Info)
            .unwrap()
            .with_clock(Arc::new(clock))
            .rotating(limits::fixed(Limits {
                max_bytes: 60,
                copies: 1,
            }));
        log.write(Level::Info, "first");
        // The folder goes: the rotation at the next line has nothing to move, and the file
        // can't be opened again.
        assert!(std::fs::remove_dir_all(&dir).is_ok(), "the folder could go");
        log.write(Level::Info, "written while the folder is gone");
        std::fs::create_dir_all(&dir).unwrap();
        log.write(Level::Info, "back");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(text.trim_end().ends_with("INFO back"), "{text:?}");
        drop(log);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 01 S249: a refused rotation of the Device Helper's log is tried again `RETRY` later, not
    // at every line. Fails on the old code: each line tried it again (a close, a folder read, a
    // refused move and an open per line), so the line after the way was clear rotated at once.
    #[test]
    fn a_refused_rotation_waits_before_it_is_tried_again() {
        use crate::log_file::{copies, limits, numbered, Limits, RETRY};
        let dir = temp_path("refused");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("device_helper.log");
        // A folder where the first older copy goes: the log can't become `.1`, so the rotation
        // is refused and the log stays where it is.
        let blocker = numbered(&path, 1);
        std::fs::create_dir_all(blocker.join("in the way")).unwrap();
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let log = SystemLog::new(Some(&path), 0, LevelFilter::Info)
            .unwrap()
            .with_clock(Arc::new(clock.clone()))
            .rotating(limits::fixed(Limits {
                max_bytes: 100,
                copies: 1,
            }));
        let lines = |file: &Path| {
            std::fs::read_to_string(file)
                .unwrap_or_default()
                .lines()
                .count()
        };
        // Each line is 38 bytes with its newline: the rotation is due from the third line on.
        for n in 0..6 {
            log.write(Level::Info, &format!("line {n}"));
        }
        assert_eq!(lines(&path), 6, "a refused rotation loses no line");
        // The way is clear, but within `RETRY` no line tries again.
        assert!(
            std::fs::remove_dir_all(&blocker).is_ok(),
            "the folder could go"
        );
        clock.step(RETRY - Duration::from_secs(1));
        log.write(Level::Info, "line 6");
        assert!(!blocker.exists(), "tried again before RETRY");
        assert_eq!(lines(&path), 7);
        // `RETRY` after the refusal: the next line rotates.
        clock.step(Duration::from_secs(1));
        log.write(Level::Info, "line 7");
        assert_eq!(copies(&path), std::slice::from_ref(&blocker));
        assert_eq!(lines(&blocker), 7);
        assert_eq!(lines(&path), 1);
        drop(log);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn records_below_the_level_are_dropped() {
        let log = SystemLog::new(None, 10, LevelFilter::Info).unwrap();
        let debug = Record::builder()
            .level(Level::Debug)
            .args(format_args!("quiet"))
            .build();
        log.log(&debug);
        assert!(log.lines().is_empty());
    }

    #[test]
    fn the_facade_reaches_the_installed_log() {
        let log = test_log();
        ::log::info!(target: "system", "facade line 5521");
        assert!(log
            .lines()
            .iter()
            .any(|l| l.ends_with("INFO facade line 5521")));
    }

    #[test]
    fn the_panic_hook_logs_thread_place_and_message() {
        let log = test_log();
        let crash = temp_path("crash.log");
        install_panic_hook(Some(crash.clone()));
        let handle = threads::start("hook test", || panic!("hooked panic 9902"), None).unwrap();
        // The hook resolves a full backtrace (dbghelp symbols for this large test exe), which
        // took over 5 s on a loaded CI runner; the wait returns as soon as the thread ends.
        assert!(handle.wait(Duration::from_secs(60)));
        let line = log
            .lines()
            .into_iter()
            .find(|l| l.contains("hooked panic 9902") && l.contains("Panic on"))
            .expect("the hook logged the panic");
        assert!(line.contains("Panic on Gremlin-Platforms: hook test at "));
        assert!(line.contains("log.rs:"));
        let crash_text = std::fs::read_to_string(&crash).unwrap();
        assert!(crash_text.contains("hooked panic 9902"));
        let _ = std::fs::remove_file(&crash);
    }
}
