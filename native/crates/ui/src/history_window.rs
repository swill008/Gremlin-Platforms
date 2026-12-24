// SPDX-License-Identifier: GPL-3.0-only

//! Tools > History, the list rules (08 S12, S12b): every
//! saved change newest first under day headings, repeated changes to one thing folded into one
//! row, rows that never change under the user (a restore tags its entry in place; changes
//! recorded meanwhile wait as "N new changes" until Show).
//!
//! No Qt. What an entry says (its title, area, dates, effect, the filter and search match,
//! the details and Restore) stays with the History owner
//! (RUST-HISTORY-WRITER): describing an entry needs the settings layout, the Device Pack
//! words, the plug-in names and the open profile, and Restore writes through the same save
//! paths as the editors. The window reaches it through [`HistoryBackend`].

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The roles, in the order of their ids (`UserRole + 1 + index`).
pub const ROLES: [&str; 13] = [
    "entryId",
    "when",
    "areaName",
    "title",
    "danger",
    "day",
    "time",
    "groupKey",
    "groupSize",
    "groupFirst",
    "groupOpen",
    "tag",
    "effect",
];

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// The role id of a role name.
pub fn role_id(name: &str) -> Option<i32> {
    ROLES
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// An entry the window lists: its id and whether it is a "History cleared" one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub danger: bool,
}

/// What the window needs from the History owner.
pub trait HistoryBackend: Send + Sync {
    /// Reads History again (`history.entries()`); `replace` forgets what was read before
    /// (a reload), otherwise ids read earlier stay known to the other calls.
    fn read(&self, replace: bool);
    /// Each restored entry's tag from the last read (`history_restore._tags`).
    fn tags(&self) -> Vec<(String, String)>;
    /// The entries of the last read that show under `filter` (the normalised filter text)
    /// and `search`, newest first, restores left out.
    fn visible(&self, filter: &str, search: &str) -> Vec<Item>;
    /// `(thing, day)` of each id (`history_restore._thing`, day), same order.
    fn grouping(&self, ids: &[String]) -> Vec<(String, String)>;
    /// One text of an entry: "when", "areaName", "title", "day", "time" or "effect".
    fn text(&self, id: &str, name: &str) -> String;
    /// The filter text as the window keeps it: the JSON of the filter object ("{}" when the
    /// text is not a JSON object).
    fn normalise_filter(&self, text: &str) -> String;
    /// `(details JSON, diffRows JSON, diffBlocks JSON)` of an entry; `tag` is its tag.
    fn detail(&self, id: &str, tag: Option<&str>) -> (String, String, String);
    /// The result JSON of Restore ("outside": after the user said yes to a copy outside the
    /// profiles folder).
    fn restore(&self, id: &str, which: &str, outside: bool) -> (String, bool);
    /// What Clear History would delete, as JSON.
    fn summary(&self) -> String;
    /// Clear History: the result JSON.
    fn clear_all(&self) -> String;
    /// What the last read says of the files it read: the shared sentence while a History file was
    /// read with a byte that isn't UTF-8 replaced (`History::read_warning`, H2), else "".
    fn read_warning(&self) -> String {
        String::new()
    }
}

static BACKEND: Mutex<Option<Arc<dyn HistoryBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn HistoryBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn HistoryBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Where one entry stands in its run of folded changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub key: String,
    pub size: i64,
    pub first: bool,
}

/// The list as shown: its entries, their runs, the open runs and the rows.
#[derive(Debug, Clone, Default)]
pub struct View {
    shown: Vec<Item>,
    runs: HashMap<String, Run>,
    open: HashSet<String>,
    rows: Vec<Item>,
}

impl View {
    /// `set_shown` + `row_list`: next to each other, the same day and the same thing fold
    /// into one run keyed by its newest entry's id.
    fn build(be: &dyn HistoryBackend, shown: Vec<Item>, open: &HashSet<String>) -> View {
        let ids: Vec<String> = shown.iter().map(|i| i.id.clone()).collect();
        let groups = be.grouping(&ids);
        let mut runs: HashMap<String, Run> = HashMap::new();
        // The head of the current run: (key, thing, day).
        let mut head: Option<(String, String, String)> = None;
        let mut sizes: HashMap<String, i64> = HashMap::new();
        for (i, item) in shown.iter().enumerate() {
            let (thing, day) = groups.get(i).cloned().unwrap_or_default();
            if let Some((key, h_thing, h_day)) = &head {
                if !thing.is_empty() && *h_thing == thing && *h_day == day {
                    *sizes.entry(key.clone()).or_insert(1) += 1;
                    runs.insert(
                        item.id.clone(),
                        Run {
                            key: key.clone(),
                            size: 0,
                            first: false,
                        },
                    );
                    continue;
                }
            }
            sizes.insert(item.id.clone(), 1);
            head = Some((item.id.clone(), thing, day));
            runs.insert(
                item.id.clone(),
                Run {
                    key: item.id.clone(),
                    size: 0,
                    first: true,
                },
            );
        }
        for run in runs.values_mut() {
            run.size = sizes.get(&run.key).copied().unwrap_or(1);
        }
        let keys: HashSet<&String> = runs.values().map(|r| &r.key).collect();
        let open: HashSet<String> = open.iter().filter(|k| keys.contains(*k)).cloned().collect();
        let rows = row_list(&shown, &runs, &open);
        View {
            shown,
            runs,
            open,
            rows,
        }
    }
}

