// SPDX-License-Identifier: GPL-3.0-only

//! The binding pages' row models (stage H, screen 24, part 2): rules only, no Qt. Their Undo
//! steps are on the open profile's one list (3.5; 16 S88).

/// Forwards every [`control_layout::Page`] method a page does not decide for itself to the
/// field `$field` (a page that wraps a backend). The page's own hooks are written beside the
/// macro call: `extra_defaults`, `extra_rows`, `parent_subtitle`, `parent_fields`,
/// `rows_before_actions`, `delete_parent_layout` and `delete_parent_edits`.
macro_rules! forward_page {
    ($field:ident) => {
        fn event(&self, event: &$crate::binding_pages::control_layout::Event) {
            self.$field.event(event)
        }
        fn rows_changed(&self, change: $crate::binding_pages::control_layout::RowChange) {
            self.$field.rows_changed(change)
        }
        fn step_place(&self) -> gremlin_core::profile_model::StepPlace {
            self.$field.step_place()
        }
        fn step_device(&self) -> Option<String> {
            self.$field.step_device()
        }
        fn reload_saved(&mut self) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.reload_saved()
        }
        fn device_guid(&self) -> String {
            self.$field.device_guid()
        }
        fn identifier(&self, kind: gremlin_core::event::InputType, id: i64) -> String {
            self.$field.identifier(kind, id)
        }
        fn emit_store_changed(&mut self) {
            self.$field.emit_store_changed()
        }
        fn memento(&self) -> serde_json::Value {
            self.$field.memento()
        }
        fn restore_memento(
            &mut self,
            m: &serde_json::Value,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.restore_memento(m)
        }
        fn group_names(&self) -> Vec<String> {
            self.$field.group_names()
        }
        fn ordered(&self) -> Vec<$crate::binding_pages::control_layout::Item> {
            self.$field.ordered()
        }
        fn exists(&self, identifier: &str) -> bool {
            self.$field.exists(identifier)
        }
        fn item(&self, identifier: &str) -> Option<$crate::binding_pages::control_layout::Item> {
            self.$field.item(identifier)
        }
        fn ensure_group(&mut self, name: &str) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.ensure_group(name)
        }
        fn rename_group(
            &mut self,
            old: &str,
            new: &str,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.rename_group(old, new)
        }
        fn delete_group(&mut self, name: &str) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.delete_group(name)
        }
        fn place(
            &mut self,
            identifier: &str,
            group: Option<&str>,
            before: Option<&str>,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.place(identifier, group, before)
        }
        fn move_group_before(
            &mut self,
            name: &str,
            before: Option<&str>,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.move_group_before(name, before)
        }
        fn sort_within(&mut self, how: &str) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.sort_within(how)
        }
        fn sort_groups(&mut self) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.sort_groups()
        }
        fn set_user_label(
            &mut self,
            identifier: &str,
            text: &str,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.set_user_label(identifier, text)
        }
        fn delete(&mut self, identifier: &str) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.delete(identifier)
        }
        fn set_hide_system(&mut self, identifier: &str, hide: bool) {
            self.$field.set_hide_system(identifier, hide)
        }
        fn type_order(&self) -> Vec<gremlin_core::event::InputType> {
            self.$field.type_order()
        }
        fn real_item(
            &self,
            item: &$crate::binding_pages::control_layout::Item,
            mode: &str,
        ) -> Option<$crate::binding_pages::control_layout::InputKey> {
            self.$field.real_item(item, mode)
        }
        fn matches(
            &self,
            item: &$crate::binding_pages::control_layout::Item,
            search: &str,
            type_filter: &str,
        ) -> bool {
            self.$field.matches(item, search, type_filter)
        }
        fn visible_parent(
            &self,
            filter: &$crate::binding_pages::control_layout::Filter,
            item: &$crate::binding_pages::control_layout::Item,
            extra_count: usize,
            binding_count: usize,
            mode: &str,
        ) -> bool {
            self.$field
                .visible_parent(filter, item, extra_count, binding_count, mode)
        }
        fn filtering(&self, filter: &$crate::binding_pages::control_layout::Filter) -> bool {
            self.$field.filtering(filter)
        }
        fn sort_system_label(&self) -> String {
            self.$field.sort_system_label()
        }
        fn can_remove(
            &self,
            item: &$crate::binding_pages::control_layout::Item,
            mode: &str,
        ) -> bool {
            self.$field.can_remove(item, mode)
        }
        fn selection_name(&self, item: &$crate::binding_pages::control_layout::Item) -> String {
            self.$field.selection_name(item)
        }
    };
}

