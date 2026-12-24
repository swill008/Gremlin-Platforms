// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): which old actions become one box per place (16 S307-S309). The old run built
//! a fresh run object for every place an action was used, so each place had its own memory. An
//! action that keeps a memory (`keeps_memory` in the registry), or holds one below it, is copied
//! for each place, with copies of what it holds (16 S308). One with no memory below it stays one
//! box with several connections in (16 S309: a Map to vJoy, a key).

use std::collections::HashMap;

use super::old_reader::{self, OldLibrary};
use crate::action_registry;

/// The answers, worked out once per old action.
#[derive(Default)]
pub(super) struct MemoryRule {
    known: HashMap<String, bool>,
}

impl MemoryRule {
    /// True when the action `id` keeps a memory itself or anywhere below it. An id met again
    /// while it is being worked out (an old loop) adds nothing.
    pub(super) fn copied(&mut self, library: &OldLibrary<'_>, id: &str) -> bool {
        let key = old_reader::key(id);
        if let Some(answer) = self.known.get(&key) {
            return *answer;
        }
        self.known.insert(key.clone(), false);
        let Some(action) = library.get(id) else {
            return false;
        };
        let own = action_registry::get(old_reader::kind_of(action)).is_some_and(|d| d.keeps_memory);
        let answer = own
            || old_reader::lists_of(action)
                .iter()
                .flat_map(|list| list.ids.iter())
                .any(|child| self.copied(library, child));
        self.known.insert(key, answer);
        answer
    }
}

/// ONE-TIME (OT-8): true when the old Condition `id` changed the value that the actions after it
/// got: a value changer anywhere in its lists, also through a Condition inside (a Condition passed
/// the value it was given on to its list). Connections give every branch its own copy (16 S17),
/// so the actions after such a Condition follow the end of each branch (`carry`, 16 S314).
pub(super) fn leaks_out_of_condition(library: &OldLibrary<'_>, id: &str, depth: usize) -> bool {
    let Some(action) = library.get(id) else {
        return false;
    };
    let kind = old_reader::kind_of(action);
    if depth > 0 && old_reader::CHANGED_THE_VALUE.contains(&kind) {
        return true;
    }
    if depth > 32 || kind != "condition" {
        return false;
    }
    old_reader::lists_of(action)
        .iter()
        .flat_map(|list| list.ids.iter())
        .any(|child| leaks_out_of_condition(library, child, depth + 1))
}
