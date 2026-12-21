// SPDX-License-Identifier: GPL-3.0-only

//! Modes: the mode sequence, the mode stack and mode resolution.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

// ---- Modes -----------------------------------------------------------------------------

/// One entry of the mode stack (`mode_manager.Mode`); equal when all three fields are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub previous: Option<String>,
    pub is_temporary: bool,
}

impl Mode {
    pub fn new(name: &str, previous: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            previous: previous.map(str::to_owned),
            is_temporary: false,
        }
    }
}

/// A Cycle action's modes and its position in them (`mode_manager.ModeSequence`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModeSequence {
    pub modes: Vec<String>,
    current_index: Option<usize>,
}

impl ModeSequence {
    pub fn new(modes: Vec<String>) -> Self {
        Self {
            modes,
            current_index: None,
        }
    }

    /// `ModeSequence.next(current, known)`: with `current`, the mode after it (the first
    /// when it is not in the list); without, the sequence's own next. Modes not in `known`
    /// (deleted since) are stepped over; an empty `known` checks nothing. None for an
    /// empty sequence.
    pub fn next(&mut self, current: Option<&str>, known: &HashSet<String>) -> Option<String> {
        let len = self.modes.len();
        if len == 0 {
            return None;
        }
        let mut idx = match current {
            Some(current) => self
                .modes
                .iter()
                .position(|m| m == current)
                .map_or(0, |i| (i + 1) % len),
            None => self.current_index.map_or(0, |i| (i + 1) % len),
        };
        if !known.is_empty() {
            for _ in 0..len {
                if known.contains(&self.modes[idx]) {
                    break;
                }
                idx = (idx + 1) % len;
            }
        }
        self.current_index = Some(idx);
        Some(self.modes[idx].clone())
    }

    /// Where the sequence is (`_current_index`; None before the first step).
    pub fn position(&self) -> Option<usize> {
        self.current_index
    }
}

/// A [`ModeSequence`] an action keeps and hands to the wiring in [`Request::Cycle`];
/// clones share it, equal when they are the same one.
#[derive(Clone, Debug, Default)]
pub struct SharedModeSequence(pub Arc<Mutex<ModeSequence>>);

impl SharedModeSequence {
    pub fn new(modes: Vec<String>) -> Self {
        Self(Arc::new(Mutex::new(ModeSequence::new(modes))))
    }
}

impl PartialEq for SharedModeSequence {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The option "action / change-mode / resolution-mode": where a mode loop goes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResolutionMode {
    #[default]
    Oldest,
    Newest,
}

/// The mode history (`mode_manager.ModeManager`). Each change returns true when Python
/// emits `mode_changed`.
#[derive(Clone, Debug)]
pub struct ModeStack {
    pub(super) stack: Vec<Mode>,
    pub(super) known: HashSet<String>,
    pub resolution: ResolutionMode,
}

impl ModeStack {
    /// `known`: the running profile's modes; a switch to any other is refused.
    pub fn new(known: HashSet<String>) -> Self {
        Self {
            stack: vec![Mode::new("Invalid", None)],
            known,
            resolution: ResolutionMode::default(),
        }
    }

    pub fn current(&self) -> &str {
        self.stack.last().map_or("Invalid", |m| m.name.as_str())
    }

    pub fn stack(&self) -> &[Mode] {
        &self.stack
    }

    /// A Run starts in `name` on a fresh stack (06 Q3, R3).
    pub fn start_run(&mut self, name: &str) -> bool {
        self.stack = vec![Mode::new(name, None)];
        true
    }

    /// At Stop temporary modes end, and the history with them.
    pub fn end_run(&mut self) -> bool {
        let before = self.current().to_owned();
        let name = self
            .stack
            .iter()
            .rev()
            .find(|m| !m.is_temporary)
            .map_or(before.clone(), |m| m.name.clone());
        self.stack = vec![Mode::new(&name, None)];
        name != before
    }

    pub fn cycle(&mut self, modes: &[String]) -> bool {
        self.cycle_sequence(&mut ModeSequence::new(modes.to_vec()))
    }

    /// `ModeManager.cycle(sequence)` (gremlin/mode_manager.py:429): the sequence steps on
    /// from the current mode; only the current mode left to go to, nothing changes.
    pub fn cycle_sequence(&mut self, sequence: &mut ModeSequence) -> bool {
        let current = self.current().to_owned();
        let Some(target) = sequence.next(Some(&current), &self.known) else {
            return false;
        };
        if target == current {
            return false;
        }
        self.switch_to(Mode::new(&target, Some(&current)))
    }

    /// Swaps the two top modes.
    pub fn previous(&mut self) -> bool {
        let n = self.stack.len();
        if n < 2 {
            return false;
        }
        self.stack.swap(n - 1, n - 2);
        true
    }

    /// Unwinds when the current mode is `name` and temporary; otherwise nothing.
    pub fn release_temporary(&mut self, name: &str) -> bool {
        match self.stack.last() {
            Some(top) if top.name == name && top.is_temporary => self.unwind(),
            _ => false,
        }
    }

    /// Drops the top mode.
    pub fn unwind(&mut self) -> bool {
        if self.stack.len() < 2 {
            return false;
        }
        self.stack.pop();
        true
    }

    pub fn switch_to(&mut self, mode: Mode) -> bool {
        if !self.known.is_empty() && !self.known.contains(&mode.name) {
            log::warn!(
                target: "system",
                "Mode '{}' is not in the profile: the mode was not changed.",
                mode.name
            );
            return false;
        }
        let mut stack = self.stack.clone();
        if let Some(idx) = stack.iter().position(|m| *m == mode) {
            match (mode.is_temporary, self.resolution) {
                (_, ResolutionMode::Oldest) => stack.truncate(idx),
                (false, ResolutionMode::Newest) => {
                    stack.drain(..=idx);
                }
                (true, ResolutionMode::Newest) => {
                    let mut idx2 = idx;
                    while idx2 > 0 && stack[idx2].is_temporary {
                        idx2 -= 1;
                    }
                    stack = stack[idx2..]
                        .iter()
                        .filter(|m| **m != mode)
                        .cloned()
                        .collect();
                    for i in 1..stack.len() {
                        let name = stack[i - 1].name.clone();
                        if stack[i].previous.as_deref() != Some(name.as_str()) {
                            stack[i].previous = Some(name);
                        }
                    }
                }
            }
        }
        stack.push(mode);
        self.stack = stack;
        true
    }

    pub fn temporary(&mut self, mut mode: Mode) -> bool {
        mode.is_temporary = true;
        self.switch_to(mode)
    }
}
