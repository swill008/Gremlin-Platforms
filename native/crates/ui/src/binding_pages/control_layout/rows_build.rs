// SPDX-License-Identifier: GPL-3.0-only

//! Building the rows: groups, parents, child rows, counts and publishing the list (`rebuild`), and
//! the free functions that look an input up (`item_for`, `default_child_rows`, `take_own_items`).

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use gremlin_core::usages::{AskOnce, UsageFacts};
use serde_json::Value;

use super::events::{Event, Link, RowChange};
use super::rows::{
    action_types, binding_targets, group_key, invalid_type_log, kind_word, parent_cant_text,
    parent_key, parse_parent_with, GroupCount, Item, Row, TYPE_ORDER, USER_ROLE,
};
use super::state::{ControlLayout, Details, Entry};
use super::traits::Page;

impl<P: Page> ControlLayout<P> {
    // --- Rows.

    pub(super) fn other_modes(&self) -> Vec<String> {
        if !self.page.has_profile() {
            return Vec::new();
        }
        let bound = self.page.device_bound_modes();
        self.page
            .mode_names()
            .into_iter()
            .filter(|m| *m != self.mode && bound.contains(m))
            .collect()
    }

    fn modes_bound(&self, item: &Item, modes: &[String]) -> Vec<String> {
        let mut found = Vec::new();
        for mode in modes {
            let real = self.page.real_item(item, mode);
            if real.is_some_and(|r| self.page.sequence_count(&r) > 0) {
                found.push(mode.clone());
            }
        }
        found
    }

    /// The details of one parent; `facts` are the build's one set of answers (`None`: the page
    /// asks no facts).
    fn parent_details(
        &self,
        item: &Item,
        others: &[String],
        facts: Option<&dyn UsageFacts>,
    ) -> Details {
        let real = self.page.real_item(item, &self.mode);
        let scan = match facts {
            Some(facts) => self.page.scan_in(real.as_ref(), facts),
            None => self.page.scan(real.as_ref()),
        };
        let leaves = self.page.leaves(real.as_ref());
        Details {
            cant_send: parent_cant_text(&scan.cant),
            binding_count: leaves.len() as i64,
            binding_targets: binding_targets(&leaves),
            action_types: action_types(&leaves),
            output_not_found: !scan.cant.is_empty(),
            other_modes: self.modes_bound(item, others),
            has_condition: scan.condition,
            custom_name: !item.second_name.is_empty(),
            scan,
            leaves,
        }
    }

    fn group_details(&self, entries: &[Entry], row: &mut Row) {
        let details: Vec<&Details> = entries.iter().map(|e| &e.3).collect();
        let rank = |k: &InputType| {
            TYPE_ORDER
                .iter()
                .position(|t| t == k)
                .unwrap_or(TYPE_ORDER.len())
        };
        let mut kinds = self.page.type_order();
        kinds.sort_by_key(rank); // stable, as Python's sorted
        let mut counts = Vec::new();
        for kind in kinds {
            let of_kind: Vec<&Details> = entries
                .iter()
                .filter(|e| e.0.kind == kind)
                .map(|e| &e.3)
                .collect();
            if !of_kind.is_empty() {
                let word = if kind == InputType::Keyboard {
                    "key"
                } else {
                    kind_word(kind)
                };
                counts.push(GroupCount {
                    kind: word.into(),
                    controls: of_kind.len() as i64,
                    bindings: of_kind.iter().map(|d| d.binding_count).sum(),
                });
            }
        }
        let mut devices: Vec<String> = Vec::new();
        let mut names: Vec<(String, i64)> = Vec::new();
        let mut modes: Vec<String> = Vec::new();
        for d in &details {
            for device in &d.scan.devices {
                if !devices.contains(device) {
                    devices.push(device.clone());
                }
            }
            for (_tag, label, _dest) in &d.leaves {
                match names.iter_mut().find(|(n, _)| n == label) {
                    Some(entry) => entry.1 += 1,
                    None => names.push((label.clone(), 1)),
                }
            }
            for m in &d.other_modes {
                if !modes.contains(m) {
                    modes.push(m.clone());
                }
            }
        }
        modes.sort_by(|a, b| {
            pytext::casefold(a)
                .cmp(&pytext::casefold(b))
                .then_with(|| a.cmp(b))
        });
        row.group_counts = counts;
        row.group_no_bindings = details.iter().filter(|d| d.binding_count == 0).count() as i64;
        row.group_output_not_found = details.iter().map(|d| d.scan.not_found).sum();
        row.group_output_devices = devices;
        row.group_action_types = names;
        row.group_custom_names = details.iter().filter(|d| d.custom_name).count() as i64;
        row.group_other_modes = modes;
    }

