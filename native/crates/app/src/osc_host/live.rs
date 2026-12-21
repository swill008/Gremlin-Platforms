// SPDX-License-Identifier: GPL-3.0-only

//! The live values, last addresses and recorders the Monitor and Macro Record read.

use super::{AppOscHost, Incoming, IncomingGuard, Live, Recorder};
use gremlin_core::sync::lock;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[allow(
    dead_code,
    reason = "the Monitor and Macro Record are not in the app yet; tests drive them"
)]
impl AppOscHost {
    /// `live(uid)`.
    pub fn live(&self, uid: &str) -> Option<Live> {
        lock(&self.inner).state.live.get(uid).cloned()
    }

    /// How long ago a `Live.last_seen` stamp was, on the host's own clock (the one that
    /// stamped it; test mode's is the stepped test clock, not the program's).
    pub fn age_of(&self, last_seen: Duration) -> Duration {
        self.clock.monotonic().saturating_sub(last_seen)
    }

    /// `last_address(uid)`.
    pub fn last_address(&self, uid: &str) -> Option<String> {
        lock(&self.inner).state.last_address.get(uid).cloned()
    }

    /// `take_press(uid)`: pressed (not by Send Test) since the last call; clears the mark.
    pub fn take_press(&self, uid: &str) -> bool {
        lock(&self.inner).state.pressed_since.remove(uid)
    }

    /// `reset_live`.
    pub fn reset_live(&self) {
        let mut inner = lock(&self.inner);
        inner.state.pressed_since.clear();
        inner.state.last_address.clear();
        inner.state.live.clear();
    }

    /// `incoming.connect`: `hear` is called for every packet, on the receiving thread, with
    /// no lock held. The guard disconnects (`incoming.disconnect`).
    pub fn subscribe_incoming(&self, hear: Incoming) -> IncomingGuard {
        let id = self.next_incoming.fetch_add(1, Ordering::Relaxed) + 1;
        lock(&self.incoming).push((id, hear));
        IncomingGuard {
            host: self.me.clone(),
            id,
        }
    }

    /// `add_recorder`: the callback hears every OSC input event, with or without a Run.
    /// Returns an id for [`remove_recorder`](Self::remove_recorder).
    pub fn add_recorder(&self, recorder: Recorder) -> u64 {
        let mut inner = lock(&self.inner);
        inner.state.next_recorder += 1;
        let id = inner.state.next_recorder;
        inner.state.recorders.push((id, recorder));
        id
    }

    /// Some recorder is registered.
    pub fn has_recorders(&self) -> bool {
        !lock(&self.inner).state.recorders.is_empty()
    }

    /// `remove_recorder`: with the last one gone and no Run, what recording alone started
    /// (pulses, held buttons) ends quietly.
    pub fn remove_recorder(&self, id: u64) {
        let mut inner = lock(&self.inner);
        inner.state.recorders.retain(|(i, _)| *i != id);
        if inner.state.recorders.is_empty() && !inner.state.running {
            inner.state.reset();
        }
    }
}
