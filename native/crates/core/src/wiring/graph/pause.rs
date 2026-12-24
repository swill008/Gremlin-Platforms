// SPDX-License-Identifier: GPL-3.0-only

//! What a press reaches while the profile is paused (16 S39, S40; 06 S36): only the boxes on
//! the way to a box that keeps running (Pause and Resume, Load Profile), and the release that
//! ends a Hold loop of a Wait box on the way to that box. Active, every box.

use std::collections::HashSet;
use std::sync::Arc;

use super::Walk;
use crate::event::Event;
use crate::wiring::actions::is_end_value;
use crate::wiring::callbacks::CallbackKind;
use crate::wiring::context::BoxIndex;
use crate::wiring::runtime::Dispatch;

impl Dispatch {
    /// The start callback a callback runs for (an axis or hat used as a button: the binding
    /// its virtual button reaches).
    pub(in crate::wiring) fn start_of(&self, cb: usize) -> usize {
        match &self.callbacks[cb].kind {
            CallbackKind::Virtual { start, .. } => *start,
            CallbackKind::Start(_) => cb,
        }
    }

    /// What a run of callback `cb` for `event` reaches now; None: it doesn't run (paused, and
    /// nothing of it keeps running).
    pub(in crate::wiring) fn walk_for(&self, cb: usize, event: &Event) -> Option<Walk> {
        let start = self.start_of(cb);
        if self.active {
            return Some(Walk {
                start: Some(start),
                only: None,
                holder: None,
            });
        }
        let paused = &self.callbacks[start].paused_path;
        if matches!(self.callbacks[cb].kind, CallbackKind::Virtual { .. }) {
            // Its own run only makes the virtual button's events; their walk decides.
            let runs = !paused.is_empty() || self.held_releases.contains_key(&start);
            return runs.then(|| Walk {
                start: Some(start),
                only: None,
                holder: None,
            });
        }
        let held = is_end_value(event.value, false)
            .then(|| self.held_releases.get(&start))
            .flatten();
        let only: Arc<HashSet<BoxIndex>> = match held {
            None if paused.is_empty() => return None,
            None => Arc::clone(paused),
            Some(held) => Arc::new(paused.iter().chain(held).copied().collect()),
        };
        Some(Walk {
            start: Some(start),
            only: Some(only),
            holder: None,
        })
    }

    /// [`ActionContext::keep_release_while_paused`](crate::wiring::ActionContext::keep_release_while_paused):
    /// the release of the walk's control reaches `index` while paused, by the boxes on the way
    /// from its start, until that release comes.
    pub(in crate::wiring) fn keep_release_while_paused(&mut self, walk: &Walk, index: BoxIndex) {
        let (Some(start), Some(target)) = (walk.start, self.boxes.get(index.0 as usize)) else {
            return;
        };
        let CallbackKind::Start(run) = &self.callbacks[start].kind else {
            return;
        };
        let target = target.id.clone();
        let way: HashSet<BoxIndex> = self
            .graph
            .on_paths_to(&run.start, &|id| id == target)
            .iter()
            .filter_map(|id| self.box_index.get(id).copied())
            .collect();
        self.held_releases.entry(start).or_default().extend(way);
    }

    /// The release of start `cb`'s control has come: a Hold loop it kept no longer holds it.
    pub(in crate::wiring) fn release_came(&mut self, cb: usize, event: &Event) {
        if !self.held_releases.is_empty() && is_end_value(event.value, false) {
            let start = self.start_of(cb);
            self.held_releases.remove(&start);
        }
    }
}
