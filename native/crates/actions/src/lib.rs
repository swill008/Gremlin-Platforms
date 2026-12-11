// SPDX-License-Identifier: GPL-3.0-only

//! The built-in actions.

pub mod math;

pub mod change_mode;
pub mod description;
pub mod pause_resume;

use gremlin_core::wiring::ActionFactory;

/// Registers every ported action with the factory.
pub fn register_all(factory: &mut ActionFactory) {
    change_mode::register(factory);
    description::register(factory);
    pause_resume::register(factory);
}
