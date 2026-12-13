// SPDX-License-Identifier: GPL-3.0-only

//! The timers a Run hands to actions (Python `gremlin/run_scope.py` `timer`, `Timer`, the
//! CANCEL and FIRE_PENDING stages of Stop): Tempo, Double Tap, Smart Toggle, pulse
//! releases, the vJoy keep-alive.
//!
//! A timer waits on a [`TimerHost`] (the input thread's [`InputThread::timer`], on its
//! clock). When it is due, its id is queued and the runner set with
//! [`RunScope::set_runner`] is called on the input thread; the runner calls
//! [`Wiring::run_due_timers`](crate::wiring::Wiring::run_due_timers), which runs each due
//! function with an [`ActionContext`] in the order they fell due. Stop cancels every timer
//! and hands back those made with [`AtStop::Fire`], so none runs after its Run.
//!
//! The scope also gives the Run's clock (the host's, [`RunScope::clock`]) and one shared
//! value per type for the Run ([`RunScope::shared`]: Python's per-program singletons such
//! as `sendinput.MouseMotionManager`).

use std::any::{Any, TypeId};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::clock::{Clock, SystemClock};
use crate::input_thread::{InputThread, InputTimer};
use crate::sync::lock;
use crate::wiring::ActionContext;

/// What a Run timer runs, on the input thread.
pub type ActionTimerFn = Box<dyn FnOnce(&mut ActionContext<'_>) + Send>;

/// Called on the input thread when a timer is due; it runs
/// [`Wiring::run_due_timers`](crate::wiring::Wiring::run_due_timers). Hold the wiring by
/// `Weak`: the scope keeps the runner.
pub type Runner = Arc<dyn Fn() + Send + Sync>;

/// What Stop does with a timer that has not run (Python `at_stop`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtStop {
    /// Tempo, Double Tap, Smart Toggle, keep-alive.
    Cancel,
    /// Runs at once at Stop, before held keys are released (a pulse's release).
    Fire,
}

/// Where timers wait: the input thread on its clock.
pub trait TimerHost: Send + Sync {
    /// Calls `due` on the input thread after `delay`.
    fn schedule(
        &self,
        name: &str,
        delay: Duration,
        due: Box<dyn FnOnce() + Send>,
    ) -> Box<dyn HostTimer>;

    /// The clock the timers wait on; actions read the time from it (`ActionContext::monotonic`).
    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(SystemClock)
    }
}

/// A host timer; `cancel` from any thread.
pub trait HostTimer: Send {
    fn cancel(&self);
}

impl HostTimer for InputTimer {
    fn cancel(&self) {
        InputTimer::cancel(self);
    }
}

impl<E: Send + 'static> TimerHost for InputThread<E> {
    fn schedule(
        &self,
        name: &str,
        delay: Duration,
        due: Box<dyn FnOnce() + Send>,
    ) -> Box<dyn HostTimer> {
        Box::new(self.timer(name, delay, due))
    }

    fn clock(&self) -> Arc<dyn Clock> {
        InputThread::clock(self)
    }
}

struct Entry {
    name: String,
    at_stop: AtStop,
    f: ActionTimerFn,
    host: Option<Box<dyn HostTimer>>,
}

#[derive(Default)]
struct Inner {
    host: Option<Arc<dyn TimerHost>>,
    runner: Option<Runner>,
    number: u64,
    running: bool,
    next_id: u64,
    /// By id, so in the order they were made.
    timers: BTreeMap<u64, Entry>,
    due: VecDeque<u64>,
    /// One value per type for the Run, dropped at Run start and Stop.
    shared: HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
    /// One value per type that Stop keeps: dropped at Run start only (Python's
    /// `log_once`, reset when a Run starts).
    kept: HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

fn slot_value<T: Default + Send + 'static>(
    map: &mut HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
) -> Arc<Mutex<T>> {
    let slot = map
        .entry(TypeId::of::<T>())
        .or_insert_with(|| Arc::new(Mutex::new(T::default())));
    match Arc::clone(slot).downcast::<Mutex<T>>() {
        Ok(value) => value,
        Err(_) => {
            // Unreachable: the slot is keyed by its own type.
            let fresh = Arc::new(Mutex::new(T::default()));
            *slot = fresh.clone();
            fresh
        }
    }
}

