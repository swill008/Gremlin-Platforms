// SPDX-License-Identifier: GPL-3.0-only

//! Log When Not Responding: where the program is stuck when it freezes (01 S112, S113).
//!
//! The main loop beats every [`BEAT`] ([`Watchdog::beat`], from a timer on the window thread).
//! A watchdog thread checks once a second ([`CHECK`]): when the main loop has not beaten for
//! [`THRESHOLD`], it writes "Not responding for N s." and where every thread is to system.log,
//! once per freeze, and "Responding again after N s" when the beats come back. While the input
//! thread runs, the same thread also reads its heartbeat: past the same limit it writes "Input
//! thread not responding for N s." with the stacks and the recent events, and "Input thread
//! responding again after N s", once per stall. Both stalls also go to the Window events
//! (areas "Main window" and "Input thread") and, while Timing is on, to trace.log.
//!
//! The option (Options > General > Diagnostics, off by default) takes effect at once:
//! [`Watchdog::apply`] starts or stops the thread. The thread waits on the program's
//! [`Clock`] in bounded steps and only writes; a freeze report is written once the stuck
//! thread lets other threads run (it cannot be stopped by it).
//!
//! What the report reads is behind [`Reporter`], so a test drives the real loop on a
//! `VirtualClock` with a fake; [`ProgramReporter`] is the program's: system.log, the Window
//! events, the tracer, and the Windows blocks of `gremlin_os_win::stall_report`.
//!
//! Differences from the old program, all because the program is Rust: every thread's stack is one native
//! sample per thread (the old program's were Python frames), and the low-level
//! hooks line says they run on their own threads (they always do here).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::config::{Config, Value as Setting};
use gremlin_core::error::GremlinError;
use gremlin_core::input_thread::InputThread;
use gremlin_core::notices::MainThread;
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, ThreadHandle, TimerHandle};
use gremlin_core::trace;
use gremlin_os_win::freeze_sample::WindowThreadSampler;
use gremlin_os_win::stall_report;
use gremlin_ui::window_plumbing::state as window_state;
use gremlin_ui::window_plumbing::trace::RememberValue;

/// The option's key (`log-when-not-responding`).
pub const OPTION: (&str, &str, &str) = ("global", "general", "log-when-not-responding");
/// How long without a beat counts as a freeze.
pub const THRESHOLD: Duration = Duration::from_secs(5);
/// How often the window thread beats.
pub const BEAT: Duration = Duration::from_millis(250);
/// The beat timer's thread name after `threads::PREFIX`.
const TIMER_NAME: &str = "not-responding beat";
/// The thread's name after `threads::PREFIX`.
pub const NAME: &str = "not-responding watchdog";
/// The longest [`Watchdog::stop`] waits for the thread.
pub const STOP_LIMIT: Duration = Duration::from_secs(2);
/// The window events' area for the window thread.
const AREA_MAIN: &str = "Main window";
/// The window events' area for the input thread.
const AREA_INPUT: &str = "Input thread";

/// The input thread's heartbeat.
pub trait Heartbeat: Send + Sync {
    fn is_running(&self) -> bool;
    /// Time since the latest beat (zero when not running).
    fn silent_for(&self) -> Duration;
    /// The clock's monotonic time of the latest beat.
    fn last_beat(&self) -> Option<Duration>;
}

impl<E: Send + 'static> Heartbeat for InputThread<E> {
    fn is_running(&self) -> bool {
        InputThread::is_running(self)
    }
    fn silent_for(&self) -> Duration {
        InputThread::silent_for(self)
    }
    fn last_beat(&self) -> Option<Duration> {
        InputThread::last_beat(self)
    }
}

