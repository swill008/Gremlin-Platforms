// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's [`FlowEditorEnv`] over the program's owners: the one open profile
//! ([`ProfileHost`], announced through its `OpenProfile::announce`, R6), the program settings
//! (the side panels' state, `device_map::options`), the device list and the Run's engine (the
//! Setup tree, the outputs, R8's state) and the Run's observers (the live layer). The Setup
//! tree's plugged devices are the program's device list (`physical_devices`, the list
//! `devices.info` and the Trace tab read; it follows `test.plug`), named by the engine's
//! `device_shown_name`, their controls by `references::input_label` (the lead, 21:59).
//!
//! It also holds the one reading of R8 for the pages: [`gate_state`].

use std::sync::{Arc, Weak};

use gremlin_core::config::Config;
use gremlin_core::device_class::UUID_LOGICAL_DEVICE;
use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::notices::NoticeHub;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::references::{control_word, input_label, IdKey};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::observe::ObserverId;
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
/// (PAGEBACK's `app/layout_world.rs`). It reads exactly `profile.state`'s sources, so the two
/// cannot drift: the active mode is the Run's `state()["mode"]` while `run_active()` (as
/// `profile.state`'s `run_mode`, `app/shell/data_calls.rs:388-393`), else the main window's mode
/// (`program_screens::shown_mode()`, `profile.state`'s `mode`), "" when neither; paused is the
/// main window's `gremlin_paused` (`profile.state`'s `paused`, `data_calls/profile.rs:44`).
/// Never called inside the profile's lock (R7): the Run's `state()` counts Health through it.
pub(crate) fn gate_state() -> (String /* active mode */, bool /* paused */) {
    let running = crate::listener_host::program_engine().filter(|e| e.run_active());
    let mode = match running {
        Some(engine) => engine.state()["mode"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_default(),
        None => shown_mode(),
    };
    (mode, window_paused())
}

/// The main window's mode; "" with no main window.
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

/// The main window's `gremlin_paused`; false with no main window.
fn window_paused() -> bool {
    #[cfg(feature = "qt")]
    {
        crate::program_screens::backend_owner().is_some_and(|address| {
            gremlin_ui::backend_model::call_address(
                address,
                "gremlin_paused",
                &serde_json::json!([]),
            )
            .get("ok")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        })
    }
    #[cfg(not(feature = "qt"))]
    {
        false
    }
}

/// A control's name by the one rule the forms use (`EditorWorld::input_label`:
/// `references::input_label` over the program's facts), else core's control word.
fn label(
    facts: Option<&Arc<dyn UsageFacts + Send + Sync>>,
    guid: &str,
    kind: InputType,
    n: u32,
) -> String {
    match facts {
        Some(facts) => input_label(&**facts as &dyn Facts, kind, &IdKey::Num(i64::from(n))),
        None => control_word(guid, kind.name(), &n.to_string()),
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
        let facts = self.host.facts();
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
                        label: label(facts.as_ref(), &guid, InputType::JoystickAxis, axis),
                    })
                    .collect();
                for (kind, count) in [
                    (InputType::JoystickButton, d.button_count),
                    (InputType::JoystickHat, d.hat_count),
                ] {
                    controls.extend((1..=count).map(|n| SetupControl {
                        input_type: kind,
                        index: n,
                        label: label(facts.as_ref(), &guid, kind, n),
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
        let facts = self.facts();
        let logical = facts
            .as_ref()
            .map(|f| {
                f.logical()
                    .controls()
                    .iter()
                    .map(|c| SetupControl {
                        input_type: c.input_type,
                        index: c.id,
                        label: label(facts.as_ref(), UUID_LOGICAL_DEVICE, c.input_type, c.id),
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

    fn watch(&self, sink: LiveSink) -> ObserverId {
        self.watches.watch(sink)
    }

    fn unwatch(&self, id: ObserverId) {
        self.watches.unwatch(id);
    }
}
