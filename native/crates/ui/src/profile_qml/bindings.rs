// SPDX-License-Identifier: GPL-3.0-only

//! An input's bindings (`InputItemModel`: delete, reorder) and one binding
//! (`InputItemBindingModel`: its input type, Treat as, the virtual button, the warnings),
//! from `gremlin/ui/profile.py`, over the open profile: a real input or a pane's draft copy
//! of one ([`ItemRef`]).
//!
//! A binding is found by its root action's id ([`BindingAt`]): Python held the
//! `InputItemBinding` object and made a new binding model when its root action was
//! replaced (`_binding_model`), so the root is the binding's identity here too.
//!
//! The binding's warnings are `gremlin_core::action_analysis` over the open profile. Not
//! here: the binding's action tree as editor objects (`rootAction`), which `action_tree` and
//! the editors' backend (`action_editor_backend.rs`) own.

use std::time::Duration;

use gremlin_core::action_analysis::sequence_feedback;
use gremlin_core::event::InputType;
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::profile_xml::{Binding, Element};

use super::{edit_refused, with_open, Out, ProfilePort, SlotError};

/// The bindings of an input or a draft's input.
fn bindings_of<'a>(m: &'a ProfileModel, item: &ItemRef) -> Option<&'a [Binding]> {
    match item {
        ItemRef::Input(key) => m.input(key).map(|i| i.bindings.as_slice()),
        ItemRef::Draft(id) => m.draft(*id).map(|d| d.item().bindings.as_slice()),
    }
}

/// The input's own type.
fn input_type_of(m: &ProfileModel, item: &ItemRef) -> Option<InputType> {
    match item {
        ItemRef::Input(key) => Some(key.input_type),
        ItemRef::Draft(id) => m
            .draft(*id)
            .and_then(|d| InputType::from_name(&d.item().input_type).ok()),
    }
}

/// One binding of an input, by its root action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingAt {
    pub item: ItemRef,
    pub root: String,
}

impl BindingAt {
    /// The binding's place in its input's list.
    pub fn index(&self, m: &ProfileModel) -> Option<usize> {
        bindings_of(m, &self.item)?
            .iter()
            .position(|b| b.root_action == self.root)
    }

    pub fn binding<'a>(&self, m: &'a ProfileModel) -> Option<&'a Binding> {
        bindings_of(m, &self.item)?
            .iter()
            .find(|b| b.root_action == self.root)
    }

    /// The binding's `<virtual-button>` (None: it has none).
    pub fn virtual_button(&self, m: &ProfileModel) -> Option<Element> {
        self.binding(m)?.virtual_button.clone()
    }

    /// Writes the binding's virtual button.
    pub fn set_virtual_button(
        &self,
        m: &mut ProfileModel,
        button: Element,
    ) -> Result<(), SlotError> {
        let index = self.index(m).ok_or_else(|| SlotError {
            class: "ProfileError",
            text: "The binding is no longer in its input".to_owned(),
        })?;
        match &self.item {
            ItemRef::Input(key) => m
                .set_virtual_button(key, index, button)
                .map_err(|e| SlotError::gremlin(&e)),
            ItemRef::Draft(id) => m
                .draft_set_virtual_button(*id, index, button)
                .map_err(|e| SlotError::gremlin(&e)),
        }
    }
}

/// A text Python's `uuid.UUID(text)` reads (32 hex digits after dropping `urn:`, `uuid:`,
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

