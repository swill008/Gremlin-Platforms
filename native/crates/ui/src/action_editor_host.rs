// SPDX-License-Identifier: GPL-3.0-only

//! H24 part b: what every Rust action editor model (`action_editor_models.rs`) shares, with
//! no Qt: the backend that reaches the editor's Python data by handle, and the replay of a
//! rule's [`Outcome`] on the Qt thread.
//!
//! The action's data stays in Python (the profile saves it and the run-time code reads it),
//! so each editor call reads what it needs from the data first, runs the rule with no
//! borrow held across a Python call, writes the changes back, then replays the rule's
//! effects in the order Python made them. A call made during the replay (a QML handler or
//! a Python listener calling back into the model) sees the state already written.
//!
//! Effects: `Signal`/`ItemSignal` and model-specific `Backend` lines go to the model's
//! [`Sink`]; the program-wide ones go to the backend (`actions_changed`, `note_edit`,
//! `trace`, `item_changed`, `program`, `later` — the last runs Python's own
//! `QTimer.singleShot(0)`, so the delivery is exactly as late as before). `EditNoted` is not
//! replayed: writing the attribute back to the `EditNoted` data object counted the edit, as
//! Python's own assignment did. A [`SlotError`] is logged after the replay as
//! `<slot> raised: <class>: <text>` (RUST-H8-SLOT-RAISE: a Rust slot cannot raise into
//! Python or QML; the effects before it were already delivered).

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::action_editor_backend::base_calls::BaseProp;
use crate::action_editor_backend::{installed, RustEditorBackend};
use crate::action_editors::base::{self, ActionBase, Activation};
use crate::action_editors::{Effect, Outcome, SlotError};

/// The backend's number for one editor's Python record (data, binding, indices).
pub type Handle = u64;

/// A Python exception raised by a backend call: class and `str()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PyError {
    pub class: String,
    pub text: String,
}

impl std::fmt::Display for PyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.class, self.text)
    }
}

impl From<SlotError> for PyError {
    fn from(e: SlotError) -> Self {
        PyError {
            class: e.class.to_owned(),
            text: e.text,
        }
    }
}