/// Everything a report writes and reads. Called on the watchdog thread only.
pub trait Reporter: Send + Sync {
    /// A system.log warning.
    fn warn(&self, text: &str);
    /// A Window event line (`window_trace.note(area, text)`).
    fn note(&self, area: &str, text: &str);
    /// A trace.log line while Timing is on.
    fn event(&self, text: &str);
    /// "Threads: ..." and every thread's stack.
    fn thread_stacks(&self) -> String;
    /// The window thread's blocks in report order (wait chain, native stack, CPU time, windows,
    /// hooks); an empty block is left out.
    fn main_thread_blocks(&self) -> Vec<String>;
    /// The stack samples of the window thread taken so far in this freeze (Response Times,
    /// 01 S205), so a program that never answers again does not lose them; empty when there
    /// are none.
    fn freeze_samples_block(&self) -> String {
        String::new()
    }
    /// The recent events and the last known window state.
    fn recent_block(&self) -> String;
}

/// `{x:.0f}` rounds half to even.
fn secs(d: Duration) -> String {
    format!("{}", d.as_secs_f64().round_ties_even())
}

/// The main freeze line: "Not responding for N s.", and the QML debug server's note while it is
/// on (01 S220: a debugger stopped at a breakpoint holds the window thread).
pub(crate) fn freeze_text(secs: &str, note: Option<&str>) -> String {
    match note {
        Some(note) => format!("Not responding for {secs} s. {note}"),
        None => format!("Not responding for {secs} s."),
    }
}

struct Shared {
    clock: Arc<dyn Clock>,
    reporter: Arc<dyn Reporter>,
    threshold: Duration,
    /// The clock's monotonic time of the latest beat, in nanoseconds.
    last_beat: AtomicU64,
    stop: Arc<Event>,
    input: Mutex<Option<Arc<dyn Heartbeat>>>,
}

impl Shared {
    fn now(&self) -> Duration {
        self.clock.monotonic()
    }

    fn beat(&self) {
        let nanos = u64::try_from(self.now().as_nanos()).unwrap_or(u64::MAX);
        self.last_beat.store(nanos, Ordering::SeqCst);
    }

    /// Time since the main loop's latest beat.
    fn main_silent_for(&self) -> Duration {
        self.now().saturating_sub(self.last())
    }

    fn last(&self) -> Duration {
        Duration::from_nanos(self.last_beat.load(Ordering::SeqCst))
    }

    /// One check of the input thread's heartbeat; returns the new stalled-since beat time
    /// (`None` when it is responding).
    fn check_input(&self, stalled_since: Option<Duration>) -> Option<Duration> {
        let input = lock(&self.input).clone()?;
        if !input.is_running() {
            return None; // not running (or stopped meanwhile): nothing to watch
        }
        let silent = input.silent_for();
        if stalled_since.is_none() && silent >= self.threshold {
            let text = format!("Input thread not responding for {} s.", secs(silent));
            self.reporter.note(
                AREA_INPUT,
                &format!("stall began: no heartbeat for {} s", secs(silent)),
            );
            self.reporter.event(&text);
            self.reporter.warn(&format!(
                "{text} Where every thread is:\n{}\n{}",
                self.reporter.thread_stacks(),
                self.reporter.recent_block()
            ));
            return Some(self.now().saturating_sub(silent));
        }
        if let Some(since) = stalled_since {
            if silent < self.threshold {
                let beat = input.last_beat().unwrap_or_else(|| self.now());
                let took = beat.saturating_sub(since);
                let text = format!("Input thread responding again after {} s", secs(took));
                self.reporter
                    .note(AREA_INPUT, &format!("stall ended after {} s", secs(took)));
                self.reporter.event(&text);
                self.reporter.warn(&text);
                return None;
            }
        }
        stalled_since
    }

