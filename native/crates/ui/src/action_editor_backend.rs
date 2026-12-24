// SPDX-License-Identifier: GPL-3.0-only

//! The action editors' backend (ACT-HOSTS part 2; typed calls,
//! `claude/plans/action-editor-typed-calls.md`): what the editor models
//! (`action_editor_models.rs`) read and write, over the open profile (`ProfilePort`) and each
//! box's settings draft (16 S127: a box's dialog edits a copy of its settings; OK is the
//! profile's, EDBACK's `box_ok`).
//!
//! Shape:
//! - An editor is opened for a box draft ([`RustEditorBackend::open_box_editor`]): its
//!   [`Record`] keeps the draft and the box. [`RustEditorBackend::close_editor`] lets it go.
//! - The calls every editor shares are typed methods by the editor's handle ([`base_calls`]).
//!   An action type's own calls are typed methods of its family's object, kept by type
//!   ([`RustEditorBackend::set_family`], each family's accessor such as
//!   [`RustEditorBackend::xbox`]) and reached through [`RustEditorBackend::on_editor`] or the
//!   models' [`editor_call`]. An action type that follows its editors' opening and closing
//!   registers [`TagCalls`] hooks for its tag ([`RustEditorBackend::register_tag`]).
//! - A table-driven editor's fields are read from and written to the draft's settings by
//!   [`fields`].
//! - What lies outside the profile (device names, settings, the WINDOW trace, the Qt
//!   timer) is the [`EditorWorld`] the app gives.
//! - The names, forms and icons of the kinds are the registry's
//!   ([`gremlin_core::action_registry`]).
//!
//! Locks: no lock of the backend is held across a call into the port or the world; the
//! profile is read and edited inside `ProfilePort::with_profile` only.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::flow;
use gremlin_core::profile_model::library_ops::{DraftId, ItemRef};
use gremlin_core::profile_model::{CreateEnv, ProfileModel};
use gremlin_core::profile_xml::Element;

use crate::action_editor_host::Handle;
use crate::action_editors::offered::{offered_kinds, OfferedKinds};
use crate::editor_error::EditorError;
use crate::profile_qml::{with_open, ProfilePort};

pub mod axis_pair;
pub mod base_calls;
pub mod condition;
pub mod detached;
pub mod fields;
pub mod macro_tag;
pub mod map_to_keyboard;
pub mod map_to_logical_device;
pub mod map_to_xbox;
pub mod merge_axis;
pub mod play_sound;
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
pub(crate) mod unknown_tests;
#[cfg(test)]
mod vjoy_button_targets_tests;

/// What the editors need from outside the profile.
pub trait EditorWorld: Send + Sync {
    /// `input_monitor.device_name(guid)`.
    fn device_name(&self, guid: &str) -> String;
    /// `references.input_label(kind, ident, guid)`.
    fn input_label(&self, kind: InputType, ident: i64, guid: &str) -> String;
    /// Options' "action-priorities" setting, as JSON: [`RustEditorBackend::offered`] reads the
    /// person's order and hidden kinds through it.
    fn action_priorities(&self) -> Value;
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
    /// A new box's own start (Map to vJoy 05 S115; Merge Axis and Dual Axis Deadzone "<name> N"
    /// 05 S120; Map to Logical Device 06 S92), inside the profile's lock: the world must not
    /// call the port. It reads what the box is for from the model: the input of the first start
    /// that reaches it (`FlowGraph::of(model.document()).starts_reaching(action)`, first in
    /// order), else its `<lane mode>`.
    fn start_new(&self, model: &mut ProfileModel, tag: &str, action: &str);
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
    /// Copies the sound `source` into the `sounds` folder of the device with this id (made as
    /// other saves make it) and gives the file name kept there (03 S152). `Err` is the
    /// words that say why nothing was copied.
    fn keep_sound(&self, _device: &str, _source: &std::path::Path) -> Result<String, String> {
        Err("This program can't keep sounds here.".to_owned())
    }
}

static INSTALLED: Mutex<Option<Arc<RustEditorBackend>>> = Mutex::new(None);

