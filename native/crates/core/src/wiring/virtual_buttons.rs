// SPDX-License-Identifier: GPL-3.0-only

//! Buttons made from an axis range or hat directions.

use std::collections::HashSet;

use crate::error::{ErrorText, GremlinError, Result};
use crate::event::{AxisButtonDirection, Event, HatDirection, InputType, InputValue};
use crate::profile_xml::Element;
use crate::pyfloat::python_float;

// ---- Buttons made from an axis range or hat directions -----------------------------------

/// The up/down state of a virtual button (`code_runner.VirtualButton._fsm`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ButtonState {
    pub(super) down: bool,
}

impl ButtonState {
    pub(super) fn press(&mut self) -> bool {
        !std::mem::replace(&mut self.down, true)
    }

    pub(super) fn release(&mut self) -> bool {
        std::mem::replace(&mut self.down, false)
    }
}

/// An axis range as a button (06 S39; `code_runner.VirtualAxisButton`).
#[derive(Clone, Debug)]
pub struct VirtualAxisButton {
    lower_limit: f64,
    upper_limit: f64,
    pub(super) direction: AxisButtonDirection,
    last_value: Option<f64>,
    held_from_start: bool,
    state: ButtonState,
}

impl VirtualAxisButton {
    pub fn new(lower_limit: f64, upper_limit: f64, direction: AxisButtonDirection) -> Self {
        Self {
            lower_limit,
            upper_limit,
            direction,
            last_value: None,
            held_from_start: false,
            state: ButtonState::default(),
        }
    }

    /// The button states this axis value sends, in order.
    pub fn update(&mut self, value: f64) -> Vec<bool> {
        let inside = self.lower_limit <= value && value <= self.upper_limit;
        let Some(last) = self.last_value.replace(value) else {
            // First value of the Run: nothing is sent, inside or not.
            self.held_from_start = inside;
            return Vec::new();
        };
        let moved = if last < value {
            AxisButtonDirection::Below
        } else if last > value {
            AxisButtonDirection::Above
        } else {
            AxisButtonDirection::Anywhere
        };
        let valid_direction =
            moved == self.direction || self.direction == AxisButtonDirection::Anywhere;
        let jumped = (last < self.lower_limit && value > self.upper_limit)
            || (last > self.upper_limit && value < self.lower_limit);
        if jumped {
            if !valid_direction {
                return Vec::new();
            }
            self.state.press();
            self.state.release();
            return vec![true, false];
        }
        if self.held_from_start {
            if !inside {
                self.held_from_start = false;
            }
            return Vec::new();
        }
        if inside && valid_direction {
            return if self.state.press() {
                vec![true]
            } else {
                Vec::new()
            };
        }
        if inside {
            return Vec::new();
        }
        if self.state.release() {
            vec![false]
        } else {
            Vec::new()
        }
    }
}

/// Hat directions as a button (`code_runner.VirtualHatButton`).
#[derive(Clone, Debug)]
pub struct VirtualHatButton {
    directions: Vec<HatDirection>,
    state: ButtonState,
}

impl VirtualHatButton {
    pub fn new(mut directions: Vec<HatDirection>) -> Self {
        // profile.VirtualHatButton keeps list(set(directions)).
        let mut seen = HashSet::new();
        directions.retain(|d| seen.insert(*d));
        Self {
            directions,
            state: ButtonState::default(),
        }
    }

    pub fn update(&mut self, value: Option<HatDirection>) -> Vec<bool> {
        let pressed = value.is_some_and(|d| self.directions.contains(&d));
        let changed = if pressed {
            self.state.press()
        } else {
            self.state.release()
        };
        if changed {
            vec![pressed]
        } else {
            Vec::new()
        }
    }
}

/// A virtual button of either kind.
#[derive(Clone, Debug)]
pub enum VirtualButton {
    Axis(VirtualAxisButton),
    Hat(VirtualHatButton),
}

impl VirtualButton {
    /// From a binding's `<virtual-button>` (`profile.VirtualAxisButton/VirtualHatButton.from_xml`).
    pub fn from_element(input_type: InputType, element: &Element) -> Result<Self> {
        let text = |tag: &str| {
            element
                .child(tag)
                .and_then(Element::text)
                // Python `read_subelement` raises ProfileError here (logged when made).
                .ok_or_else(|| GremlinError::profile(format!("<virtual-button> has no <{tag}>")))
        };
        let float = |tag: &str| -> Result<f64> {
            let t = text(tag)?;
            python_float(&t)
                // UNLOGGED: Python's `float(x.text)` raises ValueError, not a GremlinError.
                .ok_or_else(|| {
                    GremlinError::Profile(ErrorText::unlogged(format!(
                        "<{tag}> '{t}' is not a number"
                    )))
                })
        };
        match input_type {
            InputType::JoystickAxis => Ok(Self::Axis(VirtualAxisButton::new(
                float("lower-limit")?,
                float("upper-limit")?,
                AxisButtonDirection::from_name(&text("axis-button-direction")?)
                    // UNLOGGED: `e` is Python's GremlinError from `to_enum`, already logged when made.
                    .map_err(|e| GremlinError::Profile(ErrorText::unlogged(e.to_string())))?,
            ))),
            InputType::JoystickHat => {
                let directions = element
                    .elements()
                    .filter(|e| e.tag == "hat-direction")
                    .map(|e| HatDirection::from_name(&e.text().unwrap_or_default()))
                    .collect::<Result<Vec<_>>>()
                    // UNLOGGED: `e` is Python's GremlinError from `to_enum`, already logged when made.
                    .map_err(|e| GremlinError::Profile(ErrorText::unlogged(e.to_string())))?;
                Ok(Self::Hat(VirtualHatButton::new(directions)))
            }
            // UNLOGGED: Rust-only guard; Python has no such text.
            other => Err(GremlinError::Profile(ErrorText::unlogged(format!(
                "A {} input has no virtual button",
                other.name()
            )))),
        }
    }

    pub(super) fn update(&mut self, event: &Event) -> Vec<bool> {
        match self {
            Self::Axis(button) => button.update(match event.value {
                InputValue::Axis(v) => v,
                _ => 0.0,
            }),
            Self::Hat(button) => button.update(match event.value {
                InputValue::Hat(d) => Some(d),
                _ => None,
            }),
        }
    }

    pub(super) fn is_down(&self) -> bool {
        match self {
            Self::Axis(b) => b.state.down,
            Self::Hat(b) => b.state.down,
        }
    }
}
