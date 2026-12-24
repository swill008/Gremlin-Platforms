// SPDX-License-Identifier: GPL-3.0-only

//! An input's bindings (`InputItemModel`: delete, reorder) and one binding
//! (`InputItemBindingModel`: its input type, Treat as, the virtual button, the Note, the
//! warnings), over the open profile. A binding is a start of the flow graph (16 S70, S85).
//!
//! A binding is found by its start's id ([`BindingAt`]; a converted file keeps the old root's id
//! as the start's id). The binding's warnings are `gremlin_core::action_analysis` over the open
//! profile. Not here: the binding's boxes, which the Binding Flow Editor owns.
//!
//! The control box's settings dialog keeps its changes until OK (16 S83, S85; USER 1 a)): a
//! model made for it [`hold`]s its start, and while a hold is open the Treat as, virtual button
//! and Note setters write into the hold, not the profile. The editor's OK reads the hold
//! ([`take_held`]) and writes it with [`HeldEdits::apply`] inside its one Undo step; Cancel
//! drops it ([`release`]). A binding with no hold writes at once, as a page row's model does.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::action_analysis::sequence_feedback;
use gremlin_core::event::InputType;
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{default_virtual_button, normalize_uuid, ProfileModel, Refusal};
use gremlin_core::profile_xml::{Binding, Element};

use super::{edit_refused, with_open, Out, ProfilePort, SlotError};

/// The bindings of an input (of the input a box draft's start belongs to, for a draft).
fn bindings_of<'a>(m: &'a ProfileModel, item: &ItemRef) -> Option<&'a [Binding]> {
    m.item_input(item).map(|i| i.bindings.as_slice())
}

/// The input's own type.
fn input_type_of(m: &ProfileModel, item: &ItemRef) -> Option<InputType> {
    m.item_input(item)
        .and_then(|i| InputType::from_name(&i.input_type).ok())
}

/// A refusal of the model as the slot's error.
fn refused(r: &Refusal) -> SlotError {
    SlotError::Refused(r.0.clone())
}

// ---- the control box dialog's held edits -------------------------------------------------

/// What the control box's settings dialog holds until OK (USER 1 a)). `None` is "not touched".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeldEdits {
    /// Treat as.
    pub behavior: Option<InputType>,
    /// The virtual button (`Some(None)`: none). Changing Treat as sets it to what the profile
    /// would give the new behaviour, as `ProfileModel::set_behavior` does.
    pub virtual_button: Option<Option<Element>>,
    /// The Note.
    pub note: Option<String>,
}

impl HeldEdits {
    /// Nothing was touched.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Writes the held edits into the profile (the caller wraps it in its one Undo step, 16 S83).
    /// Treat as first (it removes the start's connections, 05 S46), then the virtual button,
    /// then the Note.
    pub fn apply(&self, m: &mut ProfileModel, start: &str) -> Result<(), Refusal> {
        if let Some(behavior) = self.behavior {
            m.set_behavior(start, behavior)?;
        }
        if let Some(button) = &self.virtual_button {
            m.set_virtual_button(start, button.clone())?;
        }
        if let Some(note) = &self.note {
            m.set_note(start, note)?;
        }
        Ok(())
    }
}

/// The open holds, by start id (one control box dialog at a time, USER 4 a)).
static HELD: Mutex<Option<HashMap<String, HeldEdits>>> = Mutex::new(None);

fn with_held<T>(f: impl FnOnce(&mut HashMap<String, HeldEdits>) -> T) -> T {
    let mut guard = HELD.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// Opens a hold on a start: its settings are edited in the hold until [`take_held`] or [`release`].
pub fn hold(start: &str) {
    with_held(|h| {
        h.entry(start.to_owned()).or_default();
    });
}

/// The start's held edits (None: no hold is open on it).
pub fn held(start: &str) -> Option<HeldEdits> {
    with_held(|h| h.get(start).cloned())
}

/// Closes the hold and gives its edits (the dialog's OK).
pub fn take_held(start: &str) -> Option<HeldEdits> {
    with_held(|h| h.remove(start))
}

/// Closes the hold and drops its edits (the dialog's Cancel, a forced close).
pub fn release(start: &str) {
    drop(take_held(start));
}

/// True while any open hold holds an edit (the control box dialog has changes not applied yet).
pub fn held_has_edits() -> bool {
    with_held(|h| h.values().any(|e| !e.is_empty()))
}

/// What Treat as `behavior` gives an input of `input_type`: a virtual button for an axis or a hat
/// treated as a button (`ProfileModel::set_behavior`'s rule, 04 S70).
fn virtual_button_for(input_type: InputType, behavior: InputType) -> Option<Element> {
    if behavior == InputType::JoystickButton
        && matches!(input_type, InputType::JoystickAxis | InputType::JoystickHat)
    {
        default_virtual_button(input_type)
    } else {
        None
    }
}

/// One binding of an input, by its start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingAt {
    pub item: ItemRef,
    /// The start's id.
    pub root: String,
}

