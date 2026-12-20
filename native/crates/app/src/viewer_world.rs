// SPDX-License-Identifier: GPL-3.0-only

//! J3 (feature `qt`): what the vJoy Viewer's lists ask of the program and no other owner
//! answers ([`ViewerWorld`]): the device names' owner, the device list's shown names, the
//! input names of a known stick, the Run state and the main-thread check.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::error::Result;
use gremlin_core::notices::MainThread;
use gremlin_core::sync::lock;
use gremlin_ui::main_thread_qt::QtMainThread;

use crate::device_names::AppInputNames;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;
use crate::viewer_owners::ViewerWorld;

/// The Viewer's world over the program's owners.
pub(crate) struct ProgramViewerWorld {
    aliases: Arc<DeviceAliases>,
    devices: Arc<DeviceList>,
    inputs: Arc<AppInputNames>,
    osc: Arc<gremlin_core::osc_device::OscDevice>,
    engine: Weak<Engine>,
    /// What `assert_main` already warned about (Python warns once for each).
    warned: Mutex<HashSet<String>>,
}

impl ProgramViewerWorld {
    pub(crate) fn new(
        aliases: Arc<DeviceAliases>,
        devices: Arc<DeviceList>,
        inputs: Arc<AppInputNames>,
        osc: Arc<gremlin_core::osc_device::OscDevice>,
        engine: &Arc<Engine>,
    ) -> Self {
        Self {
            aliases,
            devices,
            inputs,
            osc,
            engine: Arc::downgrade(engine),
            warned: Mutex::default(),
        }
    }

    fn running(&self) -> bool {
        self.engine.upgrade().is_some_and(|e| e.run_active())
    }
}

impl ViewerWorld for ProgramViewerWorld {
    fn display_name(&self, key: &str, default: &str) -> String {
        self.aliases
            .display_name(key, default)
            .unwrap_or_else(|_| default.to_owned())
    }

    fn init_device_name(&self, uid: &str) -> Result<String> {
        Ok(self.devices.device_name(&uid.to_uppercase()))
    }

    /// `OscDevice().rows.uid_of(type, number) or ""`.
    fn osc_uid(&self, kind: &str, number: i64) -> String {
        gremlin_core::event::InputType::from_name(kind)
            .ok()
            .and_then(|kind| self.osc.uid_of(kind, number))
            .unwrap_or_default()
    }

    fn input_name(&self, guid: &str, kind: &str, id: i64) -> Option<String> {
        self.inputs.input_name_of_kind(guid, kind, id)
    }

    fn axis_positions(&self, uid: &str) -> Vec<(i64, f64)> {
        self.engine
            .upgrade()
            .map_or_else(Vec::new, |engine| engine.axis_positions(uid))
    }

    fn gremlin_running(&self) -> bool {
        self.running()
    }

    fn runtime_active(&self) -> bool {
        self.running()
    }

    fn run_mode(&self) -> String {
        self.engine
            .upgrade()
            .filter(|e| e.run_active())
            .map(|e| e.run_mode())
            .unwrap_or_default()
    }

    /// `threads.assert_main(what)`: off the main thread Python logs a warning, once for each
    /// `what` (it raises only under the test guards); nothing is raised here.
    fn assert_main(&self, what: &str) -> Option<String> {
        if !QtMainThread.is_main() && lock(&self.warned).insert(what.to_owned()) {
            let name = std::thread::current();
            ::log::warn!(
                target: "system",
                "{what} must run on the main thread, not on {}",
                name.name().unwrap_or("unnamed")
            );
        }
        None
    }
}
