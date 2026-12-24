// SPDX-License-Identifier: GPL-3.0-only

//! The action registry's table: every kind's own `declaration()`, gathered once (16 S47-S50).

use gremlin_core::action_registry::{self, ActionDeclaration};

/// One declaration per kind, each from the kind's own file.
pub fn declarations() -> Vec<ActionDeclaration> {
    vec![
        crate::axis_delta::declaration(),
        crate::axis_sensitivity::declaration(),
        crate::chain::declaration(),
        crate::change_mode::declaration(),
        crate::condition::declaration(),
        crate::description::declaration(),
        crate::double_tap::declaration(),
        crate::dual_axis_deadzone::declaration(),
        crate::hat_buttons::declaration(),
        crate::load_profile::declaration(),
        crate::macro_action::declaration(),
        crate::map_to_keyboard::declaration(),
        crate::map_to_logical_device::declaration(),
        crate::map_to_mouse::declaration(),
        crate::map_to_vjoy::declaration(),
        crate::map_to_xbox::declaration(),
        crate::merge_axis::declaration(),
        crate::pause_resume::declaration(),
        crate::play_sound::declaration(),
        crate::response_curve::declaration(),
        crate::run_command::declaration(),
        crate::send_osc::declaration(),
        crate::smart_toggle::declaration(),
        crate::split_axis::declaration(),
        crate::tempo::declaration(),
        crate::text_to_speech::declaration(),
        crate::wait::declaration(),
    ]
}

/// Installs the table in core's registry. The program does it in the start's first step
/// (`start_steps::install_action_kinds`, called by `main`), before anything can read it; a test
/// that reads kinds installs them itself.
pub fn install() {
    action_registry::install(declarations());
}
