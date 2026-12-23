// SPDX-License-Identifier: GPL-3.0-only

//! The input thread: one named thread
//! with its own loop, where input reaches the profile.
//!
//! Work goes in through one bounded queue, run in the order it was put there: calls
//! ([`InputThread::call`], [`InputThread::call_wait`]) and input events
//! ([`InputThread::deliver`], handed to the handler set with [`InputThread::set_handler`]).
//! The idle wait for the next work is a real bounded wait ([`BEAT`]), never a `Clock` sleep.
//! Timers ([`InputThread::timer`]) wait on the [`Clock`] and run their function on this
//! thread; under a `VirtualClock` a step fires them in time order and returns after each has
//! run. The loop bumps a heartbeat every [`BEAT`] ([`InputThread::silent_for`]), read on its
//! own clock ([`InputThread::with_heartbeat_clock`]): the program's is real time, whatever
//! clock the timers run on (test mode's fake clock moves only on `test.step_clock`, 13 S32).
//!
//! [`InputThread::stop`] runs what was queued before it, refuses anything after, and waits
//! within its limit. A panic in a call or the handler is caught and logged; the loop goes on.
//! Inline mode runs calls and events on the caller's thread (tests of the wiring).

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::clock::Clock;
use crate::error::{ErrorText, GremlinError, Result};
use crate::log::panic_text;
use crate::sync::{lock, Event};
use crate::threads::{self, ThreadHandle, TimerHandle};

/// The thread's name after `threads::PREFIX`.
pub const NAME: &str = "input thread";
/// How often the loop beats while idle.
pub const BEAT: Duration = Duration::from_millis(500);
/// The longest [`InputThread::start`] waits for the loop.
pub const START_LIMIT: Duration = Duration::from_secs(2);
/// The default bound for [`InputThread::stop`].
pub const STOP_LIMIT: Duration = Duration::from_secs(2);
/// Calls and events the queue holds; more are refused.
pub const QUEUE_LIMIT: usize = 10_000;
/// The longest a timer's clock thread waits for its function to run here.
pub const TIMER_LIMIT: Duration = Duration::from_secs(2);

/// Takes each input event while a Run is on.
pub type EventHandler<E> = Box<dyn FnMut(E) + Send>;

type Job = Box<dyn FnOnce() + Send>;

enum Msg<E> {
    Call(Job),
    Event(E),
}

struct HandlerSlot<E> {
    handler: Option<EventHandler<E>>,
    /// Bumped by every set_handler, so a handler taken out to run is not put back over a newer one.
    generation: u64,
}

struct Shared<E> {
    clock: Arc<dyn Clock>,
    /// The clock the heartbeat is stamped and read on.
    heartbeat_clock: Arc<dyn Clock>,
    inline: AtomicBool,
    stopping: AtomicBool,
    wake: Event,
    ready: Event,
    sender: Mutex<Option<SyncSender<Msg<E>>>>,
    handle: Mutex<Option<ThreadHandle>>,
    thread: Mutex<Option<ThreadId>>,
    /// heartbeat_clock.monotonic() of the latest beat in nanoseconds plus one; 0 is none.
    beat: AtomicU64,
    handler: Mutex<HandlerSlot<E>>,
    dropped: AtomicU64,
    /// Calls and events in the queue now (01 S235).
    queued: AtomicU64,
    /// The most the queue has held since the thread was made.
    queued_highest: AtomicU64,
}

