// SPDX-License-Identifier: GPL-3.0-only

//! The action editors' backend on Rust (ACT-HOSTS part 2): what
//! `gremlin/ui/rust_action_editors.py`'s `Backend` answered for the editor models
//! (`action_editor_models.rs`), over the open profile (`ProfilePort`) and each binding's
//! action tree (`profile_qml::action_tree::BindingTree`). It implements the same
//! [`EditorBackend`] trait, so the models are unchanged: one entry point, a function by
//! name for an editor's handle, JSON-like values in and out.
//!
//! Shape (the contract the editor families build on):
//! - An editor is opened for a node of a binding's tree ([`RustEditorBackend::open_editor`]):
//!   its [`Record`] keeps the binding, the node, the action and the input's enumeration
//!   index. [`RustEditorBackend::close_editor`] lets it go.
//! - The calls every editor shares (Python `_BASE_CALLS`) are here. An action type's own
//!   calls (Python `register_tag`) are a [`TagCalls`] registered per tag
//!   ([`RustEditorBackend::register_tag`]); it is asked first, so it can also replace a
//!   shared call (`behavior`, `detached`, `simple_state`, ...), as Python's `_TAG_CALLS`
//!   came before `_BASE_CALLS`.
//! - A table-driven editor's fields are read from and written to the action's XML by
//!   [`fields`] (Python `_simple_state` / `_simple_write` over the data object).
//! - What lies outside the profile (device names, settings, the WINDOW trace, the Qt
//!   timer, the editor objects) is the [`EditorWorld`] the app gives.
//!
//! Locks: no lock of the backend is held across a call into the port or the world (an
//! editor redraw re-enters [`open_editor`](RustEditorBackend::open_editor)); the profile is
//! read and edited inside `ProfilePort::with_profile` only.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::action_tree::{self, Insertion, KNOWN_TAGS};
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::health::action_name;
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{CreateEnv, ProfileModel};
use gremlin_core::profile_xml::Element;

use crate::action_editor_host::{EditorBackend, Handle, PyError};
use crate::profile_qml::action_tree::BindingTree;
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::{with_open, ProfilePort};

pub mod axis_pair;
pub mod condition;
pub mod detached;
pub mod fields;
pub mod macro_tag;
pub mod map_to_keyboard;
pub mod map_to_logical_device;
pub mod map_to_xbox;
pub mod merge_axis;
pub mod play_sound;
pub mod reference;
pub mod registry;
pub mod response_curve;
pub mod rest_world;
pub mod send_osc;

#[cfg(test)]
mod rest_tests;
#[cfg(test)]
mod shared_vjoy_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod unknown_tests;
#[cfg(test)]
mod vjoy_button_targets_tests;

/// What the editors need from outside the profile (Python read these from singletons).
pub trait EditorWorld: Send + Sync {
    /// `input_monitor.device_name(guid)`.
    fn device_name(&self, guid: &str) -> String;
    /// `references.input_label(kind, ident, guid)`.
    fn input_label(&self, kind: InputType, ident: i64, guid: &str) -> String;
    /// Options' "action-priorities" setting, as JSON.
    fn action_priorities(&self) -> Value;
    /// `PluginManager().type_action_map[behavior]`: (name, tag) in the plugin order.
    fn actions_for(&self, behavior: InputType) -> Vec<(String, String)>;
    /// `QtCore.QFile("core_plugins:" + relative).fileName()`.
    fn plugin_file(&self, relative: &str) -> String;
    /// `QtCore.QFile("qml:" + relative).fileName()`: a file of the program's `qml` folder.
    fn qml_file(&self, relative: &str) -> String;
    /// What a new action of this input type reads from the program (`Library.create`).
    fn create_env(&self, behavior: InputType) -> CreateEnv;
    /// [`EditorWorld::create_env`] for a new action of type `tag`: a Map to Logical Device
    /// first makes the Logical Device's control of its type when it has none.
    fn create_env_for(&self, _tag: &str, behavior: InputType) -> CreateEnv {
        self.create_env(behavior)
    }
    /// A new action's own start (Python `action.start_new(profile, item)`, Map to vJoy and
    /// the axis pairs; 05 S115), inside the profile lock: the world must not call the port.
    fn start_new(&self, model: &mut ProfileModel, tag: &str, action: &str, item: &ItemRef);
    /// `data.user_feedback()` of one action: `{"type": ..., "message": ...}` entries. The
    /// owner is `gremlin_actions::action_feedback::feedback_json(model, action, facts)`; the
    /// world supplies the `FeedbackFacts` (a file is readable, ViGEm, Windows speech, the
    /// keyboard layout).
    fn action_feedback(&self, model: &ProfileModel, action: &Element) -> Vec<Value>;
    /// `trace.window(control, text)`.
    fn trace(&self, control: &str, text: &str);
    /// `trace.window_on()`.
    fn trace_on(&self) -> bool;
    /// `QTimer.singleShot(0, lambda: signal.<name>.emit(arg))`: the notice once the
    /// current slot has returned.
    fn later(&self, name: &str, arg: i64);
    /// The binding's tree changed: its editors are made again and the binding model sends
    /// `rootActionChanged` (Python `_create_action_models` + the signal).
    fn binding_redrawn(&self, at: &BindingAt);
    /// The editor objects' addresses of these nodes of the binding (QML gets their
    /// `QObject`s from `getActions`).
    fn editor_objects(&self, at: &BindingAt, nodes: &[usize]) -> Vec<u64>;
    /// Copies the sound `source` into the `sounds` folder of the device with this id (made as
    /// other saves make it) and gives the file name kept there (03 S152). `Err` is the
    /// words that say why nothing was copied.
    fn keep_sound(&self, _device: &str, _source: &std::path::Path) -> Result<String, String> {
        Err("This program can't keep sounds here.".to_owned())
    }
}

