// SPDX-License-Identifier: GPL-3.0-only

//! Trim RAM after a window closes (01 S232, a test switch): with the start flag
//! `--trim-after-close`, the memory release that follows a tool window's close is followed by one
//! working-set trim, the call the tray uses. Off (the default): a close notes nothing and a release
//! trims nothing, at most one atomic load per event. Not a trace row, so it works with Tracing off.

use std::sync::atomic::{AtomicBool, Ordering};

/// The switch and the close that asked for the next release.
pub(super) struct Trim {
    on: AtomicBool,
    close_pending: AtomicBool,
}

pub(super) static TRIM: Trim = Trim::new();

impl Trim {
    pub(super) const fn new() -> Self {
        Self {
            on: AtomicBool::new(false),
            close_pending: AtomicBool::new(false),
        }
    }

    /// The start flag; going off forgets a close that was waiting.
    pub(super) fn set(&self, on: bool) {
        self.on.store(on, Ordering::Release);
        if !on {
            self.close_pending.store(false, Ordering::Release);
        }
    }

    /// A tool window closed: the release that follows it is trimmed after.
    pub(super) fn closed(&self) {
        if self.on.load(Ordering::Acquire) {
            self.close_pending.store(true, Ordering::Release);
        }
    }

    /// The memory release ran (`released`) or was skipped. After a release that a close asked
    /// for, `trim` is called once; a skipped release gives the close up.
    pub(super) fn after_release(&self, released: bool, trim: &mut dyn FnMut()) {
        if !self.on.load(Ordering::Acquire) {
            return;
        }
        if self.close_pending.swap(false, Ordering::AcqRel) && released {
            trim();
        }
    }
}

#[cfg(test)]
mod tests;
