// SPDX-License-Identifier: GPL-3.0-only

//! The time the program runs on (Python `gremlin/clock.py` and the test mode's `FakeClock`
//! in `gremlin/test_api.py`). The only module that reads real time or sleeps on it.
//!
//! The program uses [`SystemClock`]; tests use a [`VirtualClock`], which only
//! [`VirtualClock::step`] moves. Test mode's program clock is a [`ShiftedClock`]: real time
//! whose wall-clock reading `test.clock.set` can move (13 S58).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant, SystemTime};

use crate::sync::{lock, Event};
use crate::threads::{self, TimerHandle};

/// A function a timer calls.
pub type TimerFn = Box<dyn FnOnce() + Send>;
/// A function a repeating timer calls each period.
pub type RepeatFn = Arc<dyn Fn() + Send + Sync>;

/// The shortest period of [`Clock::call_every`] (a zero period would never let time move).
pub const MIN_PERIOD: Duration = Duration::from_millis(1);

/// Time, sleeps, waits and timers.
pub trait Clock: Send + Sync {
    /// Wall-clock time (Python `clock.now`).
    fn now(&self) -> SystemTime;
    /// Time that only goes forward, from a fixed origin: for elapsed time.
    fn monotonic(&self) -> Duration;
    fn sleep(&self, duration: Duration);
    /// Waits `duration`, or less when `event` is set; true if it was set (Python `clock.wait`).
    fn wait_timeout(&self, event: &Event, duration: Duration) -> bool;
    /// Calls `f` on a named thread after `delay`; `cancel()` on the handle stops it.
    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle;
    /// Calls `f` every `period` (at least [`MIN_PERIOD`]) until the handle is cancelled: one
    /// timer for its whole life, never a new thread per call. A clock that doesn't override
    /// it (the real one) runs it on one thread waiting in real time.
    fn call_every(&self, name: &str, period: Duration, f: RepeatFn) -> TimerHandle {
        match threads::repeat(name, period.max(MIN_PERIOD), f) {
            Ok(handle) => handle,
            Err(error) => {
                ::log::error!(target: "system", "{error}");
                let handle = TimerHandle::new(name);
                handle.cancel();
                handle
            }
        }
    }

    /// The wall-clock shift this clock's `now()` adds, for `test.clock.set` (13 S58): a
    /// test clock has one, the real clock none (its wall time is Windows').
    fn wall_shift(&self) -> Option<&WallShift> {
        None
    }
}

/// A settable shift of a clock's wall-clock reading (`test.clock.set`, 13 S58): it moves
/// `now()` only, never `monotonic()`, sleeps or timers, which all run on monotonic time.
#[derive(Debug, Default)]
pub struct WallShift {
    /// Nanoseconds added to the unshifted `now()`; negative goes back.
    nanos: Mutex<i128>,
}

impl WallShift {
    /// The shift now, in nanoseconds.
    pub fn nanos(&self) -> i128 {
        *lock(&self.nanos)
    }

    /// Shifts so that a clock whose unshifted reading is `base` reads `at`.
    pub fn set(&self, base: SystemTime, at: SystemTime) {
        *lock(&self.nanos) = signed_nanos(at) - signed_nanos(base);
    }

    /// No shift: the clock reads its own time again.
    pub fn clear(&self) {
        *lock(&self.nanos) = 0;
    }

    /// `t` moved by the shift.
    pub fn apply(&self, t: SystemTime) -> SystemTime {
        from_signed_nanos(signed_nanos(t) + self.nanos())
    }
}

/// Nanoseconds from the Unix epoch (negative before it).
fn signed_nanos(t: SystemTime) -> i128 {
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => i128::try_from(after.as_nanos()).unwrap_or(i128::MAX),
        Err(before) => -i128::try_from(before.duration().as_nanos()).unwrap_or(i128::MAX),
    }
}

fn from_signed_nanos(n: i128) -> SystemTime {
    let magnitude = Duration::from_nanos(u64::try_from(n.unsigned_abs()).unwrap_or(u64::MAX));
    if n >= 0 {
        SystemTime::UNIX_EPOCH
            .checked_add(magnitude)
            .unwrap_or(SystemTime::UNIX_EPOCH)
    } else {
        // Before what the system time can hold (Windows: 1601): the earliest it holds.
        SystemTime::UNIX_EPOCH
            .checked_sub(magnitude)
            .unwrap_or(SystemTime::UNIX_EPOCH)
    }
}

