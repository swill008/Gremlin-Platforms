// SPDX-License-Identifier: GPL-3.0-only

//! Test now and Turn displays off now. Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    /// After `delay_s` runs the real sequence whatever the timers; a press during the
    /// countdown cancels it, not movement or program input (S37). Needs the mode on.
    pub fn start_test(&self, delay_s: f64) {
        self.with(|i| {
            if !i.running {
                self.trace("Test now: Screen Saver Mode is off");
                return;
            }
            i.test_input_at = self.input.last_press();
            i.test_at = self.mono() + delay_s.max(0.0);
            self.trace(&format!("Test now: starting in {} s", fmt_g(delay_s)));
        });
    }

    pub fn cancel_test(&self) {
        self.with(|i| {
            if i.test_at != 0.0 {
                i.test_at = 0.0;
                self.trace("Test now: cancelled");
            }
        });
    }

    /// Whole seconds until the test sequence starts, 0 = none pending.
    pub fn test_remaining(&self) -> u64 {
        let now = self.mono();
        self.with(|i| {
            if i.test_at == 0.0 {
                return 0;
            }
            (i.test_at - now - 1e-9).ceil().max(0.0) as u64
        })
    }

    /// The sequence at once (tray: Turn displays off now). Needs the mode on.
    pub fn turn_off_now(&self) {
        self.with(|i| {
            if !i.running {
                self.trace("Turn displays off now: Screen Saver Mode is off");
                return;
            }
            i.test_at = 0.0;
            self.trace("Turn displays off now: sequence started");
            // S40: the movement after the menu click must not cancel it.
            i.quiet = Some((self.input.last_press(), 0.0));
            if !self.run_sequence(i) {
                i.quiet = None;
            }
            self.drain_events(i);
            self.update_status(i, None, "", None);
        });
    }
}