/// Forwards every [`control_layout::ProfileAccess`] method to the field `$field`.
macro_rules! forward_profile {
    ($field:ident) => {
        fn has_profile(&self) -> bool {
            self.$field.has_profile()
        }
        fn editing_locked(&self) -> bool {
            self.$field.editing_locked()
        }
        fn mode_names(&self) -> Vec<String> {
            self.$field.mode_names()
        }
        fn device_bound_modes(&self) -> Vec<String> {
            self.$field.device_bound_modes()
        }
        fn find_input(
            &self,
            guid: &str,
            kind: gremlin_core::event::InputType,
            id: i64,
            mode: &str,
        ) -> Option<$crate::binding_pages::control_layout::InputKey> {
            self.$field.find_input(guid, kind, id, mode)
        }
        fn leaves(
            &self,
            real: Option<&$crate::binding_pages::control_layout::InputKey>,
        ) -> Vec<$crate::binding_pages::control_layout::Leaf> {
            self.$field.leaves(real)
        }
        fn build_facts(
            &self,
        ) -> Option<std::sync::Arc<dyn gremlin_core::usages::UsageFacts + Send + Sync>> {
            self.$field.build_facts()
        }
        fn leaves_of(
            &self,
            reals: &[Option<$crate::binding_pages::control_layout::InputKey>],
            facts: Option<&dyn gremlin_core::usages::UsageFacts>,
        ) -> Vec<Vec<$crate::binding_pages::control_layout::Leaf>> {
            self.$field.leaves_of(reals, facts)
        }
        fn details_of(
            &self,
            guid: &str,
            rows: &[(gremlin_core::event::InputType, i64)],
            mode: &str,
            facts: Option<&dyn gremlin_core::usages::UsageFacts>,
        ) -> Vec<(
            $crate::binding_pages::control_layout::InputScan,
            Vec<$crate::binding_pages::control_layout::Leaf>,
        )> {
            self.$field.details_of(guid, rows, mode, facts)
        }
        fn device_inputs(&self) -> Vec<$crate::binding_pages::control_layout::InputKey> {
            self.$field.device_inputs()
        }
        fn start_count(&self, real: &$crate::binding_pages::control_layout::InputKey) -> usize {
            self.$field.start_count(real)
        }
        fn control_text(&self, kind: gremlin_core::event::InputType, id: i64) -> String {
            self.$field.control_text(kind, id)
        }
        fn paths_of(
            &self,
            guid: &str,
            rows: &[(gremlin_core::event::InputType, i64)],
            mode: &str,
        ) -> Vec<$crate::binding_pages::control_layout::RowPicture> {
            self.$field.paths_of(guid, rows, mode)
        }
        fn offered(
            &self,
            guid: &str,
            kind: gremlin_core::event::InputType,
            id: i64,
            mode: &str,
        ) -> $crate::action_editors::offered::OfferedKinds {
            self.$field.offered(guid, kind, id, mode)
        }
        fn passed_type(
            &self,
            guid: &str,
            kind: gremlin_core::event::InputType,
            id: i64,
            mode: &str,
        ) -> gremlin_core::event::InputType {
            self.$field.passed_type(guid, kind, id, mode)
        }
        fn new_box_env(
            &self,
            guid: &str,
            kind: gremlin_core::event::InputType,
            id: i64,
            mode: &str,
            tag: &str,
        ) -> gremlin_core::profile_model::CreateEnv {
            self.$field.new_box_env(guid, kind, id, mode, tag)
        }
        fn edit_step(
            &mut self,
            place: gremlin_core::profile_model::StepPlace,
            kind: gremlin_core::profile_model::StepKind,
            label: &str,
            page: Option<gremlin_core::profile_model::PagePart>,
            edit: &mut dyn FnMut(
                &mut dyn $crate::binding_pages::control_layout::ProfileEdits,
            ) -> Result<(), gremlin_core::profile_model::Refusal>,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.edit_step(place, kind, label, page, edit)
        }
        fn push_page_step(
            &mut self,
            place: gremlin_core::profile_model::StepPlace,
            label: &str,
            part: gremlin_core::profile_model::PagePart,
            passes_lock: bool,
        ) {
            self.$field.push_page_step(place, label, part, passes_lock)
        }
        fn redraw_notice(&self) -> Option<$crate::binding_pages::page_restore::RedrawNotice> {
            self.$field.redraw_notice()
        }
        fn undo(
            &mut self,
        ) -> $crate::binding_pages::control_layout::Res<
            Option<gremlin_core::profile_model::UndoOutcome>,
        > {
            self.$field.undo()
        }
        fn redo(
            &mut self,
        ) -> $crate::binding_pages::control_layout::Res<
            Option<gremlin_core::profile_model::UndoOutcome>,
        > {
            self.$field.redo()
        }
        fn take_note(&self) -> Option<String> {
            self.$field.take_note()
        }
        fn undo_state(
            &self,
            shown_in: gremlin_core::profile_model::StepPlace,
        ) -> $crate::binding_pages::control_layout::UndoState {
            self.$field.undo_state(shown_in)
        }
        fn forget_page_steps(
            &mut self,
            place: gremlin_core::profile_model::StepPlace,
            device: Option<&str>,
        ) {
            self.$field.forget_page_steps(place, device)
        }
    };
}

/// The page backends in `crate::backends` forward their profile questions with it too.
pub(crate) use forward_profile;

pub mod control_layout; // 05 S142: the shared row model of the control pages
pub mod hardware_layout; // 05 S121-S131: the Device Bindings page
pub mod keyboard_layout; // 05 S128: the Keyboard page
pub mod keyboard_qt; // 05 S128, S131: the Keyboard page's Qt-side core (key events, pending layouts)
pub mod live_follow; // 05 S131: live tint and follow
pub mod logical_layout; // 05 S142, S131: the Logical Device page
pub mod osc_layout; // 09 S122-S164: the OSC page
pub mod page_restore; // 16 S88, B1: a place's redraw notice from the one Undo list
pub mod qt_base; // 05 S142: the pages' shared Qt side (queue, shown rows, Driver)

#[cfg(test)]
pub(crate) mod random_walk; // journey j11 on Rust: seeded random walks over the pages' row model
#[cfg(test)]
pub(crate) mod testkit; // fakes the pages' golden tests share
