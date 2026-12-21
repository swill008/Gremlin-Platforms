// SPDX-License-Identifier: GPL-3.0-only

//! Notices to the listeners, and following the open profile.

use super::*;

impl SearchIndex {
    pub(super) fn notify(&self) {
        let callbacks: Vec<Callback> = {
            let held = lock(&self.callbacks);
            held.on_change
                .iter()
                .chain(&held.listeners)
                .cloned()
                .collect()
        };
        for callback in callbacks {
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| callback())) {
                log::error!(
                    target: "system",
                    "Search: change listener failed\n{}",
                    panic_text(payload.as_ref())
                );
            }
        }
    }

    // ---- following the open profile (`_follow_program`) ----

    /// A profile, binding, action, mode or can't-send notice: the open profile's rows are
    /// rebuilt [`FOLLOW_DELAY`] after the last one, on a timer thread, from the holder.
    pub fn profile_notice(&self) {
        let mut pending = lock(&self.follow);
        if let Some(timer) = pending.take() {
            timer.cancel();
        }
        let me = self.me.clone();
        *pending = Some(self.clock.call_after(
            "Search index follow",
            FOLLOW_DELAY,
            Box::new(move || {
                if let Some(index) = me.upgrade() {
                    index.rebuild_open_from_holder();
                }
            }),
        ));
    }
}
