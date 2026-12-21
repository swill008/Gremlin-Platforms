// SPDX-License-Identifier: GPL-3.0-only

//! The action pane (open, commit, discard, end) and the properties the page reads (Undo and Redo
//! state, titles, labels, groups).

use serde_json::{json, Value};

use super::events::{Event, Link, Step};
use super::page_error::PageError;
use super::rows::{InputKey, Item, Res};
use super::state::ControlLayout;
use super::traits::Page;

impl<P: Page> ControlLayout<P> {
    // --- The action pane.

    fn clear_pane(&mut self) {
        let had = std::mem::replace(&mut self.pane.model, false);
        self.emit(Event::PaneModelChanged);
        if had {
            self.emit(Event::PaneModelDeleted);
        }
    }

    pub fn begin_pane(&mut self, parent: &str, sequence_index: i64) -> Res<i64> {
        self.begin_pane_inner(parent, sequence_index, false)
    }

    pub fn begin_new_action(&mut self, parent: &str) -> Res<i64> {
        self.begin_pane_inner(parent, -1, true)
    }

    fn begin_pane_inner(&mut self, parent: &str, seq: i64, new: bool) -> Res<i64> {
        self.end_pane();
        let Some((item, real)) = self.spec(parent) else {
            return Ok(0);
        };
        if seq >= 0 {
            match &real {
                None => return Ok(0),
                Some(r) if seq as usize >= self.page.sequence_count(r) => return Ok(0),
                _ => {}
            }
        }
        let key = InputKey {
            device: self.guid(),
            kind: item.kind,
            id: item.id,
            mode: self.mode.clone(),
        };
        let draft = self.page.draft_open(
            real.as_ref(),
            if seq < 0 { None } else { Some(seq as usize) },
            &key,
            new,
        )?;
        self.pane.real = real;
        self.pane.draft = true;
        self.pane.shadow_mode = Some(draft.mode.clone());
        self.pane.seq = seq;
        self.pane.key = parent.to_owned();
        self.pane.whole = draft.whole;
        self.pane.new = new;
        self.pane.base = draft.fingerprint.clone();
        self.pane.model = true;
        self.emit(Event::PaneModelCreated);
        self.emit(Event::PaneModelChanged);
        Ok(if draft.whole {
            draft.sequences as i64
        } else {
            0
        })
    }

    pub fn pane_dirty(&self) -> bool {
        if self.pane.shadow_mode.is_none() {
            return false;
        }
        let Some((count, fingerprint)) = self.page.draft_state() else {
            return false;
        };
        if count == 0 {
            return self.pane.whole
                && self
                    .pane
                    .real
                    .as_ref()
                    .is_some_and(|r| self.page.sequence_count(r) > 0);
        }
        fingerprint != self.pane.base
    }

    pub fn commit_pane(&mut self) -> Res<i64> {
        if !self.pane.draft || !self.pane_dirty() {
            return Ok(self.pane.seq);
        }
        if self.refused() {
            return Ok(-1);
        }
        let shadow_mode = self.pane.shadow_mode.clone().unwrap_or_default();
        let mut real = self.pane.real.clone();
        if real.is_none() {
            let Some((item, _)) = self.spec(&self.pane.key.clone()) else {
                return Ok(-1);
            };
            let mode = if shadow_mode.is_empty() {
                self.mode.clone()
            } else {
                shadow_mode
            };
            real = self
                .page
                .create_input(&self.guid(), item.kind, item.id, &mode);
            self.pane.real = real.clone();
        }
        let Some(real) = real else {
            return Ok(-1);
        };
        let owner = self.item_for(&self.pane.key.clone());
        let item_label = owner.map(|o| o.choice_label).unwrap_or_default();
        let place: Option<i64> = if self.pane.new {
            Some(-1)
        } else if self.pane.whole || self.pane.seq < 0 {
            None
        } else {
            Some(self.pane.seq)
        };
        let label = if item_label.is_empty() {
            String::new()
        } else {
            format!("Edit actions of {item_label}")
        };
        let mut result: Option<i64> = None;
        let applied = self.apply(&label, |page| {
            let before = page.snapshot(&real);
            result = Some(page.draft_commit(&real, place)?);
            Ok(vec![Link::input(
                real.clone(),
                before,
                page.snapshot(&real),
            )])
        });
        match applied {
            Err(PageError::Outdated(_)) => {
                self.emit(Event::Notify(
                    "Action Editor".into(),
                    "This input was changed while its action editor was open, so OK didn't \
                     write over that change. Close the editor and open it again."
                        .into(),
                ));
                return Ok(-1);
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        let mut index = result.unwrap_or(0);
        let only;
        if place.is_none() {
            self.pane.seq = -1;
            self.pane.whole = true;
            only = None;
            index = 0;
        } else {
            self.pane.new = false;
            self.pane.seq = index;
            self.pane.whole = false;
            only = Some(index);
        }
        self.pane.draft = false;
        self.show_saved(&real, only)?;
        self.rebuild();
        self.emit(Event::ActionsChanged);
        Ok(index)
    }

    /// `_show_saved`: the pane stays on a fresh copy of what OK just wrote.
    fn show_saved(&mut self, real: &InputKey, only: Option<i64>) -> Res<()> {
        if !self.page.has_profile() {
            return Ok(());
        }
        let draft = self
            .page
            .draft_reopen(real, only.and_then(|i| usize::try_from(i).ok()))?;
        let old = self.pane.model;
        self.pane.draft = true;
        self.pane.shadow_mode = Some(draft.mode);
        self.pane.real = Some(real.clone());
        self.pane.base = draft.fingerprint;
        self.pane.model = true;
        self.emit(Event::PaneModelCreated);
        self.emit(Event::PaneModelChanged);
        if old {
            self.emit(Event::PaneModelDeleted);
        }
        Ok(())
    }

    fn drop_draft(&mut self) {
        let had = std::mem::replace(&mut self.pane.draft, false);
        self.pane.shadow_mode = None;
        if had {
            self.page.draft_discard();
        }
    }

    pub fn discard_pane(&mut self) {
        self.drop_draft();
        self.pane.base.clear();
    }

    pub fn end_pane(&mut self) {
        self.drop_draft();
        self.pane.real = None;
        self.pane.seq = -1;
        self.pane.key.clear();
        self.pane.base.clear();
        self.pane.whole = false;
        self.pane.new = false;
        self.clear_pane();
    }

    // --- Properties.

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() && !self.page.undo_waits(self.pane.model)
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty() && !self.page.undo_waits(self.pane.model)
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
    fn top_label(steps: &[Step]) -> &str {
        steps.last().map_or("", |s| s.label.as_str())
    }
    pub fn last_change(&self) -> String {
        let l = Self::top_label(&self.undo);
        if l.is_empty() {
            String::new()
        } else {
            format!("Last change: {l}")
        }
    }
    pub fn undone(&self) -> String {
        let l = Self::top_label(&self.redo);
        if !l.is_empty() && self.just_undid {
            format!("Undone: {l}")
        } else {
            String::new()
        }
    }
    pub fn undo_tip(&self) -> String {
        let l = Self::top_label(&self.undo);
        if l.is_empty() {
            String::new()
        } else {
            format!("Undo {l}")
        }
    }
    pub fn redo_tip(&self) -> String {
        let l = Self::top_label(&self.redo);
        if l.is_empty() {
            String::new()
        } else {
            format!("Redo {l}")
        }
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
