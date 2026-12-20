// SPDX-License-Identifier: GPL-3.0-only

//! Every thread the program starts: named, listed while it runs, and stopped on exit
//! (Python `gremlin/threads.py`). The only module that calls `std::thread`'s spawn.
//!
//! A stop request only asks (sets a flag, wakes a wait, cancels a timer) and returns at
//! once; [`shutdown`] does the waiting, within one time limit. A panic in a thread is
//! caught at the thread's edge and logged.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::clock::{Clock, SystemClock};
use crate::error::{GremlinError, Result};
use crate::log::panic_text;
use crate::sync::{lock, Event};

/// Every thread name starts with this.
pub const PREFIX: &str = "Gremlin-Platforms: ";

/// A request that asks a thread to stop and returns at once.
pub type StopFn = Box<dyn Fn() + Send + Sync>;

/// A stop request that sets `event`.
pub fn stop_on(event: &Arc<Event>) -> StopFn {
    let event = Arc::clone(event);
    Box::new(move || event.set())
}

/// A started thread: its name and whether it has ended. Dropping it leaves the thread running.
#[derive(Clone, Debug)]
pub struct ThreadHandle {
    name: String,
    done: Arc<Event>,
}

impl ThreadHandle {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_alive(&self) -> bool {
        !self.done.is_set()
    }

    /// Waits up to `timeout` for the thread to end; true if it has.
    pub fn wait(&self, timeout: Duration) -> bool {
        self.done.wait_timeout(timeout)
    }
}

#[derive(Debug)]
struct TimerState {
    name: String,
    alive: AtomicBool,
    cancelled: Event,
}

/// A one-shot timer ([`timer`] or `Clock::call_after`): cancel from any thread.
#[derive(Clone, Debug)]
pub struct TimerHandle {
    state: Arc<TimerState>,
}

impl TimerHandle {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            state: Arc::new(TimerState {
                name: format!("{PREFIX}{name}"),
                alive: AtomicBool::new(true),
                cancelled: Event::new(),
            }),
        }
    }

    pub fn name(&self) -> &str {
        &self.state.name
    }

    /// Stops the timer; its function never runs after this returns (unless it already started).
    pub fn cancel(&self) {
        self.take();
        self.state.cancelled.set();
    }

    /// True until the timer fires or is cancelled.
    pub fn is_alive(&self) -> bool {
        self.state.alive.load(Ordering::SeqCst)
    }

    /// True once: for whichever of fire and cancel comes first.
    pub(crate) fn take(&self) -> bool {
        self.state.alive.swap(false, Ordering::SeqCst)
    }

    fn wait_cancelled(&self, timeout: Duration) -> bool {
        self.state.cancelled.wait_timeout(timeout)
    }
}

/// One running thread or clock timer, as `Registry::list` shows it (control API `threads.list`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadInfo {
    /// The name without the [`PREFIX`].
    pub name: String,
    /// A test clock timer, not a thread of its own.
    pub timer: bool,
    /// Still running (a thread that ended is not listed; this is true for every row).
    pub alive: bool,
}

#[derive(Clone)]
struct Entry {
    id: u64,
    name: String,
    stop: Option<Arc<StopFn>>,
    done: Arc<Event>,
    thread: Option<ThreadId>,
}

/// A list of live threads. The program uses the one behind the free functions;
/// tests make their own so a shutdown stops only theirs.
pub struct Registry {
    live: Mutex<Vec<Entry>>,
    clock_timers: Mutex<Vec<TimerHandle>>,
    next_id: AtomicU64,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

/// Removes the entry and marks the thread ended, also when the thread unwinds.
struct EndGuard<'a> {
    registry: &'a Registry,
    id: u64,
    done: Arc<Event>,
}

impl Drop for EndGuard<'_> {
    fn drop(&mut self) {
        self.registry.forget(self.id);
        self.done.set();
    }
}

impl Registry {
    pub const fn new() -> Self {
        Self {
            live: Mutex::new(Vec::new()),
            clock_timers: Mutex::new(Vec::new()),
            next_id: AtomicU64::new(1),
        }
    }

    fn forget(&self, id: u64) {
        lock(&self.live).retain(|entry| entry.id != id);
    }

