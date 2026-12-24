// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's program side (16 S54-S114): what the window's rules
//! ([`crate::flow_editor_window`]) need of the rest of the program, as one installed
//! [`FlowEditorEnv`] (`app/flow_editor_host.rs` installs it before any QML loads), in the
//! `ProfilePort` pattern (`ui/profile_qml.rs`).
//!
//! No env call is made while `with_profile` runs: the profile's lock is held then (R7).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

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
}

/// Where the observer hands its news: queues them onto the window's thread, never waits.
pub type LiveSink = Arc<dyn Fn(LiveNews) + Send + Sync>;

/// The Setup tree's sources (16 S62): the devices with their controls, the Logical Device's
/// controls and the outputs.
#[derive(Clone, Debug, Default)]
pub struct SetupSource {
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

/// The held-edits flags of the open editors: each `FlowEditor` makes its own (USER 1 a)
/// and the control box model stores into it (CONTROLBOX's `set_edits_flag`).
static EDIT_FLAGS: Mutex<Vec<Weak<AtomicBool>>> = Mutex::new(Vec::new());

/// A new held-edits flag for one editor, read by [`control_box_has_edits`] while it lives.
pub fn new_edits_flag() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let mut flags = EDIT_FLAGS.lock().unwrap_or_else(|e| e.into_inner());
    flags.retain(|f| f.strong_count() > 0);
    flags.push(Arc::downgrade(&flag));
    flag
}

/// USER 1 a): an editor's control box dialog holds edits not applied yet (the control API's
/// `settings_have_edits` reads it, 2.5). Safe off the Qt thread and inside a lend: it reads
/// only the editors' own flags.
pub fn control_box_has_edits() -> bool {
    EDIT_FLAGS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter_map(Weak::upgrade)
        .any(|flag| flag.load(Ordering::SeqCst))
}
