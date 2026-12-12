// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 skeleton (J1 group C): the device list owner, the port of Python's
//! `joystick_devices_initialization` (the device list, the vJoy checks and their notices)
//! and `event_handler`'s hot-plug handling (start-up steps 37-39).

use gremlin_core::error::GremlinError;
use gremlin_core::Result;

/// Reads the devices and runs the vJoy checks at start-up.
pub(crate) fn initialize() -> Result<()> {
    Err(GremlinError::MissingImplementation(
        "app::runtime::devices is stage J1 group C's".to_owned(),
    ))
}
