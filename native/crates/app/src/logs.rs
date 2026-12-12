// SPDX-License-Identifier: GPL-3.0-only

//! The program's three logs (J3; Python `joystick_gremlin.configure_loggers` and
//! `gremlin/log_level.py`): `system.log` and `user.log` (rotated at 1 MB, one backup) and
//! `event.log` (new each session) in the logs folder, each with Python's line format, all at
//! WARNING until the saved level is applied. A record's `target` names its logger ("user",
//! "event"); every other target is the system log's. Before the files open, a WARNING or
//! worse goes to the error stream (Python's `lastResort`).
//!
//! The level (Options › Diagnostic logs, `apply_log_level`): Off keeps errors in the system
//! log and silences the others; the other names set every logger's level.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use gremlin_core::clock::{Clock, SystemClock};

use ::log::{Level, LevelFilter, Log, Metadata, Record};
use gremlin_core::log::{level_name, stamp};
use gremlin_core::log_file::{FileMode, LogFile};
use gremlin_core::sync::lock;

/// Python's numeric levels.
const DEBUG: u8 = 10;
const INFO: u8 = 20;
const WARNING: u8 = 30;
const ERROR: u8 = 40;
/// `logging.CRITICAL + 1`: nothing passes.
const OFF: u8 = 51;
/// `RotatingFileHandler(maxBytes=1 MB, backupCount=1)`.
const ROTATE: FileMode = FileMode::Rotate {
    max_bytes: 1024 * 1024,
    backups: 1,
};
/// `LEVEL_NAMES` and `DEFAULT_LEVEL`.
pub(crate) const LEVEL_NAMES: [&str; 5] = ["Off", "ALL", "Info", "Warning", "Error"];
pub(crate) const DEFAULT_LEVEL: &str = "Warning";

/// A record's level as Python's number (Rust's Trace is below DEBUG).
fn number(level: Level) -> u8 {
    match level {
        Level::Error => ERROR,
        Level::Warn => WARNING,
        Level::Info => INFO,
        Level::Debug => DEBUG,
        Level::Trace => 5,
    }
}

#[derive(Clone, Copy)]
enum Format {
    /// `%(asctime)s %(levelname)10s %(message)s`
    System,
    /// `%(asctime)s %(message)s`
    User,
    /// `%(asctime)s,%(levelname)s,%(message)s`
    Event,
}

struct Logger {
    file_name: &'static str,
    mode: FileMode,
    format: Format,
    level: AtomicU8,
    disabled: AtomicBool,
    file: Mutex<Option<LogFile>>,
}

impl Logger {
    fn new(file_name: &'static str, mode: FileMode, format: Format) -> Self {
        Self {
            file_name,
            mode,
            format,
            level: AtomicU8::new(WARNING),
            disabled: AtomicBool::new(false),
            file: Mutex::new(None),
        }
    }

    fn passes(&self, level: Level) -> bool {
        !self.disabled.load(Ordering::Relaxed)
            && number(level) >= self.level.load(Ordering::Relaxed)
    }

    fn line(&self, time: SystemTime, level: Level, message: &str) -> String {
        let at = stamp(time);
        match self.format {
            Format::System => format!("{at} {:>10} {message}", level_name(level)),
            Format::User => format!("{at} {message}"),
            Format::Event => format!("{at},{},{message}", level_name(level)),
        }
    }
}

/// The program's loggers.
pub(crate) struct ProgramLogs {
    clock: Arc<dyn Clock>,
    system: Logger,
    user: Logger,
    event: Logger,
}

impl ProgramLogs {
    fn new() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            system: Logger::new("system.log", ROTATE, Format::System),
            user: Logger::new("user.log", ROTATE, Format::User),
            event: Logger::new("event.log", FileMode::Session, Format::Event),
        }
    }

    fn by_target(&self, target: &str) -> &Logger {
        match target {
            "user" => &self.user,
            "event" => &self.event,
            _ => &self.system,
        }
    }

    fn all(&self) -> [&Logger; 3] {
        [&self.system, &self.user, &self.event]
    }

    /// `configure_loggers`: the three files in `folder`. The first that fails to open is the
    /// error (Python raised there); the ones before it stay open.
    pub(crate) fn open(&self, folder: &Path) -> std::io::Result<()> {
        for logger in self.all() {
            let file = LogFile::open(folder.join(logger.file_name), logger.mode)?;
            *lock(&logger.file) = Some(file);
        }
        Ok(())
    }

    /// `apply_log_level`: the level name after `normalize_level`.
    pub(crate) fn apply(&self, value: &str) -> &'static str {
        let name = normalize_level(value);
        let off = name == "Off";
        let level = match name {
            "Off" => OFF,
            "ALL" => DEBUG,
            "Info" => INFO,
            "Error" => ERROR,
            _ => WARNING,
        };
        for (i, logger) in self.all().into_iter().enumerate() {
            // Off still keeps errors (and crashes) in system.log.
            let keep_errors = off && i == 0;
            logger
                .level
                .store(if keep_errors { ERROR } else { level }, Ordering::Relaxed);
            logger
                .disabled
                .store(off && !keep_errors, Ordering::Relaxed);
        }
        name
    }
}

