// SPDX-License-Identifier: GPL-3.0-only

//! The properties the page reads: the Undo and Redo state of the profile's one list as this page
//! shows it (05 S35, S36; 16 S88), the selection, the rows' keys and the groups. Moved from the
//! action pane's file with the same signatures (the pane is gone, 16 S124).

use serde_json::{json, Value};

use super::rows::Item;
use super::state::ControlLayout;
use super::traits::{Page, UndoState};

const LAST_CHANGE: &str = "Last change: ";
const UNDONE: &str = "Undone: ";

impl<P: Page> ControlLayout<P> {
    fn undo_now(&self) -> UndoState {
        self.page.undo_state(self.page.step_place())
    }

    /// Greyed while a settings dialog is open, and while the profile is running unless the newest
    /// step is a move or an OSC feedback step (05 S36; 04 S49).
    pub fn can_undo(&self) -> bool {
        self.undo_now().can_undo
    }
    pub fn can_redo(&self) -> bool {
        self.undo_now().can_redo
    }
    /// A settings dialog is open (05 S36): the bar's reason for a greyed Undo or Redo while
    /// the profile isn't running.
    pub fn settings_open(&self) -> bool {
        self.undo_now().settings_open
    }
    pub fn parent_count(&self) -> usize {
        self.rows.iter().filter(|r| r.row_kind == "parent").count()
    }
    pub fn parent_titles(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| r.row_kind == "parent")
            .map(|r| r.title.clone())
            .collect()
    }
    /// "Last change: <label>" (a page's own step plain, another window's with where it was made,
    /// 16 S88); "" right after an Undo, when [`Self::undone`] names it.
    /// After a Redo that put an input back another way, its note instead (`take_note`) until the next change.
    pub fn last_change(&self) -> String {
        if !self.note.is_empty() {
            return self.note.clone();
        }
        self.undo_now()
            .last_change
            .filter(|t| t.starts_with(LAST_CHANGE))
            .unwrap_or_default()
    }
    /// "Undone: <label>" right after an Undo, else "".
    pub fn undone(&self) -> String {
        self.undo_now()
            .last_change
            .filter(|t| t.starts_with(UNDONE))
            .unwrap_or_default()
    }
    /// Why the page's layout can't be changed now, "" when it can: what the layout controls show
    /// greyed (the shared `DisabledReason`) and what the control API's page calls are refused
    /// with.
    pub fn layout_off_reason(&self) -> String {
        self.page.layout_refusal().unwrap_or_default()
    }

    pub fn undo_tip(&self) -> String {
        self.undo_now()
            .undo_label
            .map_or_else(String::new, |l| format!("Undo {l}"))
    }
    pub fn redo_tip(&self) -> String {
        self.undo_now()
            .redo_label
            .map_or_else(String::new, |l| format!("Redo {l}"))
    }
    pub fn selection_label(&self) -> String {
        match self.selected.len() {
            0 => "No rows selected".into(),
            1 => self.item_for(&self.selected[0]).map_or_else(
                || "1 row selected".into(),
                |item| self.page.selection_name(&item),
            ),
            n => format!("{n} rows selected"),
        }
    }
    pub fn key_at(&self, row: i64) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|r| self.rows.get(r))
            .map(|r| r.key.clone())
            .unwrap_or_default()
    }

    /// The `groups` property: `[{name, title, summary}]`, Ungrouped first.
    pub fn groups(&self) -> Value {
        let names = self.page.group_names();
        let mut members: Vec<(String, Vec<Item>)> = vec![(String::new(), Vec::new())];
        for n in &names {
            if !members.iter().any(|(k, _)| k == n) {
                members.push((n.clone(), Vec::new()));
            }
        }
        for item in self.page.ordered() {
            let g = item.group_str().to_owned();
            match members.iter().position(|(k, _)| *k == g) {
                Some(i) => members[i].1.push(item),
                None => members.push((g, vec![item])),
            }
        }
        let summary = |name: &str| {
            let items: Vec<&Item> = members
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.iter().collect())
                .unwrap_or_default();
            self.page.group_summary(&items)
        };
        let mut rows = vec![json!({"name": "", "title": "Ungrouped", "summary": summary("")})];
        for name in &names {
            rows.push(json!({"name": name, "title": name, "summary": summary(name)}));
        }
        Value::Array(rows)
    }
}