impl<E: Send + 'static> Shared<E> {
    fn beat(&self) {
        let nanos =
            u64::try_from(self.heartbeat_clock.monotonic().as_nanos()).unwrap_or(u64::MAX - 1);
        self.beat.store(nanos + 1, Ordering::SeqCst);
    }

    fn is_input_thread(&self) -> bool {
        *lock(&self.thread) == Some(thread::current().id())
    }

    fn request_stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.wake.set();
    }

    fn handle(&self, msg: Msg<E>) {
        match msg {
            Msg::Call(job) => run_job(job),
            Msg::Event(event) => self.handle_event(event),
        }
    }

    /// Runs the handler on this thread; with none set the event is dropped.
    fn handle_event(&self, event: E) {
        let (taken, generation) = {
            let mut slot = lock(&self.handler);
            (slot.handler.take(), slot.generation)
        };
        let Some(mut handler) = taken else {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        };
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| handler(event))) {
            ::log::error!(
                target: "system",
                "An input event on the input thread failed: {}",
                panic_text(payload.as_ref())
            );
        }
        let mut slot = lock(&self.handler);
        if slot.generation == generation && slot.handler.is_none() {
            slot.handler = Some(handler);
        }
    }

    fn run_loop(&self, rx: &Receiver<Msg<E>>) {
        *lock(&self.thread) = Some(thread::current().id());
        self.beat();
        self.ready.set();
        loop {
            self.wake.clear();
            while let Ok(msg) = rx.try_recv() {
                self.queued.fetch_sub(1, Ordering::Relaxed);
                self.handle(msg);
                self.beat();
            }
            self.beat();
            if self.stopping.load(Ordering::SeqCst) {
                break;
            }
            // Real time, as the old loop blocked in Qt's event loop: waiting for the next
            // event is not time the program measures, so the Clock is not involved.
            self.wake.wait_timeout(BEAT);
        }
        // A send that passed the stopping check just before the exit is left in the channel.
        while rx.try_recv().is_ok() {
            self.queued.fetch_sub(1, Ordering::Relaxed);
        }
        *lock(&self.thread) = None;
        self.beat.store(0, Ordering::SeqCst);
    }

    fn send(&self, msg: Msg<E>) -> Result<()> {
        if self.stopping.load(Ordering::SeqCst) {
            return Err(not_running());
        }
        // Counted before the send, so the loop's decrement can never come first.
        let depth = self.queued.fetch_add(1, Ordering::Relaxed) + 1;
        let sent = match lock(&self.sender).as_ref() {
            None => {
                self.queued.fetch_sub(1, Ordering::Relaxed);
                return Err(not_running());
            }
            Some(sender) => sender.try_send(msg),
        };
        match sent {
            Ok(()) => {
                self.queued_highest.fetch_max(depth, Ordering::Relaxed);
                self.wake.set();
                Ok(())
            }
            Err(TrySendError::Full(_)) => {
                self.queued.fetch_sub(1, Ordering::Relaxed);
                Err(GremlinError::NotRunning(format!(
                    "The input thread's queue is full ({QUEUE_LIMIT})"
                )))
            }
            Err(TrySendError::Disconnected(_)) => {
                self.queued.fetch_sub(1, Ordering::Relaxed);
                Err(not_running())
            }
        }
    }
}

fn not_running() -> GremlinError {
    GremlinError::NotRunning("The input thread is not running".into())
}

fn run_job(job: Job) {
    if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(job)) {
        ::log::error!(
            target: "system",
            "A call on the input thread failed: {}",
            panic_text(payload.as_ref())
        );
    }
}

/// Sets the event when dropped: after a job ran, or when it is dropped unrun.
struct SetOnDrop(Arc<Event>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.set();
    }
}

/// A timer whose function runs on the input thread; cancel from any thread.
#[derive(Clone, Debug)]
pub struct InputTimer {
    clock_timer: TimerHandle,
    live: Arc<AtomicBool>,
}

impl InputTimer {
    /// Stops the timer. Called on the input thread, its function never runs after this.
    pub fn cancel(&self) {
        self.live.store(false, Ordering::SeqCst);
        self.clock_timer.cancel();
    }

    /// True until the function runs or the timer is cancelled.
    pub fn is_alive(&self) -> bool {
        self.live.load(Ordering::SeqCst)
    }
}

/// The input thread. Clones share it. Dropping it leaves the thread running;
/// [`stop`](Self::stop) or `threads::shutdown` ends it.
pub struct InputThread<E: Send + 'static> {
    shared: Arc<Shared<E>>,
}

