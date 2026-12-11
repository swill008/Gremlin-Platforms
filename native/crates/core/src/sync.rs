// SPDX-License-Identifier: GPL-3.0-only

//! Small sync helpers: a lock that survives poisoning and a settable [`Event`].

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Locks `mutex`; a panic that poisoned it does not stop the program (the data is still used).
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A flag threads wait on (Python `threading.Event`): a stop request or a wake.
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
        *guard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_returns_at_once_when_set() {
        let event = Event::new();
        event.set();
        assert!(event.wait_timeout(Duration::from_secs(5)));
        event.clear();
        assert!(!event.is_set());
    }

    #[test]
    fn wait_times_out_when_not_set() {
        assert!(!Event::new().wait_timeout(Duration::from_millis(10)));
    }
}