impl BindingAt {
    /// The binding's place in its input's list.
    pub fn index(&self, m: &ProfileModel) -> Option<usize> {
        bindings_of(m, &self.item)?
            .iter()
            .position(|b| b.id == self.root)
    }

    pub fn binding<'a>(&self, m: &'a ProfileModel) -> Option<&'a Binding> {
        bindings_of(m, &self.item)?
            .iter()
            .find(|b| b.id == self.root)
    }

    /// What the binding is treated as: the hold's, else the profile's.
    fn behavior_now(&self, m: &ProfileModel) -> Option<InputType> {
        held(&self.root)
            .and_then(|h| h.behavior)
            .or_else(|| InputType::from_name(&self.binding(m)?.behavior).ok())
    }

    /// The binding's `<virtual-button>` (None: it has none), the hold's when it holds one.
    pub fn virtual_button(&self, m: &ProfileModel) -> Option<Element> {
        let binding = self.binding(m)?;
        match held(&self.root).and_then(|h| h.virtual_button) {
            Some(button) => button,
            None => binding.virtual_button.clone(),
        }
    }

    /// Writes the binding's virtual button (into the hold when one is open).
    pub fn set_virtual_button(
        &self,
        m: &mut ProfileModel,
        button: Element,
    ) -> Result<(), SlotError> {
        if self.binding(m).is_none() {
            return Err(SlotError::ProfileData(
                "The binding is no longer in its input".to_owned(),
            ));
        }
        let held = with_held(|h| {
            h.get_mut(&self.root)
                .map(|e| e.virtual_button = Some(Some(button.clone())))
                .is_some()
        });
        if held {
            return Ok(());
        }
        m.set_virtual_button(&self.root, Some(button))
            .map_err(|e| refused(&e))
    }

    /// The binding's Note (the hold's when it holds one).
    pub fn note(&self, m: &ProfileModel) -> String {
        held(&self.root)
            .and_then(|h| h.note)
            .or_else(|| self.binding(m).map(|b| b.note.clone()))
            .unwrap_or_default()
    }
}

/// A text the old program's `uuid.UUID(text)` reads (32 hex digits after dropping `urn:`, `uuid:`,
/// braces and dashes), normalized; None when it raises `ValueError`.
fn parse_uuid(text: &str) -> Option<String> {
    let t = text.replace("urn:", "").replace("uuid:", "");
    let hex: String = t
        .trim_matches(|c| c == '{' || c == '}')
        .chars()
        .filter(|c| *c != '-')
        .collect();
    (hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| normalize_uuid(&hex))
}

/// `InputItemModel`: an input's bindings, one row (an `InputItemBindingModel`) each.
#[derive(Debug, Clone)]
pub struct InputItem {
    item: ItemRef,
    enumeration_index: i32,
}

/// A row move the old program's `dropAction` makes: `source` goes to `fin`; `destination` is
/// `beginMoveRows`' destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowMove {
    pub source: usize,
    pub fin: usize,
    pub destination: usize,
}

impl InputItem {
    pub fn new(item: ItemRef, enumeration_index: i32) -> Self {
        Self {
            item,
            enumeration_index,
        }
    }

    pub fn item(&self) -> &ItemRef {
        &self.item
    }

    /// The input's place in the device's list (`enumeration_index`).
    pub fn enumeration_index(&self) -> i32 {
        self.enumeration_index
    }

