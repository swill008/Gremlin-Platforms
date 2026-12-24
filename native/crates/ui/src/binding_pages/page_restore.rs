// SPDX-License-Identifier: GPL-3.0-only

//! A place's redraw notice (16 S88; the lead's B1 decision on the D3 design). The profile's one
//! Undo list puts a page step back through the place's long-lived backend: the backend
//! registered its restore once, writes the layout into its saved layout (for Device Bindings,
//! the device's held layout) under the profile's lock, and then calls [`RedrawNotice::notify`].
//! The notice carries no value. A page that is loaded reads its saved layout again; a page that
//! is not loaded reads it when it loads. So a step undone while its page's tab is closed is not
//! lost, and no stale value can wait in a queue. No Qt here: a listener's wake is the page
//! model's (it queues `BaseCall::RestoreQueued` on the Qt thread).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// What wakes a loaded page when its saved layout changed (the page model's: it posts to the Qt
/// thread). An `Arc`, so the notice clones the wakes out and calls them with no lock held.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A place's "the saved layout changed" notice: no payload. The backend owns it and outlives
/// the page; a loaded page listens.
#[derive(Clone, Default)]
pub struct RedrawNotice {
    listeners: Arc<Mutex<Vec<(u64, Wake)>>>,
    next: Arc<AtomicU64>,
}

impl RedrawNotice {
    pub fn new() -> Self {
        Self::default()
    }

    /// A loaded page's model listens with its wake; the id lets go when the page unloads.
    pub fn listen(&self, wake: Wake) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, wake));
        id
    }

    pub fn unlisten(&self, id: u64) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(n, _)| *n != id);
    }

    /// What the backend's restore calls after it wrote the saved layout: wakes every loaded
    /// page of the place. The wakes are cloned out first, so none runs under the notice's lock.
    pub fn notify(&self) {
        let wakes: Vec<Wake> = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(_, w)| Arc::clone(w))
            .collect();
        for wake in wakes {
            wake();
        }
    }

    /// How many pages listen (a page that unloaded no longer counts).
    pub fn listeners(&self) -> usize {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// B1: the notice wakes every listening page, a page that let go is not woken, and a
    /// clone (the backend's) reaches the same listeners. Fails on today's code: there is only a
    /// per-page mailbox that holds values, no notice.
    #[test]
    fn a_notice_wakes_the_loaded_pages_and_not_the_unloaded_ones() {
        let notice = RedrawNotice::new();
        let woken = Arc::new(AtomicUsize::new(0));
        let count = |w: &Arc<AtomicUsize>| -> Wake {
            let w = Arc::clone(w);
            Arc::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            })
        };
        let first = notice.listen(count(&woken));
        let _second = notice.listen(count(&woken));
        let backend = notice.clone();
        backend.notify();
        assert_eq!(woken.load(Ordering::SeqCst), 2);
        notice.unlisten(first);
        assert_eq!(notice.listeners(), 1);
        backend.notify();
        assert_eq!(
            woken.load(Ordering::SeqCst),
            3,
            "the page that unloaded is not woken"
        );
    }

    /// A wake that listens again from inside its own call does not deadlock (no lock held).
    #[test]
    fn a_wake_runs_with_no_lock_held() {
        let notice = RedrawNotice::new();
        let inner = notice.clone();
        notice.listen(Arc::new(move || {
            let _ = inner.listeners();
        }));
        notice.notify();
    }
}
