// SPDX-License-Identifier: GPL-3.0-only

//! The live log feed and the loggers' levels. Python: `gremlin/log_feed.py` (the feed: while it
//! runs, every line the program logs on System, Scripts and Events is caught in memory at full
//! detail) and `gremlin/log_level.py::apply_log_level` (the Diagnostic logs level, which the
//! feed's `reassert` interlocks with).
//!
//! Python had three named loggers (`system`, `user`, `event`), each with a level, a `disabled`
//! flag, a file handler with its own level, and, while the feed runs, one more handler that
//! catches everything. Rust has one `log` facade whose records carry those names as their
//! target. [`LiveFeed`] keeps the three loggers' gates (logger level and `disabled`, file level)
//! and the feed; [`FeedLog`] is the process logger that applies them: a record of one of the
//! three targets must pass its logger's gate; the feed catches it (when running) and the inner
//! writer (system.log and friends) gets it when it also passes the file level. Records of any
//! other target go straight to the inner writer, as before.
//!
//! The global `log` maximum level follows the gates (the lowest level any open gate lets
//! through; Debug while the feed runs), set through the owner's level sink so a test does not
//! touch process state.
//!
//! Differences from Python: the line of a record with an exception has no traceback (accepted,
//! user 2026-12-12); a listener can be removed again ([`LiveFeed::remove_listener`]); the feed
//! only catches records whose target is `system`, `user` or `event`.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use ::log::{Level, LevelFilter, Log, Metadata, Record};

use crate::clock::Clock;
use crate::error::{GremlinError, Result};
use crate::log::{level_name, stamp};
use crate::sync::lock;

/// Logger target -> the name shown in the feed (and the Log dropdown) (`SOURCES`).
pub const SOURCES: [(&str, &str); 3] = [
    ("system", "System"),
    ("user", "Scripts"),
    ("event", "Events"),
];
/// Most lines kept; older ones drop off the top.
pub const MAX_ENTRIES: usize = 10_000;

const DEBUG: u32 = 10;
const INFO: u32 = 20;
const WARNING: u32 = 30;
const ERROR: u32 = 40;
/// `logging.CRITICAL + 1`: nothing passes.
const OFF: u32 = 51;

/// One caught line: how serious, from which log, the text, and its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 0 debug, 1 info, 2 warning, 3 error.
    pub rank: i32,
    pub source: String,
    pub text: String,
    /// Numbered in the order caught, so a reader can take only new ones.
    pub seq: u64,
}

/// A function called when the feed starts or stops.
pub type Listener = Arc<dyn Fn() + Send + Sync>;
/// Sets the global `log` maximum level (`log::set_max_level` in the program).
pub type LevelSink = Box<dyn Fn(LevelFilter) + Send + Sync>;
/// The saved Diagnostic logs level (`apply_log_level()` with no value reads it).
pub type SavedLevel = Box<dyn Fn() -> String + Send + Sync>;

/// One logger's gate.
struct Gate {
    /// `logger.disabled`.
    disabled: AtomicBool,
    /// `logger.level`.
    logger: AtomicU32,
    /// The file handler's level.
    file: AtomicU32,
}

impl Gate {
    fn new(level: u32) -> Self {
        Self {
            disabled: AtomicBool::new(false),
            logger: AtomicU32::new(level),
            file: AtomicU32::new(level),
        }
    }
}

#[derive(Default)]
struct State {
    entries: VecDeque<Entry>,
    version: u64,
    seq: u64,
    listeners: Vec<(u64, Listener)>,
    next_listener: u64,
}

/// The feed and the loggers' levels.
pub struct LiveFeed {
    clock: Arc<dyn Clock>,
    saved_level: SavedLevel,
    sink: LevelSink,
    gates: [Gate; 3],
    /// The feed's handlers are attached (`bool(_handlers)`).
    active: AtomicBool,
    /// Serialises start, stop, apply and reassert (their listeners run after it is released).
    control: Mutex<()>,
    state: Mutex<State>,
}

/// `logging` level number of a record's level.
fn python_level(level: Level) -> u32 {
    match level {
        Level::Error => ERROR,
        Level::Warn => WARNING,
        Level::Info => INFO,
        Level::Debug => DEBUG,
        Level::Trace => 5,
    }
}

/// `_LEVEL_RANK.get(levelno, 1)`.
fn rank_of(level: Level) -> i32 {
    match level {
        Level::Error => 3,
        Level::Warn => 2,
        Level::Info => 1,
        Level::Debug | Level::Trace => 0,
    }
}