    /// Starts `f` on a new thread called `PREFIX + name`; `stop` asks it to end (leave it
    /// out for a thread that ends by itself soon).
    pub fn start<F>(&'static self, name: &str, f: F, stop: Option<StopFn>) -> Result<ThreadHandle>
    where
        F: FnOnce() + Send + 'static,
    {
        let full = format!("{PREFIX}{name}");
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let done = Arc::new(Event::new());
        lock(&self.live).push(Entry {
            id,
            name: full.clone(),
            stop: stop.map(Arc::new),
            done: Arc::clone(&done),
            thread: None,
        });
        let guard_done = Arc::clone(&done);
        let thread_name = full.clone();
        let spawned = thread::Builder::new().name(full.clone()).spawn(move || {
            let _guard = EndGuard {
                registry: self,
                id,
                done: guard_done,
            };
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(f)) {
                ::log::error!(
                    target: "system",
                    "{thread_name} ended by a panic: {}",
                    panic_text(payload.as_ref())
                );
            }
        });
        match spawned {
            Ok(handle) => {
                let thread_id = handle.thread().id();
                if let Some(entry) = lock(&self.live).iter_mut().find(|e| e.id == id) {
                    entry.thread = Some(thread_id);
                }
                Ok(ThreadHandle { name: full, done })
            }
            Err(source) => {
                self.forget(id);
                done.set();
                Err(GremlinError::ThreadStart { name: full, source })
            }
        }
    }

    /// Calls `f` on a new thread after `delay` of real time; `cancel()` stops it.
    pub fn timer<F>(&'static self, name: &str, delay: Duration, f: F) -> Result<TimerHandle>
    where
        F: FnOnce() + Send + 'static,
    {
        let handle = TimerHandle::new(name);
        let waiting = handle.clone();
        let canceller = handle.clone();
        self.start(
            name,
            move || {
                if !waiting.wait_cancelled(delay) && waiting.take() {
                    f();
                }
            },
            Some(Box::new(move || canceller.cancel())),
        )?;
        Ok(handle)
    }

    /// Calls `f` every `period` of real time on one long-lived thread until `cancel()`: one
    /// thread for the timer's whole life, never one per call. Each wait starts when the
    /// previous call has returned, so calls never pile up.
    pub fn repeat(
        &'static self,
        name: &str,
        period: Duration,
        f: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<TimerHandle> {
        let handle = TimerHandle::new(name);
        let waiting = handle.clone();
        let canceller = handle.clone();
        self.start(
            name,
            move || {
                while !waiting.wait_cancelled(period) && waiting.is_alive() {
                    f();
                }
            },
            Some(Box::new(move || canceller.cancel())),
        )?;
        Ok(handle)
    }

    /// How many threads this list has started so far (tests: a timer that should not make a
    /// thread per call).
    pub fn started(&self) -> u64 {
        self.next_id.load(Ordering::Relaxed)
    }

    /// Lists a test clock timer while it waits (running() names it, shutdown() cancels it).
    pub(crate) fn add_clock_timer(&self, timer: &TimerHandle) {
        let mut timers = lock(&self.clock_timers);
        timers.retain(TimerHandle::is_alive);
        timers.push(timer.clone());
    }

    /// The names of the threads and test clock timers still running, sorted.
    pub fn running(&self) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.live)
            .iter()
            .filter(|e| !e.done.is_set())
            .map(|e| e.name.clone())
            .collect();
        names.extend(
            lock(&self.clock_timers)
                .iter()
                .filter(|t| t.is_alive())
                .map(|t| t.name().to_owned()),
        );
        names.sort();
        names
    }

