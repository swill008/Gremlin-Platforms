// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's program side (16 S54-S114): what the window's rules
//! ([`crate::flow_editor_window`]) need of the rest of the program, as one installed
//! [`FlowEditorEnv`] (`app/flow_editor_host.rs` installs it before any QML loads), in the
//! `ProfilePort` pattern (`ui/profile_qml.rs`).
//!
//! No env call is made while `with_profile` runs: the profile's lock is held then (R7).

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::action_library::{ActionLibrary, FlowOscTarget, OscInputRow};
use gremlin_core::clock::Clock;
use gremlin_core::event::InputType;
use gremlin_core::notices::NoticeHub;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::observe::ObserverId;
use gremlin_core::wiring::path_record::PathRecord;

use crate::action_editor_backend::box_values::ValueFacts;
use crate::action_editor_backend::RustEditorBackend;
use crate::backends::hardware_layout::ControlNames;
use crate::binding_pages::live_follow::FollowState;

/// The program's side of the Binding Flow Editor (installed by `app/flow_editor_host.rs`).
/// No env call while `with_profile` runs (the profile's lock is held).
pub trait FlowEditorEnv: Send + Sync {
    /// `f` over the open profile; false: no open profile.
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool;
    /// The open profile's file name, for the title (01 S57); "" for a new profile.
    fn profile_file(&self) -> String;
    /// The gates' claims and names.
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>>;
    /// R8: the profile's run, pause and the mode the gates read.
    fn run_state(&self) -> FlowRunState;
    /// Whether a moved control may move the editor to it (16 S105, S106; 05 S131): Options
    /// "Input highlighting" and what holds highlighting (the Run, Calibration, Listen), the
    /// state the binding pages follow by (`live_follow::may_follow`).
    fn follow_state(&self) -> FollowState;
    /// Options › Switch the Map to the Control You Move (`flow-editor-follow-switch`, on by
    /// default, 16 S106): a moved control that isn't shown is shown.
    fn follow_switch(&self) -> bool;
    /// Sets that option.
    fn set_follow_switch(&self, on: bool);
    /// The Setup tree (16 S62).
    fn setup_source(&self) -> SetupSource;
    /// `options::side_panel_state`.
    fn panel_state(&self, id: &str) -> serde_json::Map<String, serde_json::Value>;
    /// `options::set_side_panel_state`.
    fn set_panel_state(&self, id: &str, state: &serde_json::Value) -> bool;
    /// `options::reset_side_panels`.
    fn reset_panels(&self, ids: &[&str]);
    /// R6: the open profile's `OpenProfile::announce`, once the lock is let go.
    fn announce(&self);
    /// ProfileChanged, BindingsChanged, ActionsChanged, ModesChanged, ModeRenamed, ModeDeleted,
    /// RunStarted, RunStopped, DevicePlugged, DeviceUnplugged: subscribed on open, dropped on
    /// close (16 S87; 05 S29, S30).
    fn hub(&self) -> Arc<dyn NoticeHub>;
    /// Adds one Run observer (06 S202). `ObserverId`'s field is private, so the trait carries
    /// the real type.
    fn watch(&self, sink: LiveSink) -> ObserverId;
    /// Removes the observer `watch` added; an id not added does nothing.
    fn unwatch(&self, id: ObserverId);
    /// The clock the live view times its events on (16 S107's quick tap): the program clock,
    /// which times the reason records too. A test's env gives its own.
    fn clock(&self) -> Arc<dyn Clock> {
        gremlin_core::clock::program()
    }
    /// The Action Library's store (16 S151-S210): Save as Flow, Import and Export call it. None
    /// before the program has made it (and in a test with no store): those actions then refuse.
    fn action_library(&self) -> Option<Arc<ActionLibrary>> {
        None
    }
    /// OSC's Send OSC targets as OSC's file holds them (id, name, network address, port), read
    /// before a cut so Save as Flow can keep each named target's address (16 S180; question D-Q9 a).
    /// None when OSC's file can't be read (Save as Flow then says so). Only read; no profile
    /// lock is held.
    fn osc_targets(&self) -> Option<Vec<FlowOscTarget>> {
        Some(Vec::new())
    }
    /// OSC's input rows as OSC's file holds them (`read_inputs()`), read before a cut so the
    /// flow keeps the row of each OSC input its boxes name (16 S180, S184; the cut's
    /// `osc_inputs`). Empty when OSC's file has none or can't be read. Only read; no profile lock
    /// is held.
    fn osc_inputs(&self) -> Vec<OscInputRow> {
        Vec::new()
    }
    /// What the in-place value editors read (16 S83-S92, S324; contract edit-on-the-chart 3.3),
    /// asked before the profile's lock (R7). Required: a default would let a side forget it.
    fn value_facts(&self) -> ValueFacts;
    /// The action editors' backend the in-place writes go through: the program's one. A test
    /// gives its own, so it never installs the global one.
    fn editor_backend(&self) -> Option<Arc<RustEditorBackend>> {
        crate::action_editor_backend::installed()
    }
    /// One of the editor's Options menu settings (`global/internal/<name>`, the settings
    /// registry; `flow_editor_window/text_sizes.rs`): its saved value, or None when none can be
    /// read (a test's env), and the editor uses the default.
    fn option(&self, _name: &str) -> Option<serde_json::Value> {
        None
    }
    /// Keeps one of them for the program, never in the profile (no History line: History
    /// leaves the `internal` group out); false when it can't be kept.
    fn set_option(&self, _name: &str, _value: &serde_json::Value) -> bool {
        false
    }
    /// LG19 (101 a): the one owner of a joystick control's own name, Device Bindings' Rename
    /// (S129). None (a test's env, or before the binding pages are installed): the map shows
    /// system names and offers no Rename.
    fn control_names(&self) -> Option<Arc<ControlNames>> {
        None
    }
}