/// The Python side of the editors (`gremlin/ui/rust_action_editors.py`): one entry point,
/// a function by name for the editor `handle`, JSON-like values in and out (a `QObject`
/// crosses as its address).
pub trait EditorBackend: Send + Sync {
    fn call(&self, handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError>;
}

static BACKEND: Mutex<Option<Arc<dyn EditorBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn install(backend: Arc<dyn EditorBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend. The lock is released before the caller uses it, so no Rust lock
/// is held across a Python call.
pub fn backend() -> Option<Arc<dyn EditorBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A backend call for `handle`; a missing backend or a Python raise is logged as
/// `<what> raised: ...` and reads as `Value::Null`.
pub fn call(handle: Handle, what: &str, name: &str, args: Vec<Value>) -> Value {
    match try_call(handle, name, args) {
        Ok(v) => v,
        Err(e) => {
            log::error!("{what} raised: {e}");
            Value::Null
        }
    }
}

/// A backend call for `handle`; the Python raise as an error.
pub fn try_call(handle: Handle, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
    match backend() {
        Some(be) => be.call(handle, name, args),
        None => Err(PyError {
            class: "RuntimeError".to_owned(),
            text: "no action editor backend".to_owned(),
        }),
    }
}

/// A typed call on the installed backend: the error when it failed (or there is none).
pub(crate) fn typed_try<T>(
    f: impl FnOnce(&RustEditorBackend) -> Result<Option<T>, PyError>,
) -> Result<Option<T>, PyError> {
    match installed() {
        Some(be) => f(&be),
        None => Err(PyError {
            class: "RuntimeError".to_owned(),
            text: "no action editor backend".to_owned(),
        }),
    }
}

/// [`typed_try`] with a failure logged as `<what> raised: ...`; None after it (and for an
/// editor whose binding is gone).
pub(crate) fn typed<T>(
    what: &str,
    f: impl FnOnce(&RustEditorBackend) -> Result<Option<T>, PyError>,
) -> Option<T> {
    match typed_try(f) {
        Ok(answer) => answer,
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

/// What a model does with the effects only it knows: its own signals and its own backend
/// lines (`binding.sync_data`, `library.release` ...).
pub trait Sink {
    fn signal(&mut self, name: &'static str);
    fn item_signal(&mut self, name: &'static str, index: usize);
    /// The editor's data changed, so its feedback (the red icon) may have: the model's
    /// `actionChanged` (05 S45; `action_model.py` connects every signal to
    /// `feedbackChanged`). A sink with no such signal overrides it.
    fn feedback_changed(&mut self) {
        self.signal("actionChanged");
    }
    /// A `Program` effect: the program's notice of this name. A model whose program lines
    /// mean more (Condition's `showNotification:...`) overrides it.
    fn program(&mut self, handle: Handle, name: &'static str) {
        typed(name, |be| be.program_notice(handle, name).map(Some));
    }
    /// A model-specific `Backend` effect; the default asks the backend to run it by name.
    fn backend_effect(&mut self, handle: Handle, name: &'static str, arg: &str) {
        call(handle, name, name, vec![json!(arg)]);
    }
}

/// Plays `effects` in order for the editor `handle`.
pub fn replay(handle: Handle, effects: Vec<Effect>, sink: &mut dyn Sink) {
    let mut effects = effects.into_iter().peekable();
    while let Some(effect) = effects.next() {
        match effect {
            Effect::Signal(name) => sink.signal(name),
            Effect::ItemSignal(name, i) => sink.item_signal(name, i),
            Effect::ActionsChanged => {
                typed("actionsChanged", |be| {
                    be.actions_changed(handle);
                    Ok(Some(()))
                });
                // Every change of the open editor re-reads the feedback, not only the
                // base's own (05 S45); the base's signal that follows says it already.
                if effects.peek() != Some(&Effect::Signal("actionChanged")) {
                    sink.feedback_changed();
                }
            }
            Effect::NoteEdit => {
                typed("note_edit", |be| be.note_edit(handle).map(Some));
            }
            // Counted by the write-back's own attribute assignment.
            Effect::EditNoted => {}
            Effect::Trace(control, text) => {
                typed("trace", |be| {
                    be.trace(handle, &control, &text);
                    Ok(Some(()))
                });
            }
            Effect::ItemChanged(i) => {
                typed("inputItemChanged", |be| {
                    be.item_changed(handle, i);
                    Ok(Some(()))
                });
            }
            Effect::Program(name) => sink.program(handle, name),
            Effect::Later(name, arg) => {
                typed(name, |be| {
                    be.later(handle, name, arg);
                    Ok(Some(()))
                });
            }
            Effect::Backend(name, arg) => sink.backend_effect(handle, name, &arg),
            Effect::Log(level, text) => log_at(level, &text),
        }
    }
}

/// Plays an outcome and logs its error the way the Rust slots report a Python raise.
/// Returns the result's value (None after an error).
pub fn finish<T>(
    handle: Handle,
    slot: &str,
    outcome: Outcome<T>,
    sink: &mut dyn Sink,
) -> Option<T> {
    replay(handle, outcome.effects, sink);
    match outcome.result {
        Ok(v) => Some(v),
        Err(e) => {
            log_raise(slot, &e);
            None
        }
    }
}

/// [`finish`] for a part of the editor (a condition's row, a macro's step) that has an object of
/// its own: when `changed` (its data was written), the action's feedback (the red icon) is
/// re-read once, through the model's `actionChanged`, unless the effects already did it (an
/// `ActionsChanged` or the signal itself). Nothing changed: nothing is sent.
pub fn finish_changed<T>(
    handle: Handle,
    slot: &str,
    outcome: Outcome<T>,
    sink: &mut dyn Sink,
    changed: bool,
) -> Option<T> {
    let says = outcome
        .effects
        .iter()
        .any(|e| matches!(e, Effect::ActionsChanged | Effect::Signal("actionChanged")));
    let result = finish(handle, slot, outcome, sink);
    if changed && !says {
        sink.feedback_changed();
    }
    result
}

/// `<slot> raised: <class>: <text>` at ERROR (RUST-H8-SLOT-RAISE).
pub fn log_raise(slot: &str, e: &SlotError) {
    log::error!("{slot} raised: {}: {}", e.class, e.text);
}

/// A `Log` effect at its Python level name on the "system" logger.
pub fn log_at(level: &str, text: &str) {
    match level {
        "ERROR" | "CRITICAL" => log::error!("{text}"),
        "WARNING" => log::warn!("{text}"),
        "INFO" => log::info!("{text}"),
        _ => log::debug!("{text}"),
    }
}

/// `trace.window_on()`: whether WINDOW trace lines are wanted now.
pub fn trace_on(handle: Handle) -> bool {
    typed("trace.window_on", |be| Ok(Some(be.trace_on(handle)))).unwrap_or(false)
}

// ---- the base editor (`ActionModel`) ---------------------------------------------------------

/// What the base flows need beyond the rules' state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BaseExtra {
    /// Reading the binding's root action raises (a detached editor's stand-in binding has
    /// none): Python's `AttributeError` text.
    pub root_error: Option<String>,
    /// The editor is detached (Response Curve in the Sensitivity window): its
    /// `_action_edited` emits `edited` instead of the program's `actionsChanged`.
    pub detached: bool,
}

/// The base rules on the data as it is now: `base_state` gives the activation's name, the
/// label, whether the action is its binding's root, the input's enumeration index, the
/// root read's error (or null) and whether the editor is detached.
pub fn base_state(handle: Handle, what: &str) -> Option<(ActionBase, BaseExtra)> {
    let state = typed(what, |be| be.base_state(handle))?;
    let activation = Activation::from_name(state.activation)?;
    let base = ActionBase::new(
        activation,
        state.label,
        state.is_root,
        state.enumeration_index,
    );
    let extra = BaseExtra {
        root_error: state.root_error,
        detached: state.detached,
    };
    Some((base, extra))
}

/// The base rules alone (property reads).
pub fn base_rules(handle: Handle, what: &str) -> Option<ActionBase> {
    base_state(handle, what).map(|(base, _)| base)
}

/// Plays a base flow's outcome: a detached editor's `_action_edited` is its `edited` signal.
fn finish_base(
    handle: Handle,
    slot: &str,
    mut outcome: Outcome,
    extra: &BaseExtra,
    sink: &mut dyn Sink,
) {
    if extra.detached {
        for effect in &mut outcome.effects {
            if *effect == Effect::ActionsChanged {
                *effect = Effect::Signal("edited");
            }
        }
    }
    finish(handle, slot, outcome, sink);
}

/// A base property as QML reads it (null after a logged failure or when the editor's
/// binding is gone).
pub fn base_get(handle: Handle, prop: BaseProp) -> Value {
    typed(prop.qml_name(), |be| be.base_get(handle, prop)).unwrap_or(Value::Null)
}

/// `actionLabel = value`: the data's label is written before the signals go out.
pub fn set_action_label(handle: Handle, value: &str, sink: &mut dyn Sink) {
    let Some((mut base, extra)) = base_state(handle, "actionLabel") else {
        return;
    };
    let mut outcome = base.set_action_label(value);
    if !outcome.effects.is_empty() {
        typed("actionLabel", |be| be.set_label(handle, value));
        // `self._data == self._binding_model.root_action` raises after the signal.
        if let Some(text) = &extra.root_error {
            outcome.result = Err(SlotError::new("AttributeError", text.clone()));
        }
    }
    finish_base(handle, "actionLabel", outcome, &extra, sink);
}

/// `activateOnPress = value` (`press`) or `activateOnRelease = value`.
pub fn set_activation(handle: Handle, press: bool, value: bool, sink: &mut dyn Sink) {
    let what = if press {
        "activateOnPress"
    } else {
        "activateOnRelease"
    };
    let Some((mut base, extra)) = base_state(handle, what) else {
        return;
    };
    let outcome = if press {
        base.set_activate_on_press(value)
    } else {
        base.set_activate_on_release(value)
    };
    if !outcome.effects.is_empty() {
        let name = base.activation().name();
        typed(what, |be| be.set_activation(handle, name));
    }
    finish_base(handle, what, outcome, &extra, sink);
}

/// The binding's `behaviorChanged`.
pub fn behavior_changed(handle: Handle, sink: &mut dyn Sink) {
    if let Some((mut base, extra)) = base_state(handle, "behaviorChanged") {
        let outcome = base.behavior_changed();
        finish_base(handle, "behaviorChanged", outcome, &extra, sink);
    }
}

/// `appendAction(name, selector)`: `library.create` runs first (its answer decides the
/// rest), then the rule's lines in order.
pub fn append_action(handle: Handle, name: &str, selector: &str, sink: &mut dyn Sink) {
    let Some((mut base, extra)) = base_state(handle, "appendAction") else {
        return;
    };
    let made = match typed_try(|be| be.library_create(handle, name)) {
        Ok(made) => made,
        Err(e) => {
            log::error!("appendAction raised: {e}");
            return;
        }
    };
    // An editor whose binding is gone: no behavior and nothing made.
    let (behavior, created) = made.map_or(("", None), |m| (m.behavior, m.created));
    let outcome = base.append_action(name, selector, behavior, created.as_ref());
    finish_base(handle, "appendAction", outcome, &extra, sink);
}

/// `dropAction(source, target, method)`.
pub fn drop_action(handle: Handle, source: i64, target: i64, method: &str, sink: &mut dyn Sink) {
    let Some((mut base, extra)) = base_state(handle, "dropAction") else {
        return;
    };
    let can_move = if source == target {
        false
    } else {
        let container = (method != "append").then_some(method);
        match typed_try(|be| be.can_move(handle, source, target, container)) {
            Ok(v) => v.unwrap_or(false),
            Err(e) => {
                log::error!("dropAction raised: {e}");
                return;
            }
        }
    };
    let outcome = base.drop_action(source, target, method, can_move);
    finish_base(handle, "dropAction", outcome, &extra, sink);
}

/// `removeAction(index)`.
pub fn remove_action(handle: Handle, index: i64, sink: &mut dyn Sink) {
    if let Some((mut base, extra)) = base_state(handle, "removeAction") {
        let outcome = base.remove_action(index);
        finish_base(handle, "removeAction", outcome, &extra, sink);
    }
}

/// `compatibleActions`: from the "action-priorities" setting and the plugin list for the
/// input type as (name, tag) pairs.
pub fn compatible_actions(handle: Handle) -> Vec<String> {
    let (priority, available) = typed("compatibleActions", |be| be.compatible_inputs(handle))
        .unwrap_or((Value::Null, Vec::new()));
    match base::compatible_actions(&priority, &available) {
        Ok(names) => names,
        Err(e) => {
            log_raise("compatibleActions", &e);
            Vec::new()
        }
    }
}

/// `sharedWith`: the other inputs that use the action, as (device, control, mode).
pub fn shared_with(handle: Handle) -> String {
    let names: Vec<String> = typed("sharedWith", |be| be.shared_with(handle))
        .unwrap_or_default()
        .iter()
        .map(|(device, control, mode)| base::input_name(Some(device.as_str()), control, mode))
        .collect();
    base::shared_with_text(&names)
}

/// `getActions(selector)`: the editor objects' addresses of the editor's children.
pub fn get_actions(handle: Handle, selector: &str) -> Vec<u64> {
    typed("getActions", |be| be.get_actions(handle, selector)).unwrap_or_default()
}

#[cfg(test)]
mod tests;
