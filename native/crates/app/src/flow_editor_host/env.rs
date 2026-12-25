// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's [`FlowEditorEnv`] over the program's owners: the one open profile
//! ([`ProfileHost`], announced through its `OpenProfile::announce`, R6), the program settings
//! (the side panels' state, `device_map::options`), the device list and the Run's engine (the
//! Setup tree, the outputs, R8's state) and the Run's observers (the live layer). The Setup
//! tree's plugged devices are the program's device list (`physical_devices`, the list
//! `devices.info` and the Trace tab read; it follows `test.plug`), named by the engine's
//! `device_shown_name`, their controls by the editor's one naming rule (`references::input_label`, the lead, 21:59).
//!
//! It also holds the one reading of R8 for the pages: [`gate_state`].

use std::sync::{Arc, Weak};

use gremlin_core::action_library::{ActionLibrary, FlowOscTarget, OscInputRow};
use gremlin_core::config::{self, Config};
use gremlin_core::device_class::UUID_LOGICAL_DEVICE;
use gremlin_core::event::InputType;
use gremlin_core::health::{self, used_twice};
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::logical_rows::LogicalRow;
use gremlin_core::notices::NoticeHub;
use gremlin_core::osc_files::DEFAULT_TARGET_PORT;
use gremlin_core::owners::{Doc, OscFilesOwner};
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::observe::ObserverId;
use gremlin_ui::action_editor_backend::box_values::{self, ValueFacts};
use gremlin_ui::backends::flow_editor::{
    FlowEditorEnv, FlowRunState, LiveSink, SetupControl, SetupDevice, SetupOutput, SetupSource,
};
use gremlin_ui::binding_pages::live_follow::FollowState;
use gremlin_ui::device_map::options;
use gremlin_ui::flow_editor_window::{control_label, Known};
use serde_json::{Map, Value};

use super::live::Watches;
use crate::profile_host::ProfileHost;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;

/// R8, the one reading of the gates' state, shared by the editor's chart and the rows' hover
/// (PAGEBACK's `app/layout_world.rs`): while the Run is active (`run_active()`), its mode
/// (`run_mode()`, the field `profile.state`'s `run_mode` reads) and whether it is paused
/// (`run_paused()`, the fact `gremlin_paused` shows); else the main window's mode
/// (`program_screens::shown_mode()`, `profile.state`'s `mode`) and not paused; "" when neither.
/// Cheap (no Health count). The Run's two facts read from any thread; the main window's mode
/// only on the Qt thread (off it, "", as `shown_mode` says). Never inside the profile's lock (R7).
pub(crate) fn gate_state() -> (String /* active mode */, bool /* paused */) {
    match crate::listener_host::program_engine().filter(|e| e.run_active()) {
        Some(engine) => (engine.run_mode(), engine.run_paused()),
        None => (shown_mode(), false),
    }
}

/// The main window's mode; "" with no main window or off the Qt thread.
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

/// A control's name by the editor's one rule (`flow_editor_window::control_label`, the
/// forms' `references::input_label` over the program's facts).
fn label(
    facts: Option<&Arc<dyn UsageFacts + Send + Sync>>,
    guid: &str,
    kind: InputType,
    n: u32,
) -> String {
    let known = Known {
        facts: facts.cloned(),
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
    };
    control_label(known.facts(), guid, kind, i64::from(n))
}

/// Where the editor's Options menu settings are kept (`flow-editor-*`, the settings registry).
const OPTIONS: (&str, &str) = ("global", "internal");

/// The env over the program's owners.
pub(crate) struct ProgramFlowEnv {
    pub(crate) host: Arc<ProfileHost>,
    pub(crate) config: Arc<Config>,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) devices: Option<Arc<DeviceList>>,
    pub(crate) engine: Option<Weak<Engine>>,
    pub(crate) watches: Watches,
    /// The Action Library's store (Save as Flow, Import, Export): None while the program has
    /// none (an unreadable Device Library).
    pub(crate) action_library: Option<Arc<ActionLibrary>>,
    /// OSC's file, read at each Save as Flow for the targets' addresses and the inputs' rows
    /// (16 S180).
    pub(crate) osc_files: Option<Arc<dyn OscFilesOwner>>,
}

/// OSC's default target port: the one `osc_files` gives a row with none (8000).
const OSC_DEFAULT_PORT: u16 = {
    assert!(DEFAULT_TARGET_PORT > 0 && DEFAULT_TARGET_PORT <= 65535);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        DEFAULT_TARGET_PORT as u16
    }
};

