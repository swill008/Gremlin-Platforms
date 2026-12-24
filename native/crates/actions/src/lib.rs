// SPDX-License-Identifier: GPL-3.0-only

//! The built-in actions.

pub mod axis_common;
pub mod axis_delta;
pub mod axis_sensitivity;
pub mod dual_axis_deadzone;
pub mod math;
pub mod merge_axis;
pub mod response_curve;
pub mod split_axis;

pub mod chain;
pub mod double_tap;
pub mod smart_toggle;
pub mod tempo;

pub mod change_mode;
pub mod description;
pub mod pause_resume;

pub mod macro_action;

pub mod condition;
pub mod hat_buttons;
pub mod load_profile;
pub mod map_to_logical_device;
pub mod reference;

pub mod map_to_keyboard;
pub mod map_to_mouse;
pub mod map_to_vjoy;
pub mod map_to_xbox;

pub mod play_sound;
pub mod run_command;
pub mod send_osc;
pub mod text_to_speech;

pub mod action_state;
pub mod gmap_write;
pub use gmap_write::py_sort::py_sort;
pub mod action_feedback;
pub(crate) mod log_once;
pub mod plugin_table;
pub mod props;
pub mod registry; // 16 S47-S50: each kind's declaration, installed into core's registry
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod testkit;
#[cfg(test)]
mod unplug_tests;
pub mod validity;
pub mod wait; // 16 S29-S39: the Wait box (declaration now; WAIT adds the run object)

use gremlin_core::wiring::ActionFactory;

/// Registers every ported action with the factory.
pub fn register_all(factory: &mut ActionFactory) {
    registry::install();
    axis_delta::register(factory);
    axis_sensitivity::register(factory);
    chain::register(factory);
    change_mode::register(factory);
    condition::register(factory);
    description::register(factory);
    double_tap::register(factory);
    dual_axis_deadzone::register(factory);
    hat_buttons::register(factory);
    load_profile::register(factory);
    macro_action::register(factory);
    map_to_keyboard::register(factory);
    map_to_logical_device::register(factory);
    map_to_mouse::register(factory);
    map_to_vjoy::register(factory);
    map_to_xbox::register(factory);
    merge_axis::register(factory);
    pause_resume::register(factory);
    play_sound::register(factory);
    reference::register(factory);
    response_curve::register(factory);
    run_command::register(factory);
    send_osc::register(factory);
    smart_toggle::register(factory);
    split_axis::register(factory);
    tempo::register(factory);
    text_to_speech::register(factory);
}