/// The index of the logger a target names.
fn source_index(target: &str) -> Option<usize> {
    SOURCES.iter().position(|(name, _)| *name == target)
}

/// `log_level._LEVEL_MAP`; a name that is not one of the five is the default, Warning.
fn level_number(name: &str) -> u32 {
    match name {
        "Off" => OFF,
        "ALL" => DEBUG,
        "Info" => INFO,
        "Error" => ERROR,
        _ => WARNING,
    }
}

impl LiveFeed {
    /// A feed that is stopped, with the loggers at Warning. `saved_level` reads the saved
    /// Diagnostic logs level when the feed stops; `sink` receives the global maximum level.
    pub fn new(clock: Arc<dyn Clock>, saved_level: SavedLevel, sink: LevelSink) -> Arc<Self> {
        Arc::new(Self {
            clock,
            saved_level,
            sink,
            gates: [Gate::new(WARNING), Gate::new(WARNING), Gate::new(WARNING)],
            active: AtomicBool::new(false),
            control: Mutex::new(()),
            state: Mutex::new(State::default()),
        })
    }

    /// `log_feed.active()`.
    pub fn active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    /// The number of the newest line caught so far.
    pub fn last_seq(&self) -> u64 {
        lock(&self.state).seq
    }

    /// The caught lines newer than `seq`, oldest first.
    pub fn entries_after(&self, seq: u64) -> Vec<Entry> {
        lock(&self.state)
            .entries
            .iter()
            .filter(|entry| entry.seq > seq)
            .cloned()
            .collect()
    }

    /// Every caught line, oldest first.
    pub fn entries(&self) -> Vec<Entry> {
        lock(&self.state).entries.iter().cloned().collect()
    }

    /// Changes whenever a line is caught or the lines are cleared.
    pub fn version(&self) -> u64 {
        lock(&self.state).version
    }

    pub fn clear(&self) {
        let mut state = lock(&self.state);
        state.entries.clear();
        state.version += 1;
    }

    /// Called when the feed starts or stops (the red debug frame). The number takes it off
    /// again.
    pub fn add_listener(&self, callback: Listener) -> u64 {
        let mut state = lock(&self.state);
        state.next_listener += 1;
        let id = state.next_listener;
        state.listeners.push((id, callback));
        id
    }

    /// Takes a listener off; false when it was not there.
    pub fn remove_listener(&self, id: u64) -> bool {
        let mut state = lock(&self.state);
        let before = state.listeners.len();
        state.listeners.retain(|(other, _)| *other != id);
        state.listeners.len() != before
    }

    /// Catches every line from now on (the caught lines so far are kept).
    pub fn start(&self) {
        {
            let _control = lock(&self.control);
            if self.active() {
                return;
            }
            self.active.store(true, Ordering::SeqCst);
            self.reassert_locked();
            self.update_max_level();
        }
        self.changed();
    }

    /// Stops catching; the loggers go back to the Diagnostic logs level.
    pub fn stop(&self) {
        {
            let _control = lock(&self.control);
            if !self.active() {
                return;
            }
            self.active.store(false, Ordering::SeqCst);
            // LOCK-OK: audit item 15: order control -> Config only; Config never calls apply_level under its lock
            let saved = (self.saved_level)();
            self.apply_locked(&saved);
        }
        self.changed();
    }

    /// While the feed runs, every logger passes everything on; the files still drop what is
    /// below their own (Diagnostic logs) level.
    #[cfg(test)]
    pub fn reassert(&self) {
        let _control = lock(&self.control);
        self.reassert_locked();
        self.update_max_level();
    }

    /// `log_level.apply_log_level` for a normalised level name (Off, ALL, Info, Warning,
    /// Error): Off keeps errors in the system log and silences the others; the file
    /// handlers follow the level; the feed, when running, keeps the loggers open.
    pub fn apply_level(&self, name: &str) {
        let _control = lock(&self.control);
        self.apply_locked(name);
    }

    fn apply_locked(&self, name: &str) {
        let off = name == "Off";
        for (index, gate) in self.gates.iter().enumerate() {
            // Off still keeps errors (and crashes) in system.log; the other logs stay silent.
            let keep_errors = off && index == 0;
            let level = if keep_errors {
                ERROR
            } else {
                level_number(name)
            };
            gate.disabled.store(off && !keep_errors, Ordering::SeqCst);
            gate.logger.store(level, Ordering::SeqCst);
            gate.file.store(level, Ordering::SeqCst);
        }
        self.reassert_locked();
        self.update_max_level();
    }