/// Another clock whose wall-clock reading can be shifted ([`WallShift`]): test mode's program
/// clock (real time; saved dates and History read it), so `test.clock.set` moves the dates
/// the program writes without moving any timer or wait.
pub struct ShiftedClock {
    base: Arc<dyn Clock>,
    shift: WallShift,
}

impl ShiftedClock {
    pub fn new(base: Arc<dyn Clock>) -> Self {
        Self {
            base,
            shift: WallShift::default(),
        }
    }
}

impl Clock for ShiftedClock {
    fn now(&self) -> SystemTime {
        self.shift.apply(self.base.now())
    }

    fn monotonic(&self) -> Duration {
        self.base.monotonic()
    }

    fn sleep(&self, duration: Duration) {
        self.base.sleep(duration);
    }

    fn wait_timeout(&self, event: &Event, duration: Duration) -> bool {
        self.base.wait_timeout(event, duration)
    }

    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        self.base.call_after(name, delay, f)
    }

    fn call_every(&self, name: &str, period: Duration, f: RepeatFn) -> TimerHandle {
        self.base.call_every(name, period, f)
    }

    fn wall_shift(&self) -> Option<&WallShift> {
        Some(&self.shift)
    }
}

/// Sets `clock`'s wall-clock reading to `at` (13 S58); false for a clock that can't be set.
pub fn set_wall(clock: &dyn Clock, at: SystemTime) -> bool {
    let Some(shift) = clock.wall_shift() else {
        return false;
    };
    shift.clear();
    shift.set(clock.now(), at);
    true
}

/// Real time.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

static ORIGIN: OnceLock<Instant> = OnceLock::new();

#[allow(
    clippy::disallowed_methods,
    reason = "the clock module is where real time is read"
)]
fn real_instant() -> Instant {
    Instant::now()
}

impl Clock for SystemClock {
    #[allow(
        clippy::disallowed_methods,
        reason = "the clock module is where real time is read"
    )]
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn monotonic(&self) -> Duration {
        let origin = *ORIGIN.get_or_init(real_instant);
        real_instant().saturating_duration_since(origin)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the clock module is where real time is slept"
    )]
    fn sleep(&self, duration: Duration) {
        thread::sleep(duration);
    }

    fn wait_timeout(&self, event: &Event, duration: Duration) -> bool {
        event.wait_timeout(duration)
    }

    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        match threads::timer(name, delay, f) {
            Ok(handle) => handle,
            Err(error) => {
                ::log::error!(target: "system", "{error}");
                let handle = TimerHandle::new(name);
                handle.cancel();
                handle
            }
        }
    }
}

/// The clock swapped in by [`set_program`]; None means the real one.
static PROGRAM: Mutex<Option<Arc<dyn Clock>>> = Mutex::new(None);

/// The program clock: what timed code reads time and makes timers on, so a test can swap in
/// a fake one (Python `gremlin.clock` functions, which tests replace). The real clock unless
/// [`set_program`] swapped another in. Read it each time; don't keep it across a swap.
pub fn program() -> Arc<dyn Clock> {
    match &*lock(&PROGRAM) {
        Some(clock) => Arc::clone(clock),
        None => Arc::new(SystemClock),
    }
}

/// Swaps the program clock for `clock`; `None` restores the real one. Thread-safe. Timers
/// already made stay on the clock they were made on.
pub fn set_program(clock: Option<Arc<dyn Clock>>) {
    *lock(&PROGRAM) = clock;
}

/// Real-time bounds of a [`VirtualClock`] (Python `SLEEP_LIMIT_S`, `SETTLE_LIMIT_S`).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The longest a sleep waits for steps to reach it.
    pub sleep: Duration,
    /// The longest a step waits for a woken thread to sleep again, or for a timer to finish.
    pub settle: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            sleep: Duration::from_secs(5),
            settle: Duration::from_secs(2),
        }
    }
}

/// Bound on wake/fire rounds in one step (Python `STEP_LIMIT`).
const STEP_LIMIT: usize = 100_000;
/// How often a sleep with an event looks at it, so a stop never waits for a step.
const EVENT_POLL: Duration = Duration::from_millis(5);
const SLEEP_POLL: Duration = Duration::from_millis(250);
const SETTLE_POLL: Duration = Duration::from_millis(20);

