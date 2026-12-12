// SPDX-License-Identifier: GPL-3.0-only

//! The binding pages' row models (stage H, screen 24, part 2): rules only, no Qt, Python's
//! models stay in place until the QML switch.

/// Forwards every [`control_layout::Page`] method a page does not decide for itself to the
/// field `$field` (a page that wraps a backend). The page's own hooks are written beside the
/// macro call: `extra_defaults`, `extra_rows`, `parent_subtitle`, `parent_fields`,
/// `rows_before_actions`, `delete_parent` and `play_link`.
macro_rules! forward_page {
    ($field:ident) => {
        fn event(&self, event: &$crate::binding_pages::control_layout::Event) {
            self.$field.event(event)
        }
        fn rows_changed(&self, change: $crate::binding_pages::control_layout::RowChange) {
            self.$field.rows_changed(change)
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
            action_count: usize,
            mode: &str,
        ) -> bool {
            self.$field
                .visible_parent(filter, item, extra_count, action_count, mode)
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
        fn undo_waits(&self, pane_open: bool) -> bool {
            self.$field.undo_waits(pane_open)
        }
        fn steps_after_profile(
            &self,
            steps: Vec<$crate::binding_pages::control_layout::Step>,
        ) -> Vec<$crate::binding_pages::control_layout::Step> {
            self.$field.steps_after_profile(steps)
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
        fn create_input(
            &mut self,
            guid: &str,
            kind: gremlin_core::event::InputType,
            id: i64,
            mode: &str,
        ) -> Option<$crate::binding_pages::control_layout::InputKey> {
            self.$field.create_input(guid, kind, id, mode)
        }
        fn sequences(
            &self,
            real: Option<&$crate::binding_pages::control_layout::InputKey>,
        ) -> Vec<(usize, String, String)> {
            self.$field.sequences(real)
        }
        fn leaves(
            &self,
            real: Option<&$crate::binding_pages::control_layout::InputKey>,
        ) -> Vec<$crate::binding_pages::control_layout::Leaf> {
            self.$field.leaves(real)
        }
        fn scan(
            &self,
            real: Option<&$crate::binding_pages::control_layout::InputKey>,
        ) -> $crate::binding_pages::control_layout::InputScan {
            self.$field.scan(real)
        }
        fn sequence_count(&self, real: &$crate::binding_pages::control_layout::InputKey) -> usize {
            self.$field.sequence_count(real)
        }
        fn snapshot(
            &self,
            real: &$crate::binding_pages::control_layout::InputKey,
        ) -> Option<serde_json::Value> {
            self.$field.snapshot(real)
        }
        fn restore_input(
            &mut self,
            key: &$crate::binding_pages::control_layout::InputKey,
            side: &Option<serde_json::Value>,
            check_only: bool,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.restore_input(key, side, check_only)
        }
        fn remove_binding(
            &mut self,
            real: &$crate::binding_pages::control_layout::InputKey,
            index: usize,
        ) -> $crate::binding_pages::control_layout::Res<()> {
            self.$field.remove_binding(real, index)
        }
        fn device_inputs(&self) -> Vec<$crate::binding_pages::control_layout::InputKey> {
            self.$field.device_inputs()
        }
        fn drop_inputs(&mut self, keys: &[$crate::binding_pages::control_layout::InputKey]) {
            self.$field.drop_inputs(keys)
        }
        fn draft_open(
            &mut self,
            real: Option<&$crate::binding_pages::control_layout::InputKey>,
            seq: Option<usize>,
            key: &$crate::binding_pages::control_layout::InputKey,
            blank: bool,
        ) -> $crate::binding_pages::control_layout::Res<
            $crate::binding_pages::control_layout::DraftInfo,
        > {
            self.$field.draft_open(real, seq, key, blank)
        }
        fn draft_reopen(
            &mut self,
            real: &$crate::binding_pages::control_layout::InputKey,
            only: Option<usize>,
        ) -> $crate::binding_pages::control_layout::Res<
            $crate::binding_pages::control_layout::DraftInfo,
        > {
            self.$field.draft_reopen(real, only)
        }
        fn draft_state(&self) -> Option<(usize, String)> {
            self.$field.draft_state()
        }
        fn draft_commit(
            &mut self,
            real: &$crate::binding_pages::control_layout::InputKey,
            place: Option<i64>,
        ) -> $crate::binding_pages::control_layout::Res<i64> {
            self.$field.draft_commit(real, place)
        }
        fn draft_discard(&mut self) {
            self.$field.draft_discard()
        }
    };
}

// The forward for a page whose profile questions are another object's (tests of the pages over
// `backends::layout_profile`).
#[cfg(test)]
pub(crate) use forward_profile;

pub mod control_layout; // 05 S142: the shared row model of the control pages
pub mod hardware_layout; // 05 S121-S131: the Device Bindings page
#[cfg(feature = "pyext")]
pub mod hardware_python; // 05 S142: the Device Bindings page's Python side; TEMP (TMP-27): removed at J3 (the switch)
pub mod keyboard_layout; // 05 S128: the Keyboard page
#[cfg(feature = "pyext")]
pub(crate) mod keyboard_python; // 05 S128: the Keyboard page's Python backend
pub mod keyboard_qt; // 05 S128, S131: the Keyboard page's Qt-side core (key events, pending layouts)
pub mod live_follow; // 05 S131: live tint and follow
pub mod logical_layout; // 05 S142, S131: the Logical Device page
#[cfg(feature = "pyext")]
pub(crate) mod logical_python; // 05 S131: the Logical Device page over Python (H24 part b)
pub mod osc_layout; // 09 S122-S164: the OSC page
#[cfg(feature = "pyext")]
pub mod osc_python; // 09 S122-S164: the OSC page's Python side
pub mod qt_base; // 05 S142: the pages' shared Qt side (queue, shown rows, Driver)

#[cfg(test)]
pub(crate) mod random_walk; // journey j11 on Rust: seeded random walks over the pages' row model
#[cfg(test)]
pub(crate) mod testkit; // fakes the pages' golden tests share
