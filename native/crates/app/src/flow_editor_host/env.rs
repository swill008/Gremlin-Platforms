// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's [`FlowEditorEnv`] over the program's owners: the one open profile
//! ([`ProfileHost`], announced through its `OpenProfile::announce`, R6), the program settings
//! (the side panels' state, `device_map::options`), the device list and the Run's engine (the
//! Setup tree, the outputs, R8's state) and the Run's observers (the live layer).
//!
//! It also holds the one reading of R8 for the pages: [`gate_state`].

use std::sync::{Arc, Weak};

use gremlin_core::config::Config;
use gremlin_core::device_class::UUID_LOGICAL_DEVICE;
use gremlin_core::event::InputType;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::notices::NoticeHub;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::references::control_word;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::flow_editor::{
    FlowEditorEnv, FlowRunState, LiveSink, SetupControl, SetupDevice, SetupOutput, SetupSource,
};
use gremlin_ui::device_map::options;
use serde_json::{Map, Value};

use super::live::Watches;
use crate::profile_host::ProfileHost;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;

/// R8, the one reading of the gates' state, shared by the editor's chart and the rows' hover
/// (PAGEBACK's `app/layout_world.rs`): the Run's mode while the profile is running, else the
/// main window's mode, "" when neither; and whether the Run is paused.
pub(crate) fn gate_state() -> (String /* active mode */, bool /* paused */) {
    let engine = crate::listener_host::program_engine();
    match engine.filter(|e| e.run_active()) {
        Some(engine) => (engine.run_mode(), engine.run_paused()),
        None => (shown_mode(), false),
    }
}

/// The main window's mode (`profile.state`'s `mode`); "" with no main window.
fn shown_mode() -> String {
    #[cfg(feature = "qt")]
    {
        crate::program_screens::shown_mode().unwrap_or_default()
    }
    #[cfg(not(feature = "qt"))]
    {
        String::new()
    }
}

/// The env over the program's owners.
pub(crate) struct ProgramFlowEnv {
    pub(crate) host: Arc<ProfileHost>,
    pub(crate) config: Arc<Config>,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) devices: Option<Arc<DeviceList>>,
    pub(crate) engine: Option<Weak<Engine>>,
    pub(crate) watches: Watches,
}

impl ProgramFlowEnv {
    fn engine(&self) -> Option<Arc<Engine>> {
        self.engine.as_ref().and_then(Weak::upgrade)
    }

    /// The joystick devices plugged in now, each with its axes, buttons and hats.
    fn plugged(&self) -> Vec<SetupDevice> {
        let Some(devices) = &self.devices else {
            return Vec::new();
        };
        let engine = self.engine();
        devices
            .physical_devices()
            .into_iter()
            .map(|d| {
                let guid = normalize_uuid(&d.guid);
                let name = engine
                    .as_ref()
                    .map_or_else(|| d.name.clone(), |e| e.device_shown_name(&guid));
                let mut controls: Vec<SetupControl> = d
                    .axes
                    .iter()
                    .map(|&axis| SetupControl {
                        input_type: InputType::JoystickAxis,
                        index: axis,
                        label: engine.as_ref().map_or_else(
                            || control_word(&guid, "axis", &axis.to_string()),
                            |e| e.axis_label(&guid, axis),
                        ),
                    })
                    .collect();
                for (kind, word, count) in [
                    (InputType::JoystickButton, "button", d.button_count),
                    (InputType::JoystickHat, "hat", d.hat_count),
                ] {
                    controls.extend((1..=count).map(|n| SetupControl {
                        input_type: kind,
                        index: n,
                        label: control_word(&guid, word, &n.to_string()),
                    }));
                }
                SetupDevice {
                    guid,
                    name,
                    plugged: true,
                    controls,
                }
            })
            .collect()
    }
}

impl FlowEditorEnv for ProgramFlowEnv {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        self.host.with_open(|model| f(model));
        true
    }

    fn profile_file(&self) -> String {
        self.host
            .profile_path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.host.facts()
    }

    fn run_state(&self) -> FlowRunState {
        let running = self.engine().is_some_and(|e| e.run_active());
        let (mode, paused) = gate_state();
        FlowRunState {
            running,
            paused,
            mode,
        }
    }

    fn setup_source(&self) -> SetupSource {
        let logical = self
            .facts()
            .map(|facts| {
                facts
                    .logical()
                    .controls()
                    .iter()
                    .map(|c| SetupControl {
                        input_type: c.input_type,
                        index: c.id,
                        label: control_word(
                            UUID_LOGICAL_DEVICE,
                            c.input_type.name(),
                            &c.id.to_string(),
                        ),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let outputs = self
            .engine()
            .map(|e| {
                e.output_vjoy_ids()
                    .into_iter()
                    .map(|id| SetupOutput {
                        id: format!("vjoy {id}"),
                        name: format!("vJoy {id}"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        SetupSource {
            devices: self.plugged(),
            logical,
            outputs,
        }
    }

    fn panel_state(&self, id: &str) -> Map<String, Value> {
        options::side_panel_state(&*self.config, id).unwrap_or_else(|e| {
            ::log::warn!(target: "system", "Binding Flow Editor: panel {id} not read: {e}");
            options::side_panel_default(id)
        })
    }

    fn set_panel_state(&self, id: &str, state: &Value) -> bool {
        options::set_side_panel_state(&*self.config, id, state).unwrap_or_else(|e| {
            ::log::warn!(target: "system", "Binding Flow Editor: panel {id} not kept: {e}");
            false
        })
    }

    fn reset_panels(&self, ids: &[&str]) {
        if let Err(e) = options::reset_side_panels(&*self.config, ids) {
            ::log::warn!(target: "system", "Binding Flow Editor: Reset Panels failed: {e}");
        }
    }

    fn announce(&self) {
        OpenProfile::announce(&*self.host);
    }

    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::clone(&self.notices)
    }

    fn watch(&self, sink: LiveSink) -> u64 {
        self.watches.watch(sink)
    }

    fn unwatch(&self, id: u64) {
        self.watches.unwatch(id);
    }
}
