// SPDX-License-Identifier: GPL-3.0-only

//! Encoder inputs: acceleration, ticks and pulses.

use super::rows::{accel_factor, encoder_turn, shape_axis, Key, Row};
use super::{g, AppOscHost, Inner, Out, ENC_ACCEL_MAX, ENC_ACCEL_WINDOW_S, MAX_ENC_TICKS};
use gremlin_core::osc::{self, Value};
use gremlin_core::trace::OscArea;

impl AppOscHost {
    fn accel(&self, inner: &mut Inner, row: &Row, ticks: f64) -> f64 {
        let factor = accel_factor(&row.enc_accel);
        if factor <= 0.0 {
            return 1.0;
        }
        let now = self.clock.monotonic().as_secs_f64();
        let recent = inner.state.enc_ticks.entry(row.uid.clone()).or_default();
        while recent
            .front()
            .is_some_and(|(at, _)| now - at > ENC_ACCEL_WINDOW_S)
        {
            recent.pop_front();
        }
        recent.push_back((now, ticks));
        let in_window: f64 = recent.iter().map(|(_, t)| t).sum();
        ENC_ACCEL_MAX.min(1.0 + factor * (in_window - 1.0).max(0.0))
    }

    /// The encoder input (D-09-OSC-ENCODER).
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per OSC field; the button takes the same set"
    )]
    pub(super) fn encoder(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        key: &Key,
        address: &str,
        value: Option<&Value>,
        mode: &str,
    ) {
        let Some(number) = value.and_then(osc::number) else {
            self.trace(
                || format!("{}: value is not a number", row.name()),
                false,
                true,
                &row.uid,
            );
            return;
        };
        let mut format = row.enc_format.clone();
        if format == "auto" {
            format = inner
                .state
                .enc_format
                .get(key)
                .cloned()
                .unwrap_or_else(|| "direction".to_owned());
            if number != 0.0 && number != 1.0 {
                format = "signed".to_owned();
            }
            inner.state.enc_format.insert(key.clone(), format.clone());
        }
        let mut turn = encoder_turn(&format, number);
        if turn == 0.0 {
            self.trace(
                || format!("{}: no turn ({format} {})", row.name(), g(number)),
                true,
                false,
                &format!("{} enc", row.uid),
            );
            return;
        }
        let accel = self.accel(inner, row, turn.abs());
        self.trace(
            || {
                format!(
                    "{}: {} ticks \u{d7}{} ({format})",
                    row.name(),
                    g(turn),
                    g(accel)
                )
            },
            true,
            false,
            &format!("{} enc", row.uid),
        );
        turn *= accel;
        if row.enc_output == "axis" {
            let moved =
                inner.state.enc_value.get(key).copied().unwrap_or(0.0) + row.enc_step * turn;
            let current = moved.clamp(-1.0, 1.0);
            inner.state.enc_value.insert(key.clone(), current);
            if current != moved {
                self.trace(
                    || format!("{}: axis stops at {} (its end)", row.name(), g(current)),
                    true,
                    false,
                    &format!("{} clamp", row.uid),
                );
            }
            let shaped = shape_axis(row, current);
            self.emit_axis(inner, out, row, shaped, mode);
            return;
        }
        if (turn > 0.0) != (row.enc_output == "pulse_cw") {
            self.trace(
                || format!("{}: turned the other way (no pulse)", row.name()),
                true,
                false,
                &format!("{} dir", row.uid),
            );
            return;
        }
        // Rounding is half to even.
        let wanted = round_half_even(turn.abs()).max(1);
        let ticks = MAX_ENC_TICKS.min(wanted);
        if inner.state.timers.contains_key(key) {
            // A pulse is under way: these follow it.
            let before = inner.state.enc_pending.get(key).copied().unwrap_or(0);
            let now = MAX_ENC_TICKS.min(before + ticks);
            inner.state.enc_pending.insert(key.clone(), now);
            self.ticks_dropped(row, wanted - (now - before));
            return;
        }
        self.ticks_dropped(row, wanted - ticks);
        inner.state.enc_pending.insert(key.clone(), ticks - 1);
        self.pulse(inner, out, row, key, address, mode);
    }

    fn ticks_dropped(&self, row: &Row, dropped: i64) {
        if dropped > 0 && self.tracer.osc_on(OscArea::Inputs) {
            self.trace(
                || format!("{}: ticks dropped (most is {MAX_ENC_TICKS})", row.name()),
                false,
                true,
                &row.uid,
            );
        }
    }
}

/// The rounding of a non-negative number: half to even.
fn round_half_even(value: f64) -> i64 {
    let floor = value.floor();
    let diff = value - floor;
    let base = floor as i64;
    if diff > 0.5 || (diff == 0.5 && base % 2 != 0) {
        base + 1
    } else {
        base
    }
}
