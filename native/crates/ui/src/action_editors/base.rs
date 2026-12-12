// SPDX-License-Identifier: GPL-3.0-only

//! The base of every action editor (`gremlin/ui/action_model.py`, `ActionModel`): the
//! activation switches, the label, the menu of compatible actions, the "shared with" note
//! and the append, drop and remove flows. No Qt: [`Effect`]s as in the other editors. What
//! the editor asks of its binding and library comes as [`Effect::Backend`] lines in the order
//! Python calls them, and what they answer is passed in.

use std::collections::HashMap;

use serde_json::Value;

use super::{Effect, Outcome, SlotError};

/// `ActionActivationMode`, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Deactivated,
    Press,
    Release,
    Both,
    Disallowed,
}

impl Activation {
    pub fn name(self) -> &'static str {
        match self {
            Activation::Deactivated => "Deactivated",
            Activation::Press => "Press",
            Activation::Release => "Release",
            Activation::Both => "Both",
            Activation::Disallowed => "Disallowed",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "Deactivated" => Activation::Deactivated,
            "Press" => Activation::Press,
            "Release" => Activation::Release,
            "Both" => Activation::Both,
            "Disallowed" => Activation::Disallowed,
            _ => return None,
        })
    }

    /// `_activation_to_tuple`: (on press, on release).
    fn tuple(self) -> (bool, bool) {
        (
            matches!(self, Activation::Both | Activation::Press),
            matches!(self, Activation::Both | Activation::Release),
        )
    }

    fn from_tuple(state: (bool, bool)) -> Self {
        match state {
            (false, false) => Activation::Deactivated,
            (true, false) => Activation::Press,
            (false, true) => Activation::Release,
            (true, true) => Activation::Both,
        }
    }
}

/// An action just made by `library.create`: its id and whether it has a `start_new` hook.
#[derive(Clone, Debug)]
pub struct Created {
    pub id: String,
    pub start_new: bool,
}

/// The state the base editor keeps of its action.
pub struct ActionBase {
    activation: Activation,
    label: String,
    /// The action is the root of its binding (a root's label is shown on the input button).
    is_root: bool,
    /// The binding's input item's enumeration index.
    enumeration_index: i64,
    out: Vec<Effect>,
}

impl ActionBase {
    pub fn new(
        activation: Activation,
        label: String,
        is_root: bool,
        enumeration_index: i64,
    ) -> Self {
        ActionBase {
            activation,
            label,
            is_root,
            enumeration_index,
            out: Vec::new(),
        }
    }

