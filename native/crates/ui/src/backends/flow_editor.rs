// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's program side (16 S54-S114): what the window's rules
//! ([`crate::flow_editor_window`]) need of the rest of the program, as one installed
//! [`FlowEditorEnv`] (`app/flow_editor_host.rs` installs it before any QML loads), in the
//! `ProfilePort` pattern (`ui/profile_qml.rs`).
//!
//! No env call is made while `with_profile` runs: the profile's lock is held then (R7).

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::Clock;
use gremlin_core::event::InputType;
use gremlin_core::notices::NoticeHub;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::observe::ObserverId;
use gremlin_core::wiring::path_record::PathRecord;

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
    /// Screen Saver Mode's Movement needed, in percent (the one Options setting
    /// `global/screen-saver-mode/controller-movement-pct`, clamped as that window clamps it).
    fn controller_movement_pct(&self) -> i64;
    /// The clock the live view times its events on (16 S107's quick tap): the program clock,
    /// which times the reason records too. A test's env gives its own.
    fn clock(&self) -> Arc<dyn Clock> {
        gremlin_core::clock::program()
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
