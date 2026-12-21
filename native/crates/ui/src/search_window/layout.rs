// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's result list: profile -> device -> results as one flat list, the sort and
//! the folds.

use std::collections::HashSet;
use std::sync::Arc;

use gremlin_core::pytext::casefold;
use gremlin_core::search_query::Match;
use serde_json::{json, Value};

use super::{spans_value, Changes, Item, SearchWindow, WindowRow};

/// How the window sorts a profile's devices' results (`SORT_COLUMNS`).
fn sort_text(row: &WindowRow, column: &str) -> (String, String) {
    match column {
        "input" => (casefold(&row.input_label), row.custom_name.clone()),
        "mode" => (casefold(&row.mode), String::new()),
        "action" => (casefold(&row.action_name), row.text.clone()),
        _ => (String::new(), String::new()),
    }
}

fn is_sort_column(name: &str) -> bool {
    matches!(name, "input" | "mode" | "action")
}

pub(super) type Pair = (Arc<WindowRow>, Option<Match>);
/// A profile's results: its key (source, path), the row that names it, its devices.
type ProfileGroup = (
    (String, String),
    Arc<WindowRow>,
    Vec<((String, String), Vec<Pair>)>,
);

impl SearchWindow {
    /// `_layout`: the flat list from the matches, the sort and the folds.
    pub(super) fn layout(&mut self) {
        fn order(source: &str) -> i32 {
            match source {
                "open" => 0,
                "profile" => 1,
                "library" => 2,
                _ => 3,
            }
        }
        // Profiles and their devices in the order first met (insertion order).
        let mut profiles: Vec<ProfileGroup> = Vec::new();
        for pair in &self.matched {
            let row = &pair.0;
            let pkey = (row.source.clone(), row.source_path.clone());
            let at = match profiles.iter().position(|p| p.0 == pkey) {
                Some(at) => at,
                None => {
                    profiles.push((pkey, row.clone(), Vec::new()));
                    profiles.len() - 1
                }
            };
            // The last row met names the profile.
            profiles[at].1 = row.clone();
            let dkey = (row.device_guid.clone(), row.device_name.clone());
            let devices = &mut profiles[at].2;
            match devices.iter().position(|d| d.0 == dkey) {
                Some(d) => devices[d].1.push(pair.clone()),
                None => devices.push((dkey, vec![pair.clone()])),
            }
        }
        profiles.sort_by_cached_key(|p| (order(&p.0 .0), casefold(&p.1.source_name)));
        let mut flat: Vec<Item> = Vec::new();
        for (pkey, first, mut devices) in profiles {
            let pkey_text = format!("{}|{}", pkey.0, pkey.1);
            let mut title = first.source_name.clone();
            if first.source == "open" {
                title = format!("{title} (open)");
            }
            let total: usize = devices.iter().map(|d| d.1.len()).sum();
            let lit = title_spans(devices.iter().flat_map(|d| &d.1), "source_name");
            flat.push(self.header("profile", title, &pkey_text, 0, total as i64, lit));
            if self.folded.contains(&pkey_text) {
                continue;
            }
            devices.sort_by_cached_key(|d| casefold(&d.0 .1));
            for (device_key, mut pairs) in devices {
                let dkey = format!("{pkey_text}|{}", device_key.0);
                if is_sort_column(&self.sort_column) {
                    pairs.sort_by_cached_key(|p| sort_text(&p.0, &self.sort_column));
                } else {
                    pairs.sort_by(|a, b| {
                        let (a, b) = (-score_of(&a.1), -score_of(&b.1));
                        a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
                if self.sort_descending && !self.sort_column.is_empty() {
                    pairs.reverse();
                }
                flat.push(self.header(
                    "device",
                    device_key.1.clone(),
                    &dkey,
                    1,
                    pairs.len() as i64,
                    title_spans(pairs.iter(), "device_name"),
                ));
                if self.folded.contains(&dkey) {
                    continue;
                }
                for (row, found) in pairs {
                    flat.push(Item::Result {
                        key: dkey.clone(),
                        highlights: found.as_ref().map_or_else(|| json!({}), spans_value),
                        score: score_of(&found),
                        row,
                    });
                }
            }
        }
        self.staged = Some(flat);
    }

    fn header(
        &self,
        kind: &'static str,
        title: String,
        key: &str,
        depth: i64,
        count: i64,
        highlights: Value,
    ) -> Item {
        Item::Header {
            kind,
            title,
            count,
            folded: self.folded.contains(key),
            key: key.to_owned(),
            depth,
            highlights,
        }
    }

    /// `setSort`: `column` is "input", "mode" or "action" ("" = best match first);
    /// `descending` is Qt's DescendingOrder (1) or "desc".
    pub fn set_sort(&mut self, column: &str, descending: bool) -> Changes {
        self.sort_column = if is_sort_column(column) {
            column.to_owned()
        } else {
            String::new()
        };
        self.sort_descending = descending;
        self.layout();
        Changes {
            results: true,
            reset: true,
            ..Changes::default()
        }
    }

    /// `toggleFold`.
    pub fn toggle_fold(&mut self, row: i64) -> Changes {
        let Some(Item::Header { key, .. }) = self.item(row) else {
            return Changes::default();
        };
        let key = key.clone();
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
        self.layout();
        Changes {
            results: true,
            reset: true,
            ..Changes::default()
        }
    }

    /// `foldAll`.
    pub fn fold_all(&mut self, folded: bool) -> Changes {
        self.folded = if folded {
            self.matched
                .iter()
                .map(|(r, _)| format!("{}|{}", r.source, r.source_path))
                .collect()
        } else {
            HashSet::new()
        };
        self.layout();
        Changes {
            results: true,
            reset: true,
            ..Changes::default()
        }
    }
}

/// A heading's highlights: where the search matched the profile's or device's name.
fn title_spans<'a>(pairs: impl IntoIterator<Item = &'a Pair>, field: &str) -> Value {
    let lit = pairs
        .into_iter()
        .filter_map(|(_, found)| found.as_ref())
        .find_map(|m| m.spans.iter().find(|(f, _)| f == field));
    match lit {
        Some((_, spans)) => {
            json!({"title": spans.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>()})
        }
        None => json!({}),
    }
}

fn score_of(found: &Option<Match>) -> f64 {
    found.as_ref().map_or(0.0, |m| m.score)
}
