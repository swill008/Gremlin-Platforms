// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the world trait the editor needs from outside the profile, the settings and
//! step types it answers with, and the per-editor state.

use super::*;

/// What the macro's editor needs from outside the profile (Python read these from the
/// Logical Device, the OSC device, the output modules, the keyboard tables, `Configuration`,
/// the input listeners and `shared_state`). Input types and enums are named as Python's
/// `to_string` gives them.
pub trait MacroWorld: Send + Sync {
    /// `common.joystick_label(guid, input_type, input_id)`.
    fn joystick_label(&self, guid: &str, input_type: &str, input_id: i64) -> String;
    /// `LogicalDevice().uid_of(type, id)`.
    fn logical_uid(&self, input_type: &str, input_id: i64) -> Option<String>;
    /// `LogicalDevice().identifier_of_uid(uid)`: (type, id).
    fn logical_ident(&self, uid: &str) -> Option<(String, i64)>;
    /// The Logical Device's first control: (type, id, its value as the step holds it).
    fn logical_first(&self) -> Option<(String, i64, Value)>;
    /// `OscDevice().rows.rows()`: (uid, label, input type).
    fn osc_rows(&self) -> Vec<(String, String, String)>;
    /// `output.first_claimed_output(button, axis, hat)`: (vJoy id, type, id).
    fn first_claimed(&self) -> Option<(i64, String, i64)>;
    /// `keyboard.key_from_code(scan, extended)`: the key's name, or the `KeyboardError` text.
    fn key(&self, scan: u32, extended: bool) -> Result<String, String>;
    /// `gremlin.clock.monotonic()`.
    fn clock_monotonic(&self) -> f64;
    /// The recorder's `time.monotonic_ns()`.
    fn clock_monotonic_ns(&self) -> i64;
    /// The macro's "axis-minimum-change-amount" and "axis-minimum-time-interval" settings.
    fn record_settings(&self) -> (f64, f64);
    /// The "record-event-types" and "record-timings" settings (read when an editor opens).
    fn record_defaults(&self) -> (Vec<String>, bool);
    /// A new recorder's highlight holder name (`record-<n>`).
    fn new_holder(&self) -> String;
    /// `Configuration().set("action", "macro", name, value)`: a list of type names for
    /// "record-event-types", else a bool.
    fn config_set(&self, name: &str, value: Value);
    /// `shared_state.hold_input_highlighting` / `release_input_highlighting`.
    fn highlight(&self, hold: bool, holder: &str);
    /// Connects or disconnects the editor's listener to the input events of `kind`
    /// (`joystick`, `keyboard`, `mouse`, `virtual`); the world calls
    /// [`MacroTag::queue_event`] for each, from its own thread.
    fn listener(&self, connect: bool, kind: &str, handle: Handle);
    /// `MouseHook().acquire()` / `release()`.
    fn mouse_hook(&self, acquire: bool);
    /// `OscRuntime().add_recorder` / `remove_recorder`: the world calls
    /// [`MacroTag::queue_osc`] for each OSC message.
    fn osc_recorder(&self, add: bool, handle: Handle);
    /// A Logical Device `InputIdentifier` made as a child of the step model at `parent`:
    /// its address.
    fn identifier_make(&self, parent: u64, input_type: &str, input_id: Option<i64>) -> u64;
    /// The (type, id) of the `InputIdentifier` at `address`.
    fn identifier_fields(&self, address: u64) -> Option<(String, i64)>;
    /// Runs `job` on the Qt thread once the current slot has returned
    /// (`QTimer.singleShot(0)`).
    fn post(&self, job: Box<dyn FnOnce() + Send>);
    /// Calls the editor's slot (`recordEvent`, `recordOsc`) on the Qt thread; false when
    /// the editor object is gone.
    fn invoke_editor(&self, handle: Handle, slot: &str, args: Vec<Value>) -> bool;
    /// An event queued to an editor deleted while recording (`kind` "event": the event as
    /// `recordEvent` takes it; "osc": `[uid, kind, value]`).
    fn orphan_record(&self, handle: Handle, kind: &str, args: Value);
}

/// What a listener queued: the recorded step's source (Python `rec.extra["events"]`).
#[derive(Debug, Clone)]
pub(super) enum Entry {
    /// The event as `recordEvent` takes it (`kind`, `guid`, `synthetic`, the kind's fields).
    Event(Value),
    /// `uid`, `kind` ("axis" or a button), `value`.
    Osc(String, String, Value),
}

/// The record settings an editor was made with (Python `extra["config"]`).
#[derive(Debug, Clone, Default)]
pub(super) struct RecordDefaults {
    pub(super) events: Vec<String>,
    pub(super) timings: bool,
    pub(super) holder: String,
}

/// The macro's recording thresholds ("axis-minimum-change-amount" and
/// "axis-minimum-time-interval").
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RecordSettings {
    pub min_change: f64,
    pub min_interval: f64,
}

/// What a Macro editor reads when it is made: the types recorded, whether timings are
/// recorded, its highlight holder name and the recording thresholds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MacroInit {
    pub events: Vec<String>,
    pub timings: bool,
    pub holder: String,
    pub settings: RecordSettings,
}

/// The macro's own settings and its number of steps. `repeat_mode` is the member name
/// (`Single`, `Count`, `Toggle`, `Hold`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacroSettings {
    pub repeat_mode: &'static str,
    pub count: i64,
    pub delay: f64,
    pub exclusive: bool,
    pub preemptive: bool,
    pub steps: usize,
}

/// A step's fields under the Python attribute names (`device_guid`, `input_type`, ...).
pub type StepFields = Map<String, Value>;

/// A new step the editor asks for (Python `_new_step`'s spec).
#[derive(Debug, Clone)]
pub enum NewStep {
    /// `create()` of the kind `tag`, then the fields that differ from it assigned.
    Create { tag: String, fields: StepFields },
    /// A recorded pause.
    Pause { duration: f64 },
    /// The recorder's step from the queued event `token`.
    Recorded { token: u64 },
}

/// One editor's state (Python `rec.extra`).
#[derive(Default)]
pub(super) struct EditorState {
    /// Python `extra["config"]`: the record settings when the editor was made.
    pub(super) config: RecordDefaults,
    /// The keys of the step models by place in the list: one place may have several.
    pub(super) slots: Vec<Vec<u64>>,
    /// The steps taken out of the list (their models still read and write).
    pub(super) gone: HashMap<u64, Element>,
    /// New steps made by `macro_write`, not yet in the list (None: never asked).
    pub(super) pending: Option<VecDeque<Element>>,
    /// Queued events by token.
    pub(super) events: HashMap<u64, Entry>,
    /// Deleted while recording: its listeners still run.
    pub(super) orphan: bool,
}

/// Macro's calls.
pub struct MacroTag {
    pub(super) world: Arc<dyn MacroWorld>,
    pub(super) states: Mutex<HashMap<Handle, EditorState>>,
    pub(super) keys: AtomicU64,
    pub(super) tokens: AtomicU64,
}