/// `normalize_level`: one of [`LEVEL_NAMES`] ("debug" and "all" are ALL, "Warn" is Warning,
/// anything else the default).
pub(crate) fn normalize_level(value: &str) -> &'static str {
    let raw = value.trim();
    let raw = if raw.is_empty() { DEFAULT_LEVEL } else { raw };
    let lower = raw.to_lowercase();
    if lower == "debug" || lower == "all" {
        return "ALL";
    }
    let title = lower
        .chars()
        .enumerate()
        .map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c })
        .collect::<String>();
    let title = if title == "Warn" {
        "Warning".to_owned()
    } else {
        title
    };
    LEVEL_NAMES
        .into_iter()
        .find(|n| *n == title)
        .unwrap_or(DEFAULT_LEVEL)
}

impl Log for ProgramLogs {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.by_target(metadata.target()).passes(metadata.level())
    }

    #[allow(
        clippy::print_stderr,
        reason = "Python's lastResort: before the files open a warning goes to the error stream"
    )]
    fn log(&self, record: &Record<'_>) {
        let logger = self.by_target(record.target());
        if !logger.passes(record.level()) {
            return;
        }
        let message = record.args().to_string();
        let file = lock(&logger.file);
        match file.as_ref() {
            Some(file) => {
                // A failed log write has nowhere to be reported.
                let _ = file.emit(&logger.line(self.clock.now(), record.level(), &message));
            }
            None if number(record.level()) >= WARNING => eprintln!("{message}"),
            None => {}
        }
    }

    fn flush(&self) {}
}

static LOGS: OnceLock<Arc<ProgramLogs>> = OnceLock::new();

/// Makes the program's loggers the process's logger (once).
pub(crate) fn install() -> Result<Arc<ProgramLogs>, String> {
    let logs = Arc::clone(LOGS.get_or_init(|| Arc::new(ProgramLogs::new())));
    // The process's logger forwards to the shared one.
    ::log::set_logger(Box::leak(Box::new(Shared(Arc::clone(&logs)))))
        .map_err(|_| "a logger is installed already".to_owned())?;
    ::log::set_max_level(LevelFilter::Trace);
    Ok(logs)
}

/// The process's logger: the shared [`ProgramLogs`].
struct Shared(Arc<ProgramLogs>);

impl Log for Shared {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.0.enabled(metadata)
    }

    fn log(&self, record: &Record<'_>) {
        self.0.log(record);
    }

    fn flush(&self) {
        self.0.flush();
    }
}

/// The installed loggers, when [`install`] ran.
pub(crate) fn installed() -> Option<Arc<ProgramLogs>> {
    LOGS.get().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_names_normalise_as_python() {
        for (raw, want) in [
            ("", "Warning"),
            ("debug", "ALL"),
            ("ALL", "ALL"),
            ("info", "Info"),
            ("WARN", "Warning"),
            ("error", "Error"),
            ("off", "Off"),
            ("loud", "Warning"),
            ("  Info ", "Info"),
        ] {
            assert_eq!(normalize_level(raw), want, "{raw:?}");
        }
    }

    #[test]
    fn off_keeps_errors_in_the_system_log_only() {
        let logs = ProgramLogs::new();
        assert_eq!(logs.apply("Off"), "Off");
        assert!(logs.system.passes(Level::Error));
        assert!(!logs.system.passes(Level::Warn));
        assert!(!logs.user.passes(Level::Error));
        assert!(!logs.event.passes(Level::Error));
        logs.apply("ALL");
        assert!(logs.user.passes(Level::Debug));
        assert!(!logs.user.passes(Level::Trace));
        logs.apply("Warning");
        assert!(logs.event.passes(Level::Warn));
        assert!(!logs.system.passes(Level::Info));
    }

    #[test]
    fn records_go_to_their_logger_in_its_format() {
        let dir = std::env::temp_dir().join(format!("j3-logs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let logs = ProgramLogs::new();
        logs.open(&dir).unwrap();
        for (target, text) in [
            ("system", "s"),
            ("user", "u"),
            ("event", "e"),
            ("gremlin_ui", "x"),
        ] {
            logs.log(
                &Record::builder()
                    .target(target)
                    .level(Level::Warn)
                    .args(format_args!("{text}"))
                    .build(),
            );
        }
        let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
        let system = read("system.log");
        assert!(system.contains("    WARNING s"), "{system}");
        assert!(system.contains("    WARNING x"), "{system}");
        assert!(read("user.log").trim_end().ends_with(" u"));
        assert!(read("event.log").trim_end().ends_with(",WARNING,e"));
        drop(logs);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