/// `row_list`: the first entry of each run, and the others of an open run.
fn row_list(shown: &[Item], runs: &HashMap<String, Run>, open: &HashSet<String>) -> Vec<Item> {
    shown
        .iter()
        .filter(|item| {
            runs.get(&item.id)
                .is_some_and(|run| run.first || open.contains(&run.key))
        })
        .cloned()
        .collect()
}

/// A new list, worked out but not yet in place (the model announces it first).
#[derive(Debug, Clone)]
pub struct Pending {
    tags: HashMap<String, String>,
    view: View,
}

/// What Show did to the rows.
#[derive(Debug, Clone)]
pub enum Shown {
    /// Nothing new waited.
    Nothing,
    /// The new rows only went above the old ones: `added` rows inserted at 0.
    Insert { added: usize, view: View },
    /// A regrouped list.
    Reset { view: View },
}

/// A run opened or closed under its first row.
#[derive(Debug, Clone)]
pub enum Toggle {
    Open { head: usize, members: Vec<Item> },
    Close { head: usize, count: usize },
}

/// One cell the model asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Bool(bool),
    Int(i64),
}

/// The window's state.
#[derive(Default)]
pub struct HistoryWindow {
    view: View,
    tags: HashMap<String, String>,
    /// Each row's effect, worked out once (describing reads both sides).
    effects: RefCell<HashMap<String, String>>,
    new: i32,
    filter: String,
    search: String,
    /// The change `detail()` last read: its rows and blocks as JSON.
    diff_rows: String,
    diff_blocks: String,
    /// What the last read said of the files ([`HistoryBackend::read_warning`]).
    read_warning: String,
}

impl HistoryWindow {
    pub fn new() -> HistoryWindow {
        HistoryWindow {
            filter: "{}".into(),
            diff_rows: "[]".into(),
            diff_blocks: "[]".into(),
            ..HistoryWindow::default()
        }
    }

    pub fn row_count(&self) -> usize {
        self.view.rows.len()
    }

    pub fn new_count(&self) -> i32 {
        self.new
    }

    /// `filterText`: the filter object as JSON.
    pub fn filter_text(&self) -> &str {
        &self.filter
    }

    pub fn diff_rows(&self) -> &str {
        &self.diff_rows
    }

    pub fn diff_blocks(&self) -> &str {
        &self.diff_blocks
    }

    /// `readWarning`: what the last read (a reload or a refresh) said of History's files, ""
    /// when nothing; the window shows it on a line of its own while it is set.
    pub fn read_warning(&self) -> &str {
        &self.read_warning
    }

    /// The ids of the rows, top to bottom.
    pub fn row_ids(&self) -> Vec<String> {
        self.view.rows.iter().map(|i| i.id.clone()).collect()
    }

    /// The run of an entry as the window keeps it.
    pub fn run_of(&self, id: &str) -> Option<&Run> {
        self.view.runs.get(id)
    }

    /// The cell of a row and role; `None` for a row or role that isn't there.
    pub fn data(&self, be: &dyn HistoryBackend, row: usize, role: i32) -> Option<Cell> {
        let item = self.view.rows.get(row)?;
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        let name = ROLES.get(index)?;
        let id = item.id.as_str();
        let run = self.view.runs.get(id);
        let key = run.map_or(id, |r| r.key.as_str());
        Some(match *name {
            "entryId" => Cell::Text(id.to_string()),
            "when" | "areaName" | "title" | "day" | "time" => Cell::Text(be.text(id, name)),
            "danger" => Cell::Bool(item.danger),
            "groupKey" => Cell::Text(key.to_string()),
            "groupSize" => Cell::Int(run.map_or(1, |r| r.size)),
            "groupFirst" => Cell::Bool(run.is_none_or(|r| r.first)),
            "groupOpen" => Cell::Bool(self.view.open.contains(key)),
            "tag" => Cell::Text(self.tags.get(id).cloned().unwrap_or_default()),
            _ => {
                let mut effects = self.effects.borrow_mut();
                let effect = effects
                    .entry(id.to_string())
                    .or_insert_with(|| be.text(id, "effect"));
                Cell::Text(effect.clone())
            }
        })
    }

    fn tag_map(be: &dyn HistoryBackend) -> HashMap<String, String> {
        be.tags().into_iter().collect()
    }

    /// `reload`, step 1: reads History and works out the whole list. The model
    /// resets, then calls [`HistoryWindow::commit`].
    pub fn reload(&mut self, be: &dyn HistoryBackend) -> Pending {
        be.read(true);
        self.read_warning = be.read_warning();
        self.prepare(be)
    }