    /// The threads and test clock timers still running, sorted by name, each with its kind
    /// (the names [`running`](Self::running) gives, as data).
    pub fn list(&self) -> Vec<ThreadInfo> {
        let mut out: Vec<ThreadInfo> = lock(&self.live)
            .iter()
            .filter(|e| !e.done.is_set())
            .map(|e| ThreadInfo {
                name: e.name.strip_prefix(PREFIX).unwrap_or(&e.name).to_owned(),
                timer: false,
                alive: true,
            })
            .collect();
        out.extend(
            lock(&self.clock_timers)
                .iter()
                .filter(|t| t.is_alive())
                .map(|t| ThreadInfo {
                    name: t.name().strip_prefix(PREFIX).unwrap_or(t.name()).to_owned(),
                    timer: true,
                    alive: true,
                }),
        );
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Asks every thread to stop and waits up to `timeout` in all. Returns the names of
    /// those still running (they are logged too).
    pub fn shutdown(&self, timeout: Duration) -> Vec<String> {
        let entries: Vec<Entry> = lock(&self.live).clone();
        let timers: Vec<TimerHandle> = lock(&self.clock_timers).drain(..).collect();
        for timer in timers {
            timer.cancel();
        }
        for entry in &entries {
            if let Some(stop) = &entry.stop {
                if panic::catch_unwind(AssertUnwindSafe(|| stop())).is_err() {
                    ::log::error!(target: "system", "Could not ask {} to stop", entry.name);
                }
            }
        }
        let clock = SystemClock;
        let deadline = clock.monotonic() + timeout;
        let me = thread::current().id();
        for entry in &entries {
            if entry.thread != Some(me) {
                entry
                    .done
                    .wait_timeout(deadline.saturating_sub(clock.monotonic()));
            }
        }
        let mut left: Vec<String> = entries
            .into_iter()
            .filter(|entry| !entry.done.is_set())
            .map(|entry| entry.name)
            .collect();
        left.sort();
        if !left.is_empty() {
            ::log::warn!(
                target: "system",
                "Still running after {:.0} s: {}",
                timeout.as_secs_f64(),
                left.join(", ")
            );
        }
        left
    }
}

static GLOBAL: Registry = Registry::new();

/// The program's thread list.
pub fn global() -> &'static Registry {
    &GLOBAL
}

/// [`Registry::start`] on the program's list.
pub fn start<F>(name: &str, f: F, stop: Option<StopFn>) -> Result<ThreadHandle>
where
    F: FnOnce() + Send + 'static,
{
    GLOBAL.start(name, f, stop)
}

/// [`Registry::timer`] on the program's list.
pub fn timer<F>(name: &str, delay: Duration, f: F) -> Result<TimerHandle>
where
    F: FnOnce() + Send + 'static,
{
    GLOBAL.timer(name, delay, f)
}

/// [`Registry::repeat`] on the program's list.
pub fn repeat(name: &str, period: Duration, f: Arc<dyn Fn() + Send + Sync>) -> Result<TimerHandle> {
    GLOBAL.repeat(name, period, f)
}

/// [`Registry::started`] on the program's list.
pub fn started() -> u64 {
    GLOBAL.started()
}

/// [`Registry::list`] on the program's list.
pub fn list() -> Vec<ThreadInfo> {
    GLOBAL.list()
}

/// [`Registry::running`] on the program's list.
pub fn running() -> Vec<String> {
    GLOBAL.running()
}

