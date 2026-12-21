// SPDX-License-Identifier: GPL-3.0-only

//! Button inputs: press and release, the auto-release pulse and the held addresses per input.

use super::rows::{clamp_delay, Key, Row};
use super::{AppOscHost, Inner, Out, Timer, MAX_DELAY_MS};
use gremlin_core::sync::lock;
use std::time::Duration;

impl AppOscHost {
    /// `_button`: one address presses or releases the input. A pattern input is pressed while
    /// any of its addresses is (OR, S147).
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per OSC field; the encoder takes the same set"
    )]
    pub(super) fn button(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        key: &Key,
        address: &str,
        pressed: bool,
        mode: &str,
    ) {
        let others = inner.state.held.keys().any(|k| k.0 == row.uid && k != key);
        if pressed {
            inner.state.held.insert(key.clone(), mode.to_owned());
        } else {
            inner.state.held.remove(key);
        }
        if !others && row.mode != "encoder" {
            Self::note_button(inner, &row.uid, pressed);
        }
        if others {
            self.trace(
                || {
                    format!(
                        "{}: {address} {}, another address still holds it (no event)",
                        row.name(),
                        if pressed { "pressed" } else { "released" }
                    )
                },
                true,
                false,
                &format!("{} hold", row.uid),
            );
            return;
        }
        self.emit_button(inner, out, row, pressed, mode);
    }

    /// A button's live pressed state follows the button itself, not only the messages: an
    /// auto-release (its wait ran out) and Stop letting go of a held button read Released
    /// again on the row (S141, S40a), and a message noted before an older one was applied
    /// ends as the button is. Last seen stays the last message's; an encoder's pulses
    /// leave it alone (its row never tints).
    pub(super) fn note_button(inner: &mut Inner, uid: &str, pressed: bool) {
        if let Some(live) = inner
            .state
            .live
            .get_mut(uid)
            .filter(|l| l.pressed.is_some())
        {
            live.pressed = Some(pressed);
        }
    }

    pub(super) fn cancel_release(inner: &mut Inner, key: &Key) {
        if let Some(timer) = inner.state.timers.remove(key) {
            timer.handle.cancel();
        }
    }

    fn delay_of(inner: &Inner, row: &Row) -> Duration {
        let ms = match row.delay_ms {
            Some(ms) => clamp_delay(ms),
            None => u64::from(inner.settings.autorelease_delay_ms).min(MAX_DELAY_MS as u64),
        };
        Duration::from_millis(ms)
    }

    /// `_pulse`: press, then release after the input's delay; a new press restarts the wait.
    pub(super) fn pulse(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        key: &Key,
        address: &str,
        mode: &str,
    ) {
        self.button(inner, out, row, key, address, true, mode);
        Self::cancel_release(inner, key);
        let delay = Self::delay_of(inner, row);
        inner.state.next_generation += 1;
        let generation = inner.state.next_generation;
        let (me, uid, key_owned) = (self.me.clone(), row.uid.clone(), key.clone());
        let (address_owned, mode_owned) = (address.to_owned(), mode.to_owned());
        let handle = self.timers.schedule(
            "OSC auto-release",
            delay,
            Box::new(move || {
                if let Some(host) = me.upgrade() {
                    host.release_due(&uid, &key_owned, generation, &address_owned, &mode_owned);
                }
            }),
        );
        inner
            .state
            .timers
            .insert(key.clone(), Timer { generation, handle });
    }

    /// `_release` / `_release_locked`: the wait is over.
    fn release_due(&self, uid: &str, key: &Key, generation: u64, address: &str, mode: &str) {
        let mut out = Out {
            now: true,
            ..Out::default()
        };
        {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            if inner.state.timers.get(key).map(|t| t.generation) != Some(generation) {
                return;
            }
            // Its own wait has run out: only the entry goes.
            inner.state.timers.remove(key);
            let Some(row) = inner.rows.by_uid(uid).cloned() else {
                return;
            };
            self.button(inner, &mut out, &row, key, address, false, mode);
            // An encoder's queued ticks: one more press + release each.
            let pending = inner.state.enc_pending.get(key).copied().unwrap_or(0);
            if pending > 0 {
                inner.state.enc_pending.insert(key.clone(), pending - 1);
                self.pulse(inner, &mut out, &row, key, address, mode);
            } else {
                inner.state.enc_pending.remove(key);
            }
        }
        self.flush(out);
    }
}
