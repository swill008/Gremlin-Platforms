// SPDX-License-Identifier: GPL-3.0-only

//! What a call to the window changed: the signals to emit, the timers, the nothing-found hints.

/// What a timer should do after a change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arm {
    #[default]
    Keep,
    Start,
    Stop,
}

/// What a call changed: the signals to emit, whether the list reset, the timers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub text: bool,
    pub toggles: bool,
    pub look_in: bool,
    pub results: bool,
    /// The list was rebuilt (`beginResetModel` / `endResetModel`).
    pub reset: bool,
    pub status: bool,
    pub recent: bool,
    pub suggestions: bool,
    pub listen: bool,
    pub detail_open: bool,
    pub undo: bool,
    pub debounce: Arm,
    pub recent_timer: Arm,
    pub rebuild_timer: Arm,
}

impl Changes {
    pub(super) fn merge(&mut self, other: Changes) {
        self.text |= other.text;
        self.toggles |= other.toggles;
        self.look_in |= other.look_in;
        self.results |= other.results;
        self.reset |= other.reset;
        self.status |= other.status;
        self.recent |= other.recent;
        self.suggestions |= other.suggestions;
        self.listen |= other.listen;
        self.detail_open |= other.detail_open;
        self.undo |= other.undo;
        for (mine, theirs) in [
            (&mut self.debounce, other.debounce),
            (&mut self.recent_timer, other.recent_timer),
            (&mut self.rebuild_timer, other.rebuild_timer),
        ] {
            if theirs != Arm::Keep {
                *mine = theirs;
            }
        }
    }
}

/// A nothing-found hint: its text and the action `apply_hint` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub text: String,
    pub action: String,
}