impl<E: Send + 'static> Clone for InputThread<E> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<E: Send + 'static> InputThread<E> {
    /// The clock the thread and its timers run on.
    pub fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.shared.clock)
    }

    /// Not started: [`start`](Self::start) it, or use inline mode. The heartbeat runs on
    /// `clock` too.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self::with_heartbeat_clock(Arc::clone(&clock), clock)
    }

    /// [`new`](Self::new), with the heartbeat on `heartbeat_clock` (01 S113: the watchdog
    /// reads it in real time) while the timers run on `clock`.
    pub fn with_heartbeat_clock(clock: Arc<dyn Clock>, heartbeat_clock: Arc<dyn Clock>) -> Self {
        Self {
            shared: Arc::new(Shared {
                clock,
                heartbeat_clock,
                inline: AtomicBool::new(false),
                stopping: AtomicBool::new(false),
                wake: Event::new(),
                ready: Event::new(),
                sender: Mutex::new(None),
                handle: Mutex::new(None),
                thread: Mutex::new(None),
                beat: AtomicU64::new(0),
                handler: Mutex::new(HandlerSlot {
                    handler: None,
                    generation: 0,
                }),
                dropped: AtomicU64::new(0),
                queued: AtomicU64::new(0),
                queued_highest: AtomicU64::new(0),
            }),
        }
    }

    /// Starts the thread (does nothing when it runs already); waits at most [`START_LIMIT`]
    /// for its loop. A stopped input thread is not started again: make a new one.
    pub fn start(&self) -> Result<()> {
        let mut handle_slot = lock(&self.shared.handle);
        if handle_slot.is_some() {
            return Ok(());
        }
        let (tx, rx) = mpsc::sync_channel::<Msg<E>>(QUEUE_LIMIT);
        *lock(&self.shared.sender) = Some(tx);
        let (body, stopper) = (Arc::clone(&self.shared), Arc::clone(&self.shared));
        let handle = threads::start(
            NAME,
            move || body.run_loop(&rx),
            Some(Box::new(move || stopper.request_stop())),
        )?;
        *handle_slot = Some(handle);
        drop(handle_slot);
        if !self.shared.ready.wait_timeout(START_LIMIT) {
            self.shared.request_stop();
            // UNLOGGED: a `RuntimeError`, not a GremlinError.
            return Err(GremlinError::Gremlin(ErrorText::unlogged(format!(
                "The input thread did not start within {:.1} s",
                START_LIMIT.as_secs_f64()
            ))));
        }
        Ok(())
    }

    /// Asks the loop to end after what was queued before this call (calls and events made
    /// later are refused) and waits at most `timeout`. True when it ended; a thread stuck in
    /// a call is left running and logged.
    pub fn stop(&self, timeout: Duration) -> Result<bool> {
        if self.shared.is_input_thread() {
            // UNLOGGED: a `RuntimeError`, not a GremlinError.
            return Err(GremlinError::Gremlin(ErrorText::unlogged(
                "The input thread cannot stop itself",
            )));
        }
        let Some(handle) = lock(&self.shared.handle).clone() else {
            return Ok(true);
        };
        self.shared.request_stop();
        if handle.wait(timeout) {
            return Ok(true);
        }
        ::log::warn!(
            target: "system",
            "The input thread did not stop within {:.1} s",
            timeout.as_secs_f64()
        );
        Ok(false)
    }

    /// Inline mode on: calls and events run at once on the caller's thread.
    #[cfg(test)]
    pub fn set_inline(&self, on: bool) {
        self.shared.inline.store(on, Ordering::SeqCst);
    }

    pub fn is_inline(&self) -> bool {
        self.shared.inline.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        lock(&self.shared.handle)
            .as_ref()
            .is_some_and(ThreadHandle::is_alive)
            && !self.shared.stopping.load(Ordering::SeqCst)
    }

    /// True on the input thread itself (not on the caller in inline mode).
    pub fn is_input_thread(&self) -> bool {
        self.shared.is_input_thread()
    }

    /// Runs `f` on the input thread after what is queued; returns at once. A panic is logged.
    pub fn call<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce() + Send + 'static,
    {
        if self.is_inline() {
            run_job(Box::new(f));
            return Ok(());
        }
        self.shared.send(Msg::Call(Box::new(f)))
    }

    /// Runs `f` on the input thread and returns its result, waiting at most `timeout`
    /// (then an error; `f` may still run later and its result is dropped). A panic in `f`
    /// is logged and returned as an error. On the input thread or inline, `f` runs at once.
    pub fn call_wait<T, F>(&self, f: F, timeout: Duration) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let name = std::any::type_name::<F>();
        if self.is_inline() || self.is_input_thread() {
            return run_for_result(f);
        }
        let outcome: Arc<Mutex<Option<Result<T>>>> = Arc::new(Mutex::new(None));
        let done = Arc::new(Event::new());
        let (out, guard) = (Arc::clone(&outcome), SetOnDrop(Arc::clone(&done)));
        self.shared.send(Msg::Call(Box::new(move || {
            let _guard = guard;
            *lock(&out) = Some(run_for_result(f));
        })))?;
        if !done.wait_timeout(timeout) {
            let text = format!(
                "Input thread call {name} took over {:.1} s",
                timeout.as_secs_f64()
            );
            ::log::warn!(target: "system", "{text}");
            return Err(GremlinError::Timeout(text));
        }
        let result = lock(&outcome).take();
        result.unwrap_or_else(|| {
            Err(GremlinError::NotRunning(format!(
                "Input thread call {name} was dropped: the thread stopped"
            )))
        })
    }

    /// Waits until everything queued before this call has run (the queue is drained and the
    /// loop is idle), at most `timeout`. True when it got there. A sync point for tests and
    /// callers that must see the effect of earlier calls and events; not a clock wait.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        self.call_wait(|| (), timeout).is_ok()
    }

    /// Hands an input event to the handler on the input thread, in order with the calls.
    /// Refused when the thread does not run (and not inline).
    pub fn deliver(&self, event: E) -> Result<()> {
        if self.is_inline() {
            self.shared.handle_event(event);
            return Ok(());
        }
        let sent = self.shared.send(Msg::Event(event));
        if sent.is_err() {
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
        }
        sent
    }

    /// [`deliver`](Self::deliver), except that on the input thread, outside the handler, the
    /// handler runs at once, before anything still queued (the old program: a signal emitted on the
    /// input thread reaches the profile before the emit returns, `osc.release_held`). Inside
    /// the handler (it is busy) the event is queued as `deliver` does.
    pub fn deliver_now(&self, event: E) -> Result<()> {
        if self.is_input_thread() && !self.is_inline() {
            let free = lock(&self.shared.handler).handler.is_some();
            if free {
                self.shared.handle_event(event);
                return Ok(());
            }
        }
        self.deliver(event)
    }

    /// The handler for events from now on; `None` drops them (a Run's Stop). From a call on
    /// the input thread it applies before the events still queued.
    pub fn set_handler(&self, handler: Option<EventHandler<E>>) {
        let mut slot = lock(&self.shared.handler);
        slot.handler = handler;
        slot.generation += 1;
    }

    /// Events dropped: no handler, or refused.
    pub fn dropped_events(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// Calls and events waiting in the one queue now.
    pub fn queue_depth(&self) -> u64 {
        self.shared.queued.load(Ordering::Relaxed)
    }

    /// The most calls and events the queue has held at once since the thread was made.
    pub fn queue_highest(&self) -> u64 {
        self.shared.queued_highest.load(Ordering::Relaxed)
    }

    /// Calls `f` on the input thread after `delay` on the clock (like `threads.thread_timer`
    /// on the input thread).
    pub fn timer<F>(&self, name: &str, delay: Duration, f: F) -> InputTimer
    where
        F: FnOnce() + Send + 'static,
    {
        let live = Arc::new(AtomicBool::new(true));
        let (job_live, me, timer_name) = (Arc::clone(&live), self.clone(), name.to_owned());
        let fire = move || {
            let done = Arc::new(Event::new());
            let guard = SetOnDrop(Arc::clone(&done));
            let job = move || {
                let _guard = guard;
                if job_live.swap(false, Ordering::SeqCst) {
                    f();
                }
            };
            match me.call(job) {
                Ok(()) => {
                    if !done.wait_timeout(TIMER_LIMIT) {
                        ::log::warn!(
                            target: "system",
                            "Timer {timer_name} had not run on the input thread after {:.1} s",
                            TIMER_LIMIT.as_secs_f64()
                        );
                    }
                }
                Err(error) => {
                    ::log::warn!(target: "system", "Timer {timer_name} did not run: {error}");
                }
            }
        };
        let clock_timer = self.shared.clock.call_after(name, delay, Box::new(fire));
        InputTimer { clock_timer, live }
    }

    /// Calls `f` on the input thread every `period` on the clock until the timer is
    /// cancelled (the old program: a `QTimer` living on the input thread). One clock timer for its
    /// whole life ([`Clock::call_every`]): the real clock waits on one thread, never a new
    /// thread per call. Each call waits (within [`TIMER_LIMIT`]) for `f` to have run here
    /// before the next period starts, so calls never pile up in the queue.
    pub fn repeat<F>(&self, name: &str, period: Duration, f: F) -> InputTimer
    where
        F: Fn() + Send + Sync + 'static,
    {
        let live = Arc::new(AtomicBool::new(true));
        let f = Arc::new(f);
        let (job_live, me, timer_name) = (Arc::clone(&live), self.clone(), name.to_owned());
        let fire = move || {
            if !job_live.load(Ordering::SeqCst) {
                return;
            }
            let done = Arc::new(Event::new());
            let guard = SetOnDrop(Arc::clone(&done));
            let (live, f) = (Arc::clone(&job_live), Arc::clone(&f));
            let job = move || {
                let _guard = guard;
                if live.load(Ordering::SeqCst) {
                    f();
                }
            };
            match me.call(job) {
                Ok(()) => {
                    if !done.wait_timeout(TIMER_LIMIT) {
                        ::log::warn!(
                            target: "system",
                            "Timer {timer_name} had not run on the input thread after {:.1} s",
                            TIMER_LIMIT.as_secs_f64()
                        );
                    }
                }
                Err(error) => {
                    ::log::warn!(target: "system", "Timer {timer_name} did not run: {error}");
                }
            }
        };
        let clock_timer = self.shared.clock.call_every(name, period, Arc::new(fire));
        InputTimer { clock_timer, live }
    }

    /// The heartbeat clock's monotonic time of the latest heartbeat (`None` when not running).
    pub fn last_beat(&self) -> Option<Duration> {
        match self.shared.beat.load(Ordering::SeqCst) {
            0 => None,
            n => Some(Duration::from_nanos(n - 1)),
        }
    }

    /// Time since the latest heartbeat (zero when not running).
    pub fn silent_for(&self) -> Duration {
        self.last_beat().map_or(Duration::ZERO, |beat| {
            self.shared.heartbeat_clock.monotonic().saturating_sub(beat)
        })
    }
}

