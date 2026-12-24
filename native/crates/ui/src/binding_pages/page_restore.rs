// SPDX-License-Identifier: GPL-3.0-only

//! A binding page's queued restores (16 S88; addendum D3). The profile's one Undo list puts a
//! page's layout back by calling the page's restore with the step's `before` (Undo) or `after`
//! (Redo). It calls it under the profile's lock, from whichever window pressed Ctrl+Z, possibly
//! while the page itself is borrowed, so the restore only keeps the value and wakes the page; the
//! page takes the values on its own thread ([`RestoreMailbox::take`]) and puts them back. No Qt
//! here: the wake is the page model's (it queues `BaseCall::RestoreQueued` on the Qt thread).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use gremlin_core::profile_model::PageRestore;
use serde_json::Value;

/// What wakes the page once a value is queued (the page model's: it posts to the Qt thread).
pub type Wake = Box<dyn Fn() + Send + Sync>;

/// One page's queued restores (3.5: a page restore only queues and takes no lock of the page).
#[derive(Default)]
pub struct RestoreMailbox {
    queued: Mutex<VecDeque<Value>>,
    wake: Mutex<Option<Wake>>,
}

impl RestoreMailbox {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The page model's wake (ROWS-BRIDGE): queues `BaseCall::RestoreQueued` on the Qt thread.
    /// `None`: no wake (a page with no Qt object; its own Undo takes the values itself).
    pub fn set_wake(&self, wake: Option<Wake>) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = wake;
    }

    /// What the model calls: keeps the value, then wakes the page. Never touches the page or the
    /// model.
    pub fn restore(self: &Arc<Self>) -> PageRestore {
        let mailbox = Arc::clone(self);
        Box::new(move |value: &Value| {
            mailbox
                .queued
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_back(value.clone());
            let wake = mailbox.wake.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(wake) = wake.as_ref() {
                wake();
            }
        })
    }

    /// The values queued since the last take, oldest first (on the page's own thread).
    pub fn take(&self) -> Vec<Value> {
        self.queued
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;

    use super::*;

    /// D3: a restore keeps its value and wakes the page; the page reads it only when it takes.
    #[test]
    fn a_restore_keeps_its_value_and_wakes_the_page() {
        let mailbox = RestoreMailbox::new();
        let woken = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        mailbox.set_wake(Some(Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        })));
        let mut restore = mailbox.restore();
        restore(&json!({"groups": ["A"]}));
        restore(&json!({"groups": []}));
        assert_eq!(woken.load(Ordering::SeqCst), 2);
        assert_eq!(
            mailbox.take(),
            vec![json!({"groups": ["A"]}), json!({"groups": []})]
        );
        assert!(mailbox.take().is_empty(), "a value is taken once");
    }
}
