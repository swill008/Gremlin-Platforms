// SPDX-License-Identifier: GPL-3.0-only

//! Timing probes (Python `gremlin/trace_timing.py`, 01 S179): input delay per hop,
//! summarised as TIMING lines in `trace.log`.
//!
//! Active only while Tracing is on and the Timing row is ticked ([`Tracer::timing_on`]).
//! Off, each hop costs one atomic load. No per-event lines: one summary line every
//! [`INTERVAL`] while there were events (and at Tracing off), plus one stall line per
//! episode when the queue wait passes [`STALL_MS`]. Nothing here panics into the input
//! path (S151).
//!
//! Stamps (nanoseconds from [`counter`]): t0 driver receive, t1 emitted (both carried as
//! `Event::t_rx`), t2 dispatch start, t3 wiring start, t4 actions done, t5 first output
//! write. The hops are called from the pump (stamp), the wiring's `process_event`
//! (dispatch, begin, end) and the output module's trace tap (output).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::clock::{Clock, SystemClock};
use crate::event::Event;
use crate::sync::lock;
use crate::threads::TimerHandle;
use crate::trace::Tracer;

/// Between summary lines.
pub const INTERVAL: Duration = Duration::from_secs(10);
/// A queue wait above this (ms) is a stall.
pub const STALL_MS: f64 = 50.0;
/// Samples kept per hop and interval; beyond it samples are replaced.
pub const MAX_SAMPLES: usize = 20000;

/// "queue wait" (t1 to t2) is split: "waited behind earlier events" is the part while the
/// input thread was still handling earlier events, "hand-over" the rest. The stall line
/// still reports the total.
pub const HOPS: [&str; 6] = [
    "driver to emit",
    "waited behind earlier events",
    "hand-over",
    "gate to wiring",
    "actions",
    "end to end",
];

/// Nanoseconds on a clock that only goes forward, from an arbitrary origin an hour before
/// the first call (Python `time.perf_counter_ns`).
pub fn counter() -> u64 {
    const ORIGIN_NS: u64 = 3_600_000_000_000;
    static START: OnceLock<Duration> = OnceLock::new();
    let now = SystemClock.monotonic();
    let start = *START.get_or_init(|| now);
    let nanos = now.saturating_sub(start).as_nanos();
    ORIGIN_NS.saturating_add(u64::try_from(nanos).unwrap_or(u64::MAX / 2))
}

/// When the driver's call arrived (t0) and the event was emitted (t1), in [`counter`] ns.
#[derive(Clone, Copy, Debug)]
pub struct RxStamp(pub u64, pub u64);

/// What the CPU figure of the summary needs: the CPU seconds used so far by the thread that
/// handles input (`which`, "input" or "main") and by the whole program (the program
/// supplies it; none, no figure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuReading {
    /// "main" or "input".
    pub which: &'static str,
    pub thread_s: f64,
    pub process_s: f64,
}

/// Reads the CPU figures of the calling thread and the program.
pub type CpuReader = Arc<dyn Fn() -> Option<CpuReading> + Send + Sync>;

struct Stall {
    max: f64,
    held: u64,
    first: std::time::SystemTime,
    why: Option<String>,
}

struct Phase {
    name: String,
    start: u64,
    end: Option<u64>,
}

#[derive(Default)]
struct Data {
    samples: HashMap<&'static str, Vec<f64>>,
    counts: HashMap<&'static str, usize>,
    max: HashMap<&'static str, f64>,
    events: u64,
    devices: HashSet<String>,
    stall: Option<Stall>,
    /// When the previous event's handling ended (t4).
    prev_end: Option<u64>,
    timer: Option<TimerHandle>,
    /// Wall ns, thread CPU s, process CPU s at the last summary.
    mark: Option<(u64, f64, f64)>,
    /// Run start and stop work on the input thread; an event queued meanwhile waits for it,
    /// which the stall line says.
    phases: Vec<Phase>,
    cpu: Option<CpuReader>,
}

/// The state of the probes; one per [`Tracer`].
#[derive(Default)]
pub(crate) struct Timing {
    data: Mutex<Data>,
}

/// The event being handled on this thread: (rx stamp, t2, t3, output done).
#[derive(Default)]
struct Current {
    rx: Option<RxStamp>,
    t2: Option<u64>,
    t3: Option<u64>,
    out_done: bool,
}