struct PendingTimer {
    due: Duration,
    order: u64,
    handle: TimerHandle,
    f: Option<TimerFn>,
    /// A repeating timer: its period and function (`f` is None); due again after each call.
    every: Option<(Duration, RepeatFn)>,
}

#[derive(Default)]
struct State {
    elapsed: Duration,
    seq: u64,
    /// Sleeping thread -> (wake time, which sleep).
    sleepers: HashMap<ThreadId, (Duration, u64)>,
    timers: Vec<PendingTimer>,
    /// Threads that slept on this clock and have ended.
    ended: HashSet<ThreadId>,
}

struct Inner {
    start_now: SystemTime,
    start_monotonic: Duration,
    limits: Limits,
    /// `test.clock.set`'s shift of `now()` only.
    shift: WallShift,
    state: Mutex<State>,
    cond: Condvar,
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn wait<'a>(&self, guard: MutexGuard<'a, State>, timeout: Duration) -> MutexGuard<'a, State> {
        self.cond
            .wait_timeout(guard, timeout)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

/// Tells each clock a thread slept on when that thread ends (thread-local destructor).
struct EndNotifier {
    thread: ThreadId,
    clocks: Vec<Weak<Inner>>,
}

impl Drop for EndNotifier {
    fn drop(&mut self) {
        for clock in self.clocks.iter().filter_map(Weak::upgrade) {
            clock.state().ended.insert(self.thread);
            clock.cond.notify_all();
        }
    }
}

thread_local! {
    static END_NOTIFIER: RefCell<Option<EndNotifier>> = const { RefCell::new(None) };
}

/// What one [`VirtualClock::step`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// Sleeps that ended.
    pub woken: usize,
    /// Timers that fired.
    pub fired: usize,
}

/// A clock that only [`step`](Self::step) moves. Clones share the same time.
///
/// A sleep waits until a step reaches its time (or `Limits::sleep` of real time passes).
/// A timer is due at the clock's time when made plus its delay. A step wakes the sleepers
/// and fires the due timers in time order (ties: the order they were made), each timer on
/// its own named thread; a timer made during a step and due within it fires in that step.
/// Per wake the step waits until that thread sleeps again or ends, and per timer until its
/// function has finished, each within `Limits::settle`.
#[derive(Clone)]
pub struct VirtualClock {
    inner: Arc<Inner>,
}

impl VirtualClock {
    pub fn new(start_now: SystemTime, start_monotonic: Duration) -> Self {
        Self::with_limits(start_now, start_monotonic, Limits::default())
    }

    /// Starts at the real time now.
    pub fn starting_now() -> Self {
        let real = SystemClock;
        Self::new(real.now(), real.monotonic())
    }

    pub fn with_limits(start_now: SystemTime, start_monotonic: Duration, limits: Limits) -> Self {
        Self {
            inner: Arc::new(Inner {
                start_now,
                start_monotonic,
                limits,
                shift: WallShift::default(),
                state: Mutex::new(State::default()),
                cond: Condvar::new(),
            }),
        }
    }

    /// How far steps have moved the clock.
    pub fn elapsed(&self) -> Duration {
        self.inner.state().elapsed
    }

    /// Threads sleeping on the clock now.
    pub fn sleeping(&self) -> usize {
        self.inner.state().sleepers.len()
    }

    pub fn is_sleeping(&self, thread: ThreadId) -> bool {
        self.inner.state().sleepers.contains_key(&thread)
    }

    /// Timers waiting for their time.
    pub fn timers(&self) -> usize {
        self.inner
            .state()
            .timers
            .iter()
            .filter(|t| t.handle.is_alive())
            .count()
    }

    fn watch_thread_end(&self, me: ThreadId) {
        let weak = Arc::downgrade(&self.inner);
        let _ = END_NOTIFIER.try_with(|cell| {
            let mut slot = cell.borrow_mut();
            let notifier = slot.get_or_insert_with(|| EndNotifier {
                thread: me,
                clocks: Vec::new(),
            });
            notifier.clocks.retain(|c| c.strong_count() > 0);
            if !notifier.clocks.iter().any(|c| c.ptr_eq(&weak)) {
                notifier.clocks.push(weak);
            }
        });
    }

