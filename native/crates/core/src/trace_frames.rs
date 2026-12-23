// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's Redraws row (01 S226) and `perf.frames` (13 S146): per window, the frames
//! drawn, the longest frame and the pages built and torn down.
//!
//! While the row is on (`Tracer::row_on(Row::Redraws)`), each window's frames are counted in
//! seconds of the clock's monotonic time. When a second in which a window drew has ended, one
//! FRAMES line is written for it (a second with no frame writes none, so an idle window writes
//! nothing), and the second is kept, numbered, for `perf.frames {after}`. A window that draws
//! more than [`LOOP_FPS`] frames in each of [`LOOP_SECONDS`] seconds in a row with no input
//! gets one warning line (a layout or binding loop); input or a calmer second starts the watch
//! again.
//!
//! The frames come from Qt's `frameSwapped` signal on the window thread
//! (`gremlin_ui::frame_counter`, connected only while the row is on: `frames_wiring`), the page
//! events from the page loader and the input from the same C++ filter. Off means off: every
//! function returns after one atomic load, and [`forget`] (the row went off) drops every kept
//! count and stops the second timer. The timer runs only while some window has a second still
//! open: a quiet second stops it, the next frame starts it again. No Windows calls.
//!
//! Lock order: the Frames lock is never held across a Tracer call; lines and stamps are made
//! after it is released.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, SystemTime};

use serde::Serialize;

use crate::clock::Clock;
use crate::sync::lock;
use crate::threads::TimerHandle;
use crate::trace::{Row, Tracer};

#[cfg(test)]
mod tests;

/// A window drawing more than this many frames a second with no input is watched [30].
pub const LOOP_FPS: u32 = 30;
/// ... and gets the loop warning after this many such seconds in a row [5].
pub const LOOP_SECONDS: u32 = 5;
/// Finished seconds kept per window for `perf.frames`.
pub const SECONDS_KEPT: usize = 120;
/// Windows kept; a further one drops the one that drew longest ago.
pub const WINDOWS_KEPT: usize = 64;
/// How often the open seconds are looked at.
const TICK: Duration = Duration::from_secs(1);
const TIMER_NAME: &str = "trace frames";

/// What `perf.frames` answers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FramesRead {
    /// The Redraws row is on (Tracing on and the row selected).
    pub measuring: bool,
    /// The newest second's number: the next call's `after`.
    pub next: u64,
    pub windows: Vec<WindowFrames>,
}

/// One window's counts since the row went on, and its finished seconds after the number asked.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WindowFrames {
    pub window: String,
    pub frames: u64,
    pub longest_ms: f64,
    pub pages_built: u32,
    pub pages_torn_down: u32,
    pub seconds: Vec<SecondFrames>,
}

/// One finished second in which the window drew.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SecondFrames {
    /// Its number (counted over every window, from 1; never reset while the program runs).
    pub n: u64,
    /// The stamp of its first frame, `HH:MM:SS.mmm` in the tracer's time zone.
    pub at: String,
    pub frames: u32,
    pub longest_ms: f64,
}

/// A second still being counted.
struct Open {
    sec: u64,
    wall: SystemTime,
    frames: u32,
    longest_ms: f64,
}

/// A finished second as kept (its stamp is made when read).
#[derive(Clone, Copy)]
struct Kept {
    n: u64,
    wall: SystemTime,
    frames: u32,
    longest_ms: f64,
}

#[derive(Default)]
struct Window {
    frames: u64,
    longest_ms: f64,
    pages_built: u32,
    pages_torn_down: u32,
    open: Option<Open>,
    /// Pages built and torn down since this window's last FRAMES line.
    line_built: u32,
    line_torn: u32,
    /// The second in which input was last seen.
    input_sec: Option<u64>,
    /// The loop watch: busy seconds in a row, the last one, their frames, warned.
    busy_run: u32,
    busy_last: u64,
    busy_frames: u64,
    warned: bool,
    kept: VecDeque<Kept>,
    /// When it last drew or had a page event (the oldest goes past [`WINDOWS_KEPT`]).
    touched: u64,
}

#[derive(Default)]
struct State {
    windows: BTreeMap<String, Window>,
    timer: Option<TimerHandle>,
    touches: u64,
}

/// A line to write once the lock is released: (window, detail, warning).
type RowLine = (String, String, bool);

struct Inner {
    tracer: Tracer,
    clock: Arc<dyn Clock>,
    /// The last second number given out.
    given: AtomicU64,
    state: Mutex<State>,
}

/// The Redraws counts of one tracer: the program's is [`global`]; tests make their own.
#[derive(Clone)]
pub struct Frames {
    inner: Arc<Inner>,
}

static GLOBAL: OnceLock<Frames> = OnceLock::new();

/// The program's counts, on the program's tracer (`trace::global()`).
pub fn global() -> &'static Frames {
    GLOBAL.get_or_init(|| Frames::new(crate::trace::global().clone()))
}

/// One frame of `window`, `frame_ms` long (window thread; from the C++ `frameSwapped` hook).
pub fn frame(window: &str, frame_ms: f64) {
    global().frame(window, frame_ms);
}

