// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the name tables of the step kinds (input types, hat directions, mouse buttons,
//! known steps, listener kinds).

use super::*;

/// The input types by `InputType.to_string`.
pub(super) const INPUT_TYPES: [&str; 7] = [
    "axis",
    "button",
    "hat",
    "key",
    "mouse",
    "virtual-button",
    "invalid",
];
pub(super) const HAT_DIRECTIONS: [&str; 9] = [
    "center",
    "north",
    "north-east",
    "east",
    "south-east",
    "south",
    "south-west",
    "west",
    "north-west",
];
pub(super) const MOUSE_BUTTONS: [&str; 7] = [
    "Left",
    "Right",
    "Middle",
    "Forward",
    "Back",
    "Wheel Up",
    "Wheel Down",
];
pub(super) const ZERO_UUID: &str = "00000000-0000-0000-0000-000000000000";
pub(super) const KNOWN_STEPS: [&str; 8] = [
    "joystick",
    "key",
    "logical-device",
    "mouse-button",
    "mouse-motion",
    "osc",
    "pause",
    "vjoy",
];
/// `EventListener`'s signals the recorder connects (`<kind>_event`).
pub(super) const LISTENER_KINDS: [&str; 4] = ["joystick", "keyboard", "mouse", "virtual"];
