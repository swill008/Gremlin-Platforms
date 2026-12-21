// SPDX-License-Identifier: GPL-3.0-only

//! Keeping the displays off (S6, S20). Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    // ----- keeping the displays off (S6, S20)

    /// Windows reported the display state (listener thread). While keeping the displays
    /// off it answers an ON report with one power-off, at most once per [`POWER_OFF_GAP_S`]
    /// (inside the gap one re-send waits for the gap's end on the listener's timer).
    pub fn on_display_state(&self, on: bool) {
        let now = self.mono();
        let arm = self.with(|i| {
            i.display_on = on;
            if !on {
                i.retry_at = 0.0;
                return None;
            }
            if !i.keeping_off || self.counted_since(i, i.keep_input_at) {
                return None;
            }
            i.wake_cause = self
                .input
                .last_seen()
                .map(|s| (s.handle, s.kind, s.counted, (now - s.at).max(0.0)));
            if now - i.last_power_off < POWER_OFF_GAP_S {
                if i.retry_at != 0.0 {
                    return None;
                }
                i.retry_at = i.last_power_off + POWER_OFF_GAP_S;
                push_bounded(&mut i.events, (Ev::Wait, self.clock.now()));
                return Some(i.retry_at - now);
            }
            self.note_resend(i, now);
            self.post_resend(i);
            None
        });
        if let Some(delay) = arm {
            self.listener.arm_timer(delay);
        }
    }

    /// The re-send timer fired (listener thread): sends the held-back re-send if still due.
    /// Seconds still to wait, None when nothing is pending.
    pub fn on_retry_timer(&self) -> Option<f64> {
        let now = self.mono();
        self.with(|i| self.retry_keep_off(i, now))
    }

    pub(super) fn note_resend(&self, i: &mut Inner, now: f64) {
        i.retry_at = 0.0;
        i.last_power_off = now;
        i.wakes += 1;
        i.wakes_total += 1;
        let cause = i.wake_cause.take();
        let wakes = i.wakes;
        push_bounded(&mut i.events, (Ev::Resend(wakes, cause), self.clock.now()));
    }

    pub(super) fn post_resend(&self, i: &mut Inner) {
        if let Err(e) = self.api.power_off_displays() {
            let wakes = i.wakes;
            push_bounded(&mut i.events, (Ev::Failed(wakes, e), self.clock.now()));
        }
    }

    pub(super) fn retry_keep_off(&self, i: &mut Inner, now: f64) -> Option<f64> {
        if i.retry_at == 0.0 {
            return None;
        }
        if !i.keeping_off || !i.display_on || self.counted_since(i, i.keep_input_at) {
            i.retry_at = 0.0;
            return None;
        }
        if now < i.retry_at {
            return Some(i.retry_at - now);
        }
        self.note_resend(i, now);
        self.post_resend(i);
        None
    }

    /// `input_at`: the counted input that ended it (fills the last time away).
    pub(super) fn end_keep_off(&self, i: &mut Inner, reason: &str, input_at: Option<f64>) {
        if !i.keeping_off {
            return;
        }
        i.keeping_off = false;
        i.retry_at = 0.0;
        i.wake_cause = None;
        let (wakes, total) = (i.wakes, i.wakes_total);
        let (sent_mono, sent_wall) = i.off_sent;
        if let Some(input_at) = input_at {
            let off_s = (input_at - sent_mono).max(0.0);
            i.last_away = Some((
                (off_s, wakes, sent_wall, sent_wall + off_s),
                i.device_record.clone(),
            ));
        }
        self.drain_events(i);
        log::info!(
            target: "system",
            "Screen Saver Mode: stopped keeping the displays off ({reason}): Windows turned them \
             back on {wakes} times in this idle period ({total} since switched on)"
        );
        self.trace(&format!("keep off ended: {reason}; {wakes} wakes"));
        self.listener.watch_controllers(false);
    }
}