    pub fn activation(&self) -> Activation {
        self.activation
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// `activateOnPress`.
    pub fn activate_on_press(&self) -> bool {
        self.activation.tuple().0
    }

    /// `activateOnRelease`.
    pub fn activate_on_release(&self) -> bool {
        self.activation.tuple().1
    }

    /// `canChangeActivation`.
    pub fn can_change_activation(&self) -> bool {
        self.activation != Activation::Disallowed
    }

    fn run<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, SlotError>) -> Outcome<T> {
        self.out.clear();
        let result = f(self);
        if let Err(SlotError {
            logged: Some(message),
            ..
        }) = &result
        {
            self.out.push(Effect::Log("ERROR", message.clone()));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    /// `actionChanged`: the program's notice (it notifies a property), then the listeners.
    fn emit_action_changed(&mut self) {
        self.out.push(Effect::ActionsChanged);
        self.out.push(Effect::Signal("actionChanged"));
    }

    /// The binding's `behaviorChanged` (connected to `actionChanged`).
    pub fn behavior_changed(&mut self) -> Outcome {
        self.run(|s| {
            s.emit_action_changed();
            Ok(())
        })
    }

    /// `activateOnPress = value`.
    pub fn set_activate_on_press(&mut self, value: bool) -> Outcome {
        self.run(|s| {
            let state = s.activation.tuple();
            if state.0 != value {
                s.set_tuple((value, state.1));
            }
            Ok(())
        })
    }

    /// `activateOnRelease = value`.
    pub fn set_activate_on_release(&mut self, value: bool) -> Outcome {
        self.run(|s| {
            let state = s.activation.tuple();
            if state.1 != value {
                s.set_tuple((state.0, value));
            }
            Ok(())
        })
    }

    fn set_tuple(&mut self, state: (bool, bool)) {
        let before = self.activation;
        self.activation = Activation::from_tuple(state);
        if self.activation != before {
            self.emit_action_changed();
        }
    }

    /// `actionLabel = value`.
    pub fn set_action_label(&mut self, value: &str) -> Outcome {
        self.run(|s| {
            if value != s.label {
                s.label = value.to_owned();
                s.emit_action_changed();
                if s.is_root {
                    s.out
                        .push(Effect::Later("inputItemChanged", s.enumeration_index));
                }
            }
            Ok(())
        })
    }

    /// `appendAction(name, selector)` after `library.create(name, type, item)`: `created` is
    /// what it returned (None: it failed).
    pub fn append_action(
        &mut self,
        name: &str,
        selector: &str,
        behavior_type: &str,
        created: Option<&Created>,
    ) -> Outcome {
        self.run(|s| {
            s.out.push(Effect::Backend(
                "library.create",
                format!("{name},{behavior_type}"),
            ));
            match created {
                Some(action) => {
                    if action.start_new {
                        s.out
                            .push(Effect::Backend("action.start_new", String::new()));
                    }
                    s.out.push(Effect::Backend(
                        "data.insert_action",
                        format!("{},{selector}", action.id),
                    ));
                    s.out
                        .push(Effect::Backend("binding.sync_data", String::new()));
                    s.out
                        .push(Effect::Later("inputItemChanged", s.enumeration_index));
                }
                None => s.out.push(Effect::Log(
                    "ERROR",
                    format!("Failed to create action of type {name}"),
                )),
            }
            Ok(())
        })
    }

    /// `dropAction(source, target, method)`; `can_move` is what `can_move_action` answers.
    pub fn drop_action(
        &mut self,
        source: i64,
        target: i64,
        method: &str,
        can_move: bool,
    ) -> Outcome {
        self.run(|s| {
            if source == target {
                s.out
                    .push(Effect::Backend("binding.sync_data", String::new()));
                return Ok(());
            }
            let container = if method == "append" {
                None
            } else {
                Some(method)
            };
            let shown = container.unwrap_or("None");
            s.out.push(Effect::Backend(
                "binding.can_move_action",
                format!("{source},{target},{shown}"),
            ));
            if can_move {
                s.out.push(Effect::Backend(
                    "binding.move_action",
                    format!("{source},{target},{shown}"),
                ));
            } else {
                s.out
                    .push(Effect::Backend("binding.sync_data", String::new()));
            }
            if target == 0 {
                s.out.push(Effect::Program("reloadCurrentInputItem"));
            }
            s.out
                .push(Effect::Later("inputItemChanged", s.enumeration_index));
            Ok(())
        })
    }

    /// `removeAction(index)`.
    pub fn remove_action(&mut self, index: i64) -> Outcome {
        self.run(|s| {
            s.out
                .push(Effect::Backend("binding.remove_action", index.to_string()));
            s.out
                .push(Effect::Later("inputItemChanged", s.enumeration_index));
            Ok(())
        })
    }
}

/// Python truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// The Python type name for "unhashable type" errors, or None for a hashable value.
fn unhashable(v: &Value) -> Option<&'static str> {
    match v {
        Value::Array(_) => Some("list"),
        Value::Object(_) => Some("dict"),
        _ => None,
    }
}

/// `compatibleActions`: the names of the actions that fit, sorted as the user's
/// "action-priorities" setting lists them and without the ones it hides. Damaged settings
/// never empty the menu: unlisted names go to the end (05 S6, S7). `available` is the
/// plugin list for the input type as (name, tag); the root action is never offered.
pub fn compatible_actions(
    priority: &Value,
    available: &[(String, String)],
) -> Result<Vec<String>, SlotError> {
    let all: Vec<&str> = available
        .iter()
        .filter(|(_, tag)| tag != "root")
        .map(|(name, _)| name.as_str())
        .collect();
    let entries: Vec<&Vec<Value>> = match priority {
        Value::Array(list) => list
            .iter()
            .filter_map(|e| match e {
                Value::Array(pair) if pair.len() == 2 => Some(pair),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    // Python keys a dict and a set by name: a list or dict name raises TypeError.
    let mut position: HashMap<String, usize> = HashMap::new();
    let mut hidden: Vec<String> = Vec::new();
    let key = |v: &Value| -> Result<String, SlotError> {
        match unhashable(v) {
            Some(kind) => Err(SlotError::new(
                "TypeError",
                format!("unhashable type: '{kind}'"),
            )),
            None => Ok(v.to_string()),
        }
    };
    for pair in &entries {
        if truthy(&pair[1]) {
            let k = key(&pair[0])?;
            let next = position.len();
            position.entry(k).or_insert(next);
        }
    }
    for pair in &entries {
        if !truthy(&pair[1]) {
            hidden.push(key(&pair[0])?);
        }
    }
    let end = position.len();
    let mut names: Vec<&str> = all
        .into_iter()
        .filter(|n| !hidden.contains(&Value::String((*n).to_owned()).to_string()))
        .collect();
    names.sort_by_key(|n| {
        position
            .get(&Value::String((*n).to_owned()).to_string())
            .copied()
            .unwrap_or(end)
    });
    Ok(names.into_iter().map(str::to_owned).collect())
}

/// `sharedWith`: the note on an action other inputs use too (05 S62); empty when none.
pub fn shared_with_text(input_names: &[String]) -> String {
    if input_names.is_empty() {
        return String::new();
    }
    format!(
        "Shared with {}. OK changes it for every input that uses it.",
        input_names.join(", ")
    )
}

/// `input_name(item)`: an input as the user knows it: device, control and mode.
/// `device` is `None` for an unknown device (no GUID); `control` is the shown control text
/// (`references.input_label`, or the identifier's text when the type or id is missing).
pub fn input_name(device: Option<&str>, control: &str, mode: &str) -> String {
    format!("{} {control} ({mode})", device.unwrap_or("Unknown device"))
}

#[cfg(test)]
mod tests;
