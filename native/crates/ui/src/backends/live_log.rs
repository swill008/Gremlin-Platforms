// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader (Config, Debug and Input Monitor tabs), Rust backend (J2-W5):
//! [`RustLogBackend`] is [`LogEnv`] and [`RustMonitorBackend`] is [`MonitorEnv`]. Python:
//! `rust_install._LiveLogBackend` and `_InputMonitorBackend`, which called `gremlin.util`,
//! `gremlin.ui.live_debug`, `gremlin.log_feed`, `gremlin.activity_log`, `gremlin.input_monitor`
//! and the logging handlers.
//!
//! Owners used: the settings owner (the three remembered choices, Start empty and the
//! Diagnostic logs level), `core::activity_log::ActivityLog` (`logs.txt`), `core::log_file`
//! (a log file's own handle, emptied by `truncate`), the program clock for the time.
//!
//! Ports: [`LogFeed`] (`gremlin/log_feed.py`: the caught lines of the Live session and its
//! start and stop; the owner is `core::log_feed::LiveFeed`), [`InputMonitorFeed`]
//! (`gremlin/input_monitor.py`; the owner is `core::input_monitor::InputMonitor`),
//! [`LogHandlers`] (the open log files by logger name; [`OpenLogFiles`] over `LogFile`s) and
//! the running-profile check. The app passes them in at J3 (gap J2W5-FEED-OWNER, closed).
//!
//! Differences from Python: none known. The three remembered choices and Start empty are
//! settings the option registry registers at start (Python registered them on first use,
//! `live_debug.register_options`), so a write to one that is missing is the settings owner's
//! error, logged by the model as a slot that raised.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::activity_log::ActivityLog;
use gremlin_core::clock::Clock;
use gremlin_core::config::Value;
use gremlin_core::log_file::LogFile;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::py_repr::value_str;
use gremlin_os_win::process_paths;

use crate::diagnostics_window::normalize_level;
use crate::facade::python_exception;
use crate::live_log_window::{FeedEntry, LogEnv, MonitorEnv, Stamp};

/// The Live session's source of caught lines (`gremlin.log_feed`).
pub trait LogFeed: Send + Sync {
    /// `log_feed.active()`: the feed is catching lines.
    fn active(&self) -> bool;
    /// The number of the newest line caught so far.
    fn last_seq(&self) -> u64;
    /// Catch every line from now on.
    fn start(&self);
    fn stop(&self);
    /// The lines newer than `seq`, oldest first.
    fn entries_after(&self, seq: u64) -> Vec<FeedEntry>;
    fn clear(&self);
    /// `callback` runs when the feed starts or stops.
    fn add_listener(&self, callback: Box<dyn Fn() + Send + Sync>);
}

/// `gremlin.input_monitor`: the capture of every input the profile handled.
pub trait InputMonitorFeed: Send + Sync {
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    fn version(&self) -> i64;
    /// `(ran, text)` oldest first (pending axis values recorded first).
    fn entries(&self) -> Vec<(bool, String)>;
    fn clear(&self);
}

/// The real owner: `core::log_feed::LiveFeed` (J2W5-FEED-OWNER). The program gives
/// `Arc<LiveFeed>` as the port; its `FeedLog` is the process logger.
impl LogFeed for gremlin_core::log_feed::LiveFeed {
    fn active(&self) -> bool {
        gremlin_core::log_feed::LiveFeed::active(self)
    }
    fn last_seq(&self) -> u64 {
        gremlin_core::log_feed::LiveFeed::last_seq(self)
    }
    fn start(&self) {
        gremlin_core::log_feed::LiveFeed::start(self);
    }
    fn stop(&self) {
        gremlin_core::log_feed::LiveFeed::stop(self);
    }
    fn entries_after(&self, seq: u64) -> Vec<FeedEntry> {
        gremlin_core::log_feed::LiveFeed::entries_after(self, seq)
            .into_iter()
            .map(|e| FeedEntry {
                rank: e.rank,
                source: e.source,
                text: e.text,
                seq: e.seq,
            })
            .collect()
    }
    fn clear(&self) {
        gremlin_core::log_feed::LiveFeed::clear(self);
    }
    fn add_listener(&self, callback: Box<dyn Fn() + Send + Sync>) {
        gremlin_core::log_feed::LiveFeed::add_listener(self, Arc::from(callback));
    }
}

/// The real owner: `core::input_monitor::InputMonitor` (J2W5-FEED-OWNER).
impl InputMonitorFeed for gremlin_core::input_monitor::InputMonitor {
    fn enabled(&self) -> bool {
        gremlin_core::input_monitor::InputMonitor::enabled(self)
    }
    fn set_enabled(&self, on: bool) {
        gremlin_core::input_monitor::InputMonitor::set_enabled(self, on);
    }
    fn version(&self) -> i64 {
        i64::try_from(gremlin_core::input_monitor::InputMonitor::version(self)).unwrap_or(i64::MAX)
    }
    fn entries(&self) -> Vec<(bool, String)> {
        gremlin_core::input_monitor::InputMonitor::entries(self)
            .into_iter()
            .map(|(kind, text)| (kind == gremlin_core::input_monitor::Kind::Ran, text))
            .collect()
    }
    fn clear(&self) {
        gremlin_core::input_monitor::InputMonitor::clear(self);
    }
}