    fn sleep_for(&self, duration: Duration, event: Option<&Event>) {
        if duration.is_zero() || event.is_some_and(Event::is_set) {
            return;
        }
        let me = thread::current().id();
        self.watch_thread_end(me);
        let limit = real_instant() + self.inner.limits.sleep;
        let poll = if event.is_some() {
            EVENT_POLL
        } else {
            SLEEP_POLL
        };
        let mut state = self.inner.state();
        state.seq += 1;
        let wake_at = state.elapsed + duration;
        let seq = state.seq;
        state.sleepers.insert(me, (wake_at, seq));
        self.inner.cond.notify_all();
        while state.elapsed < wake_at {
            if event.is_some_and(Event::is_set) {
                break;
            }
            let left = limit.saturating_duration_since(real_instant());
            if left.is_zero() {
                ::log::warn!(
                    target: "system",
                    "A sleep on the test clock gave up after {:.1} s of real time with no step",
                    self.inner.limits.sleep.as_secs_f64()
                );
                break;
            }
            state = self.inner.wait(state, left.min(poll));
        }
        state.sleepers.remove(&me);
        drop(state);
        self.inner.cond.notify_all();
    }

    /// Waits until each woken thread sleeps again (a new sleep) or has ended.
    fn settle(&self, woken: &[(ThreadId, u64)]) {
        if woken.is_empty() {
            return;
        }
        let limit = real_instant() + self.inner.limits.settle;
        let mut state = self.inner.state();
        loop {
            let busy = woken.iter().any(|(thread, seq)| {
                !state.ended.contains(thread)
                    && state.sleepers.get(thread).is_none_or(|(_, s)| s == seq)
            });
            if !busy {
                return;
            }
            let left = limit.saturating_duration_since(real_instant());
            if left.is_zero() {
                ::log::warn!(
                    target: "system",
                    "A thread woken by the test clock was still busy after {:.1} s",
                    self.inner.limits.settle.as_secs_f64()
                );
                return;
            }
            state = self.inner.wait(state, left.min(SETTLE_POLL));
        }
    }

    /// Runs a due timer on its own named thread and waits (bounded) for it to finish.
    fn fire(&self, mut timer: PendingTimer) -> bool {
        if !timer.handle.is_alive() {
            return false;
        }
        let handle = timer.handle.clone();
        let short = handle
            .name()
            .strip_prefix(threads::PREFIX)
            .unwrap_or(handle.name())
            .to_owned();
        let job: TimerFn = if let Some((_, every)) = timer.every.take() {
            // Repeating: alive until cancelled.
            Box::new(move || {
                if handle.is_alive() {
                    every();
                }
            })
        } else {
            let Some(f) = timer.f.take() else {
                return false;
            };
            Box::new(move || {
                if handle.take() {
                    f();
                }
            })
        };
        match threads::start(&short, job, None) {
            Ok(thread) => {
                if !thread.wait(self.inner.limits.settle) {
                    ::log::warn!(
                        target: "system",
                        "{} was still running after {:.1} s",
                        thread.name(),
                        self.inner.limits.settle.as_secs_f64()
                    );
                }
                true
            }
            Err(error) => {
                ::log::error!(target: "system", "{error}");
                false
            }
        }
    }

