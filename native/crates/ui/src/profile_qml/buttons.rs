// SPDX-License-Identifier: GPL-3.0-only

//! `VirtualButtonModel` (an axis range or hat directions used as a button: the binding's
//! virtual button) and `HatDirectionModel` (a list of hat directions), from
//! the old profile code. The old model edited the binding's `VirtualAxisButton` /
//! `VirtualHatButton` object in place; here the binding's `<virtual-button>` element is
//! read and written through the open profile ([`BindingAt`]).

use gremlin_core::event::{AxisButtonDirection, HatDirection};
use gremlin_core::profile_xml::{Element, Node};
use gremlin_core::py_repr::float_repr;

use super::bindings::{BindingAt, Hold};
use super::{edit_refused, with_open, Out, ProfilePort, SlotError};

/// The hat directions in the order of the models' properties (`hatNorth` ...
/// `hatNorthWest`).
pub const HAT_PROPERTIES: [(&str, HatDirection); 8] = [
    ("hatNorth", HatDirection::North),
    ("hatNorthEast", HatDirection::NorthEast),
    ("hatEast", HatDirection::East),
    ("hatSouthEast", HatDirection::SouthEast),
    ("hatSouth", HatDirection::South),
    ("hatSouthWest", HatDirection::SouthWest),
    ("hatWest", HatDirection::West),
    ("hatNorthWest", HatDirection::NorthWest),
];

fn child_float(button: &Element, tag: &str) -> f64 {
    button
        .child(tag)
        .and_then(Element::text)
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0.0)
}

fn set_child_text(button: &mut Element, tag: &str, text: &str) {
    for node in &mut button.children {
        if let Node::Element(e) = node {
            if e.tag == tag {
                e.set_text(text);
                return;
            }
        }
    }
    button
        .children
        .push(Node::Element(Element::with_text(tag, text)));
}

/// The directions a `<virtual-button>` holds (`hat-direction` entries), in order.
pub fn hat_directions(button: &Element) -> Vec<HatDirection> {
    button
        .elements()
        .filter(|e| e.tag == "hat-direction")
        .filter_map(|e| e.text().and_then(|t| HatDirection::from_name(&t).ok()))
        .collect()
}

fn write_hat_directions(button: &mut Element, directions: &[HatDirection]) {
    button
        .children
        .retain(|n| !matches!(n, Node::Element(e) if e.tag == "hat-direction"));
    for d in directions {
        button
            .children
            .push(Node::Element(Element::with_text("hat-direction", d.name())));
    }
}

/// `_set_hat_state` on a direction list: true when it changed.
pub fn set_hat_state(
    directions: &mut Vec<HatDirection>,
    direction: HatDirection,
    on: bool,
) -> bool {
    match (on, directions.iter().position(|d| *d == direction)) {
        (true, None) => {
            directions.push(direction);
            true
        }
        (false, Some(at)) => {
            directions.remove(at);
            true
        }
        _ => false,
    }
}

/// `VirtualButtonModel`: the virtual button of one binding.
#[derive(Debug, Clone)]
pub struct VirtualButton {
    at: BindingAt,
    /// The control box dialog's hold, shared with its binding model (None: writes the profile).
    hold: Option<Hold>,
}

impl VirtualButton {
    // TEMP (TMP-1243): removed at wave 3 REMOVE (the page rows' header goes): a button with no
    // hold writes the profile at once.
    pub fn new(at: BindingAt) -> Self {
        Self { at, hold: None }
    }

    /// The virtual button of the control box dialog's binding: its edits go into `hold`.
    pub fn held(at: BindingAt, hold: Option<Hold>) -> Self {
        Self { at, hold }
    }

    /// The dialog's hold, if any.
    pub fn hold(&self) -> Option<&Hold> {
        self.hold.as_ref()
    }

    pub fn at(&self) -> &BindingAt {
        &self.at
    }

    fn read(&self, port: &dyn ProfilePort) -> Option<Element> {
        with_open(port, |m| self.at.virtual_button_in(m, self.hold.as_ref())).flatten()
    }

    fn edit(
        &self,
        port: &dyn ProfilePort,
        change: impl FnOnce(&mut Element) -> bool,
    ) -> Result<bool, SlotError> {
        if edit_refused(port) {
            return Ok(false);
        }
        let Some(result) = with_open(port, |m| {
            let Some(mut button) = self.at.virtual_button_in(m, self.hold.as_ref()) else {
                return Ok(false);
            };
            if !change(&mut button) {
                return Ok(false);
            }
            self.at
                .set_virtual_button_in(m, button, self.hold.as_ref())
                .map(|()| true)
        }) else {
            return Ok(false);
        };
        result
    }