static INSTALLED: Mutex<Option<Arc<RustEditorBackend>>> = Mutex::new(None);

/// Installs the backend: the editor models call it (`action_editor_host::install`) and the
/// binding models open their editors through it ([`installed`]).
pub fn install(backend: Arc<RustEditorBackend>) {
    *lock(&INSTALLED) = Some(Arc::clone(&backend));
    crate::action_editor_host::install(backend);
}

/// Takes the backend away (program end, tests).
pub fn uninstall() {
    lock(&INSTALLED).take();
}

/// The installed backend; the lock is released before the caller uses it.
pub fn installed() -> Option<Arc<RustEditorBackend>> {
    lock(&INSTALLED).clone()
}

/// A typed call of the editor `handle` on the installed backend
/// ([`RustEditorBackend::on_editor`]): None when the editor's binding is gone.
pub fn editor_try<T>(
    handle: Handle,
    f: impl FnOnce(&CallCx<'_>) -> Result<T, PyError>,
) -> Result<Option<T>, PyError> {
    match installed() {
        Some(backend) => backend.on_editor(handle, f),
        None => Err(py_error("RuntimeError", "no action editor backend")),
    }
}

/// [`editor_try`] with a failure logged as `<what> raised: <error>`; None after it.
pub fn editor_call<T>(
    handle: Handle,
    what: &str,
    f: impl FnOnce(&CallCx<'_>) -> Result<T, PyError>,
) -> Option<T> {
    match editor_try(handle, f) {
        Ok(answer) => answer,
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

/// One open editor (Python `_Record`).
#[derive(Debug, Clone)]
pub struct Record {
    pub handle: Handle,
    pub tag: String,
    pub at: BindingAt,
    /// The node of the binding's tree (its sequence index).
    pub node: usize,
    /// The parent's node (None: the root).
    pub parent: Option<usize>,
    pub action: String,
    /// The binding model's `InputItemModel` parent's enumeration index (0 without one).
    pub enumeration_index: i64,
    /// The action `library_create` made, for `data.insert_action`.
    pub pending: Option<String>,
    /// Ids a rule took out of a list, for the `library.release` that follows.
    pub released: Vec<String>,
}

/// What an action type's own calls get (Python's `rec` and the program around it).
pub struct CallCx<'a> {
    pub backend: &'a RustEditorBackend,
    pub record: Record,
}

impl CallCx<'_> {
    pub fn port(&self) -> &dyn ProfilePort {
        &*self.backend.port
    }

    pub fn world(&self) -> &dyn EditorWorld {
        &*self.backend.world
    }

    /// Runs `f` over the open profile and this editor's action (Python `rec.data`).
    pub fn with_action<T>(
        &self,
        f: impl FnOnce(&mut ProfileModel, &str) -> Result<T, PyError>,
    ) -> Result<T, PyError> {
        let action = self.record.action.clone();
        with_open(self.port(), |m| f(m, &action)).unwrap_or_else(|| Err(no_profile()))
    }

    /// The editor's action behavior (its own or its parent's, Python `_behavior`).
    pub fn behavior(&self) -> Result<String, PyError> {
        self.backend.behavior_of(&self.record)
    }
}

/// An action type's own backend functions (Python `register_tag`): `call` answers None
/// for a name it doesn't have (the shared call then runs).
pub trait TagCalls: Send + Sync {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>>;

    /// An editor of this action type was opened (what Python's `model.__call__` did after
    /// the record was made: Macro keeps its record settings and recorder). No backend lock
    /// is held.
    fn opened(&self, _cx: &CallCx<'_>) {}

    /// The editor was closed (Python `_released`; Condition lets its per-editor state go here, which
    /// Python kept in the record's `extra`). True keeps its record, as Macro's
    /// `_keep_orphan` did for an editor deleted while recording (its listeners still reach
    /// the record).
    fn closed(&self, _record: &Record) -> bool {
        false
    }
}

/// The editors' backend over the open profile.
pub struct RustEditorBackend {
    port: Arc<dyn ProfilePort>,
    world: Arc<dyn EditorWorld>,
    records: Mutex<HashMap<Handle, Record>>,
    trees: Mutex<HashMap<String, BindingTree>>,
    tags: Mutex<HashMap<String, Arc<dyn TagCalls>>>,
    /// The properties `_to_xml` leaves out but Python's object kept, per action id
    /// (`fields` module docs).
    hidden: Mutex<HashMap<String, fields::Hidden>>,
    /// The Sensitivity window's private Response Curve data, by editor handle ([`detached`]).
    detached: Mutex<HashMap<Handle, detached::Detached>>,
    /// Each family's typed calls by their type ([`set_family`](Self::set_family)).
    families: Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
    next: AtomicU64,
}

pub fn py_error(class: &str, text: impl Into<String>) -> PyError {
    PyError {
        class: class.to_owned(),
        text: text.into(),
    }
}

/// A Gremlin exception as Python's `str()` gives it: `repr(value)` (`gremlin/error.py`).
pub fn gremlin_py_error(class: &str, text: &str) -> PyError {
    py_error(class, gremlin_core::py_repr::str_repr(text))
}

fn no_profile() -> PyError {
    py_error(
        "AttributeError",
        "'NoneType' object has no attribute 'library'",
    )
}

fn key_error(name: &str) -> PyError {
    py_error("KeyError", format!("'{name}'"))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The editor QML file of each action type, under the plugins folder.
pub fn qml_file(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "axis-delta" => "axis_delta/AxisDeltaAction.qml",
        "axis-sensitivity" => "axis_sensitivity/AxisSensitivityAction.qml",
        "chain" => "chain/ChainAction.qml",
        "change-mode" => "change_mode/ChangeModeAction.qml",
        "condition" => "condition/ConditionAction.qml",
        "description" => "description/DescriptionAction.qml",
        "double-tap" => "double_tap/DoubleTapAction.qml",
        "dual-axis-deadzone" => "dual_axis_deadzone/DualAxisDeadzoneAction.qml",
        "hat-buttons" => "hat_buttons/HatButtonsAction.qml",
        "load-profile" => "load_profile/LoadProfileAction.qml",
        "macro" => "macro/MacroAction.qml",
        "map-to-keyboard" => "map_to_keyboard/MapToKeyboardAction.qml",
        "map-to-logical-device" => "map_to_logical_device/MapToLogicalDeviceAction.qml",
        "map-to-mouse" => "map_to_mouse/MapToMouseAction.qml",
        "map-to-vjoy" => "map_to_vjoy/MapToVjoyAction.qml",
        "map-to-xbox" => "map_to_xbox/MapToXboxAction.qml",
        "merge-axis" => "merge_axis/MergeAxisAction.qml",
        "pause-resume" => "pause_resume/PauseResumeAction.qml",
        "play-sound" => "play_sound/PlaySoundAction.qml",
        "reference" => "reference/ReferenceAction.qml",
        "response-curve" => "response_curve/ResponseCurveAction.qml",
        "run-command" => "run_command/RunCommandAction.qml",
        "send-osc" => "send_osc/SendOscAction.qml",
        "smart-toggle" => "smart_toggle/SmartToggleAction.qml",
        "split-axis" => "split_axis/SplitAxisAction.qml",
        "tempo" => "tempo/TempoAction.qml",
        "text-to-speech" => "text_to_speech/TextToSpeechAction.qml",
        _ => return None,
    })
}

/// Each action type's icon (the class attribute `icon`; an unknown type has none).
pub fn icon(tag: &str) -> &'static str {
    match tag {
        "axis-delta" => "\u{f303}",
        "axis-sensitivity" => "\u{f552}",
        "chain" => "\u{f813}",
        "change-mode" => "\u{f544}",
        "condition" => "\u{f109}",
        "description" => "\u{f3b9}",
        "double-tap" => "\u{f26f}",
        "dual-axis-deadzone" => "\u{f1de}",
        "hat-buttons" => "\u{f687}",
        "load-profile" => "\u{f37b}",
        "macro" => "\u{f585}",
        "map-to-keyboard" => "\u{f451}",
        "map-to-logical-device" => "\u{f6e7}",
        "map-to-mouse" => "\u{f49b}",
        "map-to-vjoy" => "\u{f448}",
        "map-to-xbox" => "\u{f11b}",
        "merge-axis" => "\u{f85c}",
        "pause-resume" => "\u{f4c4}",
        "play-sound" => "\u{f49e}",
        "reference" => "\u{f470}",
        "response-curve" => "\u{f18c}",
        "root" => "\u{f5e2}",
        "run-command" => "\u{f5c3}",
        "send-osc" => "\u{f1d8}",
        "smart-toggle" => "\u{f41e}",
        "split-axis" => "\u{f859}",
        "tempo" => "\u{f580}",
        "text-to-speech" => "\u{f484}",
        _ => "",
    }
}

/// An action of a type this program doesn't have (Python `UnknownActionData`): not one of
/// the plugin tags and not the binding's root.
pub fn is_unknown(tag: &str) -> bool {
    tag != "root" && !KNOWN_TAGS.contains(&tag)
}

/// The shown name of an action type (`AbstractActionData.name`).
pub fn display_name(tag: &str) -> String {
    if KNOWN_TAGS.contains(&tag) {
        action_name(tag)
    } else {
        "Unknown Action".to_owned()
    }
}

/// The tag of an action type by its shown name (`PluginManager().get_class(name)`).
pub fn tag_of_name(name: &str) -> Option<&'static str> {
    KNOWN_TAGS.iter().copied().find(|t| action_name(t) == name)
}

