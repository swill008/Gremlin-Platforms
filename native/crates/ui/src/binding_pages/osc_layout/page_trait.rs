// SPDX-License-Identifier: GPL-3.0-only

//! [`OscPage`]'s implementations of [`ProfileAccess`] and [`Page`] for the shared engine.

use gremlin_core::event::InputType;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::profile_model::StepPlace;
use serde_json::{json, Value};

use super::backend::{extra_defaults, OscBackend, TYPE_ORDER};
use super::page::OscPage;
use super::text::{filtering, is_axis_input, live_fields};
use crate::binding_pages::control_layout::{
    group_key, parent_key, Event, Filter, Item, Page, ProfileAccess, Res, Row, RowChange,
};

pub(super) fn index_of(rows: &[Value], row_id: &str) -> Option<usize> {
    rows.iter().position(|r| r["id"].as_str() == Some(row_id))
}

impl<B: OscBackend> ProfileAccess for OscPage<B> {
    forward_profile!(b);
}

impl<B: OscBackend> Page for OscPage<B> {
    fn rows_changed(&self, change: RowChange) {
        self.b.rows_changed(change);
    }
    fn event(&self, event: &Event) {
        self.b.event(event);
    }
    fn step_place(&self) -> StepPlace {
        StepPlace::Osc
    }
    /// OSC's file as the backend put it back (B1): any layout it handed over is written now,
    /// then the store reads the file again.
    fn reload_saved(&mut self) -> Res<()> {
        let OscPage { store, b, .. } = self;
        for memo in b.take_restored() {
            store.restore(b, &memo)?;
        }
        store.load(b);
        Ok(())
    }
    fn device_guid(&self) -> String {
        UUID_OSC.to_owned()
    }
    fn identifier(&self, kind: InputType, id: i64) -> String {
        self.b.uid_of(kind, id).unwrap_or_default()
    }
    fn emit_store_changed(&mut self) {
        self.b.emit_modified();
    }
    fn memento(&self) -> Value {
        self.store.memento(&self.b)
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.store.restore(&mut self.b, m)
    }
    fn group_names(&self) -> Vec<String> {
        self.store.group_names()
    }
    fn ordered(&self) -> Vec<Item> {
        self.store.ordered(&self.b)
    }
    fn exists(&self, identifier: &str) -> bool {
        self.store.exists(&self.b, identifier)
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.store.get(&self.b, identifier)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.store.ensure_group(&mut self.b, name);
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        self.store
            .rename_group(&mut self.b, old, new)
            .map_err(|m| self.gremlin(&m))
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.store.delete_group(&mut self.b, name);
        Ok(())
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.store.place(&mut self.b, identifier, group, before);
        Ok(())
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.store.move_group_before(&mut self.b, name, before);
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.store.sort_within(&mut self.b, how);
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.store.sort_groups(&mut self.b);
        Ok(())
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.store.set_user_label(&mut self.b, identifier, text);
        Ok(())
    }
    fn delete(&mut self, identifier: &str) -> Res<()> {
        self.store.delete(&mut self.b, identifier);
        Ok(())
    }
    fn set_hide_system(&mut self, _identifier: &str, _hide: bool) {}

    fn type_order(&self) -> Vec<InputType> {
        TYPE_ORDER.to_vec()
    }
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        extra_defaults()
    }
    fn parent_subtitle(&self, item: &Item, _extra: &[Row], _mode: &str) -> String {
        match self.osc_row(Some(item)) {
            Some(row) => self.subtitle_of(&row),
            None => String::new(),
        }
    }
    fn parent_fields(&mut self, item: &Item, _extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
        let Some(row) = self.osc_row(Some(item)) else {
            return Vec::new();
        };
        let axis = is_axis_input(&row.mode, &row.enc_output);
        let mut out: Vec<(String, Value)> = vec![
            ("uid".into(), json!(row.uid)),
            ("address".into(), json!(row.label)),
            ("inputMode".into(), json!(row.mode)),
            ("isPattern".into(), json!(row.is_pattern)),
            ("canInvert".into(), json!(axis)),
            ("inverted".into(), json!(row.invert)),
        ];
        out.extend(live_fields(self.b.live(&row.uid).as_ref(), self.b.now()));
        let index = self.live_index(&row.uid);
        out.push(("liveIndex".into(), json!(index)));
        out
    }
    fn rows_after_actions(&mut self, item: &Item, _extra: &[Row]) -> Vec<Row> {
        let key = parent_key(item.kind, item.id);
        self.under(&item.identifier)
            .iter()
            .map(|e| {
                self.feedback_row(e, &key, &group_key(item.group.as_deref()), item.group_str())
            })
            .collect()
    }
    fn rows_at_end_filtered(&mut self, _base: &Row, filter: &Filter) -> Vec<Row> {
        self.loose_rows(filter)
    }
    fn extra_child_count(&self, item: &Item) -> i64 {
        self.under(&item.identifier).len() as i64
    }
    fn filtering(&self, filter: &Filter) -> bool {
        filtering(self.patterns_only, filter)
    }
    fn visible_parent(
        &self,
        filter: &Filter,
        item: &Item,
        extra_count: usize,
        binding_count: usize,
        _mode: &str,
    ) -> bool {
        if self.patterns_only {
            match self.osc_row(Some(item)) {
                Some(row) if row.is_pattern => {}
                _ => return false,
            }
        }
        crate::binding_pages::control_layout::default_visible_parent(
            filter,
            item,
            extra_count,
            binding_count,
        )
    }
    fn sort_system_label(&self) -> String {
        "Sort by Address".into()
    }
    fn before_rebuild(
        &mut self,
        _mode: &str,
        _facts: Option<&dyn gremlin_core::usages::UsageFacts>,
    ) {
        self.seen = self.b.seen_addresses();
        self.place_feedback();
    }
    fn after_rebuild(&mut self) {
        self.baseline = Some(self.store.memento(&self.b));
        self.refresh_editor();
    }
}