thread_local! {
    static CURRENT: RefCell<Option<Current>> = const { RefCell::new(None) };
}

impl Data {
    fn reset(&mut self) {
        self.samples.clear();
        self.counts.clear();
        self.max.clear();
        self.devices.clear();
        self.events = 0;
        self.stall = None;
        self.mark = None;
        self.prev_end = None;
        self.phases.clear();
    }

    fn record(&mut self, hop: &'static str, ms: f64) {
        let list = self.samples.entry(hop).or_default();
        let n = self.counts.get(&hop).copied().unwrap_or(0);
        if list.len() < MAX_SAMPLES {
            list.push(ms);
        } else {
            list[n % MAX_SAMPLES] = ms;
        }
        self.counts.insert(hop, n + 1);
        if ms > self.max.get(&hop).copied().unwrap_or(-1.0) {
            self.max.insert(hop, ms);
        }
    }

    fn phase_for(&self, t1: u64, t2: u64) -> Option<String> {
        self.phases
            .iter()
            .rev()
            .find(|p| t1 < p.end.unwrap_or(t2) && t2 > p.start)
            .map(|p| p.name.clone())
    }

    /// The stall bookkeeping of one event; the finished episode's line text, if one ended.
    fn stall_step(
        &mut self,
        wait: f64,
        why: Option<String>,
        now: std::time::SystemTime,
    ) -> Option<Stall> {
        if wait > STALL_MS {
            let stall = self.stall.get_or_insert_with(|| Stall {
                max: wait,
                held: 0,
                first: now - Duration::from_secs_f64(wait / 1000.0),
                why: None,
            });
            if stall.why.is_none() {
                stall.why = why;
            }
            stall.held += 1;
            stall.max = stall.max.max(wait);
            None
        } else {
            self.stall.take()
        }
    }

    fn clear_samples(&mut self) {
        self.samples.clear();
        self.counts.clear();
        self.max.clear();
        self.devices.clear();
    }
}

/// Nearest-rank percentile of a non-empty list.
pub fn percentile(values: &[f64], p: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    }
}

/// `1234567` as `1,234,567`.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Python `f"{v:,.0f}"`.
fn grouped(v: f64) -> String {
    let rounded = format!("{v:.0}");
    let (sign, digits) = rounded
        .strip_prefix('-')
        .map_or(("", rounded.as_str()), |d| ("-", d));
    format!("{sign}{}", thousands(digits.parse().unwrap_or(0)))
}

/// A figure of the summary: two decimals below 10, one below 100, else grouped whole.
pub fn num(v: f64) -> String {
    if v < 10.0 {
        format!("{v:.2}")
    } else if v < 100.0 {
        format!("{v:.1}")
    } else {
        grouped(v)
    }
}

/// The hops' part of a summary line, from the samples and maxima.
fn hop_parts(data: &Data) -> Vec<String> {
    HOPS.iter()
        .filter_map(|hop| {
            let v = data.samples.get(hop).filter(|v| !v.is_empty())?;
            Some(format!(
                "{hop} median {} ms p95 {} p99 {} max {}",
                num(median(v)),
                num(percentile(v, 95.0)),
                num(percentile(v, 99.0)),
                num(data.max.get(hop).copied().unwrap_or(0.0)),
            ))
        })
        .collect()
}

