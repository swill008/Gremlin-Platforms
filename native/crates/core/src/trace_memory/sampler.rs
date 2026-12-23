// SPDX-License-Identifier: GPL-3.0-only

//! The Memory row at work (S214-S218): the sampler, the event lines, the one-off reads.
//!
//! The sampler is one repeating timer on the tracer's clock ("trace-memory", so `threads.list`
//! shows it and the test clock steps it), running only while Tracing is on and Process is
//! selected. Each tick does at most one thing: the queued event lines, else the line due 30 s
//! after the last event, else (every 10 s) a line when something moved, or a full line when
//! a minute passed since the last one. The row's lock and the tracer's lock are never held
//! together, and neither is held while a source is called.

use std::sync::atomic::Ordering;
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

use super::{
    add_graphics, breakdown_rows, census_rows, changed, failed_row, graphics_per_window,
    process_text, processor_percent, window_rows, Breakdown, Data, FollowUp, GraphicsStats,
    MemoryEvent, MemoryPart, MemoryRead, MemoryRow, MemorySources, ProcessMemory, Queued,
    WindowMemory, WindowsRead, BREAKDOWN_FILES, CENSUS_TOP, CHECK, FULL, QUEUE_MAX, SETTLE, TICK,
    TOP_TYPES,
};
use crate::trace::Tracer;

/// What one tick writes.
enum Job {
    Events(Vec<Queued>),
    FollowUp(FollowUp),
    Check,
}

