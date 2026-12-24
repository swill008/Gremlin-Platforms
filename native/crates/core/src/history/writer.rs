// SPDX-License-Identifier: GPL-3.0-only

//! The writer: handling the queue, `flush`, the writer thread, `append`, and the hooks the
//! tests use to drive it.

use super::*;

impl History {
    // ---- writing -----------------------------------------------------------------

    /// One item, written; a work item that panics is a log line (`_handle`).
    pub(super) fn handle_item(&self, item: Item) {
        match item {
            Item::Work(work) => {
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self)));
                if run.is_err() {
                    log::error!("History: could not record a change");
                }
            }
            Item::Entry(e) => self.append(&e),
        }
    }

    /// The handle lock, waiting up to `timeout` in turn (oldest waiter first); `Some(true)` when
    /// taken now, `Some(false)` when this thread held it already (a re-entry), `None` on timeout.
    pub(super) fn take_handle(&self, timeout: Duration) -> Option<bool> {
        let me = std::thread::current().id();
        let mut state = lock(&self.handle);
        if state.owner == Some(me) {
            return Some(false);
        }
        let ticket = state.next;
        state.next = state.next.wrapping_add(1);
        state.waiting.push_back(ticket);
        let (mut state, _) = self
            .handle_free
            .wait_timeout_while(state, timeout, |h| {
                h.owner.is_some() || h.waiting.front() != Some(&ticket)
            })
            .unwrap_or_else(PoisonError::into_inner);
        let mine = state.owner.is_none() && state.waiting.front() == Some(&ticket);
        state.waiting.retain(|t| *t != ticket);
        if !mine {
            // Given up: the next in line may be first now.
            self.handle_free.notify_all();
            return None;
        }
        state.owner = Some(me);
        Some(true)
    }

    pub(super) fn release_handle(&self, taken: bool) {
        if taken {
            lock(&self.handle).owner = None;
            // All: only the oldest waiter may take it.
            self.handle_free.notify_all();
        }
    }

    /// Writes one queued item, if there is one; false when the queue was empty.
    pub(super) fn write_next(&self) -> bool {
        let item = {
            let mut q = lock(&self.queue);
            match q.items.pop_front() {
                Some(i) => {
                    q.popped += 1;
                    i
                }
                None => return false,
            }
        };
        self.handle_item(item);
        let mut q = lock(&self.queue);
        q.unfinished = q.unfinished.saturating_sub(1);
        if q.unfinished == 0 {
            self.all_done.notify_all();
        }
        true
    }

    /// Writes what was queued when it was called, now, on this thread, taking turns with a
    /// running writer (at quit, in tests, before a read that needs it); what is queued after is
    /// the writer's. Bounded twice (S24): each turn waits at most [`SETTLE`] for the writer's one
    /// item, and the whole call lasts at most [`SETTLE`] for each item it found, up to
    /// [`FLUSH_CAP`], so a writer stuck on one item, or one that is kept supplied, never holds up
    /// quit or the Qt thread. False when it gave up: the writer writes the rest.
    pub fn flush(&self) -> bool {
        let (mark, found) = {
            let q = lock(&self.queue);
            (q.pushed, q.unfinished.max(1))
        };
        let found = u32::try_from(found).unwrap_or(u32::MAX);
        // Real time: the waits below are real, whatever clock History runs on.
        let real = crate::clock::SystemClock;
        let deadline = real.monotonic() + SETTLE.saturating_mul(found).min(FLUSH_CAP);
        loop {
            let left = deadline.saturating_sub(real.monotonic());
            let Some(guard) = self.take_handle(left.min(SETTLE)) else {
                log::warn!("History: the writer is still busy; not waiting for it");
                return false;
            };
            // Under the handle: an item taken out is written. The marked items are out once
            // `popped` reaches the mark (they leave the queue first in, first out).
            let done = lock(&self.queue).popped >= mark;
            let more = !done && self.write_next();
            let done = done || lock(&self.queue).popped >= mark;
            self.release_handle(guard);
            if done || !more {
                return true;
            }
            if real.monotonic() >= deadline {
                log::warn!("History: the flush ran out of time; the writer has the rest");
                return false;
            }
        }
    }

    /// Before reading: what is queued gets written. While the writer runs it does
    /// that and this waits for it (bounded); with no writer it is written here.
    pub(super) fn settle(&self) {
        let writer = lock(&self.writer).clone();
        let own = *lock(&self.writer_thread) == Some(std::thread::current().id());
        match writer {
            Some(w) if w.is_alive() && !own => {
                let q = lock(&self.queue);
                let (_q, timed_out) = self
                    .all_done
                    .wait_timeout_while(q, SETTLE, |q| q.unfinished > 0)
                    .unwrap_or_else(PoisonError::into_inner);
                if timed_out.timed_out() {
                    log::warn!("History: the writer is busy; listing what is written");
                }
            }
            _ => {
                self.flush();
            }
        }
    }

    /// Starts the writer thread when there is none (`_wake_writer`). A store made by
    /// [`History::new`] has none: its queue is written by `flush` and the reads.
    pub(super) fn wake_writer(&self) {
        let Some(me) = self.me.upgrade() else {
            return;
        };
        let mut writer = lock(&self.writer);
        if writer.as_ref().is_some_and(ThreadHandle::is_alive) {
            return;
        }
        self.stop.clear();
        let stop = threads::stop_on(&self.stop);
        let wake = {
            let this = Arc::clone(&me);
            Box::new(move || {
                let _g = lock(&this.queue);
                this.not_empty.notify_all();
            })
        };
        let stop_and_wake: threads::StopFn = Box::new(move || {
            stop();
            wake();
        });
        match threads::start("History", move || me.run_writer(), Some(stop_and_wake)) {
            Ok(handle) => *writer = Some(handle),
            Err(e) => log::warn!("History: could not start the writer: {e}"),
        }
    }

    /// The writer thread's loop (`_run`): the limits once, then the queue until
    /// nothing more comes.
    pub(super) fn run_writer(&self) {
        *lock(&self.writer_thread) = Some(std::thread::current().id());
        self.prune_once();
        loop {
            let wait = if self.stop.is_set() {
                Duration::from_millis(50)
            } else {
                IDLE
            };
            if !self.wait_for_item(wait) {
                // Nothing more came: end. Decided under the lock a new writer is
                // started with, so an entry queued now is not left behind.
                let mut writer = lock(&self.writer);
                if lock(&self.queue).items.is_empty() {
                    *lock(&self.writer_thread) = None;
                    *writer = None;
                    return;
                }
                continue;
            }
            // Taken only under the handle lock, as flush() does: an item is never
            // held here while flush() writes later ones first (AUD-THREADS-06).
            let Some(guard) = self.take_handle(SETTLE) else {
                continue;
            };
            self.write_next();
            self.release_handle(guard);
        }
    }

    /// True once something is queued (left there), false after `timeout`.
    pub(super) fn wait_for_item(&self, timeout: Duration) -> bool {
        let q = lock(&self.queue);
        if !q.items.is_empty() {
            return true;
        }
        let (q, _) = self
            .not_empty
            .wait_timeout(q, timeout)
            .unwrap_or_else(PoisonError::into_inner);
        !q.items.is_empty()
    }

    /// At quit: writes what is queued, and anything recorded from now on at once;
    /// waits (bounded) for a writer still writing. Never fails: quit goes on.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        self.flush();
        let writer = lock(&self.writer).clone();
        let own = *lock(&self.writer_thread) == Some(std::thread::current().id());
        if let Some(w) = writer.filter(|_| !own) {
            self.stop.set();
            {
                let _g = lock(&self.queue);
                self.not_empty.notify_all();
            }
            if !w.wait(SETTLE) {
                log::warn!("History: the writer did not end in time");
            }
        }
        self.flush();
    }

    /// Appends one line to the entry's area file (`_append`). A write that fails is a
    /// log line and an "error" trace, never an error out of the writer.
    pub fn append(&self, entry: &Entry) {
        let area = str_of(entry, "area").to_string();
        let path = self.files.area_file(&area);
        let ok = {
            let _w = lock(&self.write);
            // A line cut short by a crash: this entry starts on a line of its own.
            let cut = self.files.ends_cut(&area);
            let written = match writable_line(entry) {
                Ok(line) => {
                    let line = if cut { format!("\n{line}") } else { line };
                    self.files
                        .append_area(&area, &line)
                        .map_err(|e| e.to_string())
                }
                Err(mut e) => {
                    // The old program's write of "\n" + line: the position counts the line end.
                    if cut {
                        e.start += 1;
                        e.end += 1;
                    }
                    Err(e.text())
                }
            };
            match written {
                Ok(()) => true,
                Err(e) => {
                    log::warn!("History: could not write {path}: {e}");
                    false
                }
            }
        };
        self.host.traced(&path, ok);
        if ok {
            let listeners = lock(&self.written);
            for l in listeners.iter() {
                l();
            }
        }
    }

    /// Told after each entry is written (the window's "N new changes").
    pub fn add_written_listener(&self, listener: impl Fn() + Send + 'static) {
        lock(&self.written).push(Box::new(listener));
    }

    /// Told after every clearing of History.
    pub fn add_cleared_listener(&self, listener: impl Fn() + Send + 'static) {
        lock(&self.cleared).push(Box::new(listener));
    }

    // ---- the writer, for the tests ------------------------------------------

    /// Ends the writer now (it writes what is queued first), waiting up to `timeout`;
    /// the next entry starts a new one. False when it did not end in time.
    pub fn stop_writer(&self, timeout: Duration) -> bool {
        let Some(writer) = lock(&self.writer).clone() else {
            return true;
        };
        self.stop.set();
        {
            let _g = lock(&self.queue);
            self.not_empty.notify_all();
        }
        writer.wait(timeout)
    }
}
