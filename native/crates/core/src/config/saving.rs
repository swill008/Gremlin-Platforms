// SPDX-License-Identifier: GPL-3.0-only

//! When the settings are written: dirty, deferred and immediate saves.

use super::*;

impl Config {
    /// True when a change has not been written yet.
    pub fn is_dirty(&self) -> bool {
        lock(&self.inner).dirty
    }

    pub fn save_if_dirty(&self) -> Result<()> {
        if self.is_dirty() {
            self.save_now()
        } else {
            Ok(())
        }
    }

    /// Writes the file now: a temporary file, then a swap, so a crash mid-write leaves the old
    /// file. A failure is logged every time and noticed once per session. A write that went
    /// through is traced and the settings it changed go in History.
    pub fn save_now(&self) -> Result<()> {
        save_file(&self.path, &self.inner, self.clock.as_ref())
    }

    /// Why the last save failed, in the OS's words; `None` when none failed or a later save
    /// worked. The doctor's write-back line reads it (01 S237) from its own worker, where the
    /// per-thread `module_file_io::last_write_failure` does not reach.
    pub fn last_save_failure(&self) -> Option<String> {
        lock(&self.inner).last_save_failure.clone()
    }

    /// Turns the deferred save on: from now on every change
    /// schedules one write `delay` later on the clock, a later change moves it later, and
    /// [`Config::flush`] writes a waiting one at once. `None` turns it off.
    pub fn defer_saves(&self, delay: Option<Duration>) {
        let mut inner = lock(&self.inner);
        inner.deferred = delay;
        if delay.is_none() {
            if let Some(timer) = inner.timer.take() {
                timer.cancel();
            }
        }
    }

    /// True while a deferred write is waiting.
    pub fn save_pending(&self) -> bool {
        lock(&self.inner).pending
    }

    /// Runs the write waiting for its delay now, if there is one (also what `flush_all` does on
    /// quit).
    pub fn flush(&self) {
        let waiting = {
            let mut inner = lock(&self.inner);
            let waiting = std::mem::take(&mut inner.pending);
            if waiting {
                if let Some(timer) = inner.timer.take() {
                    timer.cancel();
                }
            }
            waiting
        };
        if waiting {
            // A failure is logged and noticed by `save_file`.
            let _ = save_file(&self.path, &self.inner, self.clock.as_ref());
        }
    }

    /// A change was made: with the deferred save on, one write is scheduled (the one waiting is
    /// moved later), and the change hook is called.
    pub(super) fn after_change(&self) {
        let (hook, listeners) = {
            let inner = lock(&self.inner);
            (inner.on_change.clone(), inner.listeners.clone())
        };
        if let Some(hook) = hook {
            hook();
        }
        for listener in listeners {
            listener();
        }
        let mut inner = lock(&self.inner);
        let Some(delay) = inner.deferred else {
            return;
        };
        if let Some(timer) = inner.timer.take() {
            timer.cancel();
        }
        inner.pending = true;
        let shared = Arc::clone(&self.inner);
        // The file as it is named now: a later path change cannot redirect it.
        let path = self.path.clone();
        let clock = Arc::clone(&self.clock);
        inner.timer = Some(self.clock.call_after(
            "configuration save",
            delay,
            Box::new(move || {
                let waiting = std::mem::take(&mut lock(&shared).pending);
                if waiting {
                    let _ = save_file(&path, &shared, clock.as_ref());
                }
            }),
        ));
    }
}