/// Action types with a `start_new` hook.
const START_NEW: [&str; 4] = [
    "dual-axis-deadzone",
    "map-to-logical-device",
    "map-to-vjoy",
    "merge-axis",
];

/// `ActionActivationMode` names by their stored text.
const ACTIVATIONS: [(&str, &str); 5] = [
    ("both", "Both"),
    ("press", "Press"),
    ("release", "Release"),
    ("deactivated", "Deactivated"),
    ("disallowed", "Disallowed"),
];

/// Python's value of an `InputType` (`Keyboard = 1` ... `Invalid = 7`).
fn input_type_value(t: InputType) -> i64 {
    match t {
        InputType::Keyboard => 1,
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        InputType::JoystickHat => 4,
        InputType::Mouse => 5,
        InputType::VirtualButton => 6,
        InputType::Invalid => 7,
    }
}

fn arg_str(args: &[Value], i: usize) -> Result<&str, PyError> {
    args.get(i)
        .and_then(Value::as_str)
        .ok_or_else(|| py_error("TypeError", format!("argument {i} must be str")))
}

fn arg_i64(args: &[Value], i: usize) -> Result<i64, PyError> {
    args.get(i)
        .and_then(Value::as_i64)
        .ok_or_else(|| py_error("TypeError", format!("argument {i} must be int")))
}

