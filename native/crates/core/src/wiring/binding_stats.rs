// SPDX-License-Identifier: GPL-3.0-only

//! The binding counters (06 S197): after `start`, how often each binding ran and when it last
//! ran, and per device the events heard and dropped; the bindings that never ran are listed. A
//! binding is one start of a control in a mode, so a control with two bindings in one mode counts
//! each; a box several controls share counts for the binding whose connection reached it.
//!
//! A [`BindingStats`] is a [`RunObserver`] that is registered with the Run's observers only
//! while counting, so before `start` (and after the end) nothing in the wiring calls it: at
//! most the one check the observers' own `active()` already makes. A wiring with observers of
//! its own (Preview, 06 S201) never reports to it. Counting ends at `stop`, when the profile
//! stops (`run_stopped`), or after [`LIMIT`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::observe::{observers, BindingId, EventSeen, ObserverId, RunObserver};
use crate::clock::Clock;
use crate::sync::lock;
use crate::threads::TimerHandle;

/// Counting ends by itself this long after `start` (06 S197).
pub const LIMIT: Duration = Duration::from_secs(3600);

/// Why a count ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// `bindings.stats {stop}`.
    Stopped,
    /// The profile stopped.
    ProfileStopped,
    /// [`LIMIT`] passed.
    HourPassed,
}

/// `start` found a count already running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlreadyCounting;

/// One binding's count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingCount {
    pub binding: BindingId,
    pub runs: u64,
    pub last_run: SystemTime,
}

/// One device's events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCount {
    /// The device as the run observers name it (its uuid text).
    pub device: String,
    pub heard: u64,
    pub dropped: u64,
}

/// What `read` answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub counting: bool,
    /// When the newest count started; none before the first `start`.
    pub since: Option<SystemTime>,
    /// When the running count ends by itself; none unless counting.
    pub ends_at: Option<SystemTime>,
    /// How the newest count ended; none before the first `start` and while counting.
    pub ended: Option<Ended>,
    /// The bindings that ran, in a fixed order.
    pub bindings: Vec<BindingCount>,
    /// The bindings of the profile at `start` that have not run, in the profile's order.
    pub never_ran: Vec<BindingId>,
    pub devices: Vec<DeviceCount>,
}

/// One count: from `start` until it ends. The last one stays readable until the next `start`.
struct Run {
    since: SystemTime,
    ends_at: SystemTime,
    all: Vec<BindingId>,
    ran: HashMap<BindingId, (u64, SystemTime)>,
    /// device -> (heard, dropped)
    devices: HashMap<String, (u64, u64)>,
    ended: Option<Ended>,
    observer: Option<ObserverId>,
    timer: Option<TimerHandle>,
}

#[derive(Default)]
struct Inner {
    run: Option<Run>,
}

/// What an ended count still holds: taken out under the lock, released outside it.
struct Release {
    observer: Option<ObserverId>,
    timer: Option<TimerHandle>,
}

impl Release {
    fn run(self) {
        if let Some(timer) = self.timer {
            timer.cancel();
        }
        if let Some(id) = self.observer {
            observers().remove(id);
        }
    }
}

/// The counters. One per program (the control call owns it).
pub struct BindingStats {
    clock: Arc<dyn Clock>,
    /// True exactly while a count runs: the one check every callback makes first.
    counting: AtomicBool,
    inner: Mutex<Inner>,
}