/// The program's open log files, by logger name (`logging.getLogger(key).handlers`).
pub trait LogHandlers: Send + Sync {
    /// Empties the file at `path` through the handle logger `key` has open on it; false when
    /// it has none.
    fn truncate(&self, key: &str, path: &str) -> bool;
}

/// [`LogHandlers`] over the program's [`LogFile`]s.
pub struct OpenLogFiles {
    files: Vec<(String, Arc<LogFile>)>,
}

impl OpenLogFiles {
    pub fn new(files: Vec<(String, Arc<LogFile>)>) -> Self {
        Self { files }
    }
}

/// `os.path.normcase`: lower case, `\` separators.
fn normcase(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

impl LogHandlers for OpenLogFiles {
    fn truncate(&self, key: &str, path: &str) -> bool {
        let mut done = false;
        for (name, file) in &self.files {
            if name == key && normcase(&file.path().display().to_string()) == normcase(path) {
                done |= file.truncate();
            }
        }
        done
    }
}

/// The program's facts the Live Log Reader reads.
pub struct LogPorts {
    pub feed: Arc<dyn LogFeed>,
    pub handlers: Arc<dyn LogHandlers>,
    /// `EventListener.instance is not None and listener.gremlin_active`.
    pub profile_running: Arc<dyn Fn() -> bool + Send + Sync>,
    /// `QUrl(url).toLocalFile()`.
    pub local_file: Arc<dyn Fn(&str) -> String + Send + Sync>,
}

const START_EMPTY: (&str, &str, &str) = ("global", "internal", "live-start-empty");

/// The name a remembered choice is stored under (`live_debug._CHOICES`).
fn choice_key(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let key = match name {
        "tab" => "live-log-tab",
        "file" => "live-log-file",
        "level" => "live-log-level",
        _ => return None,
    };
    Some(("global", "internal", key))
}

/// The Live Log Reader over the program's owners.
pub struct RustLogBackend {
    logs_dir: String,
    config: Arc<dyn ConfigOwner>,
    activity: Arc<ActivityLog>,
    clock: Arc<dyn Clock>,
    offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>,
    ports: LogPorts,
}

impl RustLogBackend {
    /// `logs_dir` is `util.logs_dir()`, fixed at start.
    pub fn new(
        logs_dir: &Path,
        config: Arc<dyn ConfigOwner>,
        activity: Arc<ActivityLog>,
        clock: Arc<dyn Clock>,
        ports: LogPorts,
    ) -> Self {
        Self {
            logs_dir: logs_dir.display().to_string(),
            config,
            activity,
            clock,
            offset: Arc::new(process_paths::local_offset),
            ports,
        }
    }

    /// The same backend reading the local zone from `offset` (tests).
    pub fn with_offset(mut self, offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>) -> Self {
        self.offset = offset;
        self
    }

    fn activity_file(&self) -> PathBuf {
        Path::new(&self.logs_dir).join("logs.txt")
    }
}

impl LogEnv for RustLogBackend {
    fn logs_dir(&self) -> String {
        self.logs_dir.clone()
    }

    fn activity_path(&self) -> String {
        self.activity_file().display().to_string()
    }

    fn stat(&self, path: &str) -> Option<Stamp> {
        let found = std::fs::metadata(path).ok()?;
        let modified = found.modified().ok()?;
        // `st_mtime_ns`: whole nanoseconds since the epoch (before it: negative).
        let ns = match modified.duration_since(std::time::UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_nanos()).ok()?,
            Err(before) => -i64::try_from(before.duration().as_nanos()).ok()?,
        };
        Some((found.len(), ns))
    }

    fn is_file(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = std::fs::File::open(path).ok()?;
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    fn write_text(&self, path: &str, text: &str) -> bool {
        // `Path.write_text(text, encoding="utf-8")`: text mode, so Windows gets CR LF.
        let written = if cfg!(windows) {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        std::fs::write(path, written.as_bytes()).is_ok()
    }

    fn local_file(&self, url: &str) -> String {
        (self.ports.local_file)(url)
    }

    fn load_choice(&self, name: &str) -> String {
        let Some((s, g, n)) = choice_key(name) else {
            return String::new();
        };
        match self.config.value(s, g, n) {
            // `str(value) if value else default`
            Ok(value) => {
                let text = setting_text(&value);
                if value_is_false(&value) {
                    String::new()
                } else {
                    text
                }
            }
            Err(_) => String::new(),
        }
    }

    fn save_choice(&self, name: &str, value: &str) {
        let Some((s, g, n)) = choice_key(name) else {
            return;
        };
        if let Err(error) = self.config.set(s, g, n, Value::Text(value.to_owned())) {
            log::error!(
                "Live Log Reader: save_choice raised: {}: {error}",
                python_exception(&error).1
            );
        }
    }

    fn start_empty(&self) -> bool {
        let (s, g, n) = START_EMPTY;
        if !self.config.exists(s, g, n) {
            return false;
        }
        self.config
            .value(s, g, n)
            .map(|v| !value_is_false(&v))
            .unwrap_or(false)
    }

    fn set_start_empty(&self, value: bool) {
        let (s, g, n) = START_EMPTY;
        if let Err(error) = self.config.set(s, g, n, Value::Bool(value)) {
            log::error!(
                "Live Log Reader: set_start_empty raised: {}: {error}",
                python_exception(&error).1
            );
        }
    }

    fn logging_on(&self) -> bool {
        let level = if self.config.exists("global", "general", "log-level") {
            self.config
                .value("global", "general", "log-level")
                .ok()
                .map(|v| setting_text(&v))
        } else {
            Some("Warning".to_owned())
        };
        normalize_level(level.as_deref()) != "Off"
    }

    fn profile_running(&self) -> bool {
        (self.ports.profile_running)()
    }

    fn hms(&self) -> String {
        let now = self
            .clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let local = process_paths::unix_to_local(now, 0, &*self.offset);
        local.map_or_else(String::new, |t| {
            format!("{:02}:{:02}:{:02}", t.hour, t.minute, t.second)
        })
    }

    fn feed_last_seq(&self) -> u64 {
        self.ports.feed.last_seq()
    }

    fn feed_start(&self) {
        self.ports.feed.start();
    }

    fn feed_stop(&self) {
        self.ports.feed.stop();
    }

    fn feed_entries_after(&self, seq: u64) -> Vec<FeedEntry> {
        self.ports.feed.entries_after(seq)
    }

    fn feed_clear(&self) {
        self.ports.feed.clear();
    }

    fn truncate_through_handler(&self, key: &str, path: &str) -> bool {
        self.ports.handlers.truncate(key, path)
    }

    fn write_empty(&self, path: &str) {
        // `if Path(path).is_file(): Path(path).write_bytes(b"")`, an `OSError` ignored.
        if Path::new(path).is_file() {
            let _ = std::fs::write(path, b"");
        }
    }

    fn activity_flush(&self) {
        // `deferred_write.flush("activity-log")`: the waiting lines go to `logs.txt` now.
        if let Err(error) = self.activity.write_to(&self.activity_file()) {
            log::warn!(
                "Activity log: {} not written: {error}",
                self.activity_path()
            );
        }
    }

    fn activity_empty(&self, path: &str) -> bool {
        self.activity.empty(Path::new(path)).is_ok()
    }

    fn log_error(&self, text: &str) {
        log::error!("Live Log Reader: {text}");
    }
}

/// `str(value)` of a setting. Only the settings read here (text, bool) matter; the rest are
/// shown as Python's `str` shows them.
pub(crate) fn setting_text(value: &Value) -> String {
    match value {
        Value::Text(t) | Value::Path(t) => t.clone(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => format!("{f:?}"),
        Value::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
        Value::Hat(_) => String::new(),
        Value::Json(j) => value_str(j),
    }
}

/// Python's falsy values for a setting: `0`, `0.0`, `False`, `""`, `None`.
fn value_is_false(value: &Value) -> bool {
    match value {
        Value::Text(t) | Value::Path(t) => t.is_empty(),
        Value::Int(i) => *i == 0,
        Value::Float(f) => *f == 0.0,
        Value::Bool(b) => !b,
        Value::Hat(_) => false,
        Value::Json(j) => match j {
            serde_json::Value::Null => true,
            serde_json::Value::Bool(b) => !b,
            serde_json::Value::Number(n) => n.as_f64() == Some(0.0),
            serde_json::Value::String(s) => s.is_empty(),
            serde_json::Value::Array(a) => a.is_empty(),
            serde_json::Value::Object(o) => o.is_empty(),
        },
    }
}

/// The Input Monitor over its capture.
pub struct RustMonitorBackend {
    feed: Arc<dyn InputMonitorFeed>,
    profile_running: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl RustMonitorBackend {
    pub fn new(
        feed: Arc<dyn InputMonitorFeed>,
        profile_running: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Self {
        Self {
            feed,
            profile_running,
        }
    }
}

impl MonitorEnv for RustMonitorBackend {
    fn enabled(&self) -> bool {
        self.feed.enabled()
    }
    fn set_enabled(&self, on: bool) {
        self.feed.set_enabled(on);
    }
    fn version(&self) -> i64 {
        self.feed.version()
    }
    fn entries(&self) -> Vec<(bool, String)> {
        self.feed.entries()
    }
    fn clear(&self) {
        self.feed.clear();
    }
    fn profile_running(&self) -> bool {
        (self.profile_running)()
    }
}

/// The program's wiring: the Live Log Reader's two models use these backends from now on.
#[cfg(feature = "qt_base")]
pub fn install(log: Arc<RustLogBackend>, monitor: Arc<RustMonitorBackend>) {
    crate::live_debug_model::set_log_backend(log);
    crate::live_debug_model::set_monitor_backend(monitor);
}

#[cfg(test)]
mod tests;
