// SPDX-License-Identifier: GPL-3.0-only

//! The script vJoy object (`output.ScriptVJoy`).

use std::sync::Arc;

use super::output::OutputModule;
use crate::event::{HatDirection, InputType, InputValue};
use crate::output::VJoyWrite;

// ---- The script vJoy object (`output.ScriptVJoy`) ------------------------------------------

/// The "vjoy" object user scripts get (`output.ScriptVJoy`): used like the old driver proxy
/// (`vjoy[1].button(3).is_pressed = True`) but every read and write goes through the output
/// module, so unclaimed outputs are blocked. The scripting crate wraps these calls:
/// `device(n)` for `vjoy[n]`, then `axis(..)` / `button(i)` / `hat(i)` and their getters
/// and setters. A read never opens a device; a write opens it only when claimed.
/// A read or write that meets a failing vJoy driver tells `failed` why.
#[derive(Clone)]
pub struct ScriptVJoy {
    pub(super) output: OutputModule,
    failed: VJoyFailed,
}

/// Told the reason when a script meets a failing vJoy driver.
pub type VJoyFailed = Arc<dyn Fn(String) + Send + Sync>;

/// One vJoy device as a script sees it: claimed outputs only (`output._ScriptDevice`).
#[derive(Clone)]
pub struct ScriptDevice {
    pub(super) vjoy: ScriptVJoy,
    pub(super) vjoy_id: u32,
}

/// A script's axis (`output._ScriptAxis`); `value` reads -1..1, `set_value` writes.
#[derive(Clone)]
pub struct ScriptAxis {
    pub(super) vjoy: ScriptVJoy,
    pub(super) vjoy_id: u32,
    axis_id: u32,
}

/// A script's button (`output._ScriptButton`).
#[derive(Clone)]
pub struct ScriptButton {
    pub(super) vjoy: ScriptVJoy,
    pub(super) vjoy_id: u32,
    button_id: u32,
}

/// A script's hat (`output._ScriptHat`).
#[derive(Clone)]
pub struct ScriptHat {
    pub(super) vjoy: ScriptVJoy,
    pub(super) vjoy_id: u32,
    hat_id: u32,
}

impl ScriptVJoy {
    pub fn new(output: OutputModule, failed: VJoyFailed) -> Self {
        Self { output, failed }
    }

    /// `vjoy[vjoy_id]`.
    pub fn device(&self, vjoy_id: u32) -> ScriptDevice {
        ScriptDevice {
            vjoy: self.clone(),
            vjoy_id,
        }
    }

    /// The axis at this place in the device's axis list ([`OutputModule::linear_axis_id`]).
    pub fn linear_axis_id(&self, vjoy_id: u32, linear_index: u32) -> Option<u32> {
        let axis = self.output.linear_axis_id(vjoy_id, linear_index);
        if axis.is_none() && !self.output.vjoy_claim(vjoy_id).axes.is_empty() {
            if let Some(reason) = self.output.open_failure(vjoy_id) {
                (self.failed)(reason);
            }
        }
        axis
    }

    pub(super) fn read(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        if let Some(reason) = self.output.vjoy_failure(vjoy_id, input_type, id) {
            (self.failed)(reason);
        }
        self.output.vjoy_value(vjoy_id, input_type, id)
    }

    pub(super) fn write(&self, vjoy_id: u32, write: VJoyWrite) {
        let outcome = self.output.write_vjoy_outcome(vjoy_id, write);
        if let Some(reason) = self.output.write_failure(vjoy_id, &outcome) {
            (self.failed)(reason);
        }
    }
}

impl ScriptDevice {
    pub fn vjoy_id(&self) -> u32 {
        self.vjoy_id
    }

    /// `device.axis(axis_id=, linear_index=)`: an axis by id, else by its place in the axis
    /// list (the linear axis id, which opens the device only for a claimed axis); none found
    /// is axis 0, which no claim has.
    pub fn axis(&self, axis_id: Option<u32>, linear_index: Option<u32>) -> ScriptAxis {
        let id = match (axis_id, linear_index) {
            (None, Some(index)) => self.vjoy.linear_axis_id(self.vjoy_id, index).unwrap_or(0),
            (id, _) => id.unwrap_or(0),
        };
        ScriptAxis {
            vjoy: self.vjoy.clone(),
            vjoy_id: self.vjoy_id,
            axis_id: id,
        }
    }

    pub fn button(&self, index: u32) -> ScriptButton {
        ScriptButton {
            vjoy: self.vjoy.clone(),
            vjoy_id: self.vjoy_id,
            button_id: index,
        }
    }

    pub fn hat(&self, index: u32) -> ScriptHat {
        ScriptHat {
            vjoy: self.vjoy.clone(),
            vjoy_id: self.vjoy_id,
            hat_id: index,
        }
    }
}

impl ScriptAxis {
    pub fn value(&self) -> f64 {
        match self
            .vjoy
            .read(self.vjoy_id, InputType::JoystickAxis, self.axis_id)
        {
            InputValue::Axis(v) => v,
            _ => 0.0,
        }
    }

    pub fn set_value(&self, value: f64) {
        self.vjoy
            .write(self.vjoy_id, VJoyWrite::Axis(self.axis_id, value));
    }
}

impl ScriptButton {
    pub fn is_pressed(&self) -> bool {
        matches!(
            self.vjoy
                .read(self.vjoy_id, InputType::JoystickButton, self.button_id),
            InputValue::Button(true)
        )
    }

    pub fn set_pressed(&self, pressed: bool) {
        self.vjoy
            .write(self.vjoy_id, VJoyWrite::Button(self.button_id, pressed));
    }
}

impl ScriptHat {
    pub fn direction(&self) -> HatDirection {
        match self
            .vjoy
            .read(self.vjoy_id, InputType::JoystickHat, self.hat_id)
        {
            InputValue::Hat(d) => d,
            _ => HatDirection::Center,
        }
    }

    pub fn set_direction(&self, direction: HatDirection) {
        self.vjoy
            .write(self.vjoy_id, VJoyWrite::Hat(self.hat_id, direction));
    }
}