    fn check_main(&self, frozen_since: Option<Duration>) -> Option<Duration> {
        let last = self.last();
        let silent = self.now().saturating_sub(last);
        if frozen_since.is_none() && silent >= self.threshold {
            let text = freeze_text(&secs(silent), crate::qml_debug::freeze_note());
            self.reporter.note(
                AREA_MAIN,
                &format!("stall began: no main-loop tick for {} s", secs(silent)),
            );
            self.reporter.event(&text);
            let mut report = format!(
                "{text} Where every thread is:\n{}",
                self.reporter.thread_stacks()
            );
            for block in self.reporter.main_thread_blocks() {
                if !block.is_empty() {
                    report.push('\n');
                    report.push_str(&block);
                }
            }
            let samples = self.reporter.freeze_samples_block();
            if !samples.is_empty() {
                report.push('\n');
                report.push_str(&samples);
            }
            report.push('\n');
            report.push_str(&self.reporter.recent_block());
            self.reporter.warn(&report);
            return Some(last);
        }
        if let Some(since) = frozen_since {
            if silent < self.threshold {
                let took = last.saturating_sub(since);
                let text = format!("Responding again after {} s", secs(took));
                self.reporter
                    .note(AREA_MAIN, &format!("stall ended after {} s", secs(took)));
                self.reporter.event(&text);
                self.reporter.warn(&text);
                return None;
            }
        }
        frozen_since
    }

    /// The thread's loop: a check every [`CHECK`] (half the threshold when that is shorter).
    fn watch(&self) {
        let mut frozen_since = None;
        let mut input_stalled_since = None;
        let step = CHECK.min(self.threshold / 2);
        while !self.clock.wait_timeout(&self.stop, step) {
            input_stalled_since = self.check_input(input_stalled_since);
            frozen_since = self.check_main(frozen_since);
        }
    }
}

/// How often the thread checks.
pub const CHECK: Duration = Duration::from_secs(1);

/// The watchdog: made and applied on the window thread; its thread only reads and writes.
pub struct Watchdog {
    shared: Arc<Shared>,
    thread: Mutex<Option<ThreadHandle>>,
}

impl Watchdog {
    pub fn new(clock: Arc<dyn Clock>, reporter: Arc<dyn Reporter>) -> Self {
        Self::with_threshold(clock, reporter, THRESHOLD)
    }

    pub fn with_threshold(
        clock: Arc<dyn Clock>,
        reporter: Arc<dyn Reporter>,
        threshold: Duration,
    ) -> Self {
        let shared = Arc::new(Shared {
            clock,
            reporter,
            threshold,
            last_beat: AtomicU64::new(0),
            stop: Arc::new(Event::new()),
            input: Mutex::new(None),
        });
        shared.beat();
        Self {
            shared,
            thread: Mutex::new(None),
        }
    }

    /// The input thread to watch while it runs.
    pub fn watch_input(&self, input: Arc<dyn Heartbeat>) {
        *lock(&self.shared.input) = Some(input);
    }

    /// The main loop is alive: called every [`BEAT`] from a timer on the window thread.
    pub fn beat(&self) {
        self.shared.beat();
    }

    /// Time since the window thread's latest beat (the beat timer runs whatever the option
    /// says; control API `threads.list`, `program.ping`).
    pub fn main_silent_for(&self) -> Duration {
        self.shared.main_silent_for()
    }

    pub fn running(&self) -> bool {
        lock(&self.thread)
            .as_ref()
            .is_some_and(ThreadHandle::is_alive)
    }

    /// Starts the thread (nothing when it already runs). Run on the window thread.
    pub fn start(&self) {
        if self.running() {
            return;
        }
        self.shared.beat();
        self.shared.stop.clear();
        let shared = Arc::clone(&self.shared);
        match threads::start(
            NAME,
            move || shared.watch(),
            Some(threads::stop_on(&self.shared.stop)),
        ) {
            Ok(handle) => *lock(&self.thread) = Some(handle),
            Err(error) => ::log::error!(target: "system", "{error}"),
        }
    }

    /// Stops the thread, waiting at most [`STOP_LIMIT`].
    pub fn stop(&self) {
        self.shared.stop.set();
        let thread = lock(&self.thread).take();
        if let Some(handle) = thread {
            handle.wait(STOP_LIMIT);
        }
    }

