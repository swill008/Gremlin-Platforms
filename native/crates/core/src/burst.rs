// SPDX-License-Identifier: GPL-3.0-only

//! J1-D1: `gremlin.notice.BurstNotice` and `NoticeTimer` (D-01-OWNER-NOTICES): a fact's owner
//! announces it once per burst of changes, on the main thread, on the event loop's next turn
//! (a zero-length single-shot timer, which runs after the events already posted, not in
//! their order). Any thread may ask; without an application the notice is sent at once.
//!
//! What only the application knows comes through [`Turns`]: the program's Qt (a `QTimer` and
//! queued calls), a fake in the tests. Used by `pairing` (`bindingsChanged`) and
//! `device_aliases` (`deviceNamesChanged`).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::error::Result;

/// A call queued to run on the main thread or on its next turn.
pub type Job = Box<dyn FnOnce() + Send>;

/// The main thread's event loop.
pub trait Turns: Send + Sync {
    /// Whether there is an application (`QCoreApplication.instance()`).
    fn has_app(&self) -> bool;
    /// Whether the caller is on the main thread.
    fn is_main(&self) -> bool;
    /// A zero-length single-shot timer: `job` runs on the main thread at the loop's next
    /// turn, after the events posted before it. Called on the main thread only.
    fn next_turn(&self, job: Job);
    /// `threads.main_call` / a queued call: `job` runs on the main thread, in posting order.
    fn to_main(&self, job: Job);
}

/// What runs once when a notice starts: connects what may change the fact to [`Burst::ask`].
/// A failure (the Python function raised) leaves the notice not started, so the next
/// `watch` runs it again, as Python's `watch()` did (what it did before failing is done
/// again too).
pub type Listen = Arc<dyn Fn(&Arc<Burst>) -> Result<()> + Send + Sync>;

/// What the owner does once a notice has started (`listen`), and what it sends (`send`).
pub struct Burst {
    send: Arc<dyn Fn() + Send + Sync>,
    listen: Option<Listen>,
    turns: Arc<dyn Turns>,
    started: AtomicBool,
    pending: AtomicBool,
    /// Moves on each [`Burst::sent_elsewhere`]: a send posted before it is dropped.
    generation: AtomicU64,
}

impl Burst {
    /// `BurstNotice(send, listen)`: `send` goes out once for a burst of [`Burst::notify`]
    /// calls; `listen` (run once, when the notice starts) connects what may change the fact
    /// to [`Burst::ask`].
    pub fn new(
        send: Arc<dyn Fn() + Send + Sync>,
        listen: Option<Listen>,
        turns: Arc<dyn Turns>,
    ) -> Arc<Self> {
        Arc::new(Self {
            send,
            listen,
            turns,
            started: AtomicBool::new(false),
            pending: AtomicBool::new(false),
            generation: AtomicU64::new(0),
        })
    }

    /// `watch()`: starts the notice (once, on the main thread); false without an application,
    /// or on another thread before it started.
    pub fn watch(self: &Arc<Self>) -> Result<bool> {
        if self.started.load(Ordering::SeqCst) {
            return Ok(true);
        }
        if !self.turns.has_app() || !self.turns.is_main() {
            return Ok(false);
        }
        // Only the main thread gets here. `listen` runs without any lock (it may ask).
        if let Some(listen) = &self.listen {
            listen(self)?;
        }
        self.started.store(true, Ordering::SeqCst);
        Ok(true)
    }

    /// `NoticeTimer.ask`: the fact may have changed (main thread). The notice goes out once
    /// at the next turn however many asks come before it.
    pub fn ask(self: &Arc<Self>) {
        if self.pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let generation = self.generation.load(Ordering::SeqCst);
        let this = Arc::clone(self);
        self.turns.next_turn(Box::new(move || {
            if this.generation.load(Ordering::SeqCst) == generation {
                this.fire();
            }
        }));
    }

    /// `NoticeTimer.sent_elsewhere` (main thread): the signal went out by hand after the
    /// change, so the pending send is dropped (`timer.stop()`); nothing when none is pending.
    pub fn sent_elsewhere(&self) {
        if self.pending.swap(false, Ordering::SeqCst) {
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn fire(&self) {
        self.pending.store(false, Ordering::SeqCst);
        let send = Arc::clone(&self.send);
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| send())) {
            log::error!(
                target: "system",
                "A notice's listener failed: panic: {}",
                crate::log::panic_text(payload.as_ref())
            );
        }
    }

    /// `notify()`: the fact may have changed; any thread. Sent once for the burst, on the main
    /// thread; at once without an application.
    pub fn notify(self: &Arc<Self>) -> Result<()> {
        if self.watch()? {
            if self.turns.is_main() {
                self.ask();
            } else {
                let this = Arc::clone(self);
                self.turns.to_main(Box::new(move || this.ask()));
            }
            return Ok(());
        }
        if self.turns.has_app() {
            // Another thread before the notice started: started on the main one.
            let this = Arc::clone(self);
            self.turns.to_main(Box::new(move || {
                if let Err(error) = this.notify() {
                    log::error!(target: "system", "A notice could not start: {error}");
                }
            }));
        } else {
            (self.send)();
        }
        Ok(())
    }

    /// Whether the notice has started.
    pub fn started(&self) -> bool {
        self.started.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
pub(crate) mod tests;