/// A page of `window` was built (`built`) or torn down (the page loader).
pub fn page_event(window: &str, page: &str, built: bool) {
    global().page_event(window, page, built);
}

/// Input reached `window`: its loop watch starts again.
pub fn input_seen(window: &str) {
    global().input_seen(window);
}

/// `perf.frames {window?, after?}`.
pub fn counts(window: Option<&str>, after: Option<u64>) -> FramesRead {
    global().counts(window, after)
}

/// The row went off: every kept count goes and the second timer stops.
pub fn forget() {
    global().forget();
}

impl Frames {
    pub fn new(tracer: Tracer) -> Self {
        let clock = tracer.clock();
        Self {
            inner: Arc::new(Inner {
                tracer,
                clock,
                given: AtomicU64::new(0),
                state: Mutex::new(State::default()),
            }),
        }
    }

    fn on(&self) -> bool {
        self.inner.tracer.row_on(Row::Redraws)
    }

    /// See [`frame`].
    pub fn frame(&self, window: &str, frame_ms: f64) {
        if !self.on() {
            return;
        }
        let ms = if frame_ms.is_finite() && frame_ms > 0.0 {
            frame_ms
        } else {
            0.0
        };
        let sec = self.inner.clock.monotonic().as_secs();
        let wall = self.inner.clock.now();
        let mut rows = Vec::new();
        {
            let mut s = lock(&self.inner.state);
            let Some(w) = s.window(window) else {
                return;
            };
            if w.open.as_ref().is_some_and(|open| open.sec != sec) {
                rows = self.finish(window, w);
            }
            let open = w.open.get_or_insert(Open {
                sec,
                wall,
                frames: 0,
                longest_ms: 0.0,
            });
            open.frames = open.frames.saturating_add(1);
            open.longest_ms = open.longest_ms.max(ms);
            w.frames = w.frames.saturating_add(1);
            w.longest_ms = w.longest_ms.max(ms);
            self.keep_timer(&mut s);
        }
        self.write(rows);
    }

    /// See [`page_event`]. The page's name is not kept: the counts are per window.
    pub fn page_event(&self, window: &str, _page: &str, built: bool) {
        if !self.on() {
            return;
        }
        let mut s = lock(&self.inner.state);
        let Some(w) = s.window(window) else {
            return;
        };
        if built {
            w.pages_built = w.pages_built.saturating_add(1);
            w.line_built = w.line_built.saturating_add(1);
        } else {
            w.pages_torn_down = w.pages_torn_down.saturating_add(1);
            w.line_torn = w.line_torn.saturating_add(1);
        }
    }

    /// See [`input_seen`]. A window not counted yet has no watch to start again.
    pub fn input_seen(&self, window: &str) {
        if !self.on() {
            return;
        }
        let sec = self.inner.clock.monotonic().as_secs();
        let mut s = lock(&self.inner.state);
        if let Some(w) = s.windows.get_mut(window) {
            w.input_sec = Some(sec);
            w.busy_run = 0;
            w.busy_frames = 0;
            w.warned = false;
        }
    }

    /// See [`counts`]. The seconds that have ended are finished first (their lines written);
    /// `window` matches a window's name in any case; a name not counted gives no window.
    pub fn counts(&self, window: Option<&str>, after: Option<u64>) -> FramesRead {
        if !self.on() {
            return FramesRead {
                measuring: false,
                next: self.inner.given.load(Ordering::Acquire),
                windows: Vec::new(),
            };
        }
        let rows = self.finish_ended();
        self.write(rows);
        let after = after.unwrap_or(0);
        let wanted = window.map(str::to_lowercase);
        // Copied out under the lock; the stamps are made after it.
        let copied: Vec<(WindowFrames, Vec<Kept>)> = {
            let s = lock(&self.inner.state);
            s.windows
                .iter()
                .filter(|(name, _)| wanted.as_ref().is_none_or(|w| name.to_lowercase() == *w))
                .map(|(name, w)| {
                    let totals = WindowFrames {
                        window: name.clone(),
                        frames: w.frames,
                        longest_ms: w.longest_ms,
                        pages_built: w.pages_built,
                        pages_torn_down: w.pages_torn_down,
                        seconds: Vec::new(),
                    };
                    let kept = w.kept.iter().filter(|k| k.n > after).copied().collect();
                    (totals, kept)
                })
                .collect()
        };
        let next = self.inner.given.load(Ordering::Acquire);
        let windows = copied
            .into_iter()
            .map(|(mut w, kept)| {
                w.seconds = kept
                    .into_iter()
                    .map(|k| SecondFrames {
                        n: k.n,
                        at: self.inner.tracer.stamp_text(k.wall),
                        frames: k.frames,
                        longest_ms: k.longest_ms,
                    })
                    .collect();
                w
            })
            .collect();
        FramesRead {
            measuring: true,
            next,
            windows,
        }
    }

    /// See [`forget`].
    pub fn forget(&self) {
        let timer = {
            let mut s = lock(&self.inner.state);
            s.windows.clear();
            s.touches = 0;
            s.timer.take()
        };
        if let Some(timer) = timer {
            timer.cancel();
        }
    }

