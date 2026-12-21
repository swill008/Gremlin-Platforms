// SPDX-License-Identifier: GPL-3.0-only

//! One message on one input, and the live notes it leaves.

use super::rows::{scale_axis, shape_axis, text_of, Row, NO_VALUE};
use super::{g, AppOscHost, Inner, Last, Live, Out};
use gremlin_core::event::InputType;
use gremlin_core::osc::{self, Value};

impl AppOscHost {
    /// One message (received at `address`) on one input.
    pub(super) fn apply_row(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        args: &[Value],
        mode: &str,
        address: &str,
    ) {
        let key = row.state_key(address);
        let value = args.get(row.source).filter(|v| !matches!(v, Value::Nil));
        if row.mode == "encoder" {
            self.encoder(inner, out, row, &key, address, value, mode);
            return;
        }
        if row.input_type == InputType::JoystickAxis {
            let Some(number) = value.and_then(osc::number) else {
                self.trace(
                    || format!("{}: value is not a number", row.name()),
                    false,
                    true,
                    &row.uid,
                );
                return;
            };
            let scaled = scale_axis(number, row.range_min, row.range_max);
            let shaped = shape_axis(row, scaled);
            self.trace(
                || {
                    format!(
                        "{}: {} \u{2192} {} \u{2192} {}",
                        row.name(),
                        g(number),
                        g(scaled),
                        g(shaped)
                    )
                },
                true,
                false,
                &format!("{} shape", row.uid),
            );
            self.emit_axis(inner, out, row, shaped, mode);
            return;
        }
        if row.cmd_mode == "data" || row.trigger == Some(true) {
            self.pulse(inner, out, row, &key, address, mode);
            return;
        }
        if row.mode == "change" {
            let current = Self::change_value(value);
            let previous = inner.state.last.insert(key.clone(), current.clone());
            if previous.as_ref() != Some(&current) {
                self.pulse(inner, out, row, &key, address, mode);
            } else {
                self.trace(
                    || {
                        let shown = match &current {
                            Last::Num(n) => g(*n),
                            Last::Text(t) => t.clone(),
                        };
                        format!("{}: {shown} unchanged (no press)", row.name())
                    },
                    true,
                    false,
                    &format!("{} change", row.uid),
                );
            }
            return;
        }
        let Some(value) = value else {
            let trigger = row.trigger.unwrap_or(inner.settings.autorelease_no_arg);
            if trigger {
                self.pulse(inner, out, row, &key, address, mode);
            } else {
                Self::cancel_release(inner, &key);
                self.button(inner, out, row, &key, address, true, mode);
            }
            return;
        };
        Self::cancel_release(inner, &key);
        let pressed = osc::is_pressed(std::slice::from_ref(value));
        self.button(inner, out, row, &key, address, pressed, mode);
    }

    /// What a Change input compares: the number, else the text, else [`NO_VALUE`].
    fn change_value(value: Option<&Value>) -> Last {
        match value {
            Some(v) => osc::number(v).map_or_else(|| Last::Text(text_of(v)), Last::Num),
            None => Last::Text(NO_VALUE.to_owned()),
        }
    }

    /// Whether a Change input presses for this message: its value differs from the last one
    /// that reached the same state key (`apply_row` does the same).
    fn change_will_press(inner: &Inner, row: &Row, value: Option<&Value>) -> bool {
        let Some(address) = inner.state.last_address.get(&row.uid) else {
            return true;
        };
        let current = Self::change_value(value);
        inner.state.last.get(&row.state_key(address)) != Some(&current)
    }

    /// Notes the live value and last address.
    pub(super) fn note_live_in(
        &self,
        inner: &mut Inner,
        row: &Row,
        args: &[Value],
        synthetic: bool,
    ) {
        let value = args.get(row.source).filter(|v| !matches!(v, Value::Nil));
        let mut axis = None;
        let mut pressed = None;
        if row.input_type == InputType::JoystickAxis {
            if let Some(number) = value.and_then(osc::number) {
                if row.mode != "encoder" {
                    axis = Some(scale_axis(number, row.range_min, row.range_max));
                }
            }
        } else {
            let seen = value.is_none_or(|v| osc::is_pressed(std::slice::from_ref(v)));
            // An input that pulses (Change, data, trigger) shows the button's own state, not
            // the message's: an unchanged value presses nothing. The press and its release
            // then follow it (`note_button`). Send Test shows the value it sent.
            let pulses =
                row.mode == "change" || row.cmd_mode == "data" || row.trigger == Some(true);
            let now_pressed = if row.mode == "change" && !synthetic {
                Self::change_will_press(inner, row, value)
            } else {
                seen
            };
            pressed = Some(if pulses && !synthetic {
                inner.state.held.keys().any(|k| k.0 == row.uid)
            } else {
                seen
            });
            let was = inner
                .state
                .live
                .get(&row.uid)
                .and_then(|l| l.pressed)
                .unwrap_or(false);
            if now_pressed && !was && !synthetic {
                inner.state.pressed_since.insert(row.uid.clone());
            }
        }
        inner.state.live.insert(
            row.uid.clone(),
            Live {
                value: value.map(text_of),
                axis,
                pressed,
                last_seen: self.clock.monotonic(),
                synthetic,
            },
        );
    }
}
