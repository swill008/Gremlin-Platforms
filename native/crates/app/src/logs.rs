// SPDX-License-Identifier: GPL-3.0-only

//! The program's three log files (J3; Python `joystick_gremlin.configure_loggers`):
//! `system.log` and `user.log` (rotated at 1 MB, one backup) and `event.log` (new each
//! session) in the logs folder, each with Python's line format. The loggers' levels, the
//! Diagnostic logs level and the Live feed are `core::log_feed` (`LiveFeed`, J2W5-FEED-OWNER):
//! its `FeedLog` is the process logger and hands each record that passes a file's gate to
//! [`ProgramLogs`]. A record's `target` names its logger ("system", "user", "event"); a record
//! of any other target goes to the system log when it is a WARNING or worse (Python's other
//! loggers had no handler of their own). Before the files open, a WARNING or worse goes to
//! the error stream (Python's `lastResort`).

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use ::log::{Level, LevelFilter, Log, Metadata, Record};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::log::{level_name, stamp};
use gremlin_core::log_feed::{self, LiveFeed};
use gremlin_core::log_file::{FileMode, LogFile};
use gremlin_core::sync::lock;

/// `RotatingFileHandler(maxBytes=1 MB, backupCount=1)`.
const ROTATE: FileMode = FileMode::Rotate {
    max_bytes: 1024 * 1024,
    backups: 1,
};
/// `LEVEL_NAMES` and `DEFAULT_LEVEL`.
pub(crate) const LEVEL_NAMES: [&str; 5] = ["Off", "ALL", "Info", "Warning", "Error"];
pub(crate) const DEFAULT_LEVEL: &str = "Warning";

#[derive(Clone, Copy)]
enum Format {
    /// `%(asctime)s %(levelname)10s %(message)s`
    System,
    /// `%(asctime)s %(message)s`
    User,
    /// `%(asctime)s,%(levelname)s,%(message)s`
    Event,
}

struct File {
    name: &'static str,
    mode: FileMode,
    format: Format,
    file: Mutex<Option<Arc<LogFile>>>,
}

impl File {
    fn new(name: &'static str, mode: FileMode, format: Format) -> Self {
        Self {
            name,
            mode,
            format,
            file: Mutex::new(None),
        }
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

/// The program's log files: what `FeedLog` writes through.
pub(crate) struct ProgramLogs {
    clock: Arc<dyn Clock>,
    system: File,
    user: File,
    event: File,
}

impl ProgramLogs {
    fn new() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            system: File::new("system.log", ROTATE, Format::System),
            user: File::new("user.log", ROTATE, Format::User),
            event: File::new("event.log", FileMode::Session, Format::Event),
        }
    }

    /// The file a target writes to, and whether any level gets through on its own (the three
    /// loggers are gated by `FeedLog`; other targets need a WARNING or worse).
    fn by_target(&self, target: &str) -> (&File, bool) {
        match target {
            "system" => (&self.system, true),
            "user" => (&self.user, true),
            "event" => (&self.event, true),
            _ => (&self.system, false),
        }
    }

    /// `configure_loggers`: the three files in `folder`. The first that fails to open is the
    /// error (Python raised there); the ones before it stay open.
    pub(crate) fn open(&self, folder: &Path) -> std::io::Result<()> {
        for file in [&self.system, &self.user, &self.event] {
            let opened = LogFile::open(folder.join(file.name), file.mode)?;
            *lock(&file.file) = Some(Arc::new(opened));
        }
        Ok(())
    }
}

impl ProgramLogs {
    /// The open files by logger name (the Live Log's Clear, which empties a file through its
    /// own handle).
    fn open_files(&self) -> Vec<(String, Arc<LogFile>)> {
        [
            ("system", &self.system),
            ("user", &self.user),
            ("event", &self.event),
        ]
        .into_iter()
        .filter_map(|(name, file)| lock(&file.file).clone().map(|f| (name.to_owned(), f)))
        .collect()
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
        let (_, gated) = self.by_target(metadata.target());
        gated || metadata.level() <= Level::Warn
    }