    /// The list for the current filter and search, over what was read last.
    pub fn prepare(&self, be: &dyn HistoryBackend) -> Pending {
        let tags = Self::tag_map(be);
        let shown = be.visible(&self.filter, &self.search);
        let view = View::build(be, shown, &self.view.open);
        Pending { tags, view }
    }

    /// Puts a new list in place; "N new changes" go back to nothing.
    pub fn commit(&mut self, pending: Pending) -> bool {
        self.tags = pending.tags;
        self.view = pending.view;
        self.set_new(0)
    }

    /// `set_new`: true when the count changed.
    pub fn set_new(&mut self, count: i32) -> bool {
        if count == self.new {
            return false;
        }
        self.new = count;
        true
    }

    /// `refresh`: reads History again without changing the rows. The rows whose tag
    /// changed are returned (the model tells the view); the new count is set.
    /// The second value is true when the count changed.
    pub fn refresh(&mut self, be: &dyn HistoryBackend) -> (Vec<usize>, bool) {
        be.read(false);
        self.read_warning = be.read_warning();
        let tags = Self::tag_map(be);
        let before = std::mem::replace(&mut self.tags, tags);
        let changed: Vec<usize> = self
            .view
            .rows
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                before.get(&item.id).map_or("", String::as_str)
                    != self.tags.get(&item.id).map_or("", String::as_str)
            })
            .map(|(row, _)| row)
            .collect();
        let known: HashSet<&String> = self.view.shown.iter().map(|i| &i.id).collect();
        let waiting = be
            .visible(&self.filter, &self.search)
            .iter()
            .filter(|i| !known.contains(&i.id))
            .count();
        let moved = self.set_new(waiting as i32);
        (changed, moved)
    }

    /// `showNew`, step 1: the list with the waiting changes in it, and how it differs.
    pub fn show_new(&self, be: &dyn HistoryBackend) -> Shown {
        let shown = be.visible(&self.filter, &self.search);
        let known: HashSet<&String> = self.view.shown.iter().map(|i| &i.id).collect();
        if !shown.iter().any(|i| !known.contains(&i.id)) {
            return Shown::Nothing;
        }
        let view = View::build(be, shown, &self.view.open);
        let old_ids: Vec<&String> = self.view.rows.iter().map(|i| &i.id).collect();
        let ids: Vec<&String> = view.rows.iter().map(|i| &i.id).collect();
        let same = ids.len() > old_ids.len()
            && ids[ids.len() - old_ids.len()..] == old_ids[..]
            && old_ids
                .iter()
                .all(|id| view.runs.get(*id) == self.view.runs.get(*id));
        if same {
            Shown::Insert {
                added: ids.len() - old_ids.len(),
                view,
            }
        } else {
            Shown::Reset { view }
        }
    }

    /// `showNew`, step 2 (the model has announced the change).
    pub fn commit_shown(&mut self, view: View) -> bool {
        self.view = view;
        self.set_new(0)
    }

    /// `toggleGroup`, step 1.
    pub fn toggle(&self, key: &str) -> Option<Toggle> {
        let head = self.view.rows.iter().position(|i| i.id == key)?;
        if self.view.runs.get(key).map_or(1, |r| r.size) < 2 {
            return None;
        }
        let members: Vec<Item> = self
            .view
            .shown
            .iter()
            .filter(|i| {
                self.view
                    .runs
                    .get(&i.id)
                    .is_some_and(|r| r.key == key && !r.first)
            })
            .cloned()
            .collect();
        Some(if self.view.open.contains(key) {
            Toggle::Close {
                head,
                count: members.len(),
            }
        } else {
            Toggle::Open { head, members }
        })
    }

    /// `toggleGroup`, step 2.
    pub fn commit_toggle(&mut self, key: &str, toggle: Toggle) {
        match toggle {
            Toggle::Close { head, count } => {
                self.view.open.remove(key);
                let end = (head + 1 + count).min(self.view.rows.len());
                self.view.rows.drain(head + 1..end);
            }
            Toggle::Open { head, members } => {
                self.view.open.insert(key.to_string());
                let at = head + 1;
                self.view.rows.splice(at..at, members);
            }
        }
    }

    /// `setFilter`: keeps the filter object; the model reloads the list after it.
    pub fn set_filter(&mut self, be: &dyn HistoryBackend, text: &str) {
        self.filter = be.normalise_filter(text);
    }

    /// `setSearch`.
    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
    }

    /// `detail`: the details JSON; keeps the diff rows and blocks for their properties.
    pub fn detail(&mut self, be: &dyn HistoryBackend, id: &str) -> String {
        let tag = self.tags.get(id).cloned().unwrap_or_default();
        let (json, rows, blocks) = be.detail(id, Some(&tag));
        self.diff_rows = rows;
        self.diff_blocks = blocks;
        json
    }
}

#[cfg(test)]
mod tests;
