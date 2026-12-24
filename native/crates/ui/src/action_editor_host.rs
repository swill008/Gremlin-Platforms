// SPDX-License-Identifier: GPL-3.0-only

//! What every action editor model (`action_editor_models.rs`) shares, with no Qt: the
//! base editor's flows over the editors' backend ([`crate::action_editor_backend`], typed
//! calls by the editor's handle), and the replay of a rule's [`Outcome`] on the Qt thread.
//!
//! Each editor flow reads what it needs from the action first, runs the rule with no lock
//! held across a call into the backend, writes the changes back, then replays the rule's
//! effects in order. A call made during the replay (a QML handler calling back into the
//! model) sees the state already written.
//!
//! Effects: `Signal`/`ItemSignal`, `Program` and model-specific `Backend` lines go to the
//! model's [`Sink`]; the program-wide ones go to the backend (`actions_changed`,
//! `note_edit`, `trace`, `later`, the last a notice once the current slot
//! has returned). `EditNoted` is not replayed: the write-back counted the edit. A
//! [`SlotError`] is logged after the replay as `<slot> raised: <error>`, the error in the
//! program's words ([`EditorError`]; RUST-H8-SLOT-RAISE: the effects before it were
//! already delivered).

use serde_json::Value;

use crate::action_editor_backend::base_calls::BaseProp;
use crate::action_editor_backend::{installed, RustEditorBackend};
use crate::action_editors::base::{self, ActionBase, Activation};
use crate::action_editors::{Effect, Outcome, SlotError};
use crate::editor_error::EditorError;

/// The backend's number for one open editor (its record: the box draft and the box).
pub type Handle = u64;

/// A typed call on the installed backend: the error when it failed (or there is none).
pub(crate) fn typed_try<T>(
    f: impl FnOnce(&RustEditorBackend) -> Result<Option<T>, EditorError>,
) -> Result<Option<T>, EditorError> {
    match installed() {
        Some(be) => f(&be),
        None => Err(EditorError::NoBackend),
    }
}

/// [`typed_try`] with a failure logged as `<what> raised: ...`; None after it (and for an
/// editor whose binding is gone).
pub(crate) fn typed<T>(
    what: &str,
    f: impl FnOnce(&RustEditorBackend) -> Result<Option<T>, EditorError>,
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
    /// `actionChanged` (05 S45; every action-model signal also drives `feedbackChanged`). A
    /// sink with no such signal overrides it.
    fn feedback_changed(&mut self) {
        self.signal("actionChanged");
    }
    /// A `Program` effect: the program's notice of this name. A model whose program lines
    /// mean more (Condition's `showNotification:...`) overrides it.
    fn program(&mut self, handle: Handle, name: &'static str) {
        typed(name, |be| be.program_notice(handle, name).map(Some));
    }
    /// A model-specific `Backend` effect; the default is the base rules' own line
    /// ([`base_line`]).
    fn backend_effect(&mut self, handle: Handle, name: &'static str, arg: &str) {
        base_line(handle, name, arg);
    }
}

/// One of the base rules' `Backend` lines (`action_editors::base`, the table editors' list
/// write) on the typed backend, logged as `<line> raised: ...` when it fails. A box has no
/// child lists any more (16 S129), so no base line is left: a name that arrives is an error.
pub fn base_line(_handle: Handle, name: &'static str, _arg: &str) {
    log::error!(
        "{name} raised: {}",
        EditorError::NotFound(format!("'{name}'"))
    );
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
                    be.trace(handle, control, &text);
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

/// Plays an outcome and logs its error the way the Rust slots report a raise.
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

/// `<slot> raised: <error>` at ERROR (RUST-H8-SLOT-RAISE).
pub fn log_raise(slot: &str, e: &SlotError) {
    log::error!("{slot} raised: {e}");
}

/// A `Log` effect at its level name on the "system" logger.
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
    /// none): the error text.
    pub root_error: Option<String>,
    /// The editor is detached (Response Curve in the Sensitivity window): its
    /// edit emits `edited` instead of the program's `actionsChanged`.
    pub detached: bool,
}

/// The base rules on the data as it is now: `base_state` gives the activation's name, the
/// label, the root read's error (or null) and whether the editor is detached.
pub fn base_state(handle: Handle, what: &str) -> Option<(ActionBase, BaseExtra)> {
    let state = typed(what, |be| be.base_state(handle))?;
    let activation = Activation::from_name(state.activation)?;
    let base = ActionBase::new(activation, state.label);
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

/// Plays a base flow's outcome: a detached editor's edit is its `edited` signal.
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
        // A root action that no longer matches the model's raises its error after the signal.
        if let Some(text) = &extra.root_error {
            outcome.result = Err(SlotError::NoSuchPart(text.clone()));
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

/// `sharedWith`: the other inputs that use the action, as (device, control, mode).
pub fn shared_with(handle: Handle) -> String {
    let names: Vec<String> = typed("sharedWith", |be| be.shared_with(handle))
        .unwrap_or_default()
        .iter()
        .map(|(device, control, mode)| base::input_name(Some(device.as_str()), control, mode))
        .collect();
    base::shared_with_text(&names)
}

#[cfg(test)]
mod tests;