fn gremlin_err(e: &gremlin_core::error::GremlinError) -> PyError {
    let slot = crate::profile_qml::SlotError::gremlin(e);
    gremlin_py_error(slot.class, &slot.text)
}

fn slot_err(e: crate::profile_qml::SlotError) -> PyError {
    py_error(e.class, e.text)
}

impl RustEditorBackend {
    pub fn new(port: Arc<dyn ProfilePort>, world: Arc<dyn EditorWorld>) -> Self {
        Self {
            port,
            world,
            records: Mutex::new(HashMap::new()),
            trees: Mutex::new(HashMap::new()),
            tags: Mutex::new(HashMap::new()),
            hidden: Mutex::new(HashMap::new()),
            detached: Mutex::new(HashMap::new()),
            families: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        }
    }

    /// One typed call of the editor `handle`: `f` over its record. No record is an error
    /// (the editor was closed); a record whose binding is gone answers None, without an
    /// error ([`outlived_binding`](Self::outlived_binding)).
    pub fn on_editor<T>(
        &self,
        handle: Handle,
        f: impl FnOnce(&CallCx<'_>) -> Result<T, PyError>,
    ) -> Result<Option<T>, PyError> {
        let Some(record) = self.record(handle) else {
            return Err(key_error(&handle.to_string()));
        };
        if self.outlived_binding(&record) {
            return Ok(None);
        }
        f(&CallCx {
            backend: self,
            record,
        })
        .map(Some)
    }

    /// The properties kept aside for an action (see `fields`).
    pub fn hidden_of(&self, action: &str) -> fields::Hidden {
        lock(&self.hidden).get(action).cloned().unwrap_or_default()
    }

    fn set_hidden(&self, action: &str, kept: fields::Hidden) {
        let mut hidden = lock(&self.hidden);
        if kept.is_empty() {
            hidden.remove(action);
        } else {
            hidden.insert(action.to_owned(), kept);
        }
    }

    /// Keeps a family's typed calls (its `register`; replaces earlier ones of the type).
    pub fn set_family<T: Any + Send + Sync>(&self, calls: Arc<T>) {
        lock(&self.families).insert(TypeId::of::<T>(), calls);
    }

    /// A family's typed calls; an error when none were registered.
    pub fn family<T: Any + Send + Sync>(&self) -> Result<Arc<T>, PyError> {
        lock(&self.families)
            .get(&TypeId::of::<T>())
            .cloned()
            .and_then(|calls| calls.downcast::<T>().ok())
            .ok_or_else(|| {
                py_error(
                    "RuntimeError",
                    format!("no {} calls", std::any::type_name::<T>()),
                )
            })
    }

    /// An action type's own calls (replaces earlier ones of the tag).
    pub fn register_tag(&self, tag: &str, calls: Arc<dyn TagCalls>) {
        lock(&self.tags).insert(tag.to_owned(), calls);
    }

    /// The binding's tree as the editors last saw it (built on first use).
    pub fn tree(&self, at: &BindingAt) -> BindingTree {
        if let Some(t) = lock(&self.trees).get(&at.root) {
            return t.clone();
        }
        let tree = BindingTree::new(&*self.port, at.clone());
        lock(&self.trees).insert(at.root.clone(), tree.clone());
        tree
    }

    /// Builds the binding's tree again from the profile (after an edit made elsewhere: the
    /// binding model's Treat as).
    pub fn sync_tree(&self, at: &BindingAt) {
        let mut tree = self.tree(at);
        tree.sync_data(&*self.port);
        self.put_tree(tree);
    }

    fn put_tree(&self, tree: BindingTree) {
        lock(&self.trees).insert(tree.at().root.clone(), tree);
    }

    /// Opens an editor for the node `node` of the binding `at` (Python `RustModel(...)`):
    /// its handle, or None when the binding's tree has no such node.
    pub fn open_editor(
        &self,
        at: &BindingAt,
        node: usize,
        enumeration_index: i64,
    ) -> Option<Handle> {
        let tree = self.tree(at);
        let n = tree.tree().node(node).ok()?.clone();
        let tag = with_open(&*self.port, |m| {
            m.action(&n.action)
                .and_then(|a| a.attribute("type").map(str::to_owned))
        })
        .flatten()
        .unwrap_or_default();
        let handle = self.next.fetch_add(1, Ordering::Relaxed);
        let record = Record {
            handle,
            tag,
            at: at.clone(),
            node,
            parent: n.parent,
            action: n.action,
            enumeration_index,
            pending: None,
            released: Vec::new(),
        };
        lock(&self.records).insert(handle, record.clone());
        if let Some(calls) = self.tag_calls(&record.tag) {
            calls.opened(&CallCx {
                backend: self,
                record,
            });
        }
        Some(handle)
    }

    /// The editor is gone (Python `_released`), unless its action type keeps the record.
    pub fn close_editor(&self, handle: Handle) {
        let Some(record) = self.record(handle) else {
            lock(&self.detached).remove(&handle);
            return;
        };
        let keep = self
            .tag_calls(&record.tag)
            .is_some_and(|calls| calls.closed(&record));
        if !keep {
            lock(&self.records).remove(&handle);
        }
    }

    pub fn record(&self, handle: Handle) -> Option<Record> {
        lock(&self.records).get(&handle).cloned()
    }

    /// The handles of the open editors of the action type `tag`, oldest first (what a
    /// program notice the type's editors follow walks).
    pub fn open_handles(&self, tag: &str) -> Vec<Handle> {
        let mut handles: Vec<Handle> = lock(&self.records)
            .values()
            .filter(|r| r.tag == tag)
            .map(|r| r.handle)
            .collect();
        handles.sort_unstable();
        handles
    }

    fn update_record(&self, record: &Record) {
        if let Some(r) = lock(&self.records).get_mut(&record.handle) {
            *r = record.clone();
        }
    }

    fn tag_calls(&self, tag: &str) -> Option<Arc<dyn TagCalls>> {
        lock(&self.tags).get(tag).cloned()
    }

    /// Python `_behavior`: the tag's own (Axis Delta, Hat Buttons: "button"; Root: the
    /// binding's; a registered tag's `behavior`), else the parent editor's.
    pub fn behavior_of(&self, record: &Record) -> Result<String, PyError> {
        if let Some(calls) = self.tag_calls(&record.tag) {
            let cx = CallCx {
                backend: self,
                record: record.clone(),
            };
            if let Some(answer) = calls.call(&cx, "behavior", &[]) {
                return answer.map(|v| v.as_str().unwrap_or_default().to_owned());
            }
        }
        match record.tag.as_str() {
            "axis-delta" | "hat-buttons" => return Ok("button".to_owned()),
            "root" => {
                let item = crate::profile_qml::bindings::ItemBinding::new(record.at.clone(), None);
                return Ok(item.behavior(&*self.port));
            }
            _ => {}
        }
        let Some(parent) = record.parent else {
            return Err(gremlin_py_error(
                "GremlinError",
                "No action with sequence index None exists",
            ));
        };
        let tree = self.tree(&record.at);
        let node = tree
            .tree()
            .node(parent)
            .map_err(|e| gremlin_err(&e))?
            .clone();
        let tag = with_open(&*self.port, |m| {
            m.action(&node.action)
                .and_then(|a| a.attribute("type").map(str::to_owned))
        })
        .flatten()
        .unwrap_or_default();
        let parent_record = Record {
            handle: 0,
            tag,
            at: record.at.clone(),
            node: parent,
            parent: node.parent,
            action: node.action,
            enumeration_index: record.enumeration_index,
            pending: None,
            released: Vec::new(),
        };
        self.behavior_of(&parent_record)
    }

    fn detached(&self, record: &Record) -> bool {
        self.tag_calls(&record.tag)
            .and_then(|calls| {
                let cx = CallCx {
                    backend: self,
                    record: record.clone(),
                };
                calls.call(&cx, "detached", &[])
            })
            .and_then(Result::ok)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    fn with_profile<T>(
        &self,
        f: impl FnOnce(&mut ProfileModel) -> Result<T, PyError>,
    ) -> Result<T, PyError> {
        with_open(&*self.port, f).unwrap_or_else(|| Err(no_profile()))
    }

    fn base_state(&self, r: &Record) -> Result<Value, PyError> {
        let (activation, label) = self.with_profile(|m| {
            let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
            Ok((fields::activation_name(a), fields::label(a)))
        })?;
        Ok(json!([
            activation,
            label,
            r.action == r.at.root,
            r.enumeration_index,
            Value::Null,
            self.detached(r),
        ]))
    }

    fn base_get(&self, r: &Record, name: &str) -> Result<Value, PyError> {
        Ok(match name {
            "inputType" => {
                let behavior = self.with_profile(|m| {
                    Ok(r.at
                        .binding(m)
                        .and_then(|b| InputType::from_name(&b.behavior).ok()))
                })?;
                behavior.map_or(Value::Null, |t| json!(input_type_value(t)))
            }
            "name" => json!(display_name(&r.tag)),
            "qmlPath" => {
                if r.tag == "root" {
                    json!("")
                } else {
                    let path = match qml_file(&r.tag) {
                        Some(file) => self.world.plugin_file(file),
                        // An action of a type this program doesn't have: its editor is
                        // `qml/UnknownAction.qml` (`UnknownActionModel._qml_path_impl`).
                        None if is_unknown(&r.tag) => self.world.qml_file("UnknownAction.qml"),
                        None => return Err(key_error(&r.tag)),
                    };
                    json!(format!("file:///{path}"))
                }
            }
            "icon" => json!(icon(&r.tag)),
            // `UnknownActionModel.note`: only an action of an unknown type has one.
            "note" if is_unknown(&r.tag) => {
                json!(gremlin_actions::action_feedback::unknown_note(&r.tag))
            }
            "userFeedback" => {
                let world = Arc::clone(&self.world);
                let found = self.with_profile(|m| {
                    let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
                    Ok(world.action_feedback(m, a))
                })?;
                Value::Array(found)
            }
            "isValid" => {
                let valid = self.with_profile(|m| {
                    let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
                    Ok(m.rules().is_none_or(|rules| rules.is_valid(a)))
                })?;
                json!(valid)
            }
            "id" => json!(r.action),
            "sequenceIndex" => json!(r.node),
            "rootActionId" => json!(r.at.root),
            "lastInContainer" => json!(self
                .tree(&r.at)
                .is_last_in_container(r.node)
                .map_err(slot_err)?),
            "actionBehavior" => json!(self.behavior_of(r)?),
            other => return Err(key_error(other)),
        })
    }

    fn shared_with(&self, r: &Record) -> Result<Value, PyError> {
        let users = self.with_profile(|m| Ok(m.shared_with(&r.action, Some(&r.at.item))))?;
        Ok(Value::Array(
            users
                .into_iter()
                .map(|k| {
                    let device = if k.device_id == UUID_LOGICAL_DEVICE {
                        "Logical Device".to_owned()
                    } else {
                        self.world.device_name(&k.device_id)
                    };
                    let control = self
                        .world
                        .input_label(k.input_type, k.input_id, &k.device_id);
                    json!([device, control, k.mode])
                })
                .collect(),
        ))
    }

    fn compatible_inputs(&self, r: &Record) -> Result<Value, PyError> {
        let behavior = self.behavior_of(r)?;
        let kind = InputType::from_name(&behavior).map_err(|e| gremlin_err(&e))?;
        let actions: Vec<Value> = self
            .world
            .actions_for(kind)
            .into_iter()
            .map(|(name, tag)| json!([name, tag]))
            .collect();
        Ok(json!([self.world.action_priorities(), actions]))
    }

    fn library_create(&self, r: &mut Record, name: &str) -> Result<Value, PyError> {
        let behavior = self.behavior_of(r)?;
        let kind = InputType::from_name(&behavior).map_err(|e| gremlin_err(&e))?;
        let tag = tag_of_name(name).ok_or_else(|| key_error(name))?;
        let env = self.world.create_env_for(tag, kind);
        let made =
            self.with_profile(|m| Ok(m.create_action(tag, kind, Some(&r.at.item), true, &env)))?;
        r.pending = made.clone();
        let mut out = serde_json::Map::new();
        out.insert("behavior".into(), json!(kind.name()));
        if let Some(id) = made {
            out.insert("id".into(), json!(id));
            out.insert("start_new".into(), json!(START_NEW.contains(&tag)));
        }
        Ok(Value::Object(out))
    }

    fn redraw(&self, at: &BindingAt) {
        self.world.binding_redrawn(at);
    }

    /// One shared call (Python `_BASE_CALLS`).
    fn base_call(&self, r: &mut Record, name: &str, args: &[Value]) -> Result<Value, PyError> {
        match name {
            "base_state" => self.base_state(r),
            "base_get" => self.base_get(r, arg_str(args, 0)?),
            "shared_with" => self.shared_with(r),
            "compatible_inputs" => self.compatible_inputs(r),
            "set_label" => {
                let value = arg_str(args, 0)?.to_owned();
                self.with_profile(|m| {
                    m.edit_action(&r.action, |a| fields::set_label(a, &value));
                    Ok(Value::Null)
                })
            }
            "set_activation" => {
                let name = arg_str(args, 0)?;
                let stored = ACTIVATIONS
                    .iter()
                    .find(|(_, n)| *n == name)
                    .map(|(s, _)| *s)
                    .ok_or_else(|| key_error(name))?;
                self.with_profile(|m| {
                    m.edit_action(&r.action, |a| fields::set_activation(a, stored));
                    Ok(Value::Null)
                })
            }
            "library_create" => self.library_create(r, arg_str(args, 0)?),
            "can_move" => {
                let container = args.get(2).and_then(Value::as_str);
                let tree = self.tree(&r.at);
                Ok(json!(tree.can_move(
                    &*self.port,
                    arg_i64(args, 0)?,
                    arg_i64(args, 1)?,
                    container
                )))
            }
            "get_actions" => {
                let nodes = self.tree(&r.at).child_actions(r.node, arg_str(args, 0)?);
                Ok(json!(self.world.editor_objects(&r.at, &nodes)))
            }
            "simple_state" => {
                let wanted: Vec<String> = args
                    .first()
                    .and_then(Value::as_array)
                    .map(|l| {
                        l.iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                let tag = r.tag.clone();
                let index = r.enumeration_index;
                let hidden = self.hidden_of(&r.action);
                self.with_profile(|m| {
                    let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
                    let found = fields::read(m, &tag, a, &hidden, &wanted)?;
                    Ok(json!({
                        "fields": found,
                        "first_mode": m.first_mode(),
                        "enumeration_index": index,
                    }))
                })
            }
            "simple_write" => {
                let values = args
                    .first()
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let tag = r.tag.clone();
                let hidden = self.hidden_of(&r.action);
                let (kept, released, error) = self.with_profile(|m| {
                    let action = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
                    let first_mode = m.first_mode();
                    let ids: std::collections::HashSet<String> = m
                        .library()
                        .iter()
                        .filter_map(|a| a.attribute("id").map(str::to_owned))
                        .collect();
                    let has = |id: &str| ids.contains(id);
                    let cx = fields::WriteCx {
                        first_mode: &first_mode,
                        has_action: &has,
                    };
                    let (new, kept, released, error) =
                        fields::write(m.rules(), &tag, action, &hidden, &values, &cx);
                    m.edit_action(&r.action, |a| *a = new);
                    Ok((kept, released, error))
                })?;
                self.set_hidden(&r.action, kept);
                r.released = released;
                match error {
                    Some(e) => Err(e),
                    None => Ok(Value::Null),
                }
            }
            // Lines of the rules whose answers were asked first.
            "library.create" | "binding.can_move_action" => Ok(Value::Null),
            "action.start_new" => {
                let Some(id) = r.pending.clone() else {
                    return Ok(Value::Null);
                };
                let world = Arc::clone(&self.world);
                let item = r.at.item.clone();
                self.with_profile(|m| {
                    let tag = m
                        .action(&id)
                        .and_then(|a| a.attribute("type").map(str::to_owned))
                        .unwrap_or_default();
                    world.start_new(m, &tag, &id, &item);
                    Ok(Value::Null)
                })
            }
            "data.insert_action" => {
                let arg = arg_str(args, 0)?;
                let selector = arg.split_once(',').map_or("", |(_, s)| s).to_owned();
                let child = r
                    .pending
                    .take()
                    .ok_or_else(|| py_error("AssertionError", ""))?;
                self.with_profile(|m| {
                    action_tree::insert_action(
                        m,
                        &r.action,
                        &child,
                        &selector,
                        Insertion::Append,
                        None,
                    )
                    .map_err(|e| gremlin_err(&e))
                })?;
                Ok(Value::Null)
            }
            "binding.sync_data" => {
                let mut tree = self.tree(&r.at);
                tree.sync_data(&*self.port);
                self.put_tree(tree);
                self.redraw(&r.at);
                Ok(Value::Null)
            }
            "library.release" => {
                let removed = std::mem::take(&mut r.released);
                self.with_profile(|m| {
                    m.release(&removed);
                    Ok(Value::Null)
                })
            }
            "binding.move_action" => {
                let arg = arg_str(args, 0)?;
                let mut parts = arg.splitn(3, ',');
                let source: i64 = parts.next().unwrap_or_default().parse().unwrap_or(-1);
                let target: i64 = parts.next().unwrap_or_default().parse().unwrap_or(-1);
                let container = parts.next().filter(|c| *c != "None");
                let mut tree = self.tree(&r.at);
                let outs = tree.move_action(&*self.port, source, target, container);
                self.put_tree(tree);
                if !outs.map_err(slot_err)?.is_empty() {
                    self.redraw(&r.at);
                }
                Ok(Value::Null)
            }
            "binding.remove_action" => {
                let index: i64 = arg_str(args, 0)?
                    .parse()
                    .map_err(|_| py_error("ValueError", "invalid literal for int()"))?;
                let mut tree = self.tree(&r.at);
                let outs = tree.remove_action(&*self.port, index);
                self.put_tree(tree);
                if !outs.map_err(slot_err)?.is_empty() {
                    self.redraw(&r.at);
                }
                Ok(Value::Null)
            }
            other if NOTICE_CALLS.contains(&other) => self.notice_call(other, args),
            other => Err(key_error(other)),
        }
    }

    /// The calls that tell the program something (Python `_BASE_CALLS`' last block): none
    /// reads an editor's record, so a detached editor makes them too ([`NOTICE_CALLS`]).
    fn notice_call(&self, name: &str, args: &[Value]) -> Result<Value, PyError> {
        match name {
            "actions_changed" => {
                self.port.send(Notice::Plain(Topic::ActionsChanged));
                Ok(json!(true))
            }
            "note_edit" => self.with_profile(|m| {
                m.note_edit();
                Ok(Value::Null)
            }),
            "trace" => {
                self.world.trace(arg_str(args, 0)?, arg_str(args, 1)?);
                Ok(Value::Null)
            }
            "trace_on" => Ok(json!(self.world.trace_on())),
            "item_changed" => {
                let index = i32::try_from(arg_i64(args, 0)?).unwrap_or(0);
                self.port.send(Notice::InputItemChanged(index));
                Ok(json!(true))
            }
            "program" => {
                let name = arg_str(args, 0)?;
                let topic = Topic::from_python_name(name).ok_or_else(|| {
                    py_error("AttributeError", format!("'Signal' has no '{name}'"))
                })?;
                self.port.send(Notice::Plain(topic));
                Ok(json!(true))
            }
            "later" => {
                self.world.later(arg_str(args, 0)?, arg_i64(args, 1)?);
                Ok(Value::Null)
            }
            other => Err(key_error(other)),
        }
    }
}

/// The names [`RustEditorBackend::notice_call`] answers.
const NOTICE_CALLS: [&str; 7] = [
    "actions_changed",
    "note_edit",
    "trace",
    "trace_on",
    "item_changed",
    "program",
    "later",
];

impl RustEditorBackend {
    /// The editor's binding is no longer in the profile (its pane's draft was discarded or
    /// committed, the input lost the binding) while the editor object still lives: Qt frees
    /// it a moment later, and its QML may read it once more in between (`Qt.callLater` in
    /// `MapToXboxAction.qml`). Python's model held its own data object, so those reads
    /// worked and logged nothing; here they answer nothing, also without a log line.
    fn outlived_binding(&self, record: &Record) -> bool {
        with_open(&*self.port, |m| record.at.binding(m).is_none()).unwrap_or(false)
    }
}

impl EditorBackend for RustEditorBackend {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        if let Some(answer) = self.detached_call(handle, name, &args) {
            return answer;
        }
        let Some(mut record) = self.record(handle) else {
            // A notice call reads no record. The editor's own slot may have closed it: a flow
            // that changes the tree (`binding.sync_data`, move, remove) redraws the binding,
            // which makes its editors again (`action_tree_editors::remake`) before the slot's
            // last effect, `Later("inputItemChanged")`, is replayed. The input's row still
            // redraws, as Python's `QTimer.singleShot` did (FC-ACTIONS F5: this logged
            // `inputItemChanged raised: KeyError: '<handle>'` on every pane OK).
            if NOTICE_CALLS.contains(&name) {
                return self.notice_call(name, &args);
            }
            // The last line of a Merge Axis, Dual Axis Deadzone or Reference switch
            // (`binding.rootActionChanged`): the switch's own `binding.remove_action` has
            // redrawn the binding already, which closed this record and sent the signal
            // itself (`action_tree_editors::redrawn`), so there is nothing left to send
            // (GC-ACTIONS-3-2: "+" and a pick logged `KeyError: '<handle>'`).
            if name == "binding.rootActionChanged" {
                return Ok(json!(true));
            }
            return Err(key_error(&handle.to_string()));
        };
        if self.outlived_binding(&record) {
            return Ok(Value::Null);
        }
        if let Some(calls) = self.tag_calls(&record.tag) {
            let cx = CallCx {
                backend: self,
                record: record.clone(),
            };
            if let Some(answer) = calls.call(&cx, name, &args) {
                return answer;
            }
        }
        let answer = self.base_call(&mut record, name, &args);
        self.update_record(&record);
        answer
    }
}

/// Hat Buttons' `actionsDroppedBy(count)` (`action_plugins/hat_buttons/model.py`): how many
/// of its actions a change to `count` buttons would drop.
pub fn hat_actions_dropped_by(cx: &CallCx<'_>, count: i64) -> Result<i64, PyError> {
    cx.with_action(|m, id| {
        let a = m.action(id).ok_or_else(|| key_error(id))?;
        Ok(fields::hat_dropped_by(m, a, count))
    })
}

/// Hat Buttons' `buttonCount = count`: whether the data changed.
pub fn hat_set_button_count(cx: &CallCx<'_>, count: i64) -> Result<bool, PyError> {
    cx.with_action(|m, id| {
        let a = m.action(id).ok_or_else(|| key_error(id))?;
        let now = gremlin_core::action_write::read_int(a, "button-count").and_then(|i| i.as_i64());
        if now == Some(count) {
            return Ok(false);
        }
        let mut new = a.clone();
        fields::set_hat_count(&mut new, count)?;
        m.edit_action(id, |a| *a = new);
        Ok(true)
    })
}

/// Map to Mouse's recorded events as button names (`action_plugins/map_to_mouse/model.py`:
/// `MouseButton(event["identifier"][0]).name` for each).
pub fn mouse_button_names(events: &[Value]) -> Result<Vec<String>, PyError> {
    events
        .iter()
        .map(|event| {
            let value = event["identifier"][0].as_i64().unwrap_or_default();
            fields::MOUSE_BUTTON_VALUES
                .iter()
                .find(|(v, _)| *v == value)
                .map(|(_, n)| (*n).to_owned())
                .ok_or_else(|| {
                    py_error("ValueError", format!("{value} is not a valid MouseButton"))
                })
        })
        .collect()
}
