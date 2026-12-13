// SPDX-License-Identifier: GPL-3.0-only

//! The foreground-program watcher (Python `gremlin/process_monitor.py` `ProcessMonitor`): one
//! thread polls the program in front once a second and calls the sink with its path when the
//! program changes (02 Q19: it runs only while auto-load is on). The Windows reads are behind
//! [`ForegroundSource`]; the real one is `gremlin_os_win::foreground_watch::WinForeground`.
//!
//! * The first poll after a start always announces the program in front.
//! * A program is announced only when the process id changes, not on every poll.
//! * A program whose path can't be read (one run as administrator) is not announced.
//! * Stopping asks and waits at most [`STOP_WAIT`]; a loop still ending never runs next to a
//!   new one (each start has its own stop flag).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::Result;
use crate::sync::{lock, Event};
use crate::threads::{self, ThreadHandle};

/// The poll interval (Python `stop.wait(1.0)`).
pub const POLL: Duration = Duration::from_secs(1);
/// The longest `stop` waits for the loop to end (Python `join(timeout=2.0)`).
pub const STOP_WAIT: Duration = Duration::from_secs(2);
/// The thread's name.
pub const THREAD_NAME: &str = "process monitor";

/// The foreground window, read from the system.
pub trait ForegroundSource: Send + Sync {
    /// The id of the process that owns the window in front; 0 when none is.
    fn foreground_pid(&self) -> u32;
    /// That process's full program path with `/` separators; "" when it can't be read.
    fn image_path(&self, pid: u32) -> String;
}

/// Called (on the watcher's thread) with the path of the program that came to the front.
pub type Sink = Arc<dyn Fn(String) + Send + Sync>;

struct Run {
    stop: Arc<Event>,
    handle: ThreadHandle,
}

/// The watcher: [`start`](Self::start) and [`stop`](Self::stop) any number of times.
pub struct ProcessMonitor {
    source: Arc<dyn ForegroundSource>,
    sink: Sink,
    period: Duration,
    run: Mutex<Option<Run>>,
}

impl ProcessMonitor {
    pub fn new(source: Arc<dyn ForegroundSource>, sink: Sink) -> Self {
        Self::with_period(source, sink, POLL)
    }

    /// A watcher with its own poll interval (tests).
    pub fn with_period(source: Arc<dyn ForegroundSource>, sink: Sink, period: Duration) -> Self {
        Self {
            source,
            sink,
            period,
            run: Mutex::new(None),
        }
    }

    pub fn running(&self) -> bool {
        lock(&self.run)
            .as_ref()
            .is_some_and(|run| !run.stop.is_set())
    }

    /// Starts watching; does nothing when it already does. The program in front is announced
    /// at once.
    pub fn start(&self) -> Result<()> {
        let mut slot = lock(&self.run);
        if slot.as_ref().is_some_and(|run| !run.stop.is_set()) {
            return Ok(());
        }
        let stop = Arc::new(Event::new());
        let (source, sink) = (Arc::clone(&self.source), Arc::clone(&self.sink));
        let period = self.period;
        let flag = Arc::clone(&stop);
        let handle = threads::start(
            THREAD_NAME,
            move || watch(source.as_ref(), &sink, period, &flag),
            Some(threads::stop_on(&stop)),
        )?;
        *slot = Some(Run { stop, handle });
        Ok(())
    }

    /// Asks the loop to end and waits for it, at most [`STOP_WAIT`].
    pub fn stop(&self) {
        let run = lock(&self.run).take();
        if let Some(run) = run {
            run.stop.set();
            run.handle.wait(STOP_WAIT);
        }
    }
}

/// `_update`: the loop.
fn watch(source: &dyn ForegroundSource, sink: &Sink, period: Duration, stop: &Event) {
    let mut last: Option<u32> = None;
    while !stop.is_set() {
        let pid = source.foreground_pid();
        if last != Some(pid) {
            last = Some(pid);
            let path = source.image_path(pid);
            if !path.is_empty() {
                sink(path);
            }
        }
        stop.wait_timeout(period);
    }
}

#[cfg(test)]
mod tests;