    /// `_rebuild`.
    pub fn rebuild(&mut self) {
        let mode = self.mode.clone();
        self.page.before_rebuild(&mode);
        gremlin_core::trace_response::timed("list.bindings_rows", || self.rebuild_rows());
        self.page.after_rebuild();
    }

    fn rebuild_rows(&mut self) {
        let mut rows: Vec<Row> = Vec::new();
        let mut folders: Vec<String> = vec![String::new()];
        folders.extend(self.page.group_names());
        let filtering = self.page.filtering(&self.filter);
        let order = self.page.type_order();
        let others = self.other_modes();
        if folders.len() == 1 && self.page.ordered().is_empty() {
            folders.clear();
        }
        // One set of the program's answers for the whole build, passed to every parent's scan,
        // so a question is asked once for the page, not once per row.
        let source = self.page.build_facts();
        let once = source.as_deref().map(|facts| AskOnce::new(facts));
        let once = once.as_ref().map(|o| o as &dyn UsageFacts);
        for folder in &folders {
            let members: Vec<Item> = self
                .page
                .ordered()
                .into_iter()
                .filter(|i| i.group_str() == folder)
                .collect();
            let mut shown: Vec<Entry> = Vec::new();
            for item in members {
                let base = self.new_row();
                let extra = self.page.extra_rows(&item, &base, &self.mode);
                let mut children = self.page.child_rows(&item, &self.mode);
                let found = self.parent_details(&item, &others, once);
                for row in &mut children {
                    row.cant_send = found
                        .scan
                        .cant
                        .get(&(row.sequence_index.max(0) as usize))
                        .filter(|_| row.sequence_index >= 0)
                        .cloned()
                        .unwrap_or_default();
                }
                if filtering && self.filter.cant_send_only && found.scan.cant.is_empty() {
                    continue;
                }
                if !filtering
                    || self.page.visible_parent(
                        &self.filter,
                        &item,
                        extra.len(),
                        children.len(),
                        &self.mode,
                    )
                {
                    shown.push((item, extra, children, found));
                }
            }
            if filtering && shown.is_empty() {
                continue;
            }
            let mut head = self.new_row();
            head.row_kind = "group".into();
            head.key = group_key(Some(folder));
            head.title = if folder.is_empty() {
                "Ungrouped".into()
            } else {
                folder.clone()
            };
            let items: Vec<&Item> = shown.iter().map(|e| &e.0).collect();
            head.subtitle = self.page.group_subtitle(&items);
            head.group_key = group_key(Some(folder));
            head.group_name = folder.clone();
            head.child_count = shown.len() as i64;
            self.group_details(&shown, &mut head);
            rows.push(head);
            for kind in &order {
                for (item, extra, children, found) in shown.iter().filter(|e| e.0.kind == *kind) {
                    let key = parent_key(item.kind, item.id);
                    let mut row = self.new_row();
                    row.row_kind = "parent".into();
                    row.key = key.clone();
                    row.title = self.page.parent_title(item);
                    row.subtitle = self.page.parent_subtitle(item, extra, &self.mode);
                    row.parent_key = key;
                    row.group_key = group_key(item.group.as_deref());
                    row.group_name = item.group_str().to_owned();
                    row.system_name = item.system_name.clone();
                    row.user_name = item.second_name.clone();
                    row.child_count = children.len() as i64 + self.page.extra_child_count(item);
                    row.cant_send = found.cant_send.clone();
                    row.binding_count = found.binding_count;
                    row.binding_targets = found.binding_targets.clone();
                    row.action_types = found.action_types.clone();
                    row.output_not_found = found.output_not_found;
                    row.other_modes = found.other_modes.clone();
                    row.has_condition = found.has_condition;
                    row.custom_name = found.custom_name;
                    for (name, value) in self.page.parent_fields(item, extra, &self.mode) {
                        row.set(&name, value);
                    }
                    rows.push(row);
                    rows.extend(self.page.rows_before_actions(item, extra));
                    rows.extend(children.iter().cloned());
                    rows.extend(self.page.rows_after_actions(item, extra));
                }
            }
        }
        let base = self.new_row();
        rows.extend(self.page.rows_at_end_filtered(&base, &self.filter));
        self.publish(rows.clone());
        let alive: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        self.selected.retain(|k| alive.contains(&k.as_str()));
        self.emit(Event::RevisionChanged);
        self.emit(Event::GroupsChanged);
        self.emit(Event::SelectionChanged);
    }