    fn reassert_locked(&self) {
        if !self.active() {
            return;
        }
        for gate in &self.gates {
            gate.disabled.store(false, Ordering::SeqCst);
            gate.logger.store(DEBUG, Ordering::SeqCst);
        }
    }

    /// Hands the sink the lowest level any open gate lets through.
    pub fn update_max_level(&self) {
        let active = self.active();
        let lowest = self
            .gates
            .iter()
            .filter(|gate| !gate.disabled.load(Ordering::SeqCst))
            .map(|gate| {
                let logger = gate.logger.load(Ordering::SeqCst);
                if active {
                    logger
                } else {
                    logger.max(gate.file.load(Ordering::SeqCst))
                }
            })
            .min()
            .unwrap_or(OFF);
        let filter = match lowest {
            0..=DEBUG => LevelFilter::Debug,
            11..=INFO => LevelFilter::Info,
            21..=WARNING => LevelFilter::Warn,
            31..=ERROR => LevelFilter::Error,
            _ => LevelFilter::Off,
        };
        (self.sink)(filter);
    }

    fn changed(&self) {
        let listeners: Vec<Listener> = lock(&self.state)
            .listeners
            .iter()
            .map(|(_, callback)| Arc::clone(callback))
            .collect();
        for callback in listeners {
            // A listener's failure never stops the others or the feed.
            let _ = catch_unwind(AssertUnwindSafe(|| callback()));
        }
    }

    /// Whether a record of logger `index` at `level` passes the logger's own gate.
    fn open(&self, index: usize, level: u32) -> bool {
        let gate = &self.gates[index];
        !gate.disabled.load(Ordering::SeqCst) && level >= gate.logger.load(Ordering::SeqCst)
    }

    fn file_open(&self, index: usize, level: u32) -> bool {
        level >= self.gates[index].file.load(Ordering::SeqCst)
    }

    /// The feed's handler: one line made of the record and added.
    fn catch(&self, index: usize, record: &Record<'_>) {
        let source = SOURCES[index].1;
        let text = format!(
            "{}  [{source}]  {:<8} {}",
            stamp(self.clock.now()),
            level_name(record.level()),
            record.args()
        );
        let mut state = lock(&self.state);
        state.seq += 1;
        let seq = state.seq;
        if state.entries.len() == MAX_ENTRIES {
            state.entries.pop_front();
        }
        state.entries.push_back(Entry {
            rank: rank_of(record.level()),
            source: source.to_owned(),
            text,
            seq,
        });
        state.version += 1;
    }
}

/// The process logger: the loggers' gates, the feed, and the inner writer.
pub struct FeedLog {
    inner: Arc<dyn Log>,
    feed: Arc<LiveFeed>,
}

impl FeedLog {
    pub fn new(inner: Arc<dyn Log>, feed: Arc<LiveFeed>) -> Self {
        Self { inner, feed }
    }

    pub fn feed(&self) -> &Arc<LiveFeed> {
        &self.feed
    }
}

impl Log for FeedLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        match source_index(metadata.target()) {
            Some(index) => {
                let level = python_level(metadata.level());
                self.feed.open(index, level)
                    && (self.feed.active() || self.feed.file_open(index, level))
            }
            None => self.inner.enabled(metadata),
        }
    }

    fn log(&self, record: &Record<'_>) {
        let Some(index) = source_index(record.target()) else {
            self.inner.log(record);
            return;
        };
        let level = python_level(record.level());
        if !self.feed.open(index, level) {
            return;
        }
        if self.feed.active() {
            self.feed.catch(index, record);
        }
        if self.feed.file_open(index, level) {
            self.inner.log(record);
        }
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

/// Makes a [`FeedLog`] over `inner` the process's logger (once per process) and sets the
/// global level from the gates.
pub fn install(inner: Arc<dyn Log>, feed: Arc<LiveFeed>) -> Result<&'static FeedLog> {
    let log: &'static FeedLog = Box::leak(Box::new(FeedLog::new(inner, Arc::clone(&feed))));
    ::log::set_logger(log).map_err(|_| GremlinError::LoggerInstalled)?;
    feed.update_max_level();
    Ok(log)
}

#[cfg(test)]
mod tests;
