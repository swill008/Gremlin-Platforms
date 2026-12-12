// SPDX-License-Identifier: GPL-3.0-only

//! Live tint and follow for the Logical Device and Keyboard pages (05 S131,
//! D-05-FOLLOW-ALL-PAGES; moved from `gremlin/ui/live_follow.py`): each input's held value
//! by its row's `liveIndex` (ControlTree's `liveState` reads `kindAt` and `valueAt`), and when
//! a press moves the page to its row. No Qt.

use std::collections::HashMap;
use std::hash::Hash;

/// What `may_follow` reads: Options "Input highlighting" and the two things that hold
/// highlighting (`shared_state.suspend_input_highlighting()` and `runtime_active()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowState {
    pub input_highlighting: bool,
    pub suspended: bool,
    pub runtime_active: bool,
}

/// `may_follow`: highlighting is on and nothing holds it (Run holds it, 03 S114).
pub fn may_follow(state: FollowState) -> bool {
    state.input_highlighting && !(state.suspended || state.runtime_active)
}

/// `follows`: a new press of a button, or a hat leaving centre (not an axis, not a
/// program-made event), that may move the page to its row.
pub fn follows(kind: &str, value: f64, was: f64, synthetic: bool, state: FollowState) -> bool {
    if !matches!(kind, "button" | "hat") || value <= 0.5 || was > 0.5 || synthetic {
        return false;
    }
    may_follow(state)
}

/// Inputs' live values by index (`LiveInputs`): [`Self::index`] gives a parent row its
/// `liveIndex`; [`Self::set`] records an event's value.
#[derive(Debug, Clone)]
pub struct LiveInputs<K: Eq + Hash + Clone> {
    keys: Vec<K>,
    at: HashMap<K, usize>,
    kinds: HashMap<i64, String>,
    values: HashMap<i64, f64>,
}

impl<K: Eq + Hash + Clone> Default for LiveInputs<K> {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            at: HashMap::new(),
            kinds: HashMap::new(),
            values: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash + Clone> LiveInputs<K> {
    pub fn new() -> Self {
        Self::default()
    }

    /// The input's `liveIndex`; a non-empty `kind` ("axis", "button", "hat") shows its bar or
    /// tint at rest before any event (the first kind given stays).
    pub fn index(&mut self, key: &K, kind: &str) -> i64 {
        let index = match self.at.get(key) {
            Some(i) => *i,
            None => {
                let i = self.keys.len();
                self.at.insert(key.clone(), i);
                self.keys.push(key.clone());
                i
            }
        } as i64;
        if !kind.is_empty() {
            self.kinds.entry(index).or_insert_with(|| kind.to_owned());
        }
        index
    }

    /// How many inputs have an index.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn known(&self, key: &K) -> bool {
        self.at.contains_key(key)
    }

    pub fn value_of(&self, key: &K) -> f64 {
        self.at
            .get(key)
            .and_then(|i| self.values.get(&(*i as i64)))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn set(&mut self, key: &K, kind: &str, value: f64) {
        let index = self.index(key, "");
        self.kinds.insert(index, kind.to_owned());
        self.values.insert(index, value);
    }

    pub fn kind_at(&self, index: i64) -> String {
        self.kinds.get(&index).cloned().unwrap_or_default()
    }

    pub fn value_at(&self, index: i64) -> f64 {
        self.values.get(&index).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests;