/// R8: whether the profile runs, whether it is paused, and the mode the gates read (the Run's
/// mode while running, else the main window's mode; "" when neither).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlowRunState {
    pub running: bool,
    pub paused: bool,
    pub mode: String,
}

/// What the live observer hands the window (06 S202).
#[derive(Clone, Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "2.1's shape; one record at a time goes through the queue"
)]
pub enum LiveNews {
    Path(PathRecord),
    Stopped,
    /// The Run was paused or resumed with no press (`run.pause`, `run.resume`): the gates may
    /// need drawing again (16 S75).
    RunState,
}

/// When a record was made, read on the Run's thread as the sink hears it, so the window's
/// queue and a busy Qt thread cannot move it (16 S107's half second).
#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    /// The clock's monotonic time: the quick tap's gap.
    pub monotonic: Duration,
    /// The wall time: the lights' `at_ms`, so the fade runs from it.
    pub wall: SystemTime,
}

impl Stamp {
    /// The time on `clock` now.
    pub fn of(clock: &dyn Clock) -> Self {
        Self {
            monotonic: clock.monotonic(),
            wall: clock.now(),
        }
    }
}

/// Where the observer hands its news: queues them onto the window's thread, never waits.
pub type LiveSink = Arc<dyn Fn(LiveNews) + Send + Sync>;

/// The Setup tree's sources (16 S62): the devices with their controls, the Logical Device's
/// controls and the outputs. `gate` is the input modules' claim check (03 S13, the one owner,
/// `gremlin_core::modules::InputGate`): the tree lists only the controls it allows.
#[derive(Clone, Debug, Default)]
pub struct SetupSource {
    pub gate: gremlin_core::modules::InputGate,
    pub devices: Vec<SetupDevice>,
    pub logical: Vec<SetupControl>,
    pub outputs: Vec<SetupOutput>,
}

/// One device of the Setup tree.
#[derive(Clone, Debug)]
pub struct SetupDevice {
    pub guid: String,
    pub name: String,
    pub plugged: bool,
    pub controls: Vec<SetupControl>,
}

/// One control: its type, its profile file id and its shown name ("Button 3", "X Axis").
#[derive(Clone, Debug)]
pub struct SetupControl {
    pub input_type: InputType,
    pub index: u32,
    pub label: String,
}

/// One output of the Setup tree.
#[derive(Clone, Debug)]
pub struct SetupOutput {
    /// "vjoy 1".
    pub id: String,
    pub name: String,
}

static ENV: Mutex<Option<Arc<dyn FlowEditorEnv>>> = Mutex::new(None);

/// Installs the program's side (the app, at start-up; replaces an earlier one).
pub fn install(env: Arc<dyn FlowEditorEnv>) {
    *ENV.lock().unwrap_or_else(|e| e.into_inner()) = Some(env);
}

/// Takes the program's side away (program end, tests).
pub fn uninstall() {
    *ENV.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed env. The lock is let go before the caller uses it.
pub fn env() -> Option<Arc<dyn FlowEditorEnv>> {
    ENV.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
