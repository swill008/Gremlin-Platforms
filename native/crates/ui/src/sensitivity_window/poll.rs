// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: Precision on/off (the poll) and the live value.

use super::*;

impl Rules {
    // Precision on/off (the poll).

    pub(super) fn preview_wanted(&self) -> bool {
        self.item_present && self.precision_on && self.button.is_some()
    }

    /// `_sync_poll`: shows Precision on/off with an axis open, Precision mode on and a button
    /// set. The poll reads the button while Run is on or While held; [`Rules::poll_active`]
    /// says whether the model's 100 ms timer should run.
    pub fn sync_poll(&mut self) {
        let want = self.preview_wanted();
        let poll = want && (self.running || self.works == Works::Held);
        self.poll_active = poll;
        self.events.push(Ev::Poll(poll));
        if !want {
            self.set_precision_live("");
        } else {
            self.poll_precision();
        }
    }

    pub(super) fn set_precision_live(&mut self, value: &str) {
        if value != self.precision_live {
            self.precision_live = value.to_owned();
            self.emit_live();
        }
    }

    /// `_poll_precision`.
    pub fn poll_precision(&mut self) {
        if self.button.is_none() {
            self.set_precision_live("");
            return;
        }
        if !self.running && self.works == Works::Switched {
            let value = if self.preview_switched { "on" } else { "off" };
            self.set_precision_live(value);
            return;
        }
        let works = if self.running {
            self.works
        } else {
            Works::Held
        };
        let ident = self
            .button
            .as_ref()
            .map(|b| b.ident.clone())
            .unwrap_or_default();
        let on = self
            .button_test
            .as_ref()
            .is_some_and(|test| test(&ident, works));
        self.set_precision_live(if on { "on" } else { "off" });
    }

    /// `_on_button`: the precision button's event with Run off: a press flips the preview
    /// (Press on, press off); While held reads the button at once. `is_button` says the
    /// event is the precision button's, `pressed` that it is a press.
    pub fn on_button(&mut self, is_button: bool, pressed: bool) {
        if !self.preview_wanted() || self.running || !is_button {
            return;
        }
        if self.works == Works::Switched {
            if pressed {
                self.preview_switched = !self.preview_switched;
                self.poll_precision();
            }
        } else {
            self.poll_precision();
        }
    }

    /// `refresh` after the Run state is read again: the new state, the seeded live value
    /// (given when the stick is still unseen: `None`), the signals in the old program's order.
    /// Returns true when the Run state changed.
    pub fn refresh(&mut self, running: bool, seeded: Option<f64>) -> bool {
        let changed = running != self.running;
        if changed {
            self.running = running;
            if let Some(value) = seeded {
                if !value.is_nan() {
                    self.live = value;
                }
            }
            self.events.push(Ev::Running);
            self.emit_changed();
            self.emit_live();
        }
        self.sync_poll();
        changed
    }

    /// `_flush_live`.
    pub fn flush_live(&mut self, value: f64) {
        self.live = value;
        self.emit_live();
    }
}
