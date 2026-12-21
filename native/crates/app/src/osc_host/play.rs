// SPDX-License-Identifier: GPL-3.0-only

//! Macro playback and Send Test (`play`, `send_test`).

use super::rows::Row;
use super::{AppOscHost, Inner, Live, Out};
use gremlin_core::event::InputType;
use gremlin_core::osc::Value;
use gremlin_core::sync::lock;

#[allow(
    dead_code,
    reason = "the Monitor and Macro Record are not in the app yet; tests drive them"
)]
impl AppOscHost {
    // ---- Macro playback and Send Test ----

    /// `play`: a macro step plays the input (S159): kind "button" (value pressed) or "axis"
    /// (value -1..1, already shaped, as recorded). Marked synthetic, not shaped again, not
    /// recorded; only while a profile runs. Returns false when it was refused.
    pub fn play(&self, uid: &str, kind: &str, value: f64) -> bool {
        let mut out = Out::default();
        // The mode locks the engine state: read before the OSC lock, never under it.
        let mode = (self.mode)();
        let played = {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            let refused = |text: String| {
                self.trace(|| text, false, true, uid);
                false
            };
            if !inner.state.running {
                return refused(format!("macro step on {uid}: not running"));
            }
            let Some(row) = inner.rows.by_uid(uid).cloned() else {
                return refused(format!("macro step: no OSC input {uid}"));
            };
            let (live_axis, live_pressed);
            if kind == "axis" && row.input_type == InputType::JoystickAxis {
                if !value.is_finite() {
                    return refused(format!(
                        "macro step on {}: value is not a number",
                        row.name()
                    ));
                }
                let axis = value.clamp(-1.0, 1.0);
                (live_axis, live_pressed) = (Some(axis), None);
                self.note_played(inner, &row, live_axis, live_pressed);
                self.send_axis(inner, &mut out, &row, axis, &mode, true);
            } else if kind == "button" && row.input_type == InputType::JoystickButton {
                let pressed = value != 0.0;
                (live_axis, live_pressed) = (None, Some(pressed));
                self.note_played(inner, &row, live_axis, live_pressed);
                self.send_button(inner, &mut out, &row, pressed, &mode, true);
            } else {
                return refused(format!(
                    "macro step on {}: a {kind} step doesn't fit it",
                    row.name()
                ));
            }
            true
        };
        self.flush(out);
        played
    }

    fn note_played(&self, inner: &mut Inner, row: &Row, axis: Option<f64>, pressed: Option<bool>) {
        inner.state.live.insert(
            row.uid.clone(),
            Live {
                value: None,
                axis,
                pressed,
                last_seen: self.clock.monotonic(),
                synthetic: true,
            },
        );
    }

    /// `send_test`: as if the input received a message: kind "press", "release" or "value"
    /// (with `value`). The live value updates with or without a Run; the input fires only
    /// while a profile runs. True when it reached the running input.
    pub fn send_test(&self, uid: &str, kind: &str, value: f64) -> bool {
        let mut out = Out::default();
        // The mode locks the engine state: read before the OSC lock, never under it.
        let mode = (self.mode)();
        let reached = {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            let Some(row) = inner.rows.by_uid(uid).cloned() else {
                self.trace(
                    || format!("Send Test {kind} on {uid}: can't be tested"),
                    false,
                    true,
                    uid,
                );
                return false;
            };
            if !matches!(kind, "press" | "release" | "value") {
                self.trace(
                    || format!("Send Test {kind} on {uid}: can't be tested"),
                    false,
                    true,
                    uid,
                );
                return false;
            }
            let value = match kind {
                "press" => 1.0,
                "release" => 0.0,
                _ => value,
            };
            let payload = vec![Value::Double(value); row.source + 1];
            self.note_live_in(inner, &row, &payload, true);
            if !inner.state.running {
                self.trace(
                    || format!("Send Test on {}: not running (live value only)", row.name()),
                    false,
                    true,
                    uid,
                );
                return false;
            }
            let address = inner
                .state
                .last_address
                .get(&row.uid)
                .cloned()
                .unwrap_or_else(|| row.label.clone());
            let key = row.state_key(&address);
            if kind == "release"
                && row.input_type == InputType::JoystickButton
                && (row.cmd_mode == "data" || row.trigger == Some(true) || row.mode != "button")
            {
                // A pulsing input: a release only ends a held or pending press.
                Self::cancel_release(inner, &key);
                if inner.state.held.contains_key(&key) {
                    self.button(inner, &mut out, &row, &key, &address, false, &mode);
                }
            } else {
                self.apply_row(inner, &mut out, &row, &payload, &mode, &address);
            }
            true
        };
        self.flush(out);
        reached
    }
}