/// OSC's target rows as the flow keeps them: id, name, network address and port. A row with no
/// id is left out (a Send OSC box names its target by id).
pub(crate) fn osc_target_rows(rows: &[Doc]) -> Vec<FlowOscTarget> {
    let text = |row: &Doc, key: &str| {
        row.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    rows.iter()
        .filter_map(|row| {
            let id = text(row, "id");
            if id.is_empty() {
                return None;
            }
            let port = row
                .get("port")
                .and_then(Value::as_i64)
                .filter(|p| (1..=65535).contains(p))
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(OSC_DEFAULT_PORT);
            Some(FlowOscTarget {
                id,
                name: text(row, "name"),
                host: text(row, "host"),
                port,
            })
        })
        .collect()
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

    /// The pages' one reading (`layout_pages::follow_state`) over the program's highlighting
    /// holds (Calibration, Listen, the Run) and its Run.
    fn follow_state(&self) -> FollowState {
        let held = crate::listener_host::program_holds().is_some_and(|holds| holds.suspended());
        let running = self.engine().is_some_and(|e| e.run_active());
        crate::layout_pages::follow_state(&self.config, held, running)
    }

    fn follow_switch(&self) -> bool {
        registered(FOLLOW_SWITCH)
            .and_then(|(section, group)| self.config.value(section, group, FOLLOW_SWITCH).ok())
            .is_none_or(|value| matches!(value, config::Value::Bool(true)))
    }

    fn set_follow_switch(&self, on: bool) {
        let Some((section, group)) = registered(FOLLOW_SWITCH) else {
            ::log::warn!(target: "system", "Binding Flow Editor: {FOLLOW_SWITCH} is not registered");
            return;
        };
        if let Err(e) = self.config.set(section, group, FOLLOW_SWITCH, config::Value::Bool(on)) {
            ::log::warn!(target: "system", "Binding Flow Editor: {FOLLOW_SWITCH} not kept: {e}");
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
            gate: self.engine().map(|e| e.input_gate()).unwrap_or_default(),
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

    fn option(&self, name: &str) -> Option<Value> {
        // The Options menu's settings are on/off and sizes (`text_sizes.rs`).
        match self.config.value(OPTIONS.0, OPTIONS.1, name) {
            Ok(config::Value::Bool(on)) => Some(Value::Bool(on)),
            Ok(config::Value::Int(n)) => Some(Value::from(n)),
            Ok(_) => None,
            Err(e) => {
                ::log::warn!(target: "system", "Binding Flow Editor: option {name} not read: {e}");
                None
            }
        }
    }

    fn set_option(&self, name: &str, value: &Value) -> bool {
        let value = match value {
            Value::Bool(on) => config::Value::Bool(*on),
            Value::Number(n) => match n.as_i64() {
                Some(n) => config::Value::Int(n),
                None => return false,
            },
            _ => return false,
        };
        self.config
            .set(OPTIONS.0, OPTIONS.1, name, value)
            .map_err(|e| ::log::warn!(target: "system", "Binding Flow Editor: option {name} not kept: {e}"))
            .is_ok()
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

    fn action_library(&self) -> Option<Arc<ActionLibrary>> {
        self.action_library.clone()
    }

    fn osc_targets(&self) -> Option<Vec<FlowOscTarget>> {
        let Some(files) = &self.osc_files else {
            return Some(Vec::new());
        };
        match files.read_targets() {
            Ok(rows) => Some(osc_target_rows(&rows)),
            Err(error) => {
                ::log::error!(target: "system", "OSC's targets could not be read: {error}");
                None
            }
        }
    }

    fn osc_inputs(&self) -> Vec<OscInputRow> {
        let Some(files) = &self.osc_files else {
            return Vec::new();
        };
        files.read_inputs().unwrap_or_else(|error| {
            ::log::error!(target: "system", "OSC's inputs could not be read: {error}");
            Vec::new()
        })
    }

    /// The in-place editors' facts (contract edit-on-the-chart 3.3): the usage facts; the vJoy
    /// devices a vJoy output module claims; OSC's targets as every reader sees them (the list
    /// waiting in memory when there is one, else the file's; D-OWNERS 7.1); the Logical Device's
    /// rows; the open profile's Health rows and the outputs in use over them (6.2).
    fn value_facts(&self) -> ValueFacts {
        let facts = self.host.facts();
        let usage: &dyn UsageFacts = match &facts {
            Some(facts) => &**facts,
            None => &box_values::NO_FACTS,
        };
        let vjoy_devices = (1..=VJOY_DEVICES)
            .filter(|&id| {
                let claim = usage.vjoy_claim(id);
                !(claim.buttons.is_empty() && claim.axes.is_empty() && claim.hats.is_empty())
            })
            .collect();
        let (waiting, logical) = owners_facts();
        let osc_targets = waiting
            .or_else(|| {
                let files = self.osc_files.as_ref()?;
                Some(files.read_targets().unwrap_or_else(|error| {
                    ::log::error!(target: "system", "OSC's targets could not be read: {error}");
                    Vec::new()
                }))
            })
            .unwrap_or_default();
        let stem = self.profile_file();
        let mut rows = Vec::new();
        self.with_profile(&mut |model| {
            rows = health::rows_of(model.document(), "open", &stem, "", usage);
        });
        let in_use = Arc::new(used_twice::outputs_in_use(&rows));
        ValueFacts {
            facts,
            vjoy_devices,
            osc_targets,
            logical,
            rows,
            in_use,
        }
    }
}

/// OSC's targets waiting in memory (None: the file's list stands) and the Logical Device's rows,
/// from the program's owners (none before they are made, and none without Qt).
fn owners_facts() -> (Option<Vec<Doc>>, Vec<LogicalRow>) {
    #[cfg(feature = "qt")]
    {
        crate::program_owners::program().map_or((None, Vec::new()), |owners| {
            (owners.osc.targets_unsaved(), owners.logical.ordered())
        })
    }
    #[cfg(not(feature = "qt"))]
    {
        (None, Vec::new())
    }
}

/// The vJoy driver's most devices (vJoy 2.x: 1 to 16).
const VJOY_DEVICES: u32 = 16;

/// Options › Switch the Map to the Control You Move (16 S106): the option's name in the
/// program's registry; on when it can't be read.
const FOLLOW_SWITCH: &str = "flow-editor-follow-switch";

/// The section and group the program's registry (`settings_registry`) keeps the setting
/// `name` in.
fn registered(name: &str) -> Option<(&'static str, &'static str)> {
    gremlin_core::settings_registry::SPECS
        .iter()
        .find(|spec| spec.name == name)
        .map(|spec| (spec.section, spec.group))
}

#[cfg(test)]
mod tests;
