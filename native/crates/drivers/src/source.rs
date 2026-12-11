// SPDX-License-Identifier: GPL-3.0-only

//! The joystick input edge: [`JoystickSource`] and its dill implementation.

use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::Result;

use crate::abi::DeviceSummary;
use crate::dill::Dill;
use crate::events::{self, EventQueue};

/// Where joystick devices and their input events come from (dill, or a fake in tests).
pub trait JoystickSource: Send + Sync {
    /// Every device the driver lists, in its order.
    fn devices(&self) -> Vec<DeviceSummary>;
    /// Delivers input and device-change events into `queue` from now on.
    fn start(&self, queue: EventQueue) -> Result<()>;
    /// Stops delivery; events that still arrive are dropped and counted. Returns at once.
    fn stop(&self);
}

/// dill.dll as the [`JoystickSource`].
pub struct DillSource {
    dill: Dill,
    initialised: AtomicBool,
}

impl DillSource {
    pub fn new(dill: Dill) -> Self {
        Self {
            dill,
            initialised: AtomicBool::new(false),
        }
    }
}

impl JoystickSource for DillSource {
    fn devices(&self) -> Vec<DeviceSummary> {
        let functions = self.dill.functions();
        // SAFETY: the functions belong to the loaded `self.dill`, take and return plain
        // values, and are called with their declared signatures.
        let count = unsafe { (functions.get_device_count)() };
        (0..count)
            // SAFETY: as above; `index` is below the count dill reported.
            .map(|index| unsafe { (functions.get_device_information_by_index)(index) })
            .collect()
    }

    fn start(&self, queue: EventQueue) -> Result<()> {
        events::install(queue);
        let functions = self.dill.functions();
        if !self.initialised.swap(true, Ordering::SeqCst) {
            // SAFETY: dill's `init` takes nothing; called once per loaded DLL (Python DILL.init).
            unsafe { (functions.init)() };
        }
        // SAFETY: the callbacks are `extern "C"` functions with dill's declared signatures
        // that live for the whole program; they only enqueue (AGENTS.md).
        unsafe {
            (functions.set_device_change_callback)(Some(events::on_device_change));
            (functions.set_input_event_callback)(Some(events::on_input_event));
        }
        Ok(())
    }

    fn stop(&self) {
        // The callbacks stay set (Python sets no-op ones); with no queue they only count.
        events::uninstall();
    }
}
