// SPDX-License-Identifier: GPL-3.0-only

//! One Xbox control into a pad's report (Python `vigem/xbox.py` `XboxPad.apply`,
//! `_stick_to_short`, `_trigger_to_byte`, `_HAT_BITS`, `_BUTTON_MASK`). The output module
//! hands the control and value; the report goes to ViGEm through
//! [`XboxOutput::update`](crate::xbox_output::XboxOutput::update).

use gremlin_core::event::HatDirection;
use gremlin_core::output::{XboxTarget, XboxValue};

use crate::abi::XusbReport;

// XUSB_BUTTON bits (vigem/vigem_commons.py).
pub const DPAD_UP: u16 = 0x0001;
pub const DPAD_DOWN: u16 = 0x0002;
pub const DPAD_LEFT: u16 = 0x0004;
pub const DPAD_RIGHT: u16 = 0x0008;
const DPAD_MASK: u16 = DPAD_UP | DPAD_DOWN | DPAD_LEFT | DPAD_RIGHT;

/// A button's bit; 0 for the sticks, triggers and the D-pad as a whole.
pub fn button_mask(target: XboxTarget) -> u16 {
    match target {
        XboxTarget::DpadUp => DPAD_UP,
        XboxTarget::DpadDown => DPAD_DOWN,
        XboxTarget::DpadLeft => DPAD_LEFT,
        XboxTarget::DpadRight => DPAD_RIGHT,
        XboxTarget::Start => 0x0010,
        XboxTarget::Back => 0x0020,
        XboxTarget::LeftThumb => 0x0040,
        XboxTarget::RightThumb => 0x0080,
        XboxTarget::LeftShoulder => 0x0100,
        XboxTarget::RightShoulder => 0x0200,
        XboxTarget::Guide => 0x0400,
        XboxTarget::A => 0x1000,
        XboxTarget::B => 0x2000,
        XboxTarget::X => 0x4000,
        XboxTarget::Y => 0x8000,
        _ => 0,
    }
}

/// The D-pad bits of a hat direction (`_HAT_BITS`).
pub fn dpad_bits(direction: HatDirection) -> u16 {
    let (x, y) = direction.xy();
    let horizontal = match x {
        1 => DPAD_RIGHT,
        -1 => DPAD_LEFT,
        _ => 0,
    };
    let vertical = match y {
        1 => DPAD_UP,
        -1 => DPAD_DOWN,
        _ => 0,
    };
    horizontal | vertical
}

/// Python `float(value)` / `bool(value)` of the value.
fn number(value: XboxValue) -> f64 {
    match value {
        XboxValue::Axis(v) => v,
        XboxValue::Button(b) => f64::from(u8::from(b)),
        XboxValue::Hat(d) => f64::from(u8::from(d != HatDirection::Center)),
    }
}

/// `_stick_to_short`.
pub fn stick(value: f64) -> i16 {
    // In -32767..=32767 after the clamp.
    (value.clamp(-1.0, 1.0) * 32767.0).round_ties_even() as i16
}

/// `_trigger_to_byte((value + 1) / 2)`: -1..1 as 0..255.
pub fn trigger(value: f64) -> u8 {
    // In 0..=255 after the clamp.
    (((value + 1.0) * 0.5).clamp(0.0, 1.0) * 255.0).round_ties_even() as u8
}

/// Sets one control in `report` (`XboxPad.apply` without the send).
pub fn apply(report: &mut XusbReport, target: XboxTarget, value: XboxValue) {
    match target {
        XboxTarget::LeftStickX => report.s_thumb_lx = stick(number(value)),
        XboxTarget::LeftStickY => report.s_thumb_ly = stick(number(value)),
        XboxTarget::RightStickX => report.s_thumb_rx = stick(number(value)),
        XboxTarget::RightStickY => report.s_thumb_ry = stick(number(value)),
        XboxTarget::LeftTrigger => report.b_left_trigger = trigger(number(value)),
        XboxTarget::RightTrigger => report.b_right_trigger = trigger(number(value)),
        XboxTarget::Dpad => {
            let direction = match value {
                XboxValue::Hat(d) => d,
                other if number(other) != 0.0 => HatDirection::North,
                _ => HatDirection::Center,
            };
            report.w_buttons = (report.w_buttons & !DPAD_MASK) | dpad_bits(direction);
        }
        other => {
            let mask = button_mask(other);
            if number(value) != 0.0 {
                report.w_buttons |= mask;
            } else {
                report.w_buttons &= !mask;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_fill_the_report_as_python_does() {
        let mut report = XusbReport::default();
        apply(&mut report, XboxTarget::A, XboxValue::Button(true));
        apply(&mut report, XboxTarget::LeftStickX, XboxValue::Axis(1.0));
        apply(&mut report, XboxTarget::RightStickY, XboxValue::Axis(-2.0));
        apply(&mut report, XboxTarget::LeftTrigger, XboxValue::Axis(1.0));
        apply(&mut report, XboxTarget::RightTrigger, XboxValue::Axis(0.0));
        apply(
            &mut report,
            XboxTarget::Dpad,
            XboxValue::Hat(HatDirection::NorthEast),
        );
        assert_eq!(report.w_buttons, 0x1000 | DPAD_UP | DPAD_RIGHT);
        assert_eq!(report.s_thumb_lx, 32767);
        assert_eq!(report.s_thumb_ry, -32767);
        assert_eq!(report.b_left_trigger, 255);
        // round(127.5) is 128 in Python (half to even).
        assert_eq!(report.b_right_trigger, 128);
        apply(
            &mut report,
            XboxTarget::Dpad,
            XboxValue::Hat(HatDirection::Center),
        );
        apply(&mut report, XboxTarget::A, XboxValue::Button(false));
        assert_eq!(report.w_buttons, 0);
    }
}