/// One Run's timers. Clones share it.
#[derive(Clone, Default)]
pub struct RunScope {
    inner: Arc<Mutex<Inner>>,
}

/// A Run timer (Python `run_scope.Timer`): `cancel` / `is_alive`.
#[derive(Clone)]
pub struct ActionTimer {
    id: u64,
    scope: Weak<Mutex<Inner>>,
}

impl ActionTimer {
    /// Its function never runs after this.
    pub fn cancel(&self) {
        let Some(inner) = self.scope.upgrade() else {
            return;
        };
        let entry = {
            let mut inner = lock(&inner);
            inner.due.retain(|&id| id != self.id);
            inner.timers.remove(&self.id)
        };
        if let Some(host) = entry.and_then(|e| e.host) {
            host.cancel();
        }
    }

    /// True until it has run, was cancelled, or its Run stopped.
    pub fn is_alive(&self) -> bool {
        self.scope
            .upgrade()
            .is_some_and(|inner| lock(&inner).timers.contains_key(&self.id))
    }
}

impl RunScope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_host(&self, host: Arc<dyn TimerHost>) {
        lock(&self.inner).host = Some(host);
    }

    pub fn set_runner(&self, runner: Runner) {
        lock(&self.inner).runner = Some(runner);
    }

    /// The Run's clock: the host's (the input thread's), or the system clock without one.
    pub fn clock(&self) -> Arc<dyn Clock> {
        let host = lock(&self.inner).host.clone();
        host.map_or_else(|| Arc::new(SystemClock) as Arc<dyn Clock>, |h| h.clock())
    }

    /// The Run's one value of type `T`, made with `T::default()` on first use (Python's
    /// singletons, e.g. one `MouseMotionManager` for every Map to Mouse). Run start and
    /// Stop drop it: a later Run gets a fresh one. Take it again rather than keep it past
    /// the Run.
    pub fn shared<T: Default + Send + 'static>(&self) -> Arc<Mutex<T>> {
        slot_value(&mut lock(&self.inner).shared)
    }

    /// Like [`RunScope::shared`], but Stop keeps it: only the next Run start drops it
    /// (Python `log_once.reset()` runs at Run start, so a problem logged before Stop
    /// stays quiet until the next Run).
    pub fn kept_until_next_run<T: Default + Send + 'static>(&self) -> Arc<Mutex<T>> {
        slot_value(&mut lock(&self.inner).kept)
    }

    /// Run start: a new Run number.
    pub fn begin(&self) -> u64 {
        let mut inner = lock(&self.inner);
        inner.number += 1;
        inner.running = true;
        inner.shared.clear();
        inner.kept.clear();
        inner.number
    }

    /// The current Run's number; it changes at every Run and every Stop.
    pub fn number(&self) -> u64 {
        lock(&self.inner).number
    }

    pub fn running(&self) -> bool {
        lock(&self.inner).running
    }

    /// Timers that have neither run nor been cancelled (`pending_timers`).
    pub fn pending(&self) -> usize {
        lock(&self.inner).timers.len()
    }

    #[cfg(any(test, feature = "test-rules"))]
    /// TEST-RULES: each timer that has neither run nor been cancelled: (name, fires at Stop).
    pub fn rules_pending(&self) -> Vec<(String, bool)> {
        lock(&self.inner)
            .timers
            .values()
            .map(|e| (e.name.clone(), e.at_stop == AtStop::Fire))
            .collect()
    }

    /// Calls `f` on the input thread after `delay` (Python `run_scope.timer`). Without a
    /// host the timer is dead at once (logged).
    pub fn timer<F>(&self, name: &str, delay: Duration, at_stop: AtStop, f: F) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        let (id, host) = {
            let mut inner = lock(&self.inner);
            inner.next_id += 1;
            let id = inner.next_id;
            let host = inner.host.clone();
            if host.is_some() {
                inner.timers.insert(
                    id,
                    Entry {
                        name: name.to_owned(),
                        at_stop,
                        f: Box::new(f),
                        host: None,
                    },
                );
            }
            (id, host)
        };
        let timer = ActionTimer {
            id,
            scope: Arc::downgrade(&self.inner),
        };
        let Some(host) = host else {
            log::warn!(target: "system", "Timer {name} not started: no input thread");
            return timer;
        };
        // Scheduled outside the lock: a due timer takes it on the input thread.
        let weak = Arc::downgrade(&self.inner);
        let handle = host.schedule(name, delay, Box::new(move || fire(&weak, id)));
        let mut inner = lock(&self.inner);
        match inner.timers.get_mut(&id) {
            Some(entry) => entry.host = Some(handle),
            None => {
                drop(inner);
                handle.cancel();
            }
        }
        timer
    }

    /// The due functions, in the order they fell due; they are no longer alive.
    pub fn take_due(&self) -> Vec<ActionTimerFn> {
        let mut inner = lock(&self.inner);
        let due: Vec<u64> = inner.due.drain(..).collect();
        due.into_iter()
            .filter_map(|id| inner.timers.remove(&id).map(|e| e.f))
            .collect()
    }

    /// Stop (CANCEL, then FIRE_PENDING's list): every timer is cancelled; those made with
    /// [`AtStop::Fire`] come back, in the order they were made, for the caller to run now.
    pub fn stop(&self) -> Vec<ActionTimerFn> {
        let entries: Vec<Entry> = {
            let mut inner = lock(&self.inner);
            inner.number += 1;
            inner.running = false;
            inner.due.clear();
            inner.shared.clear();
            std::mem::take(&mut inner.timers).into_values().collect()
        };
        let mut fire = Vec::new();
        for entry in entries {
            if let Some(host) = &entry.host {
                host.cancel();
            }
            match entry.at_stop {
                AtStop::Fire => fire.push(entry.f),
                AtStop::Cancel => {
                    log::debug!(target: "system", "Timer {} cancelled at Stop", entry.name);
                }
            }
        }
        fire
    }
}