    /// `lowerLimit`.
    pub fn lower_limit(&self, port: &dyn ProfilePort) -> f64 {
        self.read(port)
            .map_or(0.0, |b| child_float(&b, "lower-limit"))
    }

    /// `upperLimit`.
    pub fn upper_limit(&self, port: &dyn ProfilePort) -> f64 {
        self.read(port)
            .map_or(0.0, |b| child_float(&b, "upper-limit"))
    }

    fn set_limit(
        &self,
        port: &dyn ProfilePort,
        tag: &str,
        value: f64,
        signal: &'static str,
    ) -> Result<Vec<Out>, SlotError> {
        let changed = self.edit(port, |b| {
            if value == child_float(b, tag) {
                return false;
            }
            set_child_text(b, tag, &float_repr(value.clamp(-1.0, 1.0)));
            true
        })?;
        Ok(if changed {
            vec![Out::Signal(signal)]
        } else {
            Vec::new()
        })
    }

    /// The `lowerLimit` setter: clamped to -1..1.
    pub fn set_lower_limit(
        &self,
        port: &dyn ProfilePort,
        value: f64,
    ) -> Result<Vec<Out>, SlotError> {
        self.set_limit(port, "lower-limit", value, "lowerLimitChanged")
    }

    /// The `upperLimit` setter: clamped to -1..1.
    pub fn set_upper_limit(
        &self,
        port: &dyn ProfilePort,
        value: f64,
    ) -> Result<Vec<Out>, SlotError> {
        self.set_limit(port, "upper-limit", value, "upperLimitChanged")
    }

    /// `direction` (`AxisButtonDirection.to_string`).
    pub fn direction(&self, port: &dyn ProfilePort) -> String {
        self.read(port)
            .and_then(|b| b.child("axis-button-direction").and_then(Element::text))
            .and_then(|t| AxisButtonDirection::from_name(&t).ok())
            .map(|d| d.name().to_owned())
            .unwrap_or_default()
    }

    /// The `direction` setter (`AxisButtonDirection.to_enum(value.lower())`; an unknown
    /// name is refused).
    pub fn set_direction(
        &self,
        port: &dyn ProfilePort,
        value: &str,
    ) -> Result<Vec<Out>, SlotError> {
        let wanted = AxisButtonDirection::from_name(&value.to_lowercase())
            .map_err(|e| SlotError::gremlin(&e))?;
        let changed = self.edit(port, |b| {
            let now = b
                .child("axis-button-direction")
                .and_then(Element::text)
                .and_then(|t| AxisButtonDirection::from_name(&t).ok());
            if now == Some(wanted) {
                return false;
            }
            set_child_text(b, "axis-button-direction", wanted.name());
            true
        })?;
        Ok(if changed {
            vec![Out::Signal("directionChanged")]
        } else {
            Vec::new()
        })
    }

    /// `hatNorth` ... `hatNorthWest`.
    pub fn hat_state(&self, port: &dyn ProfilePort, direction: HatDirection) -> bool {
        self.read(port)
            .is_some_and(|b| hat_directions(&b).contains(&direction))
    }

    /// Their setters.
    pub fn set_hat_state(
        &self,
        port: &dyn ProfilePort,
        direction: HatDirection,
        on: bool,
    ) -> Result<Vec<Out>, SlotError> {
        let changed = self.edit(port, |b| {
            let mut list = hat_directions(b);
            if !set_hat_state(&mut list, direction, on) {
                return false;
            }
            write_hat_directions(b, &list);
            true
        })?;
        Ok(if changed {
            vec![Out::Signal("hatDirectionChanged")]
        } else {
            Vec::new()
        })
    }
}

/// `HatDirectionModel`: a list of hat directions the model owns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HatDirections {
    pub directions: Vec<HatDirection>,
}

impl HatDirections {
    pub fn state(&self, direction: HatDirection) -> bool {
        self.directions.contains(&direction)
    }

    pub fn set_state(&mut self, direction: HatDirection, on: bool) -> Vec<Out> {
        if set_hat_state(&mut self.directions, direction, on) {
            vec![Out::Signal("directionsChanged")]
        } else {
            Vec::new()
        }
    }
}
