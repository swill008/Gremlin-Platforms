// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's Recent searches, `searchFor` and the suggestions.

use gremlin_core::pytext::strip as py_strip;
use gremlin_core::search_query;
use gremlin_core::search_tags;

use super::{Arm, Changes, SearchBackend, SearchWindow, RECENT_MAX};

impl SearchWindow {
    /// `searchFor`: fill the box and search now (Find uses..., Listen, a hint, Recent).
    pub fn search_for(&mut self, be: &dyn SearchBackend, text: &str) -> Changes {
        let mut changes = Changes::default();
        if text != self.text {
            self.text = text.to_owned();
            changes.text = true;
        }
        changes.suggestions = self.update_suggestions(be);
        changes.merge(self.search(be));
        changes.merge(self.add_recent(be));
        changes
    }

    /// `_add_recent`: (the recent timer stops).
    pub fn add_recent(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = Changes {
            recent_timer: Arm::Stop,
            ..Changes::default()
        };
        let text = py_strip(&self.text).to_owned();
        if text.is_empty() {
            self.save_state(be);
            return changes;
        }
        let mut recent: Vec<String> = self
            .recent
            .iter()
            .filter(|t| **t != text)
            .cloned()
            .collect();
        // Typing on from the last search replaces it.
        if recent
            .first()
            .is_some_and(|first| text.starts_with(first.as_str()))
        {
            recent.remove(0);
        }
        recent.insert(0, text);
        recent.truncate(RECENT_MAX);
        self.recent = recent;
        changes.recent = true;
        self.save_state(be);
        changes
    }

    /// `clearRecent`.
    pub fn clear_recent(&mut self, be: &dyn SearchBackend) -> Changes {
        self.recent = Vec::new();
        self.save_state(be);
        Changes {
            recent: true,
            ..Changes::default()
        }
    }

    /// `_update_suggestions`: true when the list changed.
    pub(super) fn update_suggestions(&mut self, be: &dyn SearchBackend) -> bool {
        // Names for the text being typed; a recent search with tags is no name.
        let typed = search_tags::split(&self.text).text;
        let found: Vec<String> = if self.suggestions_on && !py_strip(&typed).is_empty() {
            let recent: Vec<String> = self
                .recent
                .iter()
                .filter(|t| !t.contains(search_tags::TAG_END))
                .cloned()
                .collect();
            search_query::suggestions(&typed, &Self::vocabulary(&be.rows()), &recent, 8)
        } else {
            Vec::new()
        };
        if found != self.suggestions {
            self.suggestions = found;
            return true;
        }
        false
    }
}
