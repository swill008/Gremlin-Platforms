// SPDX-License-Identifier: GPL-3.0-only

//! The PATH line of a record (01 S225) and the value and control words it is written in.

use super::{ClaimStep, PathRecord, PathStep};
use crate::event::{HatDirection, InputId, InputType, InputValue};
use crate::flow::OUT;

impl PathRecord {
    /// The PATH line's detail (01 S225: control, then the steps, ` · ` between): the value, the
    /// claim step, the mode, the round of a Wait loop, each binding and why it ran or not, the
    /// boxes that ran with the points they took ("Condition → true, Tempo → long"), the outputs
    /// and the whole time.
    pub fn line_text(&self) -> String {
        let value = if self.control.starts_with("axis") {
            format!("{:+.3}", self.raw)
        } else if self.control.starts_with("hat") {
            hat_of(self.raw).name().to_owned()
        } else {
            format!("{}", self.raw)
        };
        let claim = match &self.claim {
            ClaimStep::Free => "claim free".to_owned(),
            ClaimStep::Claimed { by } => format!("claimed by {by}"),
            ClaimStep::NoClaimStep => "no claim step".to_owned(),
        };
        let mut parts = vec![
            format!("{} = {value}", self.control),
            claim,
            format!("mode {}", self.mode),
        ];
        if let Some(round) = self.round {
            parts.push(format!("round {round}"));
        }
        if self.bindings.is_empty() && self.round.is_none() {
            parts.push("no binding".to_owned());
        }
        for reason in &self.bindings {
            let why = if reason.ran {
                "ran".to_owned()
            } else {
                format!("not run: {}", reason.why.words())
            };
            parts.push(format!(
                "binding {} ({}) {why}",
                reason.binding.n, reason.binding.mode
            ));
        }
        if !self.steps.is_empty() {
            let steps: Vec<String> = self.steps.iter().map(step_text).collect();
            parts.push(steps.join(", "));
        }
        if !self.outputs.is_empty() {
            parts.push(self.outputs.join(", "));
        }
        if let Some((_, us)) = self.steps_us.iter().find(|(step, _)| step == "total") {
            #[allow(
                clippy::cast_precision_loss,
                reason = "microseconds of one input, far below 2^52"
            )]
            let ms = *us as f64 / 1000.0;
            parts.push(format!("{ms:.2} ms"));
        }
        parts.join(" · ")
    }
}

/// One box in the PATH line: its name, then the points it took ("Tempo → long"; a box's one
/// point "out" is not written), or where the press stopped ("Condition (stopped here: condition
/// false)", the chart's words, 16 S109).
fn step_text(step: &PathStep) -> String {
    let mut points: Vec<&str> = Vec::new();
    for taken in &step.took {
        let point = taken.point.as_str();
        if point != OUT && !points.contains(&point) {
            points.push(point);
        }
    }
    let mut text = step.name.clone();
    if !points.is_empty() {
        text.push_str(" → ");
        text.push_str(&points.join(", "));
    }
    if let Some(stop) = &step.stop {
        text.push_str(&format!(" (stopped here: {})", stop.stop_words()));
    }
    text
}

/// A hat direction in degrees, north 0 and clockwise; the centre -1.
fn hat_degrees(direction: HatDirection) -> f64 {
    match direction {
        HatDirection::Center => -1.0,
        HatDirection::North => 0.0,
        HatDirection::NorthEast => 45.0,
        HatDirection::East => 90.0,
        HatDirection::SouthEast => 135.0,
        HatDirection::South => 180.0,
        HatDirection::SouthWest => 225.0,
        HatDirection::West => 270.0,
        HatDirection::NorthWest => 315.0,
    }
}

/// The direction nearest `degrees`; below 0 the centre.
pub(super) fn hat_of(degrees: f64) -> HatDirection {
    const AROUND: [HatDirection; 8] = [
        HatDirection::North,
        HatDirection::NorthEast,
        HatDirection::East,
        HatDirection::SouthEast,
        HatDirection::South,
        HatDirection::SouthWest,
        HatDirection::West,
        HatDirection::NorthWest,
    ];
    if degrees < 0.0 || !degrees.is_finite() {
        return HatDirection::Center;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a finite angle from 0 up, rounded to one of eight steps"
    )]
    let step = ((degrees % 360.0) / 45.0).round() as usize % 8;
    AROUND[step]
}

/// A value as a number: an axis as it is, a button 1 or 0, a hat in degrees.
pub(in crate::wiring) fn raw_of(value: InputValue) -> f64 {
    match value {
        InputValue::Axis(v) => v,
        InputValue::Button(pressed) => f64::from(u8::from(pressed)),
        InputValue::Hat(direction) => hat_degrees(direction),
    }
}

/// A control's number: a key as the profile stores it (`extended << 8 | scan code`).
pub(super) fn control_number(identifier: InputId) -> u32 {
    match identifier {
        InputId::Index(n) => n,
        InputId::Key {
            scan_code,
            extended,
        } => (u32::from(extended) << 8) | scan_code,
    }
}

/// "button 3", "axis 2", "hat 1", "key 30".
pub(in crate::wiring) fn control_text(input_type: InputType, identifier: InputId) -> String {
    let word = match input_type {
        InputType::JoystickAxis => "axis",
        InputType::JoystickButton => "button",
        InputType::JoystickHat => "hat",
        InputType::Keyboard => "key",
        InputType::Mouse => "mouse",
        InputType::VirtualButton => "virtual button",
        InputType::Invalid => "input",
    };
    format!("{word} {}", control_number(identifier))
}