/// The text of a summary line (without the CPU part) from per-hop samples; exposed for the
/// golden test against Python.
#[cfg(test)]
pub fn summary_text(
    date: &str,
    events: u64,
    devices: usize,
    samples: &[(&'static str, Vec<f64>)],
) -> String {
    let mut data = Data::default();
    for (hop, values) in samples {
        for v in values {
            data.record(hop, *v);
        }
    }
    let mut text = format!(
        "{date} {} s: {} events ({devices} devices)",
        INTERVAL.as_secs(),
        thousands(events)
    );
    for part in hop_parts(&data) {
        text.push_str(" · ");
        text.push_str(&part);
    }
    text
}

fn stall_text(tracer: &Tracer, s: &Stall) -> String {
    let why = s
        .why
        .as_ref()
        .map_or(String::new(), |w| format!("; waited for {w}"));
    format!(
        "queue wait {} ms (events held: {}; first held at {}{why})",
        grouped(s.max),
        thousands(s.held),
        tracer.stamp_text(s.first),
    )
}

impl Tracer {
    fn timing_data(&self) -> std::sync::MutexGuard<'_, Data> {
        lock(&self.inner.timing.data)
    }

    /// The CPU figures for the summary line's end come from here (none: no figure).
    pub fn set_timing_cpu(&self, reader: Option<CpuReader>) {
        self.timing_data().cpu = reader;
    }

    /// Timing is on: Tracing on and the Timing row ticked (one atomic load).
    pub fn timing_fast(&self) -> bool {
        self.inner.timing_flag.load(Ordering::Acquire)
    }

    /// Sets `event.t_rx` (t0 the driver's call, t1 now) while Timing is on.
    pub fn timing_stamp(&self, event: &mut Event, t0: u64) {
        if self.timing_fast() {
            event.t_rx = Some(RxStamp(t0, counter()));
        }
    }

    /// Follows the Tracing and Timing ticks: starts clean when it turns on, cancels the
    /// summary timer when it turns off. Called by the tracer after each change.
    pub(crate) fn timing_sync(&self) {
        let new = self.timing_on();
        let was = self.inner.timing_flag.swap(new, Ordering::AcqRel);
        if was && !new {
            self.timing_flush();
            let timer = self.timing_data().timer.take();
            if let Some(timer) = timer {
                timer.cancel();
            }
        } else if new && !was {
            self.timing_data().reset();
        }
    }

    /// A Run start ("Run start") or stop ("Run stop") begins on the input thread.
    pub fn timing_phase_begin(&self, name: &str) {
        if !self.timing_fast() {
            return;
        }
        let mut data = self.timing_data();
        data.phases.push(Phase {
            name: name.to_owned(),
            start: counter(),
            end: None,
        });
        let extra = data.phases.len().saturating_sub(8);
        data.phases.drain(..extra);
    }

    pub fn timing_phase_end(&self) {
        if !self.timing_fast() {
            return;
        }
        let mut data = self.timing_data();
        if let Some(open) = data.phases.iter_mut().rev().find(|p| p.end.is_none()) {
            open.end = Some(counter());
        }
    }

    /// Dispatch start (t2): driver to emit, the two queue-wait hops, stall episodes.
    pub fn timing_dispatch(&self, event: &Event) {
        if !self.timing_fast() {
            return;
        }
        let t2 = counter();
        CURRENT.with(|c| {
            *c.borrow_mut() = Some(Current {
                rx: event.t_rx,
                t2: Some(t2),
                t3: None,
                out_done: false,
            });
        });
        let Some(RxStamp(t0, t1)) = event.t_rx else {
            return;
        };
        let wait = t2.saturating_sub(t1) as f64 / 1e6;
        let now = self.clock().now();
        let ended = {
            let mut data = self.timing_data();
            data.record("driver to emit", t1.saturating_sub(t0) as f64 / 1e6);
            let behind = data
                .prev_end
                .map_or(0.0, |end| end.min(t2).saturating_sub(t1) as f64 / 1e6);
            data.record("waited behind earlier events", behind);
            data.record("hand-over", (wait - behind).max(0.0));
            data.events += 1;
            data.devices.insert(event.device_guid.clone());
            let why = data.phase_for(t1, t2);
            data.stall_step(wait, why, now)
        };
        if let Some(stall) = ended {
            self.timing_write(&stall_text(self, &stall), true);
        }
        self.timing_arm();
    }

    /// Wiring start (t3): gate to wiring.
    pub fn timing_begin(&self, event: &Event) {
        if !self.timing_fast() {
            return;
        }
        let t3 = counter();
        let gate = CURRENT.with(|c| {
            let mut slot = c.borrow_mut();
            let cur = slot.get_or_insert_with(|| Current {
                rx: event.t_rx,
                ..Current::default()
            });
            cur.t3 = Some(t3);
            cur.t2
        });
        if let Some(t2) = gate {
            self.timing_data()
                .record("gate to wiring", t3.saturating_sub(t2) as f64 / 1e6);
        }
    }

    /// Actions done (t4): actions.
    pub fn timing_end(&self) {
        if !self.timing_fast() {
            return;
        }
        let started = CURRENT.with(|c| c.borrow_mut().as_mut().and_then(|cur| cur.t3.take()));
        let Some(t3) = started else { return };
        let t4 = counter();
        let mut data = self.timing_data();
        data.record("actions", t4.saturating_sub(t3) as f64 / 1e6);
        data.prev_end = Some(t4);
    }

    /// First output write (t5): end to end, once per event.
    pub fn timing_output(&self) {
        if !self.timing_fast() {
            return;
        }
        let t0 = CURRENT.with(|c| {
            let mut slot = c.borrow_mut();
            let cur = slot.as_mut()?;
            if cur.out_done {
                return None;
            }
            let RxStamp(t0, _) = cur.rx?;
            cur.out_done = true;
            Some(t0)
        });
        if let Some(t0) = t0 {
            let t5 = counter();
            self.timing_data()
                .record("end to end", t5.saturating_sub(t0) as f64 / 1e6);
        }
    }

    fn timing_write(&self, text: &str, warning: bool) {
        self.timing(text, warning);
    }

    /// The CPU reading, the reader called with the timing lock free (it is outside code).
    fn timing_cpu_read(&self) -> Option<CpuReading> {
        let reader = self.timing_data().cpu.clone();
        reader.and_then(|read| read())
    }

    fn timing_cpu_text(data: &mut Data, reading: Option<CpuReading>) -> String {
        let now_ns = counter();
        let mark = data.mark;
        if let Some(r) = reading {
            data.mark = Some((now_ns, r.thread_s, r.process_s));
        }
        let (Some(r), Some((then, thread_then, process_then))) = (reading, mark) else {
            return String::new();
        };
        let wall = now_ns.saturating_sub(then) as f64 / 1e9;
        if wall <= 0.0 {
            return String::new();
        }
        let cpu = 100.0 * (r.thread_s - thread_then) / wall;
        let proc = 100.0 * (r.process_s - process_then) / wall;
        format!(" · CPU {} {cpu:.0} % · process {proc:.0} %", r.which)
    }

    /// The summary line text for the samples so far (then cleared), or none.
    pub fn timing_summary(&self) -> Option<String> {
        // Read only when a line will be written (as before the reader left the lock).
        let counted = self.timing_data().events > 0;
        let reading = if counted {
            self.timing_cpu_read()
        } else {
            None
        };
        // The tracer's state lock is never taken under the timing lock.
        let date = self.day_text();
        let (stall, line) = {
            let mut data = self.timing_data();
            let stall = data.stall.take();
            if data.events == 0 {
                // Hops without a counted event are not reported (no stale figures).
                data.clear_samples();
                (stall, None)
            } else {
                let parts = hop_parts(&data);
                let (n, d) = (data.events, data.devices.len());
                data.clear_samples();
                data.events = 0;
                let cpu = Self::timing_cpu_text(&mut data, reading);
                let mut text = format!(
                    "{date} {} s: {} events ({d} devices)",
                    INTERVAL.as_secs(),
                    thousands(n)
                );
                for part in parts {
                    text.push_str(" · ");
                    text.push_str(&part);
                }
                text.push_str(&cpu);
                (stall, Some(text))
            }
        };
        if let Some(stall) = stall {
            self.timing_write(&stall_text(self, &stall), true);
        }
        line
    }

    /// Writes the summary now (interval tick, Tracing off).
    pub fn timing_flush(&self) {
        if let Some(text) = self.timing_summary() {
            self.timing_write(&text, false);
        }
    }

    /// Starts the interval timer on the tracer's clock; one for the whole life, never a new
    /// thread per call. Tracing owns it (it flushes at Tracing off).
    fn timing_arm(&self) {
        if self.timing_data().timer.is_some() {
            return;
        }
        let mark = self
            .timing_cpu_read()
            .map(|r| (counter(), r.thread_s, r.process_s));
        self.timing_data().mark = mark;
        let weak = Arc::downgrade(&self.inner);
        let timer = self.clock().call_every(
            "trace-timing",
            INTERVAL,
            Arc::new(move || {
                if let Some(inner) = weak.upgrade() {
                    let tracer = Tracer { inner };
                    if tracer.timing_fast() {
                        tracer.timing_flush();
                    }
                }
            }),
        );
        self.timing_data().timer = Some(timer);
    }
}

#[cfg(test)]
mod tests;