    /// The start id of each binding, in order (one row each).
    pub fn roots(&self, port: &dyn ProfilePort) -> Vec<String> {
        with_open(port, |m| {
            bindings_of(m, &self.item)
                .map(|b| b.iter().map(|b| b.id.clone()).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
    }

    /// `rowCount`.
    pub fn row_count(&self, port: &dyn ProfilePort) -> usize {
        with_open(port, |m| {
            bindings_of(m, &self.item).map_or(0, <[Binding]>::len)
        })
        .unwrap_or(0)
    }

    /// The row a binding would be removed from by `deleteActionSequnce` (None: refused while
    /// the profile runs, or not a binding of this input: the old program's `ValueError` is passed).
    pub fn delete_row(&self, port: &dyn ProfilePort, root: &str) -> Option<usize> {
        if edit_refused(port) {
            return None;
        }
        with_open(port, |m| {
            bindings_of(m, &self.item)?
                .iter()
                .position(|b| b.id == root)
        })
        .flatten()
    }

    /// `deleteActionSequnce` after `beginRemoveRows(row, row)`: the binding's start goes with the
    /// boxes only it reaches (`remove_start`, 13 S72; 05 S48), `inputItemChanged(enumeration_index)`
    /// follows `endRemoveRows`.
    pub fn delete(&self, port: &dyn ProfilePort, row: usize) -> Result<Vec<Out>, SlotError> {
        let result = with_open(port, |m| {
            let start = bindings_of(m, &self.item)
                .and_then(|b| b.get(row))
                .map(|b| b.id.clone());
            let Some(start) = start else {
                return Ok(());
            };
            m.remove_start(&start).map_err(|e| refused(&e))
        });
        result.unwrap_or(Ok(()))?;
        Ok(vec![Out::Notice(Notice::InputItemChanged(
            self.enumeration_index,
        ))])
    }

    /// `dropAction(source, target, method)`: the move a drop of one binding (by its root
    /// action's id) on another makes; "before" places it above the target, anything else
    /// below. None when nothing moves.
    pub fn plan_drop(
        &self,
        port: &dyn ProfilePort,
        source: &str,
        target: &str,
        method: &str,
    ) -> Option<RowMove> {
        if edit_refused(port) {
            return None;
        }
        if source.is_empty() || target.is_empty() || source == target {
            return None;
        }
        let (source_id, target_id) = (parse_uuid(source)?, parse_uuid(target)?);
        let roots = self.roots(port);
        let mut src = None;
        let mut dst = None;
        for (index, root) in roots.iter().enumerate() {
            let id = normalize_uuid(root);
            if id == source_id {
                src = Some(index);
            }
            if id == target_id {
                dst = Some(index);
            }
        }
        let (src, dst) = (src?, dst?);
        if src == dst {
            return None;
        }
        let fin = if method == "before" {
            if src > dst {
                dst
            } else {
                dst - 1
            }
        } else if src < dst {
            dst
        } else {
            dst + 1
        };
        if fin == src || fin >= roots.len() {
            return None;
        }
        let destination = if src < fin { fin + 1 } else { fin };
        Some(RowMove {
            source: src,
            fin,
            destination,
        })
    }

    /// The move, after `beginMoveRows` accepted it (`endMoveRows` follows): `move_start` takes
    /// the place from 1.
    pub fn apply_drop(&self, port: &dyn ProfilePort, mv: RowMove) -> Result<(), SlotError> {
        let result = with_open(port, |m| {
            let start = bindings_of(m, &self.item)
                .and_then(|b| b.get(mv.source))
                .map(|b| b.id.clone())
                .ok_or_else(|| SlotError::OutOfRange("no binding at that place".to_owned()))?;
            let to = u32::try_from(mv.fin + 1).unwrap_or(u32::MAX);
            m.move_start(&start, to).map_err(|e| refused(&e))
        });
        result.unwrap_or(Ok(()))
    }
}

/// One warning of a binding (`{"type": 1 | 2 | 3, "message": ...}`).
pub use gremlin_core::action_analysis::Feedback;

/// `InputItemBindingModel`: one binding of an input.
#[derive(Debug, Clone)]
pub struct ItemBinding {
    at: BindingAt,
    enumeration_index: Option<i32>,
    last_feedback_check: Option<Duration>,
}

/// The binding model's rate limit on warning refreshes (the old program's 0.1 s).
pub const FEEDBACK_INTERVAL: Duration = Duration::from_millis(100);

impl ItemBinding {
    /// A binding model; `enumeration_index` is its `InputItemModel` parent's (None without
    /// one: it then never refreshes its warnings).
    pub fn new(at: BindingAt, enumeration_index: Option<i32>) -> Self {
        Self {
            at,
            enumeration_index,
            last_feedback_check: None,
        }
    }

    pub fn at(&self) -> &BindingAt {
        &self.at
    }

    /// `inputType`: the input's own type (`InputType.to_string`).
    pub fn input_type(&self, port: &dyn ProfilePort) -> String {
        with_open(port, |m| input_type_of(m, &self.at.item))
            .flatten()
            .map(|t| t.name().to_owned())
            .unwrap_or_default()
    }

    /// A binding model for the control box's settings dialog: its edits are held until OK
    /// ([`hold`]); the model's owner [`release`]s the hold when it goes.
    pub fn held(at: BindingAt, enumeration_index: Option<i32>) -> Self {
        hold(&at.root);
        Self::new(at, enumeration_index)
    }

    fn behavior_type(&self, port: &dyn ProfilePort) -> Option<InputType> {
        with_open(port, |m| self.at.behavior_now(m)).flatten()
    }

    /// `behavior`: what the binding treats the input as; a key's binding reads as a button.
    pub fn behavior(&self, port: &dyn ProfilePort) -> String {
        match self.behavior_type(port) {
            Some(InputType::Keyboard) => InputType::JoystickButton.name().to_owned(),
            Some(t) => t.name().to_owned(),
            None => String::new(),
        }
    }

    /// The `behavior` setter (Treat as): a virtual button when one is needed, and every
    /// connection of the binding's start removed (05 S46; the dialog asks first). With a hold
    /// open nothing is written: the hold gets the behaviour and the virtual button it gives.
    pub fn set_behavior(&self, port: &dyn ProfilePort, text: &str) -> Result<Vec<Out>, SlotError> {
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        let behavior = InputType::from_name(text).map_err(|e| SlotError::gremlin(&e))?;
        let changed = with_open(port, |m| {
            let Some(binding) = self.at.binding(m) else {
                return Ok(false);
            };
            if self.at.behavior_now(m) == Some(behavior) {
                return Ok(false);
            }
            let input_type = input_type_of(m, &self.at.item).unwrap_or(InputType::Invalid);
            let kept = with_held(|h| {
                h.get_mut(&binding.id).map(|e| {
                    e.behavior = Some(behavior);
                    e.virtual_button = Some(virtual_button_for(input_type, behavior));
                })
            });
            if kept.is_some() {
                return Ok(true);
            }
            m.set_behavior(&self.at.root, behavior)
                .map(|()| true)
                .map_err(|e| refused(&e))
        })
        .unwrap_or(Ok(false))?;
        let written = held(&self.at.root).is_none();
        Ok(match (changed, written) {
            (false, _) => Vec::new(),
            (true, false) => vec![Out::Signal("behaviorChanged")],
            (true, true) => vec![
                Out::Signal("behaviorChanged"),
                Out::Notice(Notice::Plain(Topic::ActionsChanged)),
                Out::Notice(Notice::Plain(Topic::ReloadCurrentInputItem)),
            ],
        })
    }

    /// `note`: the binding's Note (the hold's when it holds one).
    pub fn note(&self, port: &dyn ProfilePort) -> String {
        with_open(port, |m| self.at.note(m)).unwrap_or_default()
    }

    /// The `note` setter (05 S43). With a hold open nothing is written.
    pub fn set_note(&self, port: &dyn ProfilePort, text: &str) -> Result<Vec<Out>, SlotError> {
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        let changed = with_open(port, |m| {
            if self.at.binding(m).is_none() || self.at.note(m) == text {
                return Ok(false);
            }
            let kept = with_held(|h| {
                h.get_mut(&self.at.root)
                    .map(|e| e.note = Some(text.to_owned()))
            });
            if kept.is_some() {
                return Ok(true);
            }
            m.set_note(&self.at.root, text)
                .map(|()| true)
                .map_err(|e| refused(&e))
        })
        .unwrap_or(Ok(false))?;
        Ok(if changed {
            vec![Out::Signal("noteChanged")]
        } else {
            Vec::new()
        })
    }

    /// `actionCount()`: the connections out of the start, which a change of Treat as removes
    /// (05 S46: the dialog asks first).
    pub fn action_count(&self, port: &dyn ProfilePort) -> i32 {
        with_open(port, |m| {
            self.at.binding(m).map_or(0, |b| {
                i32::try_from(b.connections.len()).unwrap_or(i32::MAX)
            })
        })
        .unwrap_or(0)
    }

    /// `userFeedback`: the binding's warnings (`action_analysis.action_sequence_feedback`,
    /// `gremlin_core::action_analysis`), read from the open profile; none without one.
    pub fn user_feedback(&self, port: &dyn ProfilePort) -> Vec<Feedback> {
        with_open(port, |m| {
            let Some(binding) = self.at.binding(m) else {
                return Vec::new();
            };
            let behavior = self
                .at
                .behavior_now(m)
                .map_or(binding.behavior.as_str(), |t| t.name());
            sequence_feedback(m, &binding.id, behavior)
        })
        .unwrap_or_default()
    }

    /// `_check_user_feedback(index)` on `inputItemChanged(index)`: only for this binding's
    /// input, at most every 0.1 s.
    pub fn on_input_item_changed(&mut self, index: i32, now: Duration) -> Vec<Out> {
        if self.enumeration_index != Some(index) {
            return Vec::new();
        }
        let due = self
            .last_feedback_check
            .is_none_or(|last| now.saturating_sub(last) > FEEDBACK_INTERVAL);
        if due {
            self.last_feedback_check = Some(now);
            vec![Out::Signal("userFeedbackChanged")]
        } else {
            Vec::new()
        }
    }
}
