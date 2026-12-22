// SPDX-License-Identifier: GPL-3.0-only

//! The two traits a page implements: [`ProfileAccess`] (the profile questions the rows ask) and
//! [`Page`] (the layout store, the hooks a page overrides and where events go).

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::usages::UsageFacts;
use serde_json::Value;

use super::events::{DraftInfo, Event, Link, RowChange, Step};
use super::filter::{default_filtering, default_matches, Filter};
use super::rows::{count_text, InputKey, InputScan, Item, Leaf, Res, Row, TYPE_ORDER};
use super::rows_build::{counts, default_child_rows, take_own_items};

/// What the rows ask of the open profile (read through
/// `shared_state.current_profile`): inputs by mode, their actions, copies for Undo, and the
/// pane's draft. One owner for every page.
pub trait ProfileAccess {
    // --- The profile.
    fn has_profile(&self) -> bool;
    fn editing_locked(&self) -> bool;
    fn mode_names(&self) -> Vec<String>;
    /// The modes where the device has an input with actions
    /// (`{item.mode for item in profile.inputs[guid] if item.action_sequences}`).
    fn device_bound_modes(&self) -> Vec<String>;
    /// `profile.get_input_item(guid, kind, id, mode, create_if_missing=False)`.
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey>;
    /// The same with `create_if_missing=True`.
    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Option<InputKey>;
    /// `sequences_for_item(real)`: `(index, type label, destination)`; empty for `None`.
    fn sequences(&self, real: Option<&InputKey>) -> Vec<(usize, String, String)>;
    /// `item_leaves(real)`.
    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf>;
    /// `input_scan(real)`.
    fn scan(&self, real: Option<&InputKey>) -> InputScan;
    /// The program's facts a build of the rows asks through one
    /// [`gremlin_core::usages::AskOnce`] (made at the top of the build and passed to every
    /// [`ProfileAccess::scan_in`]); `None` (the default): the page asks no facts.
    fn build_facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        None
    }
    /// [`ProfileAccess::scan`] over one build's answers `facts`, so a question is asked once for
    /// the whole build, not once per row. The default ignores them.
    fn scan_in(&self, real: Option<&InputKey>, facts: &dyn UsageFacts) -> InputScan {
        let _ = facts;
        self.scan(real)
    }
    /// `len(real.action_sequences)`.
    fn sequence_count(&self, real: &InputKey) -> usize;
    /// `profile.library.snapshot(item, keep_empty=True)`: `None` only for an input that is not in
    /// the profile; an input with no actions has a snapshot of no actions, so a restore of it
    /// (Redo of the Delete of its last action) keeps the input (KBD-REDO-LAST-ACTION).
    fn snapshot(&self, real: &InputKey) -> Option<Value>;
    /// `profile.library.restore(key, side, check_only=...)`; `ProfileError` is the kind a
    /// damaged copy raises.
    fn restore_input(&mut self, key: &InputKey, side: &Option<Value>, check_only: bool) -> Res<()>;
    /// `real.remove_item_binding(binding)` then `library.release([binding.root_action])`.
    fn remove_binding(&mut self, real: &InputKey, index: usize) -> Res<()>;
    /// The device's inputs in the profile (`profile.inputs.get(guid, [])`).
    fn device_inputs(&self) -> Vec<InputKey>;
    /// `profile.drop_inputs(guid, doomed)`.
    fn drop_inputs(&mut self, keys: &[InputKey]);

    // --- The pane's draft (one at a time).
    /// `profile.library.draft(real, seq, key=..., blank=...)`.
    fn draft_open(
        &mut self,
        real: Option<&InputKey>,
        seq: Option<usize>,
        key: &InputKey,
        blank: bool,
    ) -> Res<DraftInfo>;
    /// `library.draft(real, only_index)` over what OK just wrote.
    fn draft_reopen(&mut self, real: &InputKey, only: Option<usize>) -> Res<DraftInfo>;
    /// The open draft's sequences and fingerprint right now.
    fn draft_state(&self) -> Option<(usize, String)>;
    /// `library.commit(draft, real, where)`; kind `DraftOutdated` when the input changed.
    fn draft_commit(&mut self, real: &InputKey, place: Option<i64>) -> Res<i64>;
    /// `library.discard(draft)`.
    fn draft_discard(&mut self);
}

/// The page: its layout store and its hooks (the profile questions are [`ProfileAccess`]).
pub trait Page: ProfileAccess {
    // The signals of the engine, in order.
    fn event(&self, event: &Event);

    /// The shown rows changed (the engine's one row hook). The default sends the row event
    /// alone through [`Page::event`] (the golden tests' fake pages); a Qt page queues the change
    /// with its rows.
    fn rows_changed(&self, change: RowChange) {
        self.event(&change.event());
    }

    // --- Required hooks.
    fn device_guid(&self) -> String;
    fn identifier(&self, kind: InputType, input_id: i64) -> String;
    /// `_emit_store_changed`: tell the program the store changed. The engine holds
    /// [`ControlLayout::writing`] around the call.
    fn emit_store_changed(&mut self);

    // --- The layout store.
    fn memento(&self) -> Value;
    fn restore_memento(&mut self, memento: &Value) -> Res<()>;
    fn group_names(&self) -> Vec<String>;
    fn ordered(&self) -> Vec<Item>;
    fn exists(&self, identifier: &str) -> bool;
    fn item(&self, identifier: &str) -> Option<Item>;
    fn ensure_group(&mut self, name: &str) -> Res<()>;
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()>;
    fn delete_group(&mut self, name: &str) -> Res<()>;
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()>;
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()>;
    /// `"system"` or `"user"`.
    fn sort_within(&mut self, how: &str) -> Res<()>;
    fn sort_groups(&mut self) -> Res<()>;
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()>;
    fn delete(&mut self, identifier: &str) -> Res<()>;
    /// `setattr(item, "hide_system", hide)`; only called for items that have the attribute.
    fn set_hide_system(&mut self, identifier: &str, hide: bool);