/// A host timer is due: queue it and call the runner (on the input thread).
fn fire(weak: &Weak<Mutex<Inner>>, id: u64) {
    let Some(inner) = weak.upgrade() else {
        return;
    };
    let runner = {
        let mut inner = lock(&inner);
        if !inner.timers.contains_key(&id) {
            return; // cancelled, or its Run stopped
        }
        inner.due.push_back(id);
        inner.runner.clone()
    };
    if let Some(runner) = runner {
        runner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::VirtualClock;
    use std::time::SystemTime;

    /// Python's per-program singletons: one value per type for the Run, fresh after Stop
    /// and at the next Run start.
    #[test]
    fn shared_values_last_one_run() {
        let scope = RunScope::new();
        scope.begin();
        let a = scope.shared::<Vec<u32>>();
        lock(&a).push(1);
        assert!(Arc::ptr_eq(&a, &scope.shared::<Vec<u32>>()));
        assert!(lock(&scope.shared::<String>()).is_empty());
        scope.stop();
        assert!(lock(&scope.shared::<Vec<u32>>()).is_empty());
        lock(&scope.shared::<Vec<u32>>()).push(2);
        scope.begin();
        assert!(lock(&scope.shared::<Vec<u32>>()).is_empty());
    }

    /// Python's `log_once` set: cleared at Run start only, so Stop keeps it.
    #[test]
    fn kept_values_survive_stop_and_drop_at_run_start() {
        let scope = RunScope::new();
        scope.begin();
        lock(&scope.kept_until_next_run::<Vec<u32>>()).push(1);
        scope.stop();
        assert_eq!(*lock(&scope.kept_until_next_run::<Vec<u32>>()), vec![1]);
        scope.begin();
        assert!(lock(&scope.kept_until_next_run::<Vec<u32>>()).is_empty());
    }

    /// The Run's clock is the host's (the input thread's); without a host, the system's.
    #[test]
    fn the_clock_is_the_hosts() {
        let scope = RunScope::new();
        let real = scope.clock().monotonic();
        assert!(scope.clock().monotonic() >= real);
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let thread: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        scope.set_host(Arc::new(thread));
        assert_eq!(scope.clock().monotonic(), Duration::from_secs(100));
        clock.step(Duration::from_millis(30));
        assert_eq!(scope.clock().monotonic(), Duration::from_millis(100_030));
        assert_eq!(
            scope.clock().now(),
            SystemTime::UNIX_EPOCH + Duration::from_millis(30)
        );
    }
}