/// Installs the backend: the editor models call it and the binding models open their
/// editors through it ([`installed`]).
pub fn install(backend: Arc<RustEditorBackend>) {
    *lock(&INSTALLED) = Some(backend);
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
    f: impl FnOnce(&CallCx<'_>) -> Result<T, EditorError>,
) -> Result<Option<T>, EditorError> {
    match installed() {
        Some(backend) => backend.on_editor(handle, f),
        None => Err(EditorError::NoBackend),
    }
}

/// [`editor_try`] with a failure logged as `<what> raised: <error>`; None after it.
pub fn editor_call<T>(
    handle: Handle,
    what: &str,
    f: impl FnOnce(&CallCx<'_>) -> Result<T, EditorError>,
) -> Option<T> {
    match editor_try(handle, f) {
        Ok(answer) => answer,
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

/// One open editor: the box draft it edits (16 S127, S128: one record per box draft).
#[derive(Debug, Clone)]
pub struct Record {
    pub handle: Handle,
    /// The box's kind (its `type`): what `TagCalls` and `open_handles` go by.
    pub tag: String,
    /// Always `ItemRef::Draft` of the box draft the form was opened with (contract 3.5).
    pub item: ItemRef,
    /// The box's id.
    pub action: String,
}

impl Record {
    /// The draft this editor edits (None only for a record a test builds by hand).
    pub fn draft(&self) -> Option<DraftId> {
        match &self.item {
            ItemRef::Draft(draft) => Some(*draft),
            ItemRef::Input(_) => None,
        }
    }
}

/// What an action type's own calls get: the backend and the record of the editor called.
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

    /// The draft's settings now, a copy: the box's `<action id type>` and its settings, never its
    /// `<place>`, `<connect>` or `<lane>` ([`flow::settings_of`]).
    pub fn settings(&self) -> Result<Element, EditorError> {
        self.with_settings(|_, settings| Ok(settings.clone()))
    }

    /// Reads the open profile with the draft's settings beside it (what reaches the box, the
    /// modes, other boxes).
    pub fn with_settings<T>(
        &self,
        f: impl FnOnce(&ProfileModel, &Element) -> Result<T, EditorError>,
    ) -> Result<T, EditorError> {
        let draft = self.draft()?;
        with_open(self.port(), |m| {
            let settings = m
                .draft_settings(draft)
                .cloned()
                .ok_or_else(|| key_error(&self.record.action))?;
            f(m, &settings)
        })
        .unwrap_or_else(|| Err(EditorError::NoProfile))
    }

    /// Edits a copy of the draft's settings; when `f` answers Ok the copy becomes the draft's
    /// ([`ProfileModel::set_draft_settings`]). Nothing reaches the box until OK (05 S21,
    /// 16 S127).
    pub fn write_settings<T>(
        &self,
        f: impl FnOnce(&ProfileModel, &mut Element) -> Result<T, EditorError>,
    ) -> Result<T, EditorError> {
        let draft = self.draft()?;
        with_open(self.port(), |m| {
            let mut settings = m
                .draft_settings(draft)
                .cloned()
                .ok_or_else(|| key_error(&self.record.action))?;
            let answer = f(m, &mut settings)?;
            m.set_draft_settings(draft, settings);
            Ok(answer)
        })
        .unwrap_or_else(|| Err(EditorError::NoProfile))
    }

    /// How many of the box's connections leave from points that settings `after` no longer have
    /// (16 S23; 05 S49, S192): the live box's `points_of(box)` counts for every point not in
    /// `action_registry::point_names(tag, after)`.
    pub fn connections_lost_by(&self, after: &Element) -> Result<u32, EditorError> {
        let id = &self.record.action;
        with_open(self.port(), |m| {
            let action = m.action(id).ok_or_else(|| key_error(id))?;
            let kind = action.attribute("type").unwrap_or_default();
            let whole = flow::with_settings(action, after);
            let kept = action_registry::point_names(kind, &whole);
            Ok(m.points_of(id)
                .into_iter()
                .filter(|(point, _)| !kept.contains(point))
                .map(|(_, count)| count)
                .sum::<u32>())
        })
        .unwrap_or_else(|| Err(EditorError::NoProfile))
    }

    /// The box's input type name, the same text as `actionBehavior`
    /// ([`RustEditorBackend::behavior_of`]).
    pub fn behavior(&self) -> Result<String, EditorError> {
        self.backend.behavior_of(&self.record)
    }

    fn draft(&self) -> Result<DraftId, EditorError> {
        self.record
            .draft()
            .ok_or_else(|| EditorError::Internal("this editor has no box draft".into()))
    }
}

/// An action type's hooks on its editors' opening and closing; its calls are typed
/// methods of its family object.
pub trait TagCalls: Send + Sync {
    /// An editor of this action type was opened, after its record was made (Macro keeps its
    /// record settings and recorder). No backend lock is held.
    fn opened(&self, _cx: &CallCx<'_>) {}

    /// The editor was closed (Condition lets its per-editor state go here). True keeps its
    /// record, as Macro does for an editor deleted while recording (its listeners still reach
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
    tags: Mutex<HashMap<String, Arc<dyn TagCalls>>>,
    /// The properties the XML writer leaves out but the action keeps, per action id
    /// (`fields` module docs).
    hidden: Mutex<HashMap<String, fields::Hidden>>,
    /// The Sensitivity window's private Response Curve data, by editor handle ([`detached`]).
    detached: Mutex<HashMap<Handle, detached::Detached>>,
    /// Each family's typed calls by their type ([`set_family`](Self::set_family)).
    families: Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
    next: AtomicU64,
}

fn key_error(name: &str) -> EditorError {
    EditorError::NotFound(format!("'{name}'"))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The editor QML file of a kind, under the plugins folder: the declaration's `form` without its
/// `action_plugins/` prefix (L7). None for a tag the registry doesn't declare.
pub fn qml_file(tag: &str) -> Option<&'static str> {
    let form = action_registry::get(tag)?.form;
    Some(form.strip_prefix(FORM_PREFIX).unwrap_or(form))
}

/// The folder every declaration's `form` starts with.
pub const FORM_PREFIX: &str = "action_plugins/";

/// A kind's editor file through the world: the declaration's form without its `action_plugins/`
/// prefix, joined by `plugin_file`.
pub fn form_file(world: &dyn EditorWorld, tag: &str) -> Option<String> {
    qml_file(tag).map(|relative| world.plugin_file(relative))
}

/// A kind's icon (the declaration's; an unknown kind has none).
pub fn icon(tag: &str) -> &'static str {
    action_registry::get(tag).map_or("", |d| d.icon)
}

/// An action of a kind the registry doesn't declare (16 S5): its editor shows its note.
pub fn is_unknown(tag: &str) -> bool {
    action_registry::get(tag).is_none()
}

/// The shown name of a kind (`AbstractActionData.name`); "Unknown Action" for an undeclared one.
pub fn display_name(tag: &str) -> String {
    if is_unknown(tag) {
        "Unknown Action".to_owned()
    } else {
        action_registry::shown_name(tag)
    }
}

/// `ActionActivationMode` names by their stored text.
const ACTIVATIONS: [(&str, &str); 5] = [
    ("both", "Both"),
    ("press", "Press"),
    ("release", "Release"),
    ("deactivated", "Deactivated"),
    ("disallowed", "Disallowed"),
];

/// The numeric value of an `InputType` (`Keyboard = 1` ... `Invalid = 7`).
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

#[cfg(test)]
fn arg_str(args: &[Value], i: usize) -> Result<&str, EditorError> {
    args.get(i)
        .and_then(Value::as_str)
        .ok_or_else(|| EditorError::WrongType(format!("argument {i} must be str")))
}

#[cfg(test)]
fn arg_i64(args: &[Value], i: usize) -> Result<i64, EditorError> {
    args.get(i)
        .and_then(Value::as_i64)
        .ok_or_else(|| EditorError::WrongType(format!("argument {i} must be int")))
}

fn gremlin_err(e: &gremlin_core::error::GremlinError) -> EditorError {
    EditorError::from(e)
}

fn slot_err(e: crate::profile_qml::SlotError) -> EditorError {
    EditorError::from(e)
}

impl RustEditorBackend {
    pub fn new(port: Arc<dyn ProfilePort>, world: Arc<dyn EditorWorld>) -> Self {
        Self {
            port,
            world,
            records: Mutex::new(HashMap::new()),
            tags: Mutex::new(HashMap::new()),
            hidden: Mutex::new(HashMap::new()),
            detached: Mutex::new(HashMap::new()),
            families: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        }
    }

    /// One typed call of the editor `handle`: `f` over its record. No record is an error
    /// (the editor was closed); a record whose draft or box is gone answers None, without an
    /// error ([`outlived_draft`](Self::outlived_draft)).
    pub fn on_editor<T>(
        &self,
        handle: Handle,
        f: impl FnOnce(&CallCx<'_>) -> Result<T, EditorError>,
    ) -> Result<Option<T>, EditorError> {
        let Some(record) = self.record(handle) else {
            return Err(key_error(&handle.to_string()));
        };
        if self.outlived_draft(&record) {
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
    pub fn family<T: Any + Send + Sync>(&self) -> Result<Arc<T>, EditorError> {
        lock(&self.families)
            .get(&TypeId::of::<T>())
            .cloned()
            .and_then(|calls| calls.downcast::<T>().ok())
            .ok_or_else(|| {
                EditorError::Internal(format!("no {} calls", std::any::type_name::<T>()))
            })
    }

    /// An action type's own calls (replaces earlier ones of the tag).
    pub fn register_tag(&self, tag: &str, calls: Arc<dyn TagCalls>) {
        lock(&self.tags).insert(tag.to_owned(), calls);
    }

    /// Opens the editor of an open box draft: its handle (a new one each call), or None when no
    /// such draft is open. The kind is the box's `type`; `TagCalls::opened` runs as it did.
    pub fn open_box_editor(&self, draft: DraftId) -> Option<Handle> {
        let (action, tag) = with_open(&*self.port, |m| {
            let id = m.draft_box(draft)?.to_owned();
            let tag = m
                .action(&id)?
                .attribute("type")
                .map(str::to_owned)
                .unwrap_or_default();
            Some((id, tag))
        })
        .flatten()?;
        let handle = self.next.fetch_add(1, Ordering::Relaxed);
        let record = Record {
            handle,
            tag,
            item: ItemRef::Draft(draft),
            action,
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

    /// The editor is gone, unless its action type keeps the record.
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

    fn tag_calls(&self, tag: &str) -> Option<Arc<dyn TagCalls>> {
        lock(&self.tags).get(tag).cloned()
    }

    /// The input type of the box the editor edits: what reaches it (`input_type_of`, 16 S6,
    /// 05 S164), else the first input its kind accepts, else a button.
    pub fn input_type_for(&self, record: &Record) -> InputType {
        let known = with_open(&*self.port, |m| m.input_type_of(&record.action)).flatten();
        known
            .or_else(|| action_registry::get(&record.tag).and_then(|d| d.inputs.first().copied()))
            .unwrap_or(InputType::JoystickButton)
    }

    /// The box's input type name (`actionBehavior`): `""` for a box nothing reaches (no start
    /// reaches it: stage 1 question 7 a), so its form shows every type part until a connection
    /// gives it a type; else the name of what reaches it (`input_type_of`, 16 S6), and "button"
    /// for Axis Delta and Hat as Buttons.
    pub fn behavior_of(&self, record: &Record) -> Result<String, EditorError> {
        let reached = with_open(&*self.port, |m| {
            !flow::FlowGraph::of(m.document())
                .starts_reaching(&record.action)
                .is_empty()
        })
        .unwrap_or(false);
        if !reached {
            return Ok(String::new());
        }
        if matches!(record.tag.as_str(), "axis-delta" | "hat-buttons") {
            return Ok("button".to_owned());
        }
        Ok(self.input_type_for(record).name().to_owned())
    }

    fn with_profile<T>(
        &self,
        f: impl FnOnce(&mut ProfileModel) -> Result<T, EditorError>,
    ) -> Result<T, EditorError> {
        with_open(&*self.port, f).unwrap_or_else(|| Err(EditorError::NoProfile))
    }
}

impl RustEditorBackend {
    /// The editor's draft or box is no longer there (OK or Cancel closed the dialog, the box was
    /// deleted) while the editor object still lives: Qt frees it a moment later, and its QML may
    /// read it once more in between (`Qt.callLater` in `MapToXboxAction.qml`). The model holds
    /// its own data object, so those reads work and log nothing; here they answer nothing, also
    /// without a log line.
    fn outlived_draft(&self, record: &Record) -> bool {
        match record.draft() {
            None => true,
            Some(draft) => {
                with_open(&*self.port, |m| m.draft_box(draft).is_none()).unwrap_or(false)
            }
        }
    }
}

impl RustEditorBackend {
    /// What a new box of `kind` for `input` reads from the program (05 S164):
    /// `EditorWorld::create_env_for`, so a Map to Logical Device first makes the Logical Device's
    /// control of its type. Call it before the profile's lock (R7). `input`: the type the caller
    /// offered kinds for.
    pub fn new_box_env(&self, kind: &str, input: InputType) -> CreateEnv {
        self.world.create_env_for(kind, input)
    }

    /// A just-made box's own start (05 S115, S120; 06 S92): `EditorWorld::start_new` for its
    /// kind. Call it inside the same `record_step` (or `edit_step`) closure as `add_box` /
    /// `add_box_after`: the box and its start are one step.
    pub fn start_new_box(&self, model: &mut ProfileModel, box_id: &str) {
        let tag = model
            .action(box_id)
            .and_then(|a| a.attribute("type").map(str::to_owned))
            .unwrap_or_default();
        self.world.start_new(model, &tag, box_id);
    }

    /// The kinds the Add Action Menu offers for `input` (None: every kind), with the person's
    /// order (`world.action_priorities()`) and whether a vJoy output exists. Outside the profile's
    /// lock (R7).
    pub fn offered(&self, input: Option<InputType>) -> OfferedKinds {
        let priority = self.world.action_priorities();
        let vjoy_output = self
            .world
            .create_env(input.unwrap_or(InputType::JoystickButton))
            .vjoy_first
            .is_some();
        offered_kinds(input, vjoy_output, &priority)
    }
}

/// How many connections a Hat as Buttons box with `count` buttons would lose (05 S49): the
/// box's connections that leave from directions it no longer has.
pub fn hat_connections_lost_by(cx: &CallCx<'_>, count: i64) -> Result<i64, EditorError> {
    let mut after = cx.settings()?;
    fields::set_hat_count(&mut after, count)?;
    cx.connections_lost_by(&after).map(i64::from)
}

/// How many connections a Chain with `steps` steps would lose (16 S23; 05 S192).
pub fn chain_connections_lost_by(cx: &CallCx<'_>, steps: i64) -> Result<i64, EditorError> {
    let mut after = cx.settings()?;
    fields::set_property(&mut after, "steps", "int", &steps.to_string());
    cx.connections_lost_by(&after).map(i64::from)
}

/// Hat Buttons' `buttonCount = count`: whether the draft's settings changed.
pub fn hat_set_button_count(cx: &CallCx<'_>, count: i64) -> Result<bool, EditorError> {
    cx.write_settings(|_, settings| {
        let now =
            gremlin_core::action_write::read_int(settings, "button-count").and_then(|i| i.as_i64());
        if now == Some(count) {
            return Ok(false);
        }
        fields::set_hat_count(settings, count)?;
        Ok(true)
    })
}

/// Map to Mouse's recorded events as button names (the button of each event's first
/// identifier).
pub fn mouse_button_names(events: &[Value]) -> Result<Vec<String>, EditorError> {
    events
        .iter()
        .map(|event| {
            let value = event["identifier"][0].as_i64().unwrap_or_default();
            fields::MOUSE_BUTTON_VALUES
                .iter()
                .find(|(v, _)| *v == value)
                .map(|(_, n)| (*n).to_owned())
                .ok_or_else(|| {
                    EditorError::BadValue(format!("{value} is not a valid mouse button"))
                })
        })
        .collect()
}