fn run_for_result<T, F: FnOnce() -> T>(f: F) -> Result<T> {
    panic::catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        let text = panic_text(payload.as_ref());
        ::log::error!(target: "system", "A call on the input thread failed: {text}");
        // UNLOGGED: the line above is a logged exception; no GremlinError is made there.
        GremlinError::Gremlin(ErrorText::unlogged(format!(
            "A call on the input thread failed: {text}"
        )))
    })
}

#[cfg(test)]
mod queue_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{SystemClock, VirtualClock};
    use std::time::SystemTime;

    const LONG: Duration = Duration::from_secs(5);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    type Log = Arc<Mutex<Vec<String>>>;

    fn recorder() -> Log {
        Arc::new(Mutex::new(Vec::new()))
    }

    fn real() -> InputThread<u32> {
        let t = InputThread::new(Arc::new(SystemClock));
        t.start().unwrap();
        t
    }

    fn virtual_thread() -> (VirtualClock, InputThread<u32>) {
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let t = InputThread::new(Arc::new(clock.clone()));
        t.start().unwrap();
        (clock, t)
    }

    fn finish<E: Send + 'static>(t: &InputThread<E>) {
        assert!(t.stop(LONG).unwrap());
    }

    fn sync(t: &InputThread<u32>) {
        t.call_wait(|| (), LONG).unwrap();
    }

    /// Like [`sync`], and the loop has beaten after the call: a call's result is set
    /// while the job is still being dropped, before the loop's own `beat()`, so one
    /// call can return a moment before the beat it causes. The loop takes messages in
    /// order and beats after each, so the second call starts only after that beat.
    fn sync_and_beat(t: &InputThread<u32>) {
        sync(t);
        sync(t);
    }

    #[test]
    fn the_idle_loop_does_not_sleep_on_a_virtual_clock() {
        let (clock, t) = virtual_thread();
        let real = SystemClock;
        // Idle for longer than one BEAT: the loop never registers a sleep on the clock.
        real.sleep(BEAT + ms(100));
        assert_eq!(clock.sleeping(), 0);
        // An event wakes it promptly (well inside a BEAT), with no clock step.
        let got = Arc::new(Event::new());
        let g = Arc::clone(&got);
        t.set_handler(Some(Box::new(move |_| g.set())));
        let began = real.monotonic();
        t.deliver(1).unwrap();
        assert!(got.wait_timeout(LONG));
        assert!(real.monotonic() - began < BEAT);
        assert!(t.wait_idle(LONG));
        // Shutdown is bounded, again with no step.
        let began = real.monotonic();
        assert!(t.stop(STOP_LIMIT).unwrap());
        assert!(real.monotonic() - began < BEAT);
        assert_eq!(clock.sleeping(), 0);
    }

    #[test]
    fn calls_and_events_run_in_order_on_the_named_thread() {
        let t = real();
        let log = recorder();
        let l = Arc::clone(&log);
        t.set_handler(Some(Box::new(move |n| lock(&l).push(format!("e{n}")))));
        for i in 0..20 {
            let (l, me) = (Arc::clone(&log), t.clone());
            t.call(move || {
                assert!(me.is_input_thread());
                lock(&l).push(format!("c{i}"));
            })
            .unwrap();
            t.deliver(i).unwrap();
        }
        let name = t
            .call_wait(|| thread::current().name().map(str::to_owned), LONG)
            .unwrap();
        assert_eq!(name.as_deref(), Some("Gremlin-Platforms: input thread"));
        let want: Vec<String> = (0..20)
            .flat_map(|i| [format!("c{i}"), format!("e{i}")])
            .collect();
        assert_eq!(*lock(&log), want);
        assert!(!t.is_input_thread());
        assert!(t.is_running());
        assert!(threads::running().contains(&"Gremlin-Platforms: input thread".to_owned()));
        finish(&t);
        assert!(!t.is_running());
    }

    #[test]
    fn call_wait_returns_the_result_or_the_panic() {
        let t = real();
        assert_eq!(t.call_wait(|| 6 * 7, LONG).unwrap(), 42);
        let error = t
            .call_wait(|| -> u8 { panic!("bad call 8812") }, LONG)
            .unwrap_err();
        assert!(error.to_string().contains("bad call 8812"), "{error}");
        // On the input thread itself it runs at once instead of waiting on itself.
        let me = t.clone();
        let inner = t
            .call_wait(move || me.call_wait(|| 5, ms(10)).unwrap(), LONG)
            .unwrap();
        assert_eq!(inner, 5);
        finish(&t);
    }

    #[test]
    fn call_wait_times_out_instead_of_hanging() {
        let t = real();
        let release = Arc::new(Event::new());
        let r = Arc::clone(&release);
        let real = SystemClock;
        let began = real.monotonic();
        let error = t
            .call_wait(move || r.wait_timeout(LONG), ms(100))
            .unwrap_err();
        assert!(real.monotonic() - began < Duration::from_secs(1));
        assert!(matches!(error, GremlinError::Timeout(_)), "{error:?}");
        assert!(error.to_string().contains("took over 0.1 s"), "{error}");
        release.set();
        finish(&t);
    }

    #[test]
    fn a_full_queue_refuses_the_call_as_not_running() {
        let t = real();
        let (stuck, release) = (Arc::new(Event::new()), Arc::new(Event::new()));
        let (s, r) = (Arc::clone(&stuck), Arc::clone(&release));
        t.call(move || {
            s.set();
            r.wait_timeout(LONG);
        })
        .unwrap();
        assert!(stuck.wait_timeout(LONG));
        for _ in 0..QUEUE_LIMIT {
            t.call(|| ()).unwrap();
        }
        let error = t.call(|| ()).unwrap_err();
        assert!(matches!(error, GremlinError::NotRunning(_)), "{error:?}");
        assert!(error.to_string().contains("queue is full"), "{error}");
        release.set();
        finish(&t);
    }

    #[test]
    fn calls_without_the_thread_or_inline_mode_are_refused() {
        let t: InputThread<u32> = InputThread::new(Arc::new(SystemClock));
        assert!(!t.is_running());
        assert!(matches!(t.call(|| ()), Err(GremlinError::NotRunning(_))));
        assert!(matches!(t.deliver(1), Err(GremlinError::NotRunning(_))));
        assert!(matches!(
            t.call_wait(|| 1, ms(10)),
            Err(GremlinError::NotRunning(_))
        ));
        assert_eq!(t.last_beat(), None);
        assert_eq!(t.silent_for(), Duration::ZERO);
        assert!(t.stop(ms(10)).unwrap());
    }

    #[test]
    fn inline_mode_runs_on_the_callers_thread() {
        let t: InputThread<u32> = InputThread::new(Arc::new(SystemClock));
        t.set_inline(true);
        assert!(t.is_inline());
        let me = thread::current().id();
        let seen = Arc::new(Mutex::new(None));
        let s = Arc::clone(&seen);
        t.call(move || *lock(&s) = Some(thread::current().id()))
            .unwrap();
        assert_eq!(*lock(&seen), Some(me));
        assert_eq!(t.call_wait(|| 4, ms(1)).unwrap(), 4);
        let log = recorder();
        let l = Arc::clone(&log);
        t.set_handler(Some(Box::new(move |n| lock(&l).push(n.to_string()))));
        t.deliver(3).unwrap();
        assert_eq!(*lock(&log), ["3"]);
        assert!(!t.is_input_thread());
    }

    #[test]
    fn timers_fire_on_the_input_thread_in_time_order_under_virtual_steps() {
        let (clock, t) = virtual_thread();
        let log = recorder();
        let on_input = Arc::new(AtomicU64::new(0));
        let mut timers = Vec::new();
        for (name, delay) in [("30", 30), ("10a", 10), ("20", 20), ("10b", 10), ("50", 50)] {
            let (l, me, n) = (Arc::clone(&log), t.clone(), Arc::clone(&on_input));
            timers.push(t.timer(name, ms(delay), move || {
                if me.is_input_thread() {
                    n.fetch_add(1, Ordering::SeqCst);
                }
                lock(&l).push(name.to_owned());
            }));
        }
        let cancelled = t.timer("x", ms(15), || ());
        cancelled.cancel();
        assert!(!cancelled.is_alive());
        // The step returns after each due timer has run on the input thread.
        assert_eq!(clock.step(ms(30)).fired, 4);
        assert_eq!(*lock(&log), ["10a", "10b", "20", "30"]);
        assert!(!timers[1].is_alive() && timers[4].is_alive());
        clock.step(ms(20));
        assert_eq!(*lock(&log), ["10a", "10b", "20", "30", "50"]);
        assert_eq!(on_input.load(Ordering::SeqCst), 5);
        finish(&t);
    }

    #[test]
    fn a_timer_cancelled_on_the_input_thread_never_runs() {
        let (clock, t) = virtual_thread();
        let count = Arc::new(AtomicU64::new(0));
        let c = Arc::clone(&count);
        let timer = t.timer("cancel me", ms(10), move || {
            c.fetch_add(1, Ordering::SeqCst);
        });
        let k = timer.clone();
        t.call_wait(move || k.cancel(), LONG).unwrap();
        assert_eq!(clock.step(ms(20)).fired, 0);
        sync(&t);
        assert_eq!(count.load(Ordering::SeqCst), 0);
        finish(&t);
    }

    #[test]
    fn a_timer_on_the_system_clock_runs_on_the_input_thread() {
        let t = real();
        let fired = Arc::new(Event::new());
        let on_input = Arc::new(AtomicBool::new(false));
        let (f, o, me) = (Arc::clone(&fired), Arc::clone(&on_input), t.clone());
        t.timer("real", ms(10), move || {
            o.store(me.is_input_thread(), Ordering::SeqCst);
            f.set();
        });
        assert!(fired.wait_timeout(LONG));
        assert!(on_input.load(Ordering::SeqCst));
        finish(&t);
    }

    #[test]
    fn stop_runs_what_was_queued_before_it_and_refuses_the_rest() {
        let t = real();
        let gate = Arc::new(Event::new());
        let g = Arc::clone(&gate);
        t.call(move || {
            g.wait_timeout(LONG);
        })
        .unwrap();
        let log = recorder();
        let l = Arc::clone(&log);
        t.set_handler(Some(Box::new(move |n| lock(&l).push(format!("e{n}")))));
        let l = Arc::clone(&log);
        t.call(move || lock(&l).push("before".into())).unwrap();
        t.deliver(1).unwrap();
        let (stopper, gate_later) = (t.clone(), Arc::clone(&gate));
        let stopping = threads::start(
            "test stop caller",
            move || {
                assert!(stopper.stop(LONG).unwrap());
            },
            None,
        )
        .unwrap();
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while t.is_running() {
            assert!(real.monotonic() < end);
            real.sleep(ms(1));
        }
        assert!(matches!(t.call(|| ()), Err(GremlinError::NotRunning(_))));
        assert!(matches!(t.deliver(2), Err(GremlinError::NotRunning(_))));
        gate_later.set();
        assert!(stopping.wait(LONG));
        assert_eq!(*lock(&log), ["before", "e1"]);
        assert!(t.dropped_events() >= 1);
        assert_eq!(t.last_beat(), None);
    }

    #[test]
    fn stop_is_bounded_with_a_stuck_call() {
        let t = real();
        let (stuck, release) = (Arc::new(Event::new()), Arc::new(Event::new()));
        let (s, r) = (Arc::clone(&stuck), Arc::clone(&release));
        t.call(move || {
            s.set();
            r.wait_timeout(Duration::from_secs(10));
        })
        .unwrap();
        assert!(stuck.wait_timeout(LONG));
        let real = SystemClock;
        let began = real.monotonic();
        assert!(!t.stop(ms(100)).unwrap());
        assert!(real.monotonic() - began < Duration::from_secs(1));
        release.set();
        finish(&t);
    }

    #[test]
    fn a_run_stop_drops_the_events_queued_behind_it() {
        let t = real();
        let count = Arc::new(AtomicU64::new(0));
        let c = Arc::clone(&count);
        t.set_handler(Some(Box::new(move |_| {
            c.fetch_add(1, Ordering::SeqCst);
        })));
        let gate = Arc::new(Event::new());
        let g = Arc::clone(&gate);
        t.call(move || {
            g.wait_timeout(LONG);
        })
        .unwrap();
        for i in 0..50 {
            t.deliver(i).unwrap();
        }
        let me = t.clone();
        t.call(move || me.set_handler(None)).unwrap();
        for i in 0..50 {
            t.deliver(i).unwrap();
        }
        gate.set();
        sync(&t);
        assert_eq!(count.load(Ordering::SeqCst), 50);
        assert_eq!(t.dropped_events(), 50);
        finish(&t);
    }

    #[test]
    fn a_handler_can_clear_itself() {
        let t = real();
        let count = Arc::new(AtomicU64::new(0));
        let (c, me) = (Arc::clone(&count), t.clone());
        t.set_handler(Some(Box::new(move |_| {
            c.fetch_add(1, Ordering::SeqCst);
            me.set_handler(None);
        })));
        for i in 0..3 {
            t.deliver(i).unwrap();
        }
        sync(&t);
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(t.dropped_events(), 2);
        finish(&t);
    }

    #[test]
    fn a_panicking_call_is_logged_and_the_loop_goes_on() {
        let log = crate::log::tests::test_log();
        let t = real();
        t.call(|| panic!("boom on the input thread 5521")).unwrap();
        t.set_handler(Some(Box::new(|_| panic!("boom in an event 5522"))));
        t.deliver(1).unwrap();
        assert_eq!(t.call_wait(|| 7, LONG).unwrap(), 7);
        let lines = log.lines();
        assert!(lines.iter().any(|l| {
            l.contains("A call on the input thread failed: boom on the input thread 5521")
        }));
        assert!(lines.iter().any(|l| {
            l.contains("An input event on the input thread failed: boom in an event 5522")
        }));
        finish(&t);
    }

    #[test]
    fn the_heartbeat_follows_the_clock_and_stops_while_a_call_is_stuck() {
        let (clock, t) = virtual_thread();
        assert_eq!(t.last_beat(), Some(Duration::from_secs(100)));
        clock.step(Duration::from_secs(3));
        // The idle loop wakes in real time; a call makes it beat at the stepped time.
        sync_and_beat(&t);
        assert_eq!(t.last_beat(), Some(Duration::from_secs(103)));
        assert_eq!(t.silent_for(), Duration::ZERO);
        let (stuck, release) = (Arc::new(Event::new()), Arc::new(Event::new()));
        let (s, r) = (Arc::clone(&stuck), Arc::clone(&release));
        t.call(move || {
            s.set();
            r.wait_timeout(LONG);
        })
        .unwrap();
        assert!(stuck.wait_timeout(LONG));
        clock.step(Duration::from_secs(3));
        assert!(
            t.silent_for() >= Duration::from_secs(3),
            "{:?}",
            t.silent_for()
        );
        release.set();
        sync_and_beat(&t);
        assert_eq!(t.silent_for(), Duration::ZERO);
        finish(&t);
    }

    /// To-do 248 (01 S113): the heartbeat is stamped and read on its own clock, not the
    /// timers'. A thread stuck in a call is silent on the heartbeat clock however the timers'
    /// clock stands, and a step of the timers' clock alone is no silence (test mode's
    /// `test.step_clock`). Does not compile on the old code (no `with_heartbeat_clock`), where
    /// the heartbeat followed the timers' clock, which in test mode stood still.
    #[test]
    fn the_heartbeat_runs_on_its_own_clock_whatever_clock_the_timers_run_on() {
        let timers = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let beats = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(500));
        let t: InputThread<u32> =
            InputThread::with_heartbeat_clock(Arc::new(timers.clone()), Arc::new(beats.clone()));
        t.start().unwrap();
        assert_eq!(t.last_beat(), Some(Duration::from_secs(500)));
        assert_eq!(
            t.clock().monotonic(),
            Duration::from_secs(100),
            "the timers' clock"
        );
        timers.step(Duration::from_secs(10));
        assert_eq!(
            t.silent_for(),
            Duration::ZERO,
            "the timers' clock is no silence"
        );
        let (stuck, release) = (Arc::new(Event::new()), Arc::new(Event::new()));
        let (s, r) = (Arc::clone(&stuck), Arc::clone(&release));
        t.call(move || {
            s.set();
            r.wait_timeout(LONG);
        })
        .unwrap();
        assert!(stuck.wait_timeout(LONG));
        beats.step(Duration::from_secs(6));
        assert!(
            t.silent_for() >= Duration::from_secs(6),
            "{:?}",
            t.silent_for()
        );
        release.set();
        sync_and_beat(&t);
        assert_eq!(t.last_beat(), Some(Duration::from_secs(506)));
        assert_eq!(t.silent_for(), Duration::ZERO);
        finish(&t);
    }

    #[test]
    fn the_input_thread_cannot_stop_itself() {
        let t = real();
        let me = t.clone();
        let refused = t.call_wait(move || me.stop(ms(10)).is_err(), LONG).unwrap();
        assert!(refused);
        finish(&t);
    }
}