impl BindingStats {
    pub fn new(clock: Arc<dyn Clock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            counting: AtomicBool::new(false),
            inner: Mutex::new(Inner::default()),
        })
    }

    pub fn is_counting(&self) -> bool {
        self.counting.load(Ordering::Relaxed)
    }

    /// Starts counting for the bindings `all` (every binding of the running profile); the
    /// earlier count is dropped. A count already running is refused.
    pub fn start(self: &Arc<Self>, all: Vec<BindingId>) -> Result<(), AlreadyCounting> {
        let now = self.clock.now();
        {
            let mut inner = lock(&self.inner);
            if self.is_counting() {
                return Err(AlreadyCounting);
            }
            inner.run = Some(Run {
                since: now,
                ends_at: now + LIMIT,
                all,
                ran: HashMap::new(),
                devices: HashMap::new(),
                ended: None,
                observer: None,
                timer: None,
            });
            self.counting.store(true, Ordering::Relaxed);
        }
        // Registered outside the lock: the observers may hold their own lock while they call
        // back into this one.
        let id = observers().add(Arc::clone(self) as Arc<dyn RunObserver>);
        let weak = Arc::downgrade(self);
        let timer = self.clock.call_after(
            "bindings-stats-limit",
            LIMIT,
            Box::new(move || {
                if let Some(stats) = weak.upgrade() {
                    stats.end(Ended::HourPassed).run();
                }
            }),
        );
        let mut inner = lock(&self.inner);
        let counting = self.is_counting();
        let release = match inner.run.as_mut() {
            Some(run) if counting => {
                run.observer = Some(id);
                run.timer = Some(timer);
                None
            }
            // The count ended before it was fully set up (the profile stopped).
            _ => Some(Release {
                observer: Some(id),
                timer: Some(timer),
            }),
        };
        drop(inner);
        if let Some(release) = release {
            release.run();
        }
        Ok(())
    }

    /// Ends the count (a no-op when none runs); the counts stay readable.
    pub fn stop(&self) {
        self.end(Ended::Stopped).run();
    }

    /// The counts now (or as the last count ended).
    pub fn read(&self) -> Snapshot {
        let inner = lock(&self.inner);
        let Some(run) = &inner.run else {
            return Snapshot {
                counting: false,
                since: None,
                ends_at: None,
                ended: None,
                bindings: Vec::new(),
                never_ran: Vec::new(),
                devices: Vec::new(),
            };
        };
        let mut bindings: Vec<BindingCount> = run
            .ran
            .iter()
            .map(|(binding, (runs, last_run))| BindingCount {
                binding: binding.clone(),
                runs: *runs,
                last_run: *last_run,
            })
            .collect();
        bindings.sort_by(|a, b| key(&a.binding).cmp(&key(&b.binding)));
        let never_ran = run
            .all
            .iter()
            .filter(|b| !run.ran.contains_key(*b))
            .cloned()
            .collect();
        let mut devices: Vec<DeviceCount> = run
            .devices
            .iter()
            .map(|(device, (heard, dropped))| DeviceCount {
                device: device.clone(),
                heard: *heard,
                dropped: *dropped,
            })
            .collect();
        devices.sort_by(|a, b| a.device.cmp(&b.device));
        let counting = self.is_counting();
        Snapshot {
            counting,
            since: Some(run.since),
            ends_at: counting.then_some(run.ends_at),
            ended: run.ended,
            bindings,
            never_ran,
            devices,
        }
    }

    /// Marks the count ended and takes what must be released; nothing when none runs.
    fn end(&self, why: Ended) -> Release {
        let mut inner = lock(&self.inner);
        let Some(run) = inner.run.as_mut().filter(|_| self.is_counting()) else {
            return Release {
                observer: None,
                timer: None,
            };
        };
        self.counting.store(false, Ordering::Relaxed);
        run.ended = Some(why);
        Release {
            observer: run.observer.take(),
            timer: run.timer.take(),
        }
    }

    /// Runs `f` on the running count; nothing when none runs.
    fn with_run(&self, f: impl FnOnce(&mut Run)) {
        if !self.is_counting() {
            return;
        }
        if let Some(run) = lock(&self.inner).run.as_mut() {
            if run.ended.is_none() {
                f(run);
            }
        }
    }
}

fn key(binding: &BindingId) -> (&str, &str, &str, u32) {
    (&binding.device, &binding.control, &binding.mode, binding.n)
}

impl RunObserver for BindingStats {
    fn event(&self, seen: &EventSeen) {
        self.with_run(|run| match run.devices.get_mut(seen.device.as_str()) {
            Some(count) => count.0 += 1,
            None => {
                run.devices.insert(seen.device.clone(), (1, 0));
            }
        });
    }

    fn dropped(&self, device: &str, _why: &str) {
        self.with_run(|run| match run.devices.get_mut(device) {
            Some(count) => count.1 += 1,
            None => {
                run.devices.insert(device.to_owned(), (0, 1));
            }
        });
    }

    fn binding_ran(&self, binding: &BindingId) {
        if !self.is_counting() {
            return;
        }
        let now = self.clock.now();
        self.with_run(|run| match run.ran.get_mut(binding) {
            Some(count) => {
                count.0 += 1;
                count.1 = now;
            }
            None => {
                run.ran.insert(binding.clone(), (1, now));
            }
        });
    }

    fn run_stopped(&self) {
        // This runs on the input thread, inside the observers' call: the observer is taken out
        // of the observers on a timer thread instead, never from inside its own callback.
        let release = self.end(Ended::ProfileStopped);
        if release.observer.is_some() || release.timer.is_some() {
            self.clock.call_after(
                "bindings-stats-end",
                Duration::ZERO,
                Box::new(move || release.run()),
            );
        }
    }
}

#[cfg(test)]
mod tests;