/// A row move Python's `dropAction` makes: `source` goes to `fin`; `destination` is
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

    /// The root action of each binding, in order (one row each).
    pub fn roots(&self, port: &dyn ProfilePort) -> Vec<String> {
        with_open(port, |m| {
            bindings_of(m, &self.item)
                .map(|b| b.iter().map(|b| b.root_action.clone()).collect())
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
    /// the profile runs, or not a binding of this input: Python's `ValueError` is passed).
    pub fn delete_row(&self, port: &dyn ProfilePort, root: &str) -> Option<usize> {
        if edit_refused(port) {
            return None;
        }
        with_open(port, |m| {
            bindings_of(m, &self.item)?
                .iter()
                .position(|b| b.root_action == root)
        })
        .flatten()
    }

    /// `deleteActionSequnce` after `beginRemoveRows(row, row)`: the binding goes, its
    /// actions leave this input's library unless used elsewhere (the one removal rule),
    /// `inputItemChanged(enumeration_index)` follows `endRemoveRows`.
    pub fn delete(&self, port: &dyn ProfilePort, row: usize) -> Result<Vec<Out>, SlotError> {
        let result = with_open(port, |m| {
            let root = bindings_of(m, &self.item)
                .and_then(|b| b.get(row))
                .map(|b| b.root_action.clone());
            let Some(root) = root else {
                return Ok(());
            };
            match &self.item {
                ItemRef::Input(key) => m
                    .remove_binding(key, row)
                    .map_err(|e| SlotError::gremlin(&e))?,
                ItemRef::Draft(id) => {
                    m.draft_remove_binding(*id, row);
                }
            }
            m.release(&[root]);
            Ok(())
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

    /// The move, after `beginMoveRows` accepted it (`endMoveRows` follows).
    pub fn apply_drop(&self, port: &dyn ProfilePort, mv: RowMove) -> Result<(), SlotError> {
        let result = with_open(port, |m| match &self.item {
            ItemRef::Input(key) => {
                let binding = m
                    .input(key)
                    .and_then(|i| i.bindings.get(mv.source))
                    .cloned()
                    .ok_or_else(|| SlotError {
                        class: "IndexError",
                        text: "pop index out of range".to_owned(),
                    })?;
                m.remove_binding(key, mv.source)
                    .and_then(|()| m.insert_binding(key, mv.fin, binding))
                    .map_err(|e| SlotError::gremlin(&e))
            }
            ItemRef::Draft(id) => m
                .draft_move_binding(*id, mv.source, mv.fin)
                .map_err(|e| SlotError::gremlin(&e)),
        });
        result.unwrap_or(Ok(()))
    }
}

/// One warning of a binding (`{"type": 1 | 2 | 3, "message": ...}`): Python's `UserFeedback`.
pub use gremlin_core::action_analysis::Feedback;

/// `InputItemBindingModel`: one binding of an input.
#[derive(Debug, Clone)]
pub struct ItemBinding {
    at: BindingAt,
    enumeration_index: Option<i32>,
    last_feedback_check: Option<Duration>,
}

/// The binding model's rate limit on warning refreshes (Python's 0.1 s).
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

    fn behavior_type(&self, port: &dyn ProfilePort) -> Option<InputType> {
        with_open(port, |m| {
            self.at
                .binding(m)
                .and_then(|b| InputType::from_name(&b.behavior).ok())
        })
        .flatten()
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
    /// action of the binding removed (05 S35).
    pub fn set_behavior(&self, port: &dyn ProfilePort, text: &str) -> Result<Vec<Out>, SlotError> {
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        let behavior = InputType::from_name(text).map_err(|e| SlotError::gremlin(&e))?;
        let changed = with_open(port, |m| {
            let Some(binding) = self.at.binding(m) else {
                return Ok(false);
            };
            if InputType::from_name(&binding.behavior).ok() == Some(behavior) {
                return Ok(false);
            }
            let index = self.at.index(m).unwrap_or(0);
            match &self.at.item {
                ItemRef::Input(key) => m.set_behavior(key, index, behavior),
                ItemRef::Draft(id) => m.draft_set_behavior(*id, index, behavior),
            }
            .map(|()| true)
            .map_err(|e| SlotError::gremlin(&e))
        })
        .unwrap_or(Ok(false))?;
        Ok(if changed {
            // The root's action model follows `behaviorChanged` and reports the edit
            // (`ActionModel._action_edited`, 07 S73) before the binding redraws.
            vec![
                Out::Signal("behaviorChanged"),
                Out::Notice(Notice::Plain(Topic::ActionsChanged)),
                Out::Signal("rootActionChanged"),
                Out::Notice(Notice::Plain(Topic::ReloadCurrentInputItem)),
            ]
        } else {
            Vec::new()
        })
    }

    /// `actionCount()`: the actions a change of behaviour would remove (the root's own).
    pub fn action_count(&self, port: &dyn ProfilePort) -> i32 {
        with_open(port, |m| {
            m.container(&self.at.root, "actions")
                .map_or(0, |c| i32::try_from(c.len()).unwrap_or(i32::MAX))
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
            sequence_feedback(m, &binding.root_action, &binding.behavior)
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
