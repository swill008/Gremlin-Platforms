// SPDX-License-Identifier: GPL-3.0-only

//! `MacroModel` and its step models (`action_plugins/macro/model.py`), the list model of the
//! steps (`ActionListModel`) and the recorder (`MacroRecorder`, `gremlin/ui/util.py`): the step
//! list (add, remove, move), each step kind's properties and setters, the repeat settings,
//! the record settings and the whole recording flow: which captured event becomes which
//! step, the pause between steps, which axis changes count, Esc held (no inputs, nothing
//! changes). No Qt: see [`Effect`] and [`SlotError`].
//!
//! Part b contract (what the Qt model around this does):
//!
//! * Every call returns an [`Outcome`]: emit its effects in order, then raise the error if
//!   there is one (RUST-H8-SLOT-RAISE). `Signal("changed")` and `Signal("recordingChanged")`
//!   are signals of the macro model (each comes right after the `ActionsChanged` the base
//!   model sends for every property signal); `ItemSignal("step.changed", i)` is the
//!   `changed` signal of the step model at row `i` (a step model is no `ActionModel`: no
//!   `ActionsChanged` for it).
//! * List model: `Backend("list.rowsInserted", row)` / `list.rowsRemoved` /
//!   `list.rowsMoved` ("from>to", the destination as Qt's `rowsMoved` gives it) /
//!   `list.actionAdded` are the end of `beginInsertRows` / `beginRemoveRows` /
//!   `beginMoveRows` (the caller makes the matching "begin" itself) and `actionAdded`.
//!   `NoteEdit` is the list model's explicit `note_edit()` (append, remove, move);
//!   `EditNoted` is an `EditNoted` attribute of a step or of the macro data set to another
//!   value.
//! * Other backends, as `Backend(name, text)` lines in Python's order: `config.set`
//!   (`record-event-types=['key', 'mouse']`, `record-timings=True`: `Configuration().set`),
//!   `highlight.hold` / `highlight.release` (the recorder's holder name),
//!   `listener.connect` / `listener.disconnect` (`keyboard`, `mouse`, `joystick`; a
//!   disconnect is only attempted, failure is ignored), `mouse_hook.acquire` / `release`,
//!   `osc.add_recorder` / `osc.remove_recorder`, and `showNotification` ("Macro|text",
//!   `signal.showNotification.emit("Macro", text)`).
//! * What the model reads from outside comes through [`World`]: the Logical Device's
//!   controls and permanent ids, the OSC rows, the first claimed vJoy output, the joystick's
//!   label and the key table (`key_from_code`, with the layout). The caller reads them at
//!   the call, as Python did.
//! * The event hook: a hardware event is given to [`MacroEditor::queue_event`] (false: the
//!   event was synthetic and is dropped); when it returns true the caller calls
//!   [`MacroEditor::record_event`] on the next zero-delay timer turn (`QTimer.singleShot(0)`),
//!   with `now_ns` = `time.monotonic_ns()` then. OSC events: [`MacroEditor::record_osc`] the
//!   same way. A key the table can't resolve gives `KeyboardError` after a WARNING and an
//!   ERROR log (the error is the slot's, or the timer callback's, to print).
//! * The Qt property types coerce what QML sends (bool, float, int, string) before calling
//!   a setter; the setters here take them as [`Prop`].
//!
//! Left to the caller: the QML-side `Joystick` / `Key` / mouse listeners (they give the
//! recorded events; a Joystick step only takes joystick events, a Key step key events and a
//! Mouse button step mouse events, as the QML offers), and whatever "Esc held" does in the
//! listener itself (it sends no inputs, so these slots keep what the step has).

use std::collections::BTreeMap;

use gremlin_core::event::{UUID_LOGICAL_DEVICE, UUID_VIRTUAL};
use gremlin_core::profile_xml::py_float;

use super::{py_repr_str, Effect, Outcome, SlotError};

include!("macro/types.rs");

include!("macro/step.rs");

include!("macro/editor.rs");

include!("macro/step_values.rs");

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests;
