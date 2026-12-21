// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's search: scope, matching, counts, the nothing-found hints and the status.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use gremlin_core::pytext::casefold;
use gremlin_core::pytext::strip as py_strip;
use gremlin_core::search_query;
use gremlin_core::search_tags;

use super::{
    is_kind_filter, look_in_label, Arm, Changes, Hint, IndexStatus, Pair, SearchBackend,
    SearchWindow, WindowRow, KIND_FILTERS,
};

impl SearchWindow {
    /// `search`: search now (no debounce).
    pub fn search(&mut self, be: &dyn SearchBackend) -> Changes {
        let mut changes = Changes {
            debounce: Arm::Stop,
            ..Changes::default()
        };
        changes.merge(self.run(be));
        changes
    }

    /// The rows to search, by the Look in setting (open profile, library or all profiles).
    fn in_scope(&self, rows: &[Arc<WindowRow>]) -> Vec<Arc<WindowRow>> {
        match self.look_in.as_str() {
            "this" => rows
                .iter()
                .filter(|r| r.source == "open")
                .cloned()
                .collect(),
            "library" => rows
                .iter()
                .filter(|r| r.source == "library")
                .cloned()
                .collect(),
            _ => {
                // The open profile stands for its file (its unsaved changes count).
                let open: HashSet<&str> = rows
                    .iter()
                    .filter(|r| r.source == "open")
                    .map(|r| r.source_path.as_str())
                    .collect();
                rows.iter()
                    .filter(|r| !(r.source == "profile" && open.contains(r.source_path.as_str())))
                    .cloned()
                    .collect()
            }
        }
    }

    /// Whether a row has one of the kinds picked in the kind filters (any row if none are picked).
    fn passes(&self, row: &WindowRow) -> bool {
        let kinds: Vec<&String> = self
            .filters_on
            .iter()
            .filter(|n| is_kind_filter(n))
            .collect();
        kinds.is_empty() || kinds.iter().any(|k| row.kinds.contains(k))
    }

    /// Match the in-scope rows, count the kinds, then lay the results out.
    pub fn run(&mut self, be: &dyn SearchBackend) -> Changes {
        let rows = self.in_scope(&be.rows());
        let text = py_strip(&self.text).to_owned();
        let mut matched: Vec<Pair> = Vec::new();
        // `parse` gives a bad pattern as `Query.error` and never raises, so
        // The query error stays empty (every row then fails to match).
        self.query_error = String::new();
        if !text.is_empty() {
            let query = search_query::parse(&text, self.case, self.word, self.regex);
            for row in &rows {
                if let Some(found) = search_query::match_one(row.as_ref(), &query, be.labels()) {
                    matched.push((row.clone(), Some(found)));
                }
            }
        } else if !self.filters_on.is_empty() {
            matched = rows.iter().map(|r| (r.clone(), None)).collect();
        }
        let mut counts: HashMap<String, i64> = HashMap::new();
        for (row, _) in &matched {
            for (name, _) in KIND_FILTERS {
                if row.kinds.iter().any(|k| k == name) {
                    *counts.entry(name.to_owned()).or_insert(0) += 1;
                }
            }
        }
        self.counts = counts;
        self.matched = matched
            .into_iter()
            .filter(|(row, _)| self.passes(row))
            .collect();
        self.result_count = self.matched.len() as i64;
        self.profile_count = self
            .matched
            .iter()
            .map(|(r, _)| (r.source.as_str(), r.source_path.as_str()))
            .collect::<HashSet<_>>()
            .len() as i64;
        self.nothing_found(&text, &rows);
        let status = self.update_status(be);
        self.layout();
        Changes {
            results: true,
            reset: true,
            status,
            ..Changes::default()
        }
    }

