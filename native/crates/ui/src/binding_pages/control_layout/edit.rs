// SPDX-License-Identifier: GPL-3.0-only

//! The slots that change the layout: groups, names, moving, sorting, deleting, the filters and the
//! selection.

use gremlin_core::pytext;
use serde_json::{json, Value};

use super::events::{Event, Link};
use super::page_error::PageError;
use super::rows::{input_type_value, InputKey, Item, Res};
use super::rows_build::item_for;
use super::state::ControlLayout;
use super::traits::Page;

impl<P: Page> ControlLayout<P> {
    // --- Slots.

    /// `findQuery`.
    pub fn find_query(&self, key: &str) -> Value {
        match self.item_for(key) {
            None => json!({}),
            Some(item) => json!({
                "kind": "input",
                "deviceGuid": self.guid(),
                "inputType": input_type_value(item.kind),
                "inputId": item.id,
            }),
        }
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.mode = if mode.is_empty() {
            "Default".into()
        } else {
            mode.into()
        };
        self.rebuild();
    }

    /// `(item, the input in the shown mode)` for a parent key (`_spec`).
    pub(crate) fn spec(&self, key: &str) -> Option<(Item, Option<InputKey>)> {
        let item = self.item_for(key)?;
        if !self.page.has_profile() {
            return None;
        }
        let real = self
            .page
            .find_input(&self.guid(), item.kind, item.id, &self.mode);
        Some((item, real))
    }

    pub fn delete_action(&mut self, parent: &str, sequence_index: i64) -> Res<bool> {
        let Some((item, real)) = self.spec(parent) else {
            return Ok(false);
        };
        let Some(real) = real else {
            return Ok(false);
        };
        if sequence_index < 0 || sequence_index as usize >= self.page.sequence_count(&real) {
            return Ok(false);
        }
        let index = sequence_index as usize;
        let label = format!("Delete action from {}", item.choice_label);
        self.apply(&label, |page| {
            let before = page.snapshot(&real);
            page.remove_binding(&real, index)?;
            Ok(vec![Link::input(
                real.clone(),
                before,
                page.snapshot(&real),
            )])
        })
    }

    pub fn add_group(&mut self, name: &str) -> Res<()> {
        let n = name.to_owned();
        self.apply(&format!("New Group {name}"), |p| {
            p.ensure_group(&n)?;
            Ok(vec![])
        })?;
        Ok(())
    }

