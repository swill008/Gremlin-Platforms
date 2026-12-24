// SPDX-License-Identifier: GPL-3.0-only

//! Building the rows: groups, parents and the page's own rows under them, counts, each parent's
//! scan and leaves (one `details_of` per build) and small paths and hover
//! picture (one `paths_of` per build, 16 S116-S121), and publishing the list (`rebuild`);
//! `item_for` looks a parent up. No action rows (16 S124).

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use gremlin_core::usages::{AskOnce, UsageFacts};
use serde_json::Value;

use super::events::{Event, RowChange};
use super::rows::{
    action_types, group_key, invalid_type_log, kind_word, no_hover, no_paths, parent_key,
    parse_parent_with, GroupCount, InputScan, Item, Leaf, Row, TYPE_ORDER, USER_ROLE,
};
use super::state::{ControlLayout, Details, Entry};
use super::traits::{Page, RowPicture};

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
            if real.is_some_and(|r| self.page.start_count(&r) > 0) {
                found.push(mode.clone());
            }
        }
        found
    }

    /// The details of one parent, with its scan and leaves (asked for the whole build at once,
    /// [`Self::rows_details`]).
    fn parent_details(
        &self,
        item: &Item,
        (scan, leaves): (InputScan, Vec<Leaf>),
        others: &[String],
    ) -> Details {
        let real = self.page.real_item(item, &self.mode);
        // A binding is one start of the control in the shown mode (16 S123, S116), however many
        // actions its path holds: "Bindings [n]" and the group counts count starts, not leaves.
        let starts = real.as_ref().map_or(0, |r| self.page.start_count(r));
        Details {
            binding_count: starts as i64,
            starts,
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
        let details: Vec<&Details> = entries.iter().map(|e| &e.2).collect();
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
                .map(|e| &e.2)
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
        // The step covers the whole build, the snapshot too: Response Times says what it costs.
        gremlin_core::trace_response::timed("list.bindings_rows", || {
            // One set of the program's answers for the whole build, one snapshot of the program,
            // passed to the page's own asks and to every parent's scan: a question is asked once
            // for the page, not once per row or per ask.
            let source = self.page.build_facts();
            let once = source.as_deref().map(|facts| AskOnce::new(facts));
            let facts = once.as_ref().map(|o| o as &dyn UsageFacts);
            self.page.before_rebuild(&mode, facts);
            self.rebuild_rows(facts);
        });
        self.page.after_rebuild();
    }

    /// Each parent's small paths and hover picture in the shown mode, asked once for the whole
    /// build (D5), by the parent's `(kind, id)`.
    fn pictures(&self, items: &[Item]) -> Vec<((InputType, i64), RowPicture)> {
        if !self.page.has_profile() || items.is_empty() {
            return Vec::new();
        }
        let rows: Vec<(InputType, i64)> = items.iter().map(|i| (i.kind, i.id)).collect();
        let found = self.page.paths_of(&self.guid(), &rows, &self.mode);
        rows.into_iter().zip(found).collect()
    }

    /// Each parent's scan and leaves in the shown mode, asked once for the whole build (one walk
    /// of the profile's connections for all the rows, not one per row), by the parent's place in
    /// `items`. `facts` are the build's one set of answers (`None`: the page asks no facts).
    fn rows_details(
        &self,
        items: &[Item],
        facts: Option<&dyn UsageFacts>,
    ) -> Vec<Option<(InputScan, Vec<Leaf>)>> {
        if !self.page.has_profile() || items.is_empty() {
            return items.iter().map(|_| None).collect();
        }
        let rows: Vec<(InputType, i64)> = items.iter().map(|i| (i.kind, i.id)).collect();
        let found = self.page.details_of(&self.guid(), &rows, &self.mode, facts);
        found.into_iter().map(Some).collect()
    }

    fn rebuild_rows(&mut self, facts: Option<&dyn UsageFacts>) {
        let mut rows: Vec<Row> = Vec::new();
        let mut folders: Vec<String> = vec![String::new()];
        folders.extend(self.page.group_names());
        let filtering = self.page.filtering(&self.filter);
        let order = self.page.type_order();
        let others = self.other_modes();
        let all = self.page.ordered();
        if folders.len() == 1 && all.is_empty() {
            folders.clear();
        }
        let pictures = self.pictures(&all);
        let picture_of = |item: &Item| {
            pictures
                .iter()
                .find(|(k, _)| *k == (item.kind, item.id))
                .map(|(_, p)| p.clone())
        };
        let mut details = self.rows_details(&all, facts);
        for folder in &folders {
            let members: Vec<usize> = (0..all.len())
                .filter(|&n| all[n].group_str() == folder)
                .collect();
            let mut shown: Vec<Entry> = Vec::new();
            for n in members {
                let item = all[n].clone();
                let base = self.new_row();
                let extra = self.page.extra_rows(&item, &base, &self.mode);
                let asked = details
                    .get_mut(n)
                    .and_then(Option::take)
                    .unwrap_or_default();
                let found = self.parent_details(&item, asked, &others);
                if filtering && self.filter.cant_send_only && found.scan.cant.is_empty() {
                    continue;
                }
                if !filtering
                    || self.page.visible_parent(
                        &self.filter,
                        &item,
                        extra.len(),
                        found.starts,
                        &self.mode,
                    )
                {
                    shown.push((item, extra, found));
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
                for (item, extra, found) in shown.iter().filter(|e| e.0.kind == *kind) {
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
                    row.binding_count = found.binding_count;
                    row.action_types = found.action_types.clone();
                    row.output_not_found = found.output_not_found;
                    row.other_modes = found.other_modes.clone();
                    row.has_condition = found.has_condition;
                    row.custom_name = found.custom_name;
                    let picture = picture_of(item);
                    row.paths = picture.as_ref().map_or_else(no_paths, |p| p.paths.clone());
                    row.hover = picture.map_or_else(no_hover, |p| p.hover);
                    for (name, value) in self.page.parent_fields(item, extra, &self.mode) {
                        row.set(&name, value);
                    }
                    // The rows under it are the page's own (writers, feedback), never actions.
                    let before = self.page.rows_before_actions(item, extra);
                    let after = self.page.rows_after_actions(item, extra);
                    row.child_count = before.len() as i64 + self.page.extra_child_count(item);
                    rows.push(row);
                    rows.extend(before);
                    rows.extend(after);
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

/// `(buttons, axes, hats)` of some parents (`_counts`).
pub(super) fn counts(items: &[&Item]) -> (i64, i64, i64) {
    let n = |k: InputType| items.iter().filter(|i| i.kind == k).count() as i64;
    (
        n(InputType::JoystickButton),
        n(InputType::JoystickAxis),
        n(InputType::JoystickHat),
    )
}