    /// Every name the rows hold, sorted by `casefold`.
    pub(super) fn vocabulary(rows: &[Arc<WindowRow>]) -> Vec<String> {
        let mut words: BTreeSet<String> = BTreeSet::new();
        for row in rows {
            for value in [
                &row.custom_name,
                &row.input_label,
                &row.action_name,
                &row.device_name,
                &row.mode,
                &row.source_name,
            ]
            .into_iter()
            .chain(row.targets.iter())
            {
                if !value.is_empty() {
                    words.insert(value.clone());
                }
            }
        }
        let mut words: Vec<String> = words.into_iter().collect();
        // A set has no order for equal keys; here equal keys
        // stay in text order.
        words.sort_by_cached_key(|w| casefold(w));
        words
    }

    /// Builds the nothing-found text, the did-you-mean suggestion and the hints.
    fn nothing_found(&mut self, text: &str, rows: &[Arc<WindowRow>]) {
        self.did_you_mean = String::new();
        self.hints = Vec::new();
        self.nothing_text = String::new();
        if text.is_empty() || !self.matched.is_empty() {
            return;
        }
        let where_ = look_in_label(&self.look_in).unwrap_or("All profiles");
        let asked = search_tags::split(text);
        self.nothing_text = format!("Nothing found for '{}' in {where_}.", asked.shown());
        let typed = py_strip(&asked.text);
        if !self.regex && !typed.is_empty() {
            self.did_you_mean =
                search_query::did_you_mean(typed, &Self::vocabulary(rows)).unwrap_or_default();
        }
        let mut hints = Vec::new();
        if !self.did_you_mean.is_empty() {
            hints.push(Hint {
                text: format!("Did you mean {}?", self.did_you_mean),
                action: format!("text:{}", self.did_you_mean),
            });
        }
        if self.look_in != "all" {
            hints.push(Hint {
                text: "Search all profiles".into(),
                action: "lookIn:all".into(),
            });
        }
        if !self.filters_on.is_empty() {
            hints.push(Hint {
                text: "Clear filters".into(),
                action: "filters:clear".into(),
            });
        }
        for (on, field, label) in [
            (self.case, "_case", "Match case"),
            (self.word, "_word", "Whole word"),
            (self.regex, "_regex", "Regular expression"),
        ] {
            if on {
                hints.push(Hint {
                    text: format!("Turn off {label}"),
                    action: format!("off:{field}"),
                });
            }
        }
        self.hints = hints;
    }

    /// `applyHint`: do a nothing-found hint's action.
    pub fn apply_hint(&mut self, be: &dyn SearchBackend, action: &str) -> Changes {
        let (kind, value) = action.split_once(':').unwrap_or((action, ""));
        match kind {
            // The typed text changes; the tags stay.
            "text" => {
                let tags = search_tags::split(&self.text).tags;
                self.search_for(be, &search_tags::join(&tags, value))
            }
            "lookIn" => self.set_look_in(be, value),
            "filters" => self.clear_filters(be),
            "off" if matches!(value, "_case" | "_word" | "_regex") => {
                match value {
                    "_case" => self.case = false,
                    "_word" => self.word = false,
                    _ => self.regex = false,
                }
                let mut changes = Changes {
                    toggles: true,
                    ..Changes::default()
                };
                changes.merge(self.changed(be));
                changes
            }
            _ => Changes::default(),
        }
    }

    /// True when the status text or the unreadable list changed.
    fn update_status(&mut self, be: &dyn SearchBackend) -> bool {
        let status = be.status().unwrap_or_else(IndexStatus::building);
        let bad = status.unreadable;
        let text = if status.state == "building" {
            format!(
                "Indexing {} of {} profiles\u{2026}",
                status.done, status.total
            )
        } else {
            let (uses, profiles) = (self.result_count, self.profile_count);
            format!(
                "{uses} {} in {profiles} {}",
                if uses == 1 { "use" } else { "uses" },
                if profiles == 1 { "profile" } else { "profiles" }
            )
        };
        let text = match bad.len() {
            0 => text,
            1 => format!("{text} \u{b7} 1 couldn't be read"),
            n => format!("{text} \u{b7} {n} couldn't be read"),
        };
        if text != self.status_text || bad != self.unreadable {
            self.status_text = text;
            self.unreadable = bad;
            return true;
        }
        false
    }
}