    /// `_publish`: the rows that differ are changed, removed or inserted, never a reset.
    fn publish(&mut self, rows: Vec<Row>) {
        if rows == self.rows {
            return;
        }
        let old_len = self.rows.len();
        let limit = old_len.min(rows.len());
        let mut start = 0;
        while start < limit && self.rows[start] == rows[start] {
            start += 1;
        }
        let mut tail = 0;
        while tail < limit - start && self.rows[old_len - 1 - tail] == rows[rows.len() - 1 - tail] {
            tail += 1;
        }
        let old_end = old_len - tail;
        let new_end = rows.len() - tail;
        let common = old_end.min(new_end) - start;
        if common > 0 {
            self.rows[start..start + common].clone_from_slice(&rows[start..start + common]);
            self.page.rows_changed(RowChange::Changed {
                first: start,
                rows: rows[start..start + common].to_vec(),
                roles: Vec::new(),
            });
        }
        if old_end > new_end {
            self.rows.drain(start + common..old_end);
            self.page.rows_changed(RowChange::Removed {
                first: start + common,
                last: old_end - 1,
            });
        } else if new_end > old_end {
            for (n, row) in rows[start + common..new_end].iter().enumerate() {
                self.rows.insert(start + common + n, row.clone());
            }
            self.page.rows_changed(RowChange::Inserted {
                first: start + common,
                rows: rows[start + common..new_end].to_vec(),
            });
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// `data(index, role)`; `None` for a row or role that doesn't exist.
    pub fn data(&self, row: i64, role: i32) -> Option<Value> {
        let row = usize::try_from(row).ok()?;
        let names = self.role_names();
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        self.rows.get(row)?.get(names.get(index)?)
    }

    pub fn item_for(&self, key: &str) -> Option<Item> {
        item_for(&self.page, key)
    }
}

/// `_item_for`.
pub fn item_for<P: Page + ?Sized>(page: &P, key: &str) -> Option<Item> {
    let (kind, id) = parse_parent_with(key, || page.event(&invalid_type_log()))?;
    let ident = page.identifier(kind, id);
    if !page.exists(&ident) {
        return None;
    }
    page.item(&ident)
}

/// `_child_rows` of the shared base.
pub fn default_child_rows<P: Page + ?Sized>(page: &P, item: &Item, mode: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    if !page.has_profile() {
        return rows;
    }
    let real = page.real_item(item, mode);
    let key = parent_key(item.kind, item.id);
    let group = group_key(item.group.as_deref());
    for (index, label, dest) in page.sequences(real.as_ref()) {
        let mut row = Row::new(&page.extra_defaults());
        row.row_kind = "child".into();
        row.key = format!("child:{}:{}:{}", kind_word(item.kind), item.id, index);
        row.title = if label.is_empty() {
            "Action".into()
        } else {
            label
        };
        row.subtitle = dest;
        row.parent_key = key.clone();
        row.group_key = group.clone();
        row.group_name = item.group_str().to_owned();
        row.system_name = item.system_name.clone();
        row.sequence_index = index as i64;
        rows.push(row);
    }
    rows
}

/// `(buttons, axes, hats)` of some parents (`_counts`).
pub(super) fn counts(items: &[&Item]) -> (i64, i64, i64) {
    let n = |k: InputType| items.iter().filter(|i| i.kind == k).count() as i64;
    (
        n(InputType::JoystickButton),
        n(InputType::JoystickAxis),
        n(InputType::JoystickHat),
    )
}

/// `_take_own_items`.
pub fn take_own_items<P: Page + ?Sized>(page: &mut P, kind: InputType, id: i64) -> Vec<Link> {
    if !page.has_profile() {
        return Vec::new();
    }
    let mut taken = Vec::new();
    let mut doomed = Vec::new();
    for key in page.device_inputs() {
        if key.kind == kind && key.id == id {
            taken.push(Link::input(key.clone(), page.snapshot(&key), None));
            doomed.push(key);
        }
    }
    if !doomed.is_empty() {
        page.drop_inputs(&doomed);
    }
    taken
}