    /// Moves the clock on by `duration`, waking sleepers and firing timers on the way.
    pub fn step(&self, duration: Duration) -> Step {
        let mut result = Step::default();
        let target = self.inner.state().elapsed + duration;
        // Sleeps already woken in this step, so a slow thread is not counted twice.
        let mut done: HashSet<u64> = HashSet::new();
        for _ in 0..STEP_LIMIT {
            let (woken, firing) = {
                let mut state = self.inner.state();
                state.timers.retain(|t| t.handle.is_alive());
                let next = state
                    .sleepers
                    .values()
                    .filter(|(at, seq)| *at <= target && !done.contains(seq))
                    .map(|(at, _)| *at)
                    .chain(
                        state
                            .timers
                            .iter()
                            .map(|t| t.due)
                            .filter(|due| *due <= target),
                    )
                    .min();
                let Some(next) = next else {
                    break;
                };
                state.elapsed = state.elapsed.max(next);
                let now = state.elapsed;
                let woken: Vec<(ThreadId, u64)> = state
                    .sleepers
                    .iter()
                    .filter(|(_, (at, seq))| *at <= now && !done.contains(seq))
                    .map(|(thread, (_, seq))| (*thread, *seq))
                    .collect();
                let (mut firing, waiting): (Vec<_>, Vec<_>) =
                    state.timers.drain(..).partition(|t| t.due <= now);
                state.timers = waiting;
                firing.sort_by_key(|t| (t.due, t.order));
                drop(state);
                self.inner.cond.notify_all();
                (woken, firing)
            };
            for timer in firing {
                let again = timer
                    .every
                    .as_ref()
                    .map(|(period, f)| (timer.due + *period, *period, Arc::clone(f)));
                let handle = timer.handle.clone();
                if self.fire(timer) {
                    result.fired += 1;
                }
                if let Some((due, period, f)) = again {
                    if handle.is_alive() {
                        let mut state = self.inner.state();
                        state.seq += 1;
                        let order = state.seq;
                        state.timers.push(PendingTimer {
                            due,
                            order,
                            handle,
                            f: None,
                            every: Some((period, f)),
                        });
                    }
                }
            }
            done.extend(woken.iter().map(|(_, seq)| *seq));
            result.woken += woken.len();
            self.settle(&woken);
        }
        let mut state = self.inner.state();
        state.elapsed = state.elapsed.max(target);
        drop(state);
        self.inner.cond.notify_all();
        result
    }
}

impl Clock for VirtualClock {
    fn now(&self) -> SystemTime {
        self.inner
            .shift
            .apply(self.inner.start_now + self.elapsed())
    }

    fn monotonic(&self) -> Duration {
        self.inner.start_monotonic + self.elapsed()
    }

    fn sleep(&self, duration: Duration) {
        self.sleep_for(duration, None);
    }

