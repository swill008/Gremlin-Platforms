// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's remembered state, its read-only properties and the setters of the typed
//! text, toggles, Look in and quick filters.

use std::sync::Arc;

use gremlin_core::json_value::truthy;
use gremlin_core::search_query;
use serde_json::{json, Map, Value};

use super::{
    is_kind_filter, py_str, Arm, Changes, Hint, Item, SearchBackend, SearchWindow, WindowRow,
    KIND_FILTERS, LOOK_IN, RECENT_MAX, ROLES, USER_ROLE,
};

impl SearchWindow {
    /// `_load_state`.
    pub fn load_state(&mut self, state: &Value) {
        let get = |name: &str| state.get(name);
        self.text = get("text")
            .filter(|v| truthy(v))
            .map(py_str)
            .unwrap_or_default();
        self.case = get("matchCase").is_some_and(truthy);
        self.word = get("wholeWord").is_some_and(truthy);
        self.regex = get("regex").is_some_and(truthy);
        let look_in = get("lookIn").map_or_else(|| "all".to_owned(), py_str);
        self.look_in = if LOOK_IN.contains(&look_in.as_str()) {
            look_in
        } else {
            "all".into()
        };
        self.filters_on = get("filters")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|n| is_kind_filter(n))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        self.suggestions_on = get("suggestionsOn").is_some_and(truthy);
        self.detail_open = get("detailOpen").is_none_or(truthy);
        self.recent = get("recent")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter(|t| truthy(t))
                    .map(py_str)
                    .take(RECENT_MAX)
                    .collect()
            })
            .unwrap_or_default();
    }

    /// `_save_state`'s value.
    pub fn state_value(&self) -> Value {
        json!({
            "text": self.text,
            "matchCase": self.case,
            "wholeWord": self.word,
            "regex": self.regex,
            "lookIn": self.look_in,
            "filters": self.filters_on.iter().collect::<Vec<_>>(),
            "suggestionsOn": self.suggestions_on,
            "detailOpen": self.detail_open,
            "recent": self.recent,
        })
    }

    pub(super) fn save_state(&self, be: &dyn SearchBackend) {
        be.save_state(&self.state_value());
    }

    /// Puts the list the last call worked out in place (the model brackets this with
    /// `beginResetModel` / `endResetModel`); false when there was none.
    pub fn commit(&mut self) -> bool {
        match self.staged.take() {
            Some(rows) => {
                self.rows = rows;
                true
            }
            None => false,
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn result_count(&self) -> i64 {
        self.result_count
    }

    pub fn profile_count(&self) -> i64 {
        self.profile_count
    }

    pub fn did_you_mean(&self) -> &str {
        &self.did_you_mean
    }

    pub fn nothing_found_hints(&self) -> &[Hint] {
        &self.hints
    }

    pub fn nothing_found_text(&self) -> &str {
        &self.nothing_text
    }

    pub fn query_error(&self) -> &str {
        &self.query_error
    }

    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    /// `unreadable`: (path, reason) of profiles the index couldn't read.
    pub fn unreadable(&self) -> &[(String, String)] {
        &self.unreadable
    }

    pub fn suggestions(&self) -> &[String] {
        &self.suggestions
    }

    pub fn listening(&self) -> bool {
        self.listening
    }

    pub fn heard_text(&self) -> &str {
        &self.heard
    }

    pub fn listen_error(&self) -> &str {
        &self.listen_error
    }

    /// `filters`: `[{name, label, group "show", on, count}]`.
    pub fn filters(&self) -> Value {
        Value::Array(
            KIND_FILTERS
                .iter()
                .map(|(name, label)| {
                    json!({
                        "name": name,
                        "label": label,
                        "group": "show",
                        "on": self.filters_on.contains(*name),
                        "count": self.counts.get(*name).copied().unwrap_or(0),
                    })
                })
                .collect(),
        )
    }

    /// `prefixes`: `[{name, description}]` (the ? popup).
    pub fn prefixes() -> Value {
        Value::Array(
            search_query::PREFIXES
                .iter()
                .map(|(name, _, description)| json!({"name": name, "description": description}))
                .collect(),
        )
    }

    /// The row's roles as a map (`get`, `_plain`); empty for a row that isn't there.
    pub fn plain(&self, row: i64) -> Map<String, Value> {
        self.item(row).map(Item::plain).unwrap_or_default()
    }

    /// `data`: one role of one row.
    pub fn data(&self, row: usize, role: i32) -> Option<Value> {
        let name = ROLES.get(usize::try_from(role - USER_ROLE - 1).ok()?)?;
        self.rows.get(row)?.role(name)
    }

    pub fn item(&self, row: i64) -> Option<&Item> {
        usize::try_from(row).ok().and_then(|i| self.rows.get(i))
    }

    pub(super) fn found(&self, row: i64) -> Option<Arc<WindowRow>> {
        self.item(row)?.result_row().cloned()
    }

    /// `_editable`: the row's `SearchRow` when it is an action of the open profile.
    pub(super) fn editable(&self, row: i64) -> Option<Arc<WindowRow>> {
        self.found(row)
            .filter(|f| f.source == "open" && !f.action_tag.is_empty())
    }

    /// `text = value`: the model then starts both timers.
    pub fn set_text(&mut self, be: &dyn SearchBackend, value: &str) -> Changes {
        if value == self.text {
            return Changes::default();
        }
        self.text = value.to_owned();
        let mut changes = Changes {
            text: true,
            debounce: Arm::Start,
            recent_timer: Arm::Start,
            ..Changes::default()
        };
        changes.suggestions = self.update_suggestions(be);
        changes
    }

    /// matchCase (0), wholeWord (1) and regex (2): `_toggle`.
    pub fn set_toggle(&mut self, be: &dyn SearchBackend, which: usize, value: bool) -> Changes {
        let field = match which {
            0 => &mut self.case,
            1 => &mut self.word,
            _ => &mut self.regex,
        };
        if value == *field {
            return Changes::default();
        }
        *field = value;
        let mut changes = Changes {
            toggles: true,
            ..Changes::default()
        };
        changes.merge(self.changed(be));
        changes
    }

    pub fn set_suggestions_on(&mut self, be: &dyn SearchBackend, value: bool) -> Changes {
        if value == self.suggestions_on {
            return Changes::default();
        }
        self.suggestions_on = value;
        let changes = Changes {
            toggles: true,
            suggestions: self.update_suggestions(be),
            ..Changes::default()
        };
        self.save_state(be);
        changes
    }

    /// `lookIn = value` (an unknown name or the same one does nothing).
    pub fn set_look_in(&mut self, be: &dyn SearchBackend, value: &str) -> Changes {
        if !LOOK_IN.contains(&value) || value == self.look_in {
            return Changes::default();
        }
        self.look_in = value.to_owned();
        let mut changes = Changes {
            look_in: true,
            ..Changes::default()
        };
        changes.merge(self.changed(be));
        changes
    }

    pub fn set_detail_open(&mut self, be: &dyn SearchBackend, value: bool) -> Changes {
        if value == self.detail_open {
            return Changes::default();
        }
        self.detail_open = value;
        self.save_state(be);
        Changes {
            detail_open: true,
            ..Changes::default()
        }
    }

    /// `_changed`: a toggle, scope or filter changed: search now and remember it.
    pub(super) fn changed(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = Changes {
            debounce: Arm::Stop,
            ..Changes::default()
        };
        changes.merge(self.run(be));
        self.save_state(be);
        changes
    }

    /// `setFilter`.
    pub fn set_filter(&mut self, be: &dyn SearchBackend, name: &str, on: bool) -> Changes {
        if !is_kind_filter(name) || on == self.filters_on.contains(name) {
            return Changes::default();
        }
        if on {
            self.filters_on.insert(name.to_owned());
        } else {
            self.filters_on.remove(name);
        }
        self.changed(be)
    }

    /// `clearFilters`.
    pub fn clear_filters(&mut self, be: &dyn SearchBackend) -> Changes {
        if self.filters_on.is_empty() {
            return Changes::default();
        }
        self.filters_on.clear();
        self.changed(be)
    }
}