    // --- Optional hooks (with defaults).
    fn type_order(&self) -> Vec<InputType> {
        TYPE_ORDER.to_vec()
    }
    /// The page's own roles and their defaults (Logical: `EXTRA_DEFAULTS`).
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        Vec::new()
    }
    /// `mode` is the shown mode.
    fn extra_rows(&mut self, _item: &Item, _base: &Row, _mode: &str) -> Vec<Row> {
        Vec::new()
    }
    fn parent_title(&self, item: &Item) -> String {
        item.row_title.clone()
    }
    fn parent_subtitle(&self, _item: &Item, _extra: &[Row], _mode: &str) -> String {
        String::new()
    }
    fn parent_fields(&mut self, _item: &Item, _extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
        Vec::new()
    }
    fn rows_before_actions(&mut self, _item: &Item, extra: &[Row]) -> Vec<Row> {
        extra.to_vec()
    }
    fn rows_after_actions(&mut self, _item: &Item, _extra: &[Row]) -> Vec<Row> {
        Vec::new()
    }
    fn rows_at_end(&mut self, _base: &Row) -> Vec<Row> {
        Vec::new()
    }
    /// [`Page::rows_at_end`] with the filter in force (the OSC page's bottom group follows it).
    fn rows_at_end_filtered(&mut self, base: &Row, _filter: &Filter) -> Vec<Row> {
        self.rows_at_end(base)
    }
    /// Child rows a page adds to a parent's `childCount` besides its actions (the OSC page's
    /// feedback rows, the `_row` override).
    fn extra_child_count(&self, _item: &Item) -> i64 {
        0
    }
    /// The profile's input behind a parent row in `mode` (`_real_item` with the
    /// shown mode set to `mode`).
    fn real_item(&self, item: &Item, mode: &str) -> Option<InputKey> {
        if !self.has_profile() {
            return None;
        }
        self.find_input(&self.device_guid(), item.kind, item.id, mode)
    }
    fn matches(&self, item: &Item, search: &str, type_filter: &str) -> bool {
        default_matches(item, search, type_filter)
    }
    fn visible_parent(
        &self,
        filter: &Filter,
        item: &Item,
        extra_count: usize,
        action_count: usize,
        _mode: &str,
    ) -> bool {
        if filter.ungrouped_only && !item.group_str().is_empty() {
            return false;
        }
        if filter.no_writer && extra_count > 0 {
            return false;
        }
        if filter.no_actions && action_count > 0 {
            return false;
        }
        self.matches(item, &filter.search, &filter.type_filter)
    }
    fn filtering(&self, filter: &Filter) -> bool {
        default_filtering(filter)
    }
    /// The child rows of a parent in the shown mode (`_child_rows`).
    fn child_rows(&self, item: &Item, mode: &str) -> Vec<Row> {
        default_child_rows(self, item, mode)
    }
    /// Runs at the start of every rebuild (Device Bindings: the Output choices).
    fn before_rebuild(&mut self, _mode: &str) {}
    /// Runs after a rebuild's signals (Device Bindings: `filtersChanged`).
    fn after_rebuild(&mut self) {}
    /// Tells the other views an Undo step's input links changed (Device Bindings).
    fn announce(&mut self, _links: &[Link]) {}
    fn sort_system_label(&self) -> String {
        "Sort by System Name".into()
    }
    /// True while the page lets an edit through a running profile (the OSC page's feedback
    /// steps, `_refused` returning False).
    fn edit_lock_bypassed(&self) -> bool {
        false
    }
    /// A group row's text under its name, over the parents it shows (`_counts` and
    /// `count_text`; the Keyboard page says "N keys").
    fn group_subtitle(&self, items: &[&Item]) -> String {
        let (b, a, h) = counts(items);
        count_text(b, a, h)
    }
    /// A group's line in the `groups` property, over all its members (every type that is not a
    /// button or axis counts as a hat).
    fn group_summary(&self, items: &[&Item]) -> String {
        let mut c = [0_i64; 3];
        for item in items {
            c[match item.kind {
                InputType::JoystickButton => 0,
                InputType::JoystickAxis => 1,
                _ => 2,
            }] += 1;
        }
        count_text(c[0], c[1], c[2])
    }
    fn can_remove(&self, _item: &Item, _mode: &str) -> bool {
        true
    }
    fn selection_name(&self, item: &Item) -> String {
        item.system_name.clone()
    }
    /// True while Undo and Redo must wait (Device Bindings: an action open in the pane).
    fn undo_waits(&self, _pane_open: bool) -> bool {
        false
    }
    /// Plays a page's own link record (`op` other than `"input"`).
    fn play_link(&mut self, _link: &Link, _forward: bool) -> Res<()> {
        Ok(())
    }
    /// `_steps_after_profile`: the store part of each step stays (the store is shared by every
    /// profile), links go, a step with nothing left goes too.
    fn steps_after_profile(&self, steps: Vec<Step>) -> Vec<Step> {
        steps
            .into_iter()
            .filter(|s| s.before != s.after)
            .map(|mut s| {
                s.links.clear();
                s
            })
            .collect()
    }
    /// `_delete_parent`: takes the page's own inputs (Undo copies), deletes the store entry.
    fn delete_parent(&mut self, item: &Item, _mode: &str) -> Res<Vec<Link>> {
        let links = take_own_items(self, item.kind, item.id);
        self.delete(&item.identifier)?;
        Ok(links)
    }
}