    /// Starts or stops the watchdog to match the option; run on the window thread at start-up
    /// and on every settings change.
    pub fn apply(&self, config: &Config) {
        self.apply_wanted(wanted(config));
    }

    pub fn apply_wanted(&self, wanted: bool) {
        if wanted {
            self.start();
        } else {
            self.stop();
        }
    }
}

/// Whether Log When Not Responding is on (`bool(Configuration().value(*OPTION))`; off by
/// default and when unreadable).
pub fn wanted(config: &Config) -> bool {
    match config.value(OPTION.0, OPTION.1, OPTION.2) {
        Ok(Setting::Bool(on)) => on,
        Ok(Setting::Text(text)) => text.trim().eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// The program's reporter: system.log, the Window events, the tracer and Windows.
pub struct ProgramReporter {
    /// The window thread's id (`GetCurrentThreadId` on it), where the Windows blocks look.
    main_thread: u32,
    clock: Arc<dyn Clock>,
    /// Where the stall lines and the recent events go and come from.
    tracer: trace::Tracer,
    /// The Window events and the last known window state.
    windows: &'static window_state::WindowState,
}

impl ProgramReporter {
    /// Made on the window thread, over the program's tracer and window store.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self::over(clock, trace::global().clone(), window_state::global())
    }

    /// Made on the window thread, over the given tracer and window store.
    fn over(
        clock: Arc<dyn Clock>,
        tracer: trace::Tracer,
        windows: &'static window_state::WindowState,
    ) -> Self {
        Self {
            main_thread: stall_report::current_thread_id(),
            clock,
            tracer,
            windows,
        }
    }
}

/// `Last known window state:` lines, `  {k}: {v}`.
fn known_text(known: &std::collections::BTreeMap<String, RememberValue>) -> String {
    known
        .iter()
        .map(|(key, value)| {
            let shown = match value {
                RememberValue::Bool(Some(true)) => "True".to_owned(),
                RememberValue::Bool(Some(false)) => "False".to_owned(),
                RememberValue::Bool(None) => "None".to_owned(),
                RememberValue::Text(text) => text.clone(),
            };
            format!("  {key}: {shown}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The recent events and the last known window state, as plain text.
pub fn recent_text(lines: &[String], known: &str) -> String {
    let events = if lines.is_empty() {
        "(none)".to_owned()
    } else {
        lines.join("\n")
    };
    format!("Recent events:\n{events}\nLast known window state:\n{known}")
}

impl Reporter for ProgramReporter {
    fn warn(&self, text: &str) {
        ::log::warn!(target: "system", "{text}");
    }

    fn note(&self, area: &str, text: &str) {
        self.windows.note(area, text, true);
    }

    fn event(&self, text: &str) {
        if self.tracer.timing_on() {
            self.tracer.event(text);
        }
    }

    fn thread_stacks(&self) -> String {
        stall_report::thread_stacks_block()
    }

    fn main_thread_blocks(&self) -> Vec<String> {
        let names = HashMap::from([(self.main_thread, "window thread".to_owned())]);
        vec![
            stall_report::wait_chain_block(self.main_thread, &names),
            stall_report::native_stack_block(self.main_thread, 2),
            stall_report::cpu_block(self.main_thread, &*self.clock),
            stall_report::windows_block(self.main_thread),
            "Low-level hooks on the main thread: no (the keyboard and mouse hooks run on their own threads)"
                .to_owned(),
        ]
    }

    fn freeze_samples_block(&self) -> String {
        gremlin_core::trace_response::pending_freeze_text()
    }

    fn recent_block(&self) -> String {
        recent_text(
            &self.tracer.recent_lines(),
            &known_text(&self.windows.last_known()),
        )
    }
}

/// The install line's one call (`shell/program.rs`, on the window thread, after the program
/// clock and the settings exist): makes the watchdog over the program's reporter and applies the
/// option. The caller then (1) keeps the returned watchdog, (2) calls `beat()` from a repeating
/// window-thread timer every [`BEAT`], (3) calls `apply(&config)` on every settings change and
/// `stop()` at quit, and (4) hands the input thread over with `watch_input` once it exists.
pub fn install(clock: Arc<dyn Clock>, config: &Config) -> Watchdog {
    let watchdog = Watchdog::new(Arc::clone(&clock), Arc::new(ProgramReporter::new(clock)));
    watchdog.apply(config);
    watchdog
}

/// The watchdog as the program runs it (WATCHDOG-WIRE): [`install`], the window thread's
/// beat every [`BEAT`], [`Watchdog::apply`] on every settings change, the input thread's
/// heartbeat, and the stop at quit.
pub struct Wired {
    watchdog: Arc<Watchdog>,
    sampler: Arc<WindowThreadSampler>,
    config: Arc<Config>,
    timer: TimerHandle,
}

/// Installs the watchdog and wires it to the program: `beat()` runs on the window thread (a
/// timer thread only posts it, one post at a time, so a stalled window never queues beats),
/// `apply` runs there after every settings change. Run on the window thread: the timer thread
/// also samples that thread while it does not answer (Response Times, 01 S205); `program` is
/// what the samples say about the program ("version 2.0.2, commit abc").
pub fn wire(
    clock: Arc<dyn Clock>,
    config: &Arc<Config>,
    main: Arc<dyn MainThread>,
    input: Arc<dyn Heartbeat>,
    program: &str,
) -> Result<Wired, GremlinError> {
    let sampler = Arc::new(WindowThreadSampler::new(
        stall_report::current_thread_id(),
        program,
    ));
    let watchdog = Arc::new(install(clock, config));
    watchdog.watch_input(input);
    let pending = Arc::new(AtomicBool::new(false));
    let beat = {
        let (watchdog, main) = (Arc::clone(&watchdog), Arc::clone(&main));
        let sampler = Arc::clone(&sampler);
        Arc::new(move || {
            // Response Times (gripe 16): this thread's own tick says whether a gap between
            // beats is a freeze or a sleep or a starved timer.
            gremlin_core::trace_response::poster_tick();
            // While the window thread does not answer: one stack sample of it per tick (before
            // the pending check below, which holds while it is frozen).
            gremlin_core::trace_response::poster_sample(&*sampler);
            if pending.swap(true, Ordering::SeqCst) {
                return;
            }
            let (watchdog, pending) = (Arc::clone(&watchdog), Arc::clone(&pending));
            main.post(Box::new(move || {
                watchdog.beat();
                // A gap between beats is a freeze, written whatever the option says. Here
                // and not in `beat`, so the tests that call `beat` write nothing global.
                gremlin_core::trace_response::main_beat();
                pending.store(false, Ordering::SeqCst);
            }));
        })
    };
    let timer = threads::repeat(TIMER_NAME, BEAT, beat)?;
    let changed = {
        let (watchdog, config) = (Arc::clone(&watchdog), Arc::clone(config));
        Arc::new(move || {
            let (watchdog, config) = (Arc::clone(&watchdog), Arc::clone(&config));
            main.post(Box::new(move || watchdog.apply(&config)));
        })
    };
    config.use_on_change(Some(changed));
    Ok(Wired {
        watchdog,
        sampler,
        config: Arc::clone(config),
        timer,
    })
}

impl Wired {
    /// The watchdog, for the control API's health calls.
    pub fn watchdog(&self) -> Arc<Watchdog> {
        Arc::clone(&self.watchdog)
    }

    /// Quit: no more beats or settings calls, the watchdog thread stopped (bounded).
    pub fn stop(&self) {
        self.config.use_on_change(None);
        self.timer.cancel();
        self.sampler.stop();
        // A freeze that is still going on keeps its samples.
        gremlin_core::trace_response::exit_freeze();
        self.watchdog.stop();
    }
}

#[cfg(test)]
mod tests;