    #[allow(
        clippy::print_stderr,
        reason = "Python's lastResort: before the files open a warning goes to the error stream"
    )]
    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let (file, _) = self.by_target(record.target());
        let message = record.args().to_string();
        let open = lock(&file.file);
        match open.as_ref() {
            Some(open) => {
                // A failed log write has nowhere to be reported.
                let _ = open.emit(&file.line(self.clock.now(), record.level(), &message));
            }
            None if record.level() <= Level::Warn => eprintln!("{message}"),
            None => {}
        }
    }

    fn flush(&self) {}
}

/// The installed files, the Live feed and the settings its saved level is read from.
struct Installed {
    logs: Arc<ProgramLogs>,
    feed: Arc<LiveFeed>,
}

static INSTALLED: OnceLock<Installed> = OnceLock::new();
static CONFIG: OnceLock<Arc<Config>> = OnceLock::new();

/// The saved Diagnostic logs level (`apply_log_level()` with no value).
fn saved_level() -> String {
    CONFIG.get().map_or_else(
        || DEFAULT_LEVEL.to_owned(),
        |config| {
            if config.exists("global", "general", "log-level") {
                config
                    .value("global", "general", "log-level")
                    .map(|v| v.wire().1)
                    .unwrap_or_default()
            } else {
                DEFAULT_LEVEL.to_owned()
            }
        },
    )
}

/// Makes `FeedLog` over the program's files the process's logger (once).
pub(crate) fn install() -> Result<(), String> {
    let logs = Arc::new(ProgramLogs::new());
    let feed = LiveFeed::new(
        Arc::new(SystemClock),
        Box::new(|| normalize_level(&saved_level()).to_owned()),
        Box::new(::log::set_max_level as fn(LevelFilter)),
    );
    log_feed::install(Arc::clone(&logs) as Arc<dyn Log>, Arc::clone(&feed))
        .map_err(|e| e.to_string())?;
    INSTALLED
        .set(Installed { logs, feed })
        .map_err(|_| "the logs are installed already".to_owned())
}

/// `configure_loggers` and `apply_log_level()`: the files open in `folder` and the saved
/// level (read from `config` from now on) is applied.
pub(crate) fn open(folder: &Path, config: &Arc<Config>) -> std::io::Result<()> {
    let _ = CONFIG.set(Arc::clone(config));
    if let Some(installed) = INSTALLED.get() {
        std::fs::create_dir_all(folder)?;
        installed.logs.open(folder)?;
        apply(&saved_level());
    }
    Ok(())
}

/// `apply_log_level(value)`.
pub(crate) fn apply(value: &str) {
    if let Some(installed) = INSTALLED.get() {
        installed.feed.apply_level(normalize_level(value));
    }
}

/// The open log files by logger name.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Live Log screen (feature qt)")
)]
pub(crate) fn open_files() -> Vec<(String, Arc<LogFile>)> {
    INSTALLED
        .get()
        .map(|i| i.logs.open_files())
        .unwrap_or_default()
}

/// The Live feed (the Live Log screen's owner).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Live Log screen (feature qt)")
)]
pub(crate) fn feed() -> Option<Arc<LiveFeed>> {
    INSTALLED.get().map(|i| Arc::clone(&i.feed))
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
    fn records_go_to_their_file_in_its_format() {
        let dir = std::env::temp_dir().join(format!("j3-logs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let logs = ProgramLogs::new();
        logs.open(&dir).unwrap();
        for (target, level, text) in [
            ("system", Level::Info, "s"),
            ("user", Level::Warn, "u"),
            ("event", Level::Warn, "e"),
            ("gremlin_ui", Level::Warn, "x"),
            ("gremlin_ui", Level::Info, "dropped"),
        ] {
            logs.log(
                &Record::builder()
                    .target(target)
                    .level(level)
                    .args(format_args!("{text}"))
                    .build(),
            );
        }
        let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
        let system = read("system.log");
        assert!(system.contains("       INFO s"), "{system}");
        assert!(system.contains("    WARNING x"), "{system}");
        assert!(!system.contains("dropped"), "{system}");
        assert!(read("user.log").trim_end().ends_with(" u"));
        assert!(read("event.log").trim_end().ends_with(",WARNING,e"));
        drop(logs);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