    /// The second timer is running (tests).
    #[cfg(test)]
    fn timer_running(&self) -> bool {
        lock(&self.inner.state)
            .timer
            .as_ref()
            .is_some_and(TimerHandle::is_alive)
    }

    /// Starts the second timer when none runs (the Frames lock is held: `s`).
    fn keep_timer(&self, s: &mut State) {
        if s.timer.as_ref().is_some_and(TimerHandle::is_alive) {
            return;
        }
        let me: Weak<Inner> = Arc::downgrade(&self.inner);
        s.timer = Some(self.inner.clock.call_every(
            TIMER_NAME,
            TICK,
            Arc::new(move || {
                if let Some(inner) = me.upgrade() {
                    Frames { inner }.tick();
                }
            }),
        ));
    }

    /// The timer's look: the ended seconds are finished; with none still open the timer stops.
    /// Found off, everything is forgotten.
    fn tick(&self) {
        if !self.on() {
            self.forget();
            return;
        }
        let rows = self.finish_ended();
        let idle = {
            let mut s = lock(&self.inner.state);
            let idle = s.windows.values().all(|w| w.open.is_none());
            if idle {
                s.timer.take()
            } else {
                None
            }
        };
        if let Some(timer) = idle {
            timer.cancel();
        }
        self.write(rows);
    }

    /// Finishes every window's open second that has ended.
    fn finish_ended(&self) -> Vec<RowLine> {
        let sec = self.inner.clock.monotonic().as_secs();
        let mut rows = Vec::new();
        let mut s = lock(&self.inner.state);
        for (name, w) in &mut s.windows {
            if w.open.as_ref().is_some_and(|open| open.sec < sec) {
                rows.extend(self.finish(name, w));
            }
        }
        rows
    }

    /// Ends `w`'s open second: keeps it, numbered, and gives its FRAMES line and, when the
    /// loop watch reaches [`LOOP_SECONDS`], the warning (none without an open second). The
    /// Frames lock is held.
    fn finish(&self, name: &str, w: &mut Window) -> Vec<RowLine> {
        let Some(open) = w.open.take() else {
            return Vec::new();
        };
        let n = self.inner.given.fetch_add(1, Ordering::AcqRel) + 1;
        let mut rows = vec![(
            name.to_owned(),
            frames_line(open.frames, open.longest_ms, w.line_built, w.line_torn),
            false,
        )];
        w.line_built = 0;
        w.line_torn = 0;
        let busy = open.frames > LOOP_FPS && w.input_sec != Some(open.sec);
        if busy {
            if w.busy_run > 0 && w.busy_last + 1 == open.sec {
                w.busy_run += 1;
                w.busy_frames += u64::from(open.frames);
            } else {
                w.busy_run = 1;
                w.busy_frames = u64::from(open.frames);
                w.warned = false;
            }
            w.busy_last = open.sec;
            if w.busy_run >= LOOP_SECONDS && !w.warned {
                w.warned = true;
                let fps = w.busy_frames / u64::from(w.busy_run);
                rows.push((name.to_owned(), loop_line(fps, w.busy_run), true));
            }
        } else {
            w.busy_run = 0;
            w.busy_frames = 0;
            w.warned = false;
        }
        w.kept.push_back(Kept {
            n,
            wall: open.wall,
            frames: open.frames,
            longest_ms: open.longest_ms,
        });
        while w.kept.len() > SECONDS_KEPT {
            w.kept.pop_front();
        }
        rows
    }

    fn write(&self, rows: Vec<RowLine>) {
        for (window, detail, warning) in rows {
            self.inner
                .tracer
                .row_line(Row::Redraws, &window, &detail, warning);
        }
    }
}

impl State {
    /// The window's counts, made when new (dropping the one touched longest ago past
    /// [`WINDOWS_KEPT`]); touched now. Always `Some`.
    fn window(&mut self, name: &str) -> Option<&mut Window> {
        self.touches += 1;
        let touches = self.touches;
        if !self.windows.contains_key(name) {
            if self.windows.len() >= WINDOWS_KEPT {
                let oldest = self
                    .windows
                    .iter()
                    .min_by_key(|(_, w)| w.touched)
                    .map(|(n, _)| n.clone());
                if let Some(oldest) = oldest {
                    self.windows.remove(&oldest);
                }
            }
            self.windows.insert(name.to_owned(), Window::default());
        }
        let w = self.windows.get_mut(name)?;
        w.touched = touches;
        Some(w)
    }
}

/// A second's FRAMES detail: `57 frames · longest 21.4 ms · pages built 1 · torn down 0`.
pub fn frames_line(frames: u32, longest_ms: f64, built: u32, torn: u32) -> String {
    let word = if frames == 1 { "frame" } else { "frames" };
    format!("{frames} {word} · longest {longest_ms:.1} ms · pages built {built} · torn down {torn}")
}

/// The loop warning's detail.
pub fn loop_line(fps: u64, seconds: u32) -> String {
    format!(
        "drawing without input: {fps} frames a second for {seconds} s (a layout or binding loop?)"
    )
}
