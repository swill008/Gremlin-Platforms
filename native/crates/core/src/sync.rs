// SPDX-License-Identifier: GPL-3.0-only

//! Small sync helpers: a lock that survives poisoning and a settable [`Event`].
//!
//! Lock owners (01 S243, test builds only): built with this crate's `lock-owners` switch (a
//! Cargo feature that release builds leave out), [`lock`] also remembers which thread took each
//! lock and where, and which threads wait for one (`sync/owners.rs`); [`lock_waits`] names them
//! for a freeze report (S113) and `program.stacks` (13 S154), and a thread taking a lock it
//! already holds is written to system.log at once. Without the switch [`lock`] is the plain
//! lock and nothing is kept.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[cfg(feature = "lock-owners")]
mod owners;

/// Locks `mutex`; a panic that poisoned it does not stop the program (the data is still used).
#[cfg(not(feature = "lock-owners"))]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Locks `mutex`; a panic that poisoned it does not stop the program (the data is still used).
/// Test build (S243): the take, the caller's place and any wait are put on record.
#[cfg(feature = "lock-owners")]
#[track_caller]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    owners::lock(mutex, std::panic::Location::caller())
}

/// The threads that wait for the program's lock now (01 S243): one text per waiting thread,
/// naming the lock, where the thread waits, and the thread holding the lock and where that one
/// took it. Always empty without the `lock-owners` switch, which keeps nothing.
#[cfg(not(feature = "lock-owners"))]
pub fn lock_waits() -> Vec<String> {
    Vec::new()
}

/// The threads that wait for the program's lock now (01 S243): one text per waiting thread,
/// naming the lock, where the thread waits, and the thread holding the lock and where that one
/// took it.
#[cfg(feature = "lock-owners")]
pub fn lock_waits() -> Vec<String> {
    owners::wait_lines()
}

/// A flag threads wait on: a stop request or a wake.
#[derive(Debug, Default)]
pub struct Event {
    set: Mutex<bool>,
    cond: Condvar,
}

impl Event {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the flag and wakes every waiter.
    pub fn set(&self) {
        *lock(&self.set) = true;
        self.cond.notify_all();
    }

    pub fn clear(&self) {
        *lock(&self.set) = false;
    }

    pub fn is_set(&self) -> bool {
        *lock(&self.set)
    }

    /// Waits up to `timeout` of real time for the flag; true if it is set.
    /// Code that may run on the test clock waits through `Clock::wait_timeout` instead.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let guard = lock(&self.set);
        let (guard, _) = self
            .cond
            .wait_timeout_while(guard, timeout, |set| !*set)
            .unwrap_or_else(PoisonError::into_inner);
        // The wait took the lock back without `lock`: put this thread on record again.
        #[cfg(feature = "lock-owners")]
        owners::retaken(&self.set);
        *guard
    }
}

#[cfg(test)]
mod tests;