/// [`Registry::shutdown`] on the program's list.
pub fn shutdown(timeout: Duration) -> Vec<String> {
    GLOBAL.shutdown(timeout)
}

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::AtomicUsize;

    fn registry() -> &'static Registry {
        Box::leak(Box::new(Registry::new()))
    }

    const LONG: Duration = Duration::from_secs(5);

    // Fails on the old code: the list only had names (`running`), no data per thread.
    #[test]
    fn list_gives_each_running_thread_as_data() {
        let reg = registry();
        assert!(reg.list().is_empty());
        let release = Arc::new(Event::new());
        let handle = reg
            .start(
                "worker",
                {
                    let r = Arc::clone(&release);
                    move || {
                        r.wait_timeout(LONG);
                    }
                },
                Some(stop_on(&release)),
            )
            .unwrap();
        assert_eq!(
            reg.list(),
            vec![ThreadInfo {
                name: "worker".to_owned(),
                timer: false,
                alive: true
            }]
        );
        release.set();
        assert!(handle.wait(LONG));
        assert!(reg.list().is_empty(), "an ended thread is not listed");
    }

    #[test]
    fn a_thread_is_named_and_listed_while_it_runs() {
        let reg = registry();
        let release = Arc::new(Event::new());
        let seen = Arc::new(Mutex::new(None));
        let (r, s) = (Arc::clone(&release), Arc::clone(&seen));
        let handle = reg
            .start(
                "worker",
                move || {
                    *lock(&s) = thread::current().name().map(str::to_owned);
                    r.wait_timeout(LONG);
                },
                Some(stop_on(&release)),
            )
            .unwrap();
        assert_eq!(handle.name(), "Gremlin-Platforms: worker");
        assert_eq!(reg.running(), vec!["Gremlin-Platforms: worker".to_owned()]);
        release.set();
        assert!(handle.wait(LONG));
        assert!(reg.running().is_empty());
        assert_eq!(lock(&seen).as_deref(), Some("Gremlin-Platforms: worker"));
    }

    #[test]
    fn shutdown_asks_each_thread_and_waits() {
        let reg = registry();
        let stop = Arc::new(Event::new());
        let s = Arc::clone(&stop);
        let handle = reg
            .start(
                "loop",
                move || while !s.wait_timeout(LONG) {},
                Some(stop_on(&stop)),
            )
            .unwrap();
        assert!(reg.shutdown(LONG).is_empty());
        assert!(!handle.is_alive());
    }

    #[test]
    fn shutdown_is_bounded_and_names_who_did_not_stop() {
        let reg = registry();
        let release = Arc::new(Event::new());
        let r = Arc::clone(&release);
        // No stop request: it ignores shutdown until the test releases it.
        let handle = reg
            .start(
                "stubborn",
                move || {
                    r.wait_timeout(LONG);
                },
                None,
            )
            .unwrap();
        let clock = SystemClock;
        let began = clock.monotonic();
        let left = reg.shutdown(Duration::from_millis(100));
        let took = clock.monotonic() - began;
        assert_eq!(left, vec!["Gremlin-Platforms: stubborn".to_owned()]);
        assert!(took < Duration::from_secs(2), "shutdown took {took:?}");
        release.set();
        assert!(handle.wait(LONG));
    }

    #[test]
    fn a_panic_is_caught_logged_and_the_thread_leaves_the_list() {
        let reg = registry();
        let log = crate::log::tests::test_log();
        let handle = reg
            .start("panicker", || panic!("boom in a worker 7341"), None)
            .unwrap();
        assert!(handle.wait(LONG));
        assert!(reg.running().is_empty());
        assert!(log
            .lines()
            .iter()
            .any(|l| l
                .contains("Gremlin-Platforms: panicker ended by a panic: boom in a worker 7341")));
    }

    #[test]
    fn a_timer_fires_once_after_its_delay() {
        let reg = registry();
        let count = Arc::new(AtomicUsize::new(0));
        let fired = Arc::new(Event::new());
        let (c, f) = (Arc::clone(&count), Arc::clone(&fired));
        let timer = reg
            .timer("tick", Duration::from_millis(10), move || {
                c.fetch_add(1, Ordering::SeqCst);
                f.set();
            })
            .unwrap();
        assert!(fired.wait_timeout(LONG));
        assert!(!timer.is_alive());
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_cancelled_timer_never_runs_and_shutdown_cancels_timers() {
        let reg = registry();
        let count = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&count);
        let timer = reg
            .timer("never", LONG, move || {
                c.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        assert_eq!(reg.running(), vec!["Gremlin-Platforms: never".to_owned()]);
        timer.cancel();
        assert!(!timer.is_alive());
        let c = Arc::clone(&count);
        let other = reg
            .timer("also never", LONG, move || {
                c.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        assert!(reg.shutdown(LONG).is_empty());
        assert!(!other.is_alive());
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn only_this_module_starts_threads() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        assert!(files.len() > 1);
        let banned = ["thread::spawn", "thread::Builder", "tokio::spawn"];
        let offenders: Vec<String> = files
            .iter()
            .filter(|p| p.file_name().is_some_and(|n| n != "threads.rs"))
            .filter(|p| {
                let text = std::fs::read_to_string(p).unwrap();
                banned.iter().any(|b| text.contains(b))
            })
            .map(|p| p.display().to_string())
            .collect();
        assert!(
            offenders.is_empty(),
            "threads started outside threads.rs: {offenders:?}"
        );
    }
}
