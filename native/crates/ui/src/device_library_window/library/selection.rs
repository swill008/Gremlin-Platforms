// SPDX-License-Identifier: GPL-3.0-only

//! The selection: open and closed devices, `select`, `pick`, the filters and the search.

use serde_json::Value;

use super::Library;
use crate::device_library_window::{fold_key, get, is_autosave, python_strip, Reads, FOLD_PREFIX};

impl Library {
    /// `toggleOpen`: a device, or a device's "Autosaved Configurations" line (a fold key).
    pub fn toggle_open(&mut self, key: &str, reads: &mut dyn Reads) {
        if !self.open.remove(key) {
            self.open.insert(key.to_owned());
        }
        self.rebuild(reads);
    }

    /// `setAllOpen`: View > Expand All / Collapse All. The autosaved lines stay as they are
    /// when everything opens.
    pub fn set_all_open(&mut self, on: bool, reads: &mut dyn Reads) {
        if on {
            let with_setups: Vec<String> = self
                .devices
                .iter()
                .filter(|d| !Self::setups_of(d).is_empty())
                .map(Self::key_of)
                .collect();
            self.open.extend(with_setups);
        } else {
            self.open.clear();
        }
        self.rebuild(reads);
    }

    /// `select`. Returns true when the rows were rebuilt (the key is a configuration, whose
    /// device opens, and its fold when it is an autosaved one); otherwise only the selection
    /// changed. A fold line is not selected (it only folds).
    pub fn select(&mut self, key: &str, reads: &mut dyn Reads) -> bool {
        if key.starts_with(FOLD_PREFIX) {
            return false;
        }
        self.selected = key.to_owned();
        self.picked = if key.is_empty() {
            Vec::new()
        } else {
            vec![key.to_owned()]
        };
        let found = self
            .setup(key)
            .map(|(d, st)| (Self::key_of(d), is_autosave(&st)));
        match found {
            Some((dk, autosaved)) => {
                if autosaved {
                    self.open.insert(fold_key(&dk));
                }
                self.open.insert(dk);
                self.rebuild(reads);
                true
            }
            None => false,
        }
    }

    /// `pick` (S50): Ctrl-click ("toggle") adds or takes away a row, Shift-click ("range")
    /// selects the rows from the last one clicked to this one. Several saved setups, or several
    /// devices: a row of the other kind starts a new selection. Anything else selects only this
    /// row.
    pub fn pick(&mut self, key: &str, how: &str, reads: &mut dyn Reads) {
        if (how != "toggle" && how != "range") || self.picked.is_empty() {
            self.select(key, reads);
            return;
        }
        let kind = self.kind(key);
        let mut same: Vec<String> = self
            .picked
            .iter()
            .filter(|k| self.kind(k) == kind)
            .cloned()
            .collect();
        if same.is_empty() {
            self.select(key, reads);
            return;
        }
        if how == "toggle" {
            if let Some(at) = same.iter().position(|k| k == key) {
                same.remove(at);
                if same.is_empty() {
                    self.select("", reads);
                    return;
                }
                self.picked = same.clone();
                if self.selected == key {
                    self.selected = same[same.len() - 1].clone();
                }
            } else {
                same.push(key.to_owned());
                self.picked = same;
                self.selected = key.to_owned();
            }
        } else {
            let order: Vec<String> = self
                .rows
                .iter()
                .filter(|r| get(r, "kind").and_then(Value::as_str) == Some(kind))
                .map(Self::key_of)
                .collect();
            let anchor = if same.contains(&self.selected) {
                self.selected.clone()
            } else {
                same[same.len() - 1].clone()
            };
            let (Some(ia), Some(ib)) = (
                order.iter().position(|k| *k == anchor),
                order.iter().position(|k| k == key),
            ) else {
                self.select(key, reads);
                return;
            };
            let (a, b) = (ia.min(ib), ia.max(ib));
            self.picked = order[a..=b].to_vec();
            self.selected = key.to_owned();
        }
    }

    /// `setFilter`: a known filter name only.
    pub fn set_filter(&mut self, name: &str, on: bool, reads: &mut dyn Reads) {
        if let Some(slot) = self.filters.iter_mut().find(|(n, _)| n == name) {
            slot.1 = on;
            self.rebuild(reads);
        }
    }

    /// `setSearch`: the trimmed text; no text clears the matches.
    pub fn set_search(&mut self, text: &str, reads: &mut dyn Reads) {
        self.search = python_strip(text);
        self.matches = if self.search.is_empty() {
            None
        } else {
            Some(self.search_keys(&self.search.clone(), reads))
        };
        self.rebuild(reads);
    }
}