    fn wait_timeout(&self, event: &Event, duration: Duration) -> bool {
        self.sleep_for(duration, Some(event));
        event.is_set()
    }

    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        let handle = TimerHandle::new(name);
        threads::global().add_clock_timer(&handle);
        let mut state = self.inner.state();
        state.seq += 1;
        let pending = PendingTimer {
            due: state.elapsed + delay,
            order: state.seq,
            handle: handle.clone(),
            f: Some(f),
            every: None,
        };
        state.timers.retain(|t| t.handle.is_alive());
        state.timers.push(pending);
        drop(state);
        self.inner.cond.notify_all();
        handle
    }

    /// One pending timer that is due again `period` after each call, in step order.
    fn call_every(&self, name: &str, period: Duration, f: RepeatFn) -> TimerHandle {
        let period = period.max(MIN_PERIOD);
        let handle = TimerHandle::new(name);
        threads::global().add_clock_timer(&handle);
        let mut state = self.inner.state();
        state.seq += 1;
        let pending = PendingTimer {
            due: state.elapsed + period,
            order: state.seq,
            handle: handle.clone(),
            f: None,
            every: Some((period, f)),
        };
        state.timers.retain(|t| t.handle.is_alive());
        state.timers.push(pending);
        drop(state);
        self.inner.cond.notify_all();
        handle
    }

    fn wall_shift(&self) -> Option<&WallShift> {
        Some(&self.inner.shift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(5);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn clock() -> VirtualClock {
        VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100))
    }

    /// Records the order things happened in.
    fn recorder() -> Arc<Mutex<Vec<String>>> {
        Arc::new(Mutex::new(Vec::new()))
    }

    fn push(log: &Arc<Mutex<Vec<String>>>, text: &str) -> TimerFn {
        let log = Arc::clone(log);
        let text = text.to_owned();
        Box::new(move || lock(&log).push(text))
    }

    /// Waits (real time, bounded) until `n` threads sleep on the clock.
    fn until_sleeping(clock: &VirtualClock, n: usize) {
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while clock.sleeping() < n {
            assert!(real.monotonic() < end, "threads never slept");
            real.sleep(ms(1));
        }
    }

    /// `test.clock.set` (13 S58): the wall clock moves; monotonic time, sleeps and timers
    /// don't. Fails on the old code: no `set_wall` / `wall_shift` (and `now()` ignored it).
    #[test]
    fn setting_the_wall_clock_moves_now_only() {
        let c = clock();
        let log = recorder();
        let _timer = c.call_after("t", ms(1000), push(&log, "fired"));
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_772_856_359);
        assert!(set_wall(&c, at));
        assert_eq!(c.now(), at);
        assert_eq!(
            c.monotonic(),
            Duration::from_secs(100),
            "monotonic time stays"
        );
        assert_eq!(c.elapsed(), Duration::ZERO);
        assert_eq!(c.timers(), 1, "no timer fired or went");
        assert!(lock(&log).is_empty());
        // A step still moves both, the wall clock from where it was set.
        c.step(ms(2000));
        assert_eq!(c.now(), at + ms(2000));
        assert_eq!(c.monotonic(), ms(102_000));
        assert_eq!(*lock(&log), vec!["fired".to_owned()]);
        // Back in time and cleared.
        let early = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        assert!(set_wall(&c, early));
        assert_eq!(c.now(), early);
        c.wall_shift().unwrap().clear();
        assert_eq!(c.now(), SystemTime::UNIX_EPOCH + ms(2000));
    }

    /// The program clock of test mode: real time with a settable wall reading; monotonic
    /// time is the base clock's. The real clock can't be set.
    #[test]
    fn a_shifted_clock_moves_its_wall_time_only() {
        let base = clock();
        let shifted = ShiftedClock::new(Arc::new(base.clone()));
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(86_400 * 400);
        assert!(set_wall(&shifted, at));
        assert_eq!(shifted.now(), at);
        assert_eq!(
            base.now(),
            SystemTime::UNIX_EPOCH,
            "the base clock is not moved"
        );
        assert_eq!(shifted.monotonic(), base.monotonic());
        base.step(ms(500));
        assert_eq!(shifted.now(), at + ms(500));
        assert!(!set_wall(&SystemClock, at));
        assert!(SystemClock.wall_shift().is_none());
    }

    #[test]
    fn time_moves_only_with_step() {
        let c = clock();
        assert_eq!(c.monotonic(), Duration::from_secs(100));
        assert_eq!(c.now(), SystemTime::UNIX_EPOCH);
        c.step(ms(1500));
        assert_eq!(c.monotonic(), ms(101_500));
        assert_eq!(c.now(), SystemTime::UNIX_EPOCH + ms(1500));
        assert_eq!(c.elapsed(), ms(1500));
    }

    #[test]
    fn system_clock_monotonic_goes_forward() {
        let real = SystemClock;
        let a = real.monotonic();
        real.sleep(ms(2));
        assert!(real.monotonic() > a);
    }

    #[test]
    fn timers_fire_in_time_order_ties_in_creation_order() {
        let c = clock();
        let log = recorder();
        c.call_after("t30", ms(30), push(&log, "30"));
        c.call_after("t10a", ms(10), push(&log, "10a"));
        c.call_after("t20", ms(20), push(&log, "20"));
        c.call_after("t10b", ms(10), push(&log, "10b"));
        c.call_after("t50", ms(50), push(&log, "50"));
        let step = c.step(ms(30));
        assert_eq!(step.fired, 4);
        assert_eq!(*lock(&log), ["10a", "10b", "20", "30"]);
        assert_eq!(c.timers(), 1);
        c.step(ms(20));
        assert_eq!(lock(&log).last().map(String::as_str), Some("50"));
    }

    #[test]
    fn a_timer_runs_on_its_named_thread() {
        let c = clock();
        let name = Arc::new(Mutex::new(None));
        let n = Arc::clone(&name);
        c.call_after(
            "named",
            ms(1),
            Box::new(move || *lock(&n) = thread::current().name().map(str::to_owned)),
        );
        c.step(ms(1));
        assert_eq!(lock(&name).as_deref(), Some("Gremlin-Platforms: named"));
    }

    #[test]
    fn a_timer_made_in_a_step_and_due_within_it_fires_in_that_step() {
        let c = clock();
        let log = recorder();
        let (inner_clock, inner_log) = (c.clone(), Arc::clone(&log));
        c.call_after(
            "outer",
            ms(10),
            Box::new(move || {
                lock(&inner_log).push(format!("outer@{}", inner_clock.elapsed().as_millis()));
                let (l, k) = (Arc::clone(&inner_log), inner_clock.clone());
                inner_clock.call_after(
                    "inner",
                    ms(5),
                    Box::new(move || lock(&l).push(format!("inner@{}", k.elapsed().as_millis()))),
                );
                let late = Arc::clone(&inner_log);
                inner_clock.call_after(
                    "late",
                    ms(100),
                    Box::new(move || lock(&late).push("late".into())),
                );
            }),
        );
        let step = c.step(ms(20));
        assert_eq!(step.fired, 2);
        assert_eq!(*lock(&log), ["outer@10", "inner@15"]);
        assert_eq!(c.timers(), 1);
        assert_eq!(c.elapsed(), ms(20));
    }

    #[test]
    fn a_cancelled_timer_never_fires() {
        let c = clock();
        let log = recorder();
        let timer = c.call_after("cancelled", ms(10), push(&log, "x"));
        assert!(timer.is_alive());
        assert!(threads::running().contains(&"Gremlin-Platforms: cancelled".to_owned()));
        timer.cancel();
        assert!(!timer.is_alive());
        assert_eq!(c.step(ms(20)).fired, 0);
        assert!(lock(&log).is_empty());
    }

    #[test]
    fn sleepers_wake_in_time_order_and_settle_before_the_next() {
        let c = clock();
        let log = recorder();
        let mut handles = Vec::new();
        for (name, wait) in [("s30", 30), ("s10", 10), ("s20", 20)] {
            let (k, l) = (c.clone(), Arc::clone(&log));
            handles.push(
                threads::start(
                    name,
                    move || {
                        k.sleep(ms(wait));
                        lock(&l).push(format!("{name}@{}", k.elapsed().as_millis()));
                    },
                    None,
                )
                .unwrap(),
            );
        }
        until_sleeping(&c, 3);
        let step = c.step(ms(100));
        assert_eq!(step.woken, 3);
        assert_eq!(*lock(&log), ["s10@10", "s20@20", "s30@30"]);
        for h in handles {
            assert!(h.wait(LONG));
        }
    }

    #[test]
    fn a_thread_that_sleeps_again_is_woken_again_in_the_same_step() {
        let c = clock();
        let log = recorder();
        let (k, l) = (c.clone(), Arc::clone(&log));
        let handle = threads::start(
            "ticker",
            move || {
                for _ in 0..3 {
                    k.sleep(ms(10));
                    lock(&l).push(k.elapsed().as_millis().to_string());
                }
            },
            None,
        )
        .unwrap();
        until_sleeping(&c, 1);
        assert_eq!(c.step(ms(25)).woken, 2);
        assert_eq!(*lock(&log), ["10", "20"]);
        assert_eq!(c.step(ms(5)).woken, 1);
        assert!(handle.wait(LONG));
        assert_eq!(*lock(&log), ["10", "20", "30"]);
    }

    #[test]
    fn a_step_is_bounded_when_a_woken_thread_stays_busy() {
        let limits = Limits {
            sleep: LONG,
            settle: ms(100),
        };
        let c = VirtualClock::with_limits(SystemTime::UNIX_EPOCH, Duration::ZERO, limits);
        let release = Arc::new(Event::new());
        let (k, r) = (c.clone(), Arc::clone(&release));
        let handle = threads::start(
            "busy",
            move || {
                k.sleep(ms(10));
                // Busy on something other than the clock until the test lets go.
                r.wait_timeout(LONG);
            },
            None,
        )
        .unwrap();
        until_sleeping(&c, 1);
        let real = SystemClock;
        let began = real.monotonic();
        assert_eq!(c.step(ms(10)).woken, 1);
        let took = real.monotonic() - began;
        assert!(took >= ms(90) && took < Duration::from_secs(2), "{took:?}");
        release.set();
        assert!(handle.wait(LONG));
    }

    #[test]
    fn a_wait_ends_at_once_when_its_event_is_set() {
        let c = clock();
        let event = Arc::new(Event::new());
        let result = Arc::new(Mutex::new(None));
        let (k, e, r) = (c.clone(), Arc::clone(&event), Arc::clone(&result));
        let handle = threads::start(
            "waiter",
            move || *lock(&r) = Some(k.wait_timeout(&e, Duration::from_secs(60))),
            None,
        )
        .unwrap();
        until_sleeping(&c, 1);
        event.set();
        assert!(handle.wait(LONG));
        assert_eq!(*lock(&result), Some(true));
        assert_eq!(c.elapsed(), Duration::ZERO);
    }

    #[test]
    fn a_sleep_with_no_step_gives_up_after_its_limit() {
        let limits = Limits {
            sleep: ms(50),
            settle: ms(50),
        };
        let c = VirtualClock::with_limits(SystemTime::UNIX_EPOCH, Duration::ZERO, limits);
        let real = SystemClock;
        let began = real.monotonic();
        c.sleep(Duration::from_secs(60));
        assert!(real.monotonic() - began < Duration::from_secs(2));
        assert_eq!(c.sleeping(), 0);
    }

    /// The program clock is process-wide, so tests that swap it take turns.
    static PROGRAM_TESTS: Mutex<()> = Mutex::new(());

    #[test]
    fn program_clock_is_real_by_default_and_swaps_and_restores() {
        let _turn = lock(&PROGRAM_TESTS);
        set_program(None);
        let real = program();
        let a = real.monotonic();
        real.sleep(ms(2));
        assert!(program().monotonic() > a, "real time moves on its own");

        let fake = clock();
        set_program(Some(Arc::new(fake.clone())));
        assert_eq!(program().monotonic(), Duration::from_secs(100));
        fake.step(ms(500));
        assert_eq!(program().monotonic(), ms(100_500));
        assert_eq!(program().now(), SystemTime::UNIX_EPOCH + ms(500));

        set_program(None);
        assert!(program().now() > SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
        let b = program().monotonic();
        program().sleep(ms(2));
        assert!(program().monotonic() > b);
    }

    #[test]
    fn timers_made_through_program_follow_the_swapped_clock() {
        let _turn = lock(&PROGRAM_TESTS);
        let fake = clock();
        set_program(Some(Arc::new(fake.clone())));
        let log = recorder();
        program().call_after("prog timer", ms(10), push(&log, "once"));
        let k = fake.clone();
        let l = Arc::clone(&log);
        let every = program().call_every(
            "prog every",
            ms(10),
            Arc::new(move || lock(&l).push(format!("every@{}", k.elapsed().as_millis()))),
        );
        assert_eq!(fake.timers(), 2, "both timers are on the fake clock");
        assert!(lock(&log).is_empty(), "nothing fires without a step");
        assert_eq!(fake.step(ms(20)).fired, 3);
        assert_eq!(*lock(&log), ["once", "every@10", "every@20"]);
        every.cancel();
        set_program(None);
    }

    /// A repeating timer on the test clock: due each period within a step, in time order
    /// with one-shot timers; nothing after cancel; one pending timer throughout.
    #[test]
    fn a_repeating_timer_fires_each_period_until_cancelled() {
        let c = clock();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let (k, r) = (c.clone(), Arc::clone(&calls));
        let every = c.call_every(
            "every",
            ms(10),
            Arc::new(move || lock(&r).push(k.elapsed())),
        );
        assert_eq!(c.timers(), 1);
        assert_eq!(c.step(ms(35)).fired, 3);
        assert_eq!(*lock(&calls), vec![ms(10), ms(20), ms(30)]);
        assert_eq!(c.timers(), 1, "one pending timer, due again");
        c.step(ms(5));
        assert_eq!(lock(&calls).len(), 4, "due at 40");
        every.cancel();
        assert_eq!(c.step(ms(100)).fired, 0);
        assert_eq!(lock(&calls).len(), 4);
        assert_eq!(c.timers(), 0);
    }

    /// On the real clock a repeating timer runs every call on one thread (no thread per
    /// call) and ends at cancel.
    #[test]
    fn a_real_repeating_timer_keeps_one_thread() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = Arc::clone(&seen);
        let every = SystemClock.call_every(
            "real every",
            ms(2),
            Arc::new(move || lock(&s).push(thread::current().id())),
        );
        let real = SystemClock;
        let began = real.monotonic();
        while lock(&seen).len() < 10 && real.monotonic() - began < Duration::from_secs(5) {
            real.sleep(ms(1));
        }
        every.cancel();
        let ids: HashSet<ThreadId> = lock(&seen).iter().copied().collect();
        assert!(lock(&seen).len() >= 10);
        assert_eq!(ids.len(), 1, "every call on the same thread");
        let after = lock(&seen).len();
        real.sleep(ms(20));
        assert!(lock(&seen).len() <= after + 1, "nothing after cancel");
    }
}
