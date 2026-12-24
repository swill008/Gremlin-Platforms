// SPDX-License-Identifier: GPL-3.0-only

//! The control box's values edited right on the chart (16 S85, 05 S46; contract 3.11, round 3
//! ruling 5): Treat as, the virtual button's Activate between and when entered from, and the
//! Note. Each change is one step "Edit <control>: <label>" through the same calls, in the same
//! order, as the control box's settings window's OK ([`write_control`], which `box_ok_control`
//! calls too). The values are declared once, in `box_values::control_values()` (EDIT-VALUES),
//! and read, listed and written there; the rules of when they may change are here.

use gremlin_core::action_registry::ValueEditor;
use gremlin_core::event::InputType;
use gremlin_core::profile_model::{ProfileModel, Refusal, StepKind};
use gremlin_core::profile_xml::{Binding, Input};
use serde_json::Value;

use super::values::{joined, text_of, Found, Named};
use super::{ControlEdits, Dialog, FlowEditor, Out, NO_PROFILE};
use crate::action_editor_backend::box_values::{self, Choice, ValuePart};

/// A control box value clicked while its own settings window is open (3.10 p): new words for the
/// words table.
pub const CONTROL_OPEN: &str = "The control's settings are open.";
/// The Note: always a value of the control box, also when it is empty and draws no line (3.11).
pub const NOTE: &str = "note";

/// 05 S46's question as its text (`InputBehavior.qml`'s words, `treat_as.js`): the refusal a
/// Treat as change with connections gets without `confirm`.
pub fn treat_as_words(connections: usize) -> String {
    if connections == 1 {
        "Changing how this input is treated removes the connection it has now.".to_owned()
    } else {
        format!(
            "Changing how this input is treated removes the {connections} connections it has now."
        )
    }
}

/// The control box's value `key` ("" its first shown value, else the Note): a value is one the
/// box shows now (each shown only when the window shows it), or the Note.
pub(super) fn control_value(
    start: &str,
    control: &str,
    lines: &[Vec<ValuePart>],
    key: &str,
) -> Result<Found, Named> {
    let declared = box_values::control_values();
    let shown: Vec<&str> = declared
        .iter()
        .map(|v| v.key)
        .filter(|k| *k == NOTE || lines.iter().flatten().any(|p| p.key == Some(*k)))
        .collect();
    let wanted = if key.is_empty() {
        shown.iter().copied().find(|k| *k != NOTE).unwrap_or(NOTE)
    } else {
        key
    };
    let Some(value) = declared
        .iter()
        .find(|v| v.key == wanted && shown.contains(&v.key))
        .copied()
    else {
        return Err(Named {
            sentence: format!(
                "{control} has no value {key}. Its values are {}.",
                joined(&shown)
            ),
            code: "bad_args",
        });
    };
    let text = lines
        .iter()
        .flatten()
        .filter(|p| p.key == Some(value.key))
        .map(|p| p.text.as_str())
        .collect::<String>();
    Ok(Found {
        box_id: start.to_owned(),
        box_name: control.to_owned(),
        control: true,
        value,
        text,
        shared: None,
    })
}

/// The window's OK and the in-place change write alike (3.11 step 3; a pure move of
/// `box_ok_control`'s body): Treat as first, as it puts a new virtual button in, then the
/// virtual button, then the Note.
pub(super) fn write_control(
    m: &mut ProfileModel,
    start: &str,
    edits: &ControlEdits,
) -> Result<(), Refusal> {
    if let Some(behavior) = edits.behavior {
        m.set_behavior(start, behavior)?;
    }
    if let Some(virtual_button) = &edits.virtual_button {
        m.set_virtual_button(start, virtual_button.clone())?;
    }
    if let Some(note) = &edits.note {
        m.set_note(start, note)?;
    }
    Ok(())
}

impl FlowEditor {
    /// The start's input and binding, copied out of the profile's lock.
    fn control_parts(&self, start: &str) -> Result<(Input, Binding), String> {
        self.read(|m| {
            super::chart::starts_by_id(m.document())
                .get(start)
                .map(|(input, binding)| ((*input).clone(), (*binding).clone()))
        })
        .ok_or_else(|| NO_PROFILE.to_owned())?
        .ok_or_else(|| format!("No box is named {start}."))
    }

    /// The control box dialog's answer when it is open on `start` (3.10 p).
    pub(super) fn control_window_open(&self, start: &str) -> Option<String> {
        match &self.dialog {
            Some(Dialog::Control {
                start: open,
                answer,
                ..
            }) if open == start => Some(answer.clone()),
            _ => None,
        }
    }

    /// The control box's List choices (Treat as, when entered from), EDIT-VALUES' own.
    pub(super) fn control_choices(&self, found: &Found) -> Result<Vec<Choice>, String> {
        let (input, binding) = self.control_parts(&found.box_id)?;
        box_values::control_choices(&input, &binding, found.value.key)
            .map_err(|error| error.to_string())
    }

    /// A typed text of a control box value checked as it is typed (C-3): EDIT-VALUES' own check
    /// of the text, which this does not read again (S3).
    pub(super) fn control_check(&self, found: &Found, text: &str) -> Result<(), String> {
        box_values::control_check(found.value.key, text).map(|_| ())
    }

    /// `value_set` on a control box (3.11), in order: the refusals; the edit made before the
    /// lock; one step through [`write_control`]. An unchanged value makes no step (05 S24). A
    /// Treat as yes removes the connections in the same step (S85, 05 S46).
    pub(super) fn control_set(&mut self, found: &Found, to: &Value, confirm: bool) -> String {
        // 1. Its own window holds its edits until OK and has no fingerprint check, so an
        //    in-place edit beside it would be overwritten by its OK (3.10 p): to the front.
        if let Some(answer) = self.control_window_open(&found.box_id) {
            self.out.push(Out::OpenSettings(answer));
            return self.refuse(CONTROL_OPEN.to_owned());
        }
        let (input, binding) = match self.control_parts(&found.box_id) {
            Ok(parts) => parts,
            Err(sentence) => return self.refuse(sentence),
        };
        // 2. The edit, before the lock: a `ControlEdits` with one field set.
        //    A number typed as text goes through EDIT-VALUES' own check first, which makes the
        //    number `control_write` takes (S3).
        let to = match (found.value.key, &found.value.editor) {
            (NOTE, _) => Value::String(text_of(to)),
            (key, ValueEditor::Number { .. }) if to.is_string() => {
                match box_values::control_check(key, &text_of(to)) {
                    Ok(number) => number,
                    Err(sentence) => return self.refuse(sentence),
                }
            }
            _ => to.clone(),
        };
        let edits = match box_values::control_write(&input, &binding, found.value.key, &to) {
            Ok(edits) => edits,
            Err(error) => return self.refuse(error.to_string()),
        };
        let connections = binding.connections.len();
        let changes_treat_as = edits
            .behavior
            .is_some_and(|b| InputType::from_name(binding.behavior.trim()).ok() != Some(b));
        if changes_treat_as && connections > 0 && !confirm {
            return self.refuse(treat_as_words(connections));
        }
        // 3. One step, the window's own calls in its order.
        let label = format!("Edit {}: {}", found.box_name, found.value.label);
        let start = found.box_id.clone();
        match self.edit(StepKind::Settings, &label, |m| {
            write_control(m, &start, &edits)
        }) {
            Ok(()) => {
                self.keep_settings_open();
                String::new()
            }
            Err(refusal) => refusal.0,
        }
    }
}
