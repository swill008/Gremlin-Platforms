// SPDX-License-Identifier: GPL-3.0-only

//! `MapToKeyboardModel` (`action_plugins/map_to_keyboard/model.py`): the key combination
//! the listener recorded. The caller resolves each recorded scan code to a key with core's
//! key table ([`gremlin_core::keys`]) and says which are modifiers; the order rule and the
//! signals are here.

use super::{Effect, Outcome};

/// A recorded key as the key table resolved it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedKey {
    pub name: String,
    /// The key is one of `keyboard.modifier_keys()`.
    pub modifier: bool,
}

/// The editor of one Map to Keyboard action.
pub struct MapToKeyboardEditor {
    keys: Vec<String>,
    out: Vec<Effect>,
}

impl MapToKeyboardEditor {
    pub fn new(keys: Vec<String>) -> Self {
        MapToKeyboardEditor {
            keys,
            out: Vec::new(),
        }
    }

    /// The names of the keys now held by the action.
    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    /// `keyCombination`: the key names joined by " + ".
    pub fn key_combination(&self) -> String {
        self.keys.join(" + ")
    }

    /// `updateInputs(data)`: the recorded keys, modifiers first (each group in the order
    /// recorded). No keys (Esc held) keeps the current ones.
    pub fn update_inputs(&mut self, recorded: &[ResolvedKey]) -> Outcome {
        self.out.clear();
        if !recorded.is_empty() {
            let (modifiers, normal): (Vec<&ResolvedKey>, Vec<&ResolvedKey>) =
                recorded.iter().partition(|k| k.modifier);
            let keys: Vec<String> = modifiers
                .into_iter()
                .chain(normal)
                .map(|k| k.name.clone())
                .collect();
            // `data.keys` is an `EditNoted` attribute: another list is a counted edit (a key
            // is the same key when its scan code is, which is when its name is).
            if keys != self.keys {
                self.out.push(Effect::EditNoted);
            }
            self.keys = keys;
            // `changed` notifies keyCombination; `super().actionChanged` notifies the name.
            self.out.push(Effect::ActionsChanged);
            self.out.push(Effect::Signal("changed"));
            self.out.push(Effect::ActionsChanged);
            self.out.push(Effect::Signal("actionChanged"));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result: Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