impl Tracer {
    fn memory_data(&self) -> MutexGuard<'_, Data> {
        self.inner.memory.data()
    }

    /// Follows Tracing and the Memory ticks (after every tick change, Tracing on or off, new
    /// sources or the census pin): the sampler runs only while Tracing is on and Process is
    /// selected, and forgets everything when it stops; the census counts only while pinned or
    /// Tracing is on and QML objects is selected (told when that changes).
    pub(crate) fn memory_sync(&self) {
        let enabled = self.enabled();
        let ticked = self.memory_ticked();
        let on = |part: MemoryPart| enabled && ticked.contains(&part);
        self.inner.memory_flag.store(
            on(MemoryPart::Process) || on(MemoryPart::Windows) || on(MemoryPart::QmlObjects),
            Ordering::Release,
        );
        let clock = self.clock();
        let tell = {
            let mut data = self.memory_data();
            let running = data.timer.as_ref().is_some_and(|t| t.is_alive());
            if on(MemoryPart::Process) && !running {
                let weak = Arc::downgrade(&self.inner);
                data.next_check = clock.monotonic() + CHECK;
                data.timer = Some(clock.call_every(
                    "trace-memory",
                    TICK,
                    Arc::new(move || {
                        if let Some(inner) = weak.upgrade() {
                            Tracer { inner }.memory_tick();
                        }
                    }),
                ));
            } else if !on(MemoryPart::Process) {
                data.forget();
            }
            let counting = data.census_pinned || on(MemoryPart::QmlObjects);
            if counting == data.census_counting {
                None
            } else {
                data.census_counting = counting;
                data.sources.census.clone().map(|census| (census, counting))
            }
        };
        if let Some((census, counting)) = tell {
            census.set_counting(counting);
        }
    }

    /// The program's sources, once at start. A new census source starts uncounted and is told.
    pub fn set_memory_sources(&self, sources: MemorySources) {
        {
            let mut data = self.memory_data();
            data.sources = sources;
            data.census_counting = false;
        }
        self.memory_sync();
    }

    /// `--qml-census`: the census counts from start-up whatever the ticks say (S218).
    pub fn set_census_pinned(&self, on: bool) {
        self.memory_data().census_pinned = on;
        self.memory_sync();
    }

    /// The Process sampler runs now.
    pub fn memory_sampling(&self) -> bool {
        self.memory_data()
            .timer
            .as_ref()
            .is_some_and(|t| t.is_alive())
    }

    /// A memory event (S215-S218). Off (Tracing off or no part that follows events selected):
    /// one atomic load. Process: queued for the sampler's next tick, and the line due after
    /// the previous event is dropped. Windows: the window lines now (window kinds, raised on
    /// the window thread). QML objects: at a window close, the types still alive.
    pub fn memory_event(&self, event: MemoryEvent, label: &str) {
        if !self.inner.memory_flag.load(Ordering::Acquire) {
            return;
        }
        let ticked = self.memory_ticked();
        if ticked.contains(&MemoryPart::Process) {
            let at = self.clock().monotonic();
            let mut data = self.memory_data();
            if data.timer.as_ref().is_some_and(|t| t.is_alive()) {
                data.follow_up = None;
                if data.queued.len() < QUEUE_MAX {
                    data.queued.push_back(Queued {
                        event,
                        label: label.to_owned(),
                        at,
                    });
                }
            }
        }
        if ticked.contains(&MemoryPart::Windows) && event.is_window_kind() {
            let rows = self.memory_window_rows();
            self.add_memory_lines(&rows);
        }
        if ticked.contains(&MemoryPart::QmlObjects) && event == MemoryEvent::WindowClosed {
            let census = self.memory_data().sources.census.clone();
            let rows = match census.map(|c| c.read(CENSUS_TOP)) {
                Some(Ok(read)) if read.counting => census_rows(label, &read),
                Some(Err(why)) => vec![failed_row("QML objects", &why)],
                _ => Vec::new(),
            };
            self.add_memory_lines(&rows);
        }
    }

    /// The window walk's lines; the walk and the screen cards read with no lock held.
    fn memory_window_rows(&self) -> Vec<MemoryRow> {
        let sources = self.memory_data().sources.clone();
        if sources.windows.is_none() {
            return Vec::new();
        }
        match self.memory_windows(TOP_TYPES) {
            Ok(read) => {
                let cards = sources
                    .process
                    .map(|p| p.screen_cards())
                    .unwrap_or_default();
                let mut rows = window_rows(&read.windows, &cards, read.took_ms);
                if let Some(figures) = self.memory_graphics(&read.windows) {
                    add_graphics(&mut rows, &figures);
                }
                rows
            }
            Err(why) => vec![failed_row("Windows", &why)],
        }
    }

    /// The window walk now, `top_types` types per window, writing no line (`perf.memory
    /// {windows}`). Window thread only.
    pub fn memory_windows(&self, top_types: usize) -> Result<WindowsRead, String> {
        let windows = self.memory_data().sources.windows.clone();
        let Some(windows) = windows else {
            return Err("The window walk is not available.".to_owned());
        };
        let clock = self.clock();
        let began = clock.monotonic();
        let list = windows.windows(top_types)?;
        let took_ms = clock.monotonic().saturating_sub(began).as_secs_f64() * 1000.0;
        Ok(WindowsRead {
            windows: list,
            took_ms,
        })
    }

    /// Qt's graphics figures for each of `windows` (S231), or `None` where the program has no
    /// graphics statistics source. Read with no lock held; window thread only.
    pub fn memory_graphics(&self, windows: &[WindowMemory]) -> Option<Vec<GraphicsStats>> {
        let source = self.memory_data().sources.graphics.clone()?;
        Some(graphics_per_window(windows, &source.stats()))
    }

    /// A read someone asked for (S214, setting 1): works while cleared and writes no line.
    /// Processor use is since the process started. Never on the window thread.
    pub fn memory_read(&self, breakdown: bool) -> MemoryRead {
        let source = self.memory_data().sources.process.clone();
        let Some(source) = source else {
            let none = "The memory counters are not available.".to_owned();
            return MemoryRead {
                process: Err(none.clone()),
                processor_percent: None,
                breakdown: breakdown.then_some(Err(none)),
            };
        };
        let process = source.process();
        MemoryRead {
            processor_percent: process
                .as_ref()
                .ok()
                .and_then(|p| processor_percent(None, p)),
            process,
            breakdown: breakdown.then(|| source.breakdown(BREAKDOWN_FILES)),
        }
    }

    /// The breakdown's lines while Breakdown is selected and Tracing is on (S217: asked for,
    /// never timed; `perf.memory {breakdown}` calls it off the window thread).
    pub fn memory_breakdown_lines(&self, b: &Breakdown) {
        if self.memory_on(MemoryPart::Breakdown) {
            self.add_memory_lines(&breakdown_rows(b));
        }
    }

    /// One sampler tick (see the module text).
    fn memory_tick(&self) {
        if !self.memory_on(MemoryPart::Process) {
            return;
        }
        let now = self.clock().monotonic();
        let (job, source, generation) = {
            let mut data = self.memory_data();
            let job = if !data.queued.is_empty() {
                Job::Events(data.queued.drain(..).collect())
            } else if let Some(follow_up) = data.follow_up.take_if(|f| now >= f.due) {
                Job::FollowUp(follow_up)
            } else if now >= data.next_check {
                data.next_check = now + CHECK;
                Job::Check
            } else {
                return;
            };
            (job, data.sources.process.clone(), data.generation)
        };
        let Some(source) = source else { return };
        let read = source.process();
        let rows = {
            let mut data = self.memory_data();
            if data.generation != generation {
                return;
            }
            match read {
                Ok(mem) => Self::memory_rows(&mut data, job, mem, now),
                Err(why) => vec![failed_row("Program", &why)],
            }
        };
        self.add_memory_lines(&rows);
    }

    /// The Process lines of one tick's job, from one read; keeps the last line's numbers and
    /// the follow-up of the last event.
    fn memory_rows(data: &mut Data, job: Job, mem: ProcessMemory, now: Duration) -> Vec<MemoryRow> {
        let named = |event: MemoryEvent, label: &str| {
            if label.is_empty() {
                event.text().to_owned()
            } else {
                format!("{}: {label}", event.text())
            }
        };
        let heads: Vec<String> = match job {
            Job::Events(mut events) => {
                let heads = events.iter().map(|q| named(q.event, &q.label)).collect();
                data.follow_up = events.pop().map(|q| FollowUp {
                    event: q.event,
                    label: q.label,
                    due: q.at + SETTLE,
                });
                heads
            }
            Job::FollowUp(f) => vec![format!("{}, after 30 s", named(f.event, &f.label))],
            Job::Check => match &data.last {
                Some((before, at)) if now.saturating_sub(*at) < FULL => {
                    if !changed(before, &mem) {
                        return Vec::new();
                    }
                    vec!["sample, changed".to_owned()]
                }
                _ => vec!["sample, every minute".to_owned()],
            },
        };
        let mut rows = Vec::new();
        for head in heads {
            let before = data.last.as_ref().map(|(b, _)| b);
            rows.push((
                "Program".to_owned(),
                process_text(&head, before, &mem),
                false,
            ));
            data.last = Some((mem.clone(), now));
        }
        rows
    }
}