    /// `renameGroup`: a refused name is shown as a notification.
    pub fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        let (o, n) = (old.to_owned(), new.to_owned());
        match self.apply(&format!("Rename Group {old} to {new}"), |p| {
            p.rename_group(&o, &n)?;
            Ok(vec![])
        }) {
            Err(PageError::Refused(text)) => {
                self.emit(Event::Notify("Rename Group".into(), text));
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }

    pub fn remove_group(&mut self, name: &str) -> Res<()> {
        let n = name.to_owned();
        self.apply(&format!("Delete Group {name}"), |p| {
            p.delete_group(&n)?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn set_user_name(&mut self, key: &str, name: &str) -> Res<()> {
        self.set_row_label(key, name, false)
    }

    pub fn hides_system(&self, key: &str) -> bool {
        match self.item_for(key) {
            None => false,
            Some(item) => item.hide_system == Some(true) && !item.second_name.is_empty(),
        }
    }

    pub fn set_row_label(&mut self, key: &str, name: &str, hide_system: bool) -> Res<()> {
        let Some(item) = self.item_for(key) else {
            return Ok(());
        };
        let label = format!("Rename {}", item.system_name);
        let name = name.to_owned();
        let key = key.to_owned();
        self.apply(&label, |page| {
            page.set_user_label(&item.identifier, &name)?;
            // The item as it is now (the store may have changed it).
            if let Some(current) = item_for(page, &key) {
                if current.hide_system.is_some() {
                    let hide = hide_system && !current.second_name.is_empty();
                    page.set_hide_system(&current.identifier, hide);
                }
            }
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn move_selected(&mut self, group: &str) -> Res<()> {
        let keys: Vec<String> = self
            .selected
            .iter()
            .filter(|k| k.starts_with("parent:"))
            .cloned()
            .collect();
        if keys.is_empty() {
            return Ok(());
        }
        let label = format!(
            "Move to {}",
            if group.is_empty() { "Ungrouped" } else { group }
        );
        self.apply(&label, |page| {
            for key in &keys {
                if let Some(item) = item_for(page, key) {
                    page.place(&item.identifier, Some(group), None)?;
                }
            }
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn delete_parents(&mut self, keys: &[String]) -> Res<()> {
        let parents: Vec<String> = keys
            .iter()
            .filter(|k| k.starts_with("parent:"))
            .filter(|k| {
                self.item_for(k)
                    .is_none_or(|i| self.page.can_remove(&i, &self.mode))
            })
            .cloned()
            .collect();
        if parents.is_empty() {
            return Ok(());
        }
        let first = self.item_for(&parents[0]);
        let label = match (parents.len(), first) {
            (1, Some(first)) => format!("Delete {}", first.choice_label),
            _ => format!("Delete {} rows", parents.len()),
        };
        let mode = self.mode.clone();
        self.apply(&label, |page| {
            let mut links = Vec::new();
            for key in &parents {
                if let Some(item) = item_for(page, key) {
                    links.extend(page.delete_parent(&item, &mode)?);
                }
            }
            Ok(links)
        })?;
        Ok(())
    }

    pub fn move_row(&mut self, source: &str, target: &str) -> Res<()> {
        if source.is_empty() || source == target {
            return Ok(());
        }
        if let (Some(name), Some(before)) =
            (source.strip_prefix("group:"), target.strip_prefix("group:"))
        {
            if name.is_empty() || name == "Ungrouped" {
                return Ok(());
            }
            let (n, b) = (name.to_owned(), before.to_owned());
            self.apply(&format!("Move Group {name}"), |p| {
                p.move_group_before(&n, if b.is_empty() { None } else { Some(&b) })?;
                Ok(vec![])
            })?;
            return Ok(());
        }
        if !source.starts_with("parent:") {
            return Ok(());
        }
        let Some(item) = self.item_for(source) else {
            return Ok(());
        };
        let label = format!("Move {}", item.choice_label);
        if let Some(group) = target.strip_prefix("group:") {
            let g = group.to_owned();
            let ident = item.identifier.clone();
            self.apply(&label, |p| {
                p.place(&ident, Some(&g), None)?;
                Ok(vec![])
            })?;
            return Ok(());
        }
        let Some(other) = self.item_for(target) else {
            return Ok(());
        };
        let ident = item.identifier.clone();
        self.apply(&label, |p| {
            p.place(&ident, other.group.as_deref(), Some(&other.identifier))?;
            Ok(vec![])
        })?;
        Ok(())
    }

    fn next_in_group(&self, item: &Item) -> Option<String> {
        let mut seen = false;
        let group = item.group_str();
        for entry in self.page.ordered() {
            if entry.identifier == item.identifier {
                seen = true;
                continue;
            }
            if seen && entry.group_str() == group {
                return Some(entry.identifier);
            }
        }
        None
    }

    pub fn move_parent(&mut self, source: &str, target: &str, method: &str) -> Res<()> {
        if !source.starts_with("parent:") || source == target {
            return Ok(());
        }
        let Some(item) = self.item_for(source) else {
            return Ok(());
        };
        let label = format!("Move {}", item.choice_label);
        let ident = item.identifier.clone();
        if let Some(group) = target.strip_prefix("group:") {
            let g = group.to_owned();
            self.apply(&label, |p| {
                p.place(&ident, Some(&g), None)?;
                Ok(vec![])
            })?;
            return Ok(());
        }
        let Some(other) = self.item_for(target) else {
            return Ok(());
        };
        let before = if method == "after" {
            self.next_in_group(&other)
        } else {
            Some(other.identifier.clone())
        };
        if before.as_deref() == Some(item.identifier.as_str()) {
            return Ok(());
        }
        if method == "after"
            && before.is_none()
            && item.group_str() == other.group_str()
            && self.next_in_group(&item).is_none()
        {
            return Ok(());
        }
        self.apply(&label, |p| {
            match &before {
                None => p.place(&ident, other.group.as_deref(), None)?,
                Some(b) => p.place(&ident, other.group.as_deref(), Some(b))?,
            }
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn sort_by_system(&mut self) -> Res<()> {
        let label = self.page.sort_system_label();
        self.apply(&label, |p| {
            p.sort_within("system")?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn sort_by_name(&mut self) -> Res<()> {
        self.apply("Sort by Your Name", |p| {
            p.sort_within("user")?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn sort_group_names(&mut self) -> Res<()> {
        self.apply("Sort Group Names A to Z", |p| {
            p.sort_groups()?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn move_group_up(&mut self, name: &str) -> Res<()> {
        let names = self.page.group_names();
        let Some(index) = names.iter().position(|n| n == name) else {
            return Ok(());
        };
        if index == 0 {
            return Ok(());
        }
        let before = names[index - 1].clone();
        let n = name.to_owned();
        self.apply(&format!("Move Group {name} Up"), |p| {
            p.move_group_before(&n, Some(&before))?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn move_group_down(&mut self, name: &str) -> Res<()> {
        let names = self.page.group_names();
        let Some(index) = names.iter().position(|n| n == name) else {
            return Ok(());
        };
        if index + 1 >= names.len() {
            return Ok(());
        }
        let before = names.get(index + 2).cloned().unwrap_or_default();
        let n = name.to_owned();
        self.apply(&format!("Move Group {name} Down"), |p| {
            p.move_group_before(
                &n,
                if before.is_empty() {
                    None
                } else {
                    Some(&before)
                },
            )?;
            Ok(vec![])
        })?;
        Ok(())
    }

    pub fn set_filter(
        &mut self,
        search: &str,
        type_name: &str,
        ungrouped: bool,
        no_writer: bool,
        no_actions: bool,
    ) {
        self.filter.search = pytext::strip(search).to_owned();
        self.filter.type_filter = if type_name.is_empty() {
            "all".into()
        } else {
            type_name.into()
        };
        self.filter.ungrouped_only = ungrouped;
        self.filter.no_writer = no_writer;
        self.filter.no_actions = no_actions;
        self.rebuild();
    }

    pub fn set_cant_send_only(&mut self, on: bool) {
        if on == self.filter.cant_send_only {
            return;
        }
        self.filter.cant_send_only = on;
        self.rebuild();
    }

    pub fn set_selection(&mut self, keys: &[String]) {
        self.selected = keys
            .iter()
            .filter(|k| k.starts_with("parent:"))
            .cloned()
            .collect();
        self.emit(Event::SelectionChanged);
    }
}
