// SPDX-License-Identifier: GPL-3.0-only

//! The traits a page implements and uses: [`ProfileAccess`] (the profile questions the rows ask,
//! the rows' small paths and the one Undo list), [`ProfileEdits`] (the profile edits a page makes
//! inside one Undo step) and [`Page`] (the layout store, the hooks a page overrides and where
//! events go). Inside an [`ProfileAccess::edit_step`] closure a page calls only
//! [`ProfileEdits`], never [`ProfileAccess`]: the profile's lock is held there.

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::{CreateEnv, PagePart, Refusal, StepKind, StepPlace, UndoOutcome};
use gremlin_core::usages::UsageFacts;
use serde_json::Value;

use super::events::{Event, RowChange};
use super::filter::{default_filtering, default_matches, Filter};
use super::rows::{count_text, InputKey, InputScan, Item, Leaf, Res, Row, TYPE_ORDER};
use super::rows_build::counts;
use crate::action_editors::offered::OfferedKinds; // FORMS-A, merged in batch 8
use crate::binding_pages::page_restore::RedrawNotice;

/// What the rows ask of the open profile, and the one Undo list (3.5; 16 S88-S91). One owner
/// for every page: the layout profile backend.
pub trait ProfileAccess {
    // --- The profile (unchanged).
    fn has_profile(&self) -> bool;
    fn editing_locked(&self) -> bool;
    fn mode_names(&self) -> Vec<String>;
    /// The modes where the device has an input with bindings.
    fn device_bound_modes(&self) -> Vec<String>;
    /// The input of this control in `mode`, if the profile has it.
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey>;
    /// The input's leaves (each action's tag, label and target).
    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf>;
    /// The program's facts a build of the rows asks through one
    /// [`gremlin_core::usages::AskOnce`] (made at the top of the build and passed to
    /// [`ProfileAccess::details_of`]); `None` (the default): the page asks no facts.
    fn build_facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        None
    }
    /// [`ProfileAccess::leaves`] of every row of a build, in `reals`' order: the profile's
    /// connections are walked once for all of them, not once per row. `facts` are the build's one
    /// set of answers (`None`: the profile asks its own). The default asks each.
    fn leaves_of(
        &self,
        reals: &[Option<InputKey>],
        _facts: Option<&dyn UsageFacts>,
    ) -> Vec<Vec<Leaf>> {
        reals
            .iter()
            .map(|real| self.leaves(real.as_ref()))
            .collect()
    }
    /// Each row's scan (what its bindings use and lack, over the build's answers `facts`; `None`:
    /// the program's own) and leaves in `mode`, in `rows`' order, under one lock: one walk of the
    /// profile's connections for every row of a build, not one per row (as
    /// [`ProfileAccess::paths_of`]).
    fn details_of(
        &self,
        guid: &str,
        rows: &[(InputType, i64)],
        mode: &str,
        facts: Option<&dyn UsageFacts>,
    ) -> Vec<(InputScan, Vec<Leaf>)>;
    /// The device's inputs in the profile.
    fn device_inputs(&self) -> Vec<InputKey>;
    /// The input's bindings: its starts in its mode (3.1). Was `sequence_count`.
    fn start_count(&self, real: &InputKey) -> usize;

    // --- The rows' paths and the row calls (16 S116-S122, S134, S135; 3.16).
    /// R5's control text: the `control` of Main.openBindingFlowEditor and the Setup rows.
    fn control_text(&self, kind: InputType, id: i64) -> String;
    /// Each row's small paths and hover picture in `mode`, in `rows`' order, under one lock: one
    /// SummaryView, one FlowGraph, the gates' facts and R8's state taken once before the lock (D5).
    fn paths_of(&self, guid: &str, rows: &[(InputType, i64)], mode: &str) -> Vec<RowPicture>;
    /// The kinds the row's Insert offers: for what the control's first binding passes (its Treat
    /// as), else the control's own type; the person's order and hiding (16 S134, S135).
    /// `RustEditorBackend::offered` (R7).
    fn offered(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> OfferedKinds;
    /// What the control passes in `mode`: its first binding's Treat as, else the control's own
    /// type (`kind`, the default). What `offered` and `new_box_env` read, and the row drop's
    /// Fits check (`rowInput`, 16 S146).
    fn passed_type(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> InputType {
        let _ = (guid, id, mode);
        kind
    }
    /// What the row's Insert of `tag` reads from the program, for the input type `offered` uses
    /// (`RustEditorBackend::new_box_env`); taken before the step's lock (R7).
    fn new_box_env(&self, guid: &str, kind: InputType, id: i64, mode: &str, tag: &str)
        -> CreateEnv;

    // --- The one Undo list (3.5; 16 S88-S91).
    /// One step: `edit` inside `record_step` (page None) or W2-CORE's `record_step_with_page`. A
    /// Refusal is `Err(PageError::Refused(sentence))`. The backend announces the change once the
    /// lock is let go (R6).
    fn edit_step(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        page: Option<PagePart>,
        edit: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>,
    ) -> Res<()>;
    /// A page's own layout step (groups, order, names; OSC's address, settings, feedback rows with
    /// passes_lock).
    fn push_page_step(&mut self, place: StepPlace, label: &str, part: PagePart, passes_lock: bool);
    /// The place's redraw notice (B1). The long-lived backend registered the place's restore
    /// once (the real `set_page_restore(place, Some(restore))`); that restore writes the layout
    /// into the backend's saved layout and calls [`RedrawNotice::notify`]. A loaded page listens.
    /// `None`: no backend restores this place.
    fn redraw_notice(&self) -> Option<RedrawNotice> {
        None
    }
    fn undo(&mut self) -> Res<Option<UndoOutcome>>;
    fn redo(&mut self) -> Res<Option<UndoOutcome>>;
    /// What the last Redo had to change on its way (an insert's made input that came back under another
    /// label, "Button 3 was taken, so the input came back as Button 4."), once; the same
    /// `FlowInsertWorld::take_note` the Binding Flow Editor reads. The engine shows it in the status bar after a
    /// Redo. `None` (the default): no note.
    fn take_note(&self) -> Option<String> {
        None
    }
    /// can_binding_undo/redo, binding_undo_label_in/redo_label_in(shown_in),
    /// last_change_in(shown_in).
    fn undo_state(&self, shown_in: StepPlace) -> UndoState;
    /// Discard and a page file read again (06 S83; 09 S131): the place's page steps of `device`
    /// (its page part's `device`), or of the whole place for `None` (W2-CORE).
    fn forget_page_steps(&mut self, place: StepPlace, device: Option<&str>);
}

/// The profile edits a page makes inside one step, in page-level keys (the backend converts,
/// `core_id`).
pub trait ProfileEdits {
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey>;
    fn start_count(&self, real: &InputKey) -> usize;
    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Result<InputKey, Refusal>;
    fn drop_inputs(&mut self, keys: &[InputKey]) -> Result<(), Refusal>;
    /// The device's inputs of this control in every mode, with their starts (09 S26).
    fn drop_control(&mut self, guid: &str, kind: InputType, id: i64) -> Result<(), Refusal>;
    /// Delete actions… (05 S48): every start of the input in its mode, with the boxes only they
    /// reach.
    fn remove_starts(&mut self, real: &InputKey) -> Result<usize, Refusal>;
    /// Insert (16 S134): the input (made if missing), its first start (made if none), then
    /// `add_box_after(start, "out", tag, env)` connected last, then
    /// `RustEditorBackend::start_new_box` (L5). The new box's id.
    fn insert_item(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
        tag: &str,
        env: &CreateEnv,
    ) -> Result<String, Refusal>;
    /// The Map to Logical Device boxes that write this Logical Device control (its Delete; was
    /// detach_links).
    fn detach_logical_links(&mut self, kind: InputType, id: i64) -> Result<(), Refusal>;
    /// Assign Hardware on (2.14 Q7, 16 S134's rule): for each record, a Map to Logical Device box
    /// connected from the hardware control's first binding after its other connections, the
    /// binding made when there is none. Every control of one gesture in one call, inside the
    /// gesture's one edit_step. A control already linked in the record's mode is left as it is.
    /// `env`: the new boxes' facts, read before the profile's lock (R7, `new_box_env`).
    fn add_logical_link(&mut self, records: &[Value], env: &CreateEnv) -> Result<(), Refusal>;
    /// Assign Hardware off: each record's Map to Logical Device box and its connections go; the
    /// boxes after it stay (16 S9). Every control of one gesture in one call, inside the same
    /// edit_step. `env` as `add_logical_link`'s, so the two calls are alike.
    fn remove_logical_link(&mut self, records: &[Value], env: &CreateEnv) -> Result<(), Refusal>;
}

/// One row's `paths` (RowPaths, 3.9) and `hover` (D5) roles.
#[derive(Debug, Clone, PartialEq)]
pub struct RowPicture {
    pub paths: Value,
    pub hover: Value,
}

/// The one Undo list as a page shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UndoState {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
    /// "Last change: …" or "Undone: …".
    pub last_change: Option<String>,
    /// A settings dialog is open (`ProfileModel::settings_open`, 05 S36): why Undo and Redo
    /// are greyed when the profile isn't running.
    pub settings_open: bool,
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
    /// The place this page's steps carry (DeviceBindings, Keyboard, LogicalDevice, Osc).
    fn step_place(&self) -> StepPlace;
    /// The device a page step's layout belongs to (its `PagePart.device`): Device Bindings'
    /// shown device; `None` (the default): the whole place (one device per place).
    fn step_device(&self) -> Option<String> {
        None
    }
    /// Reads the layout store again from the backend's saved layout (B1): after an Undo or Redo,
    /// and on the redraw notice. The default: the store is the backend's itself (Logical Device).
    fn reload_saved(&mut self) -> Res<()> {
        Ok(())
    }
    /// Why the page's layout can't be changed now (every layout step is refused with it, and
    /// the controls show it greyed); `None` (the default): it can be.
    fn layout_refusal(&self) -> Option<String> {
        None
    }
    fn device_guid(&self) -> String;
    fn identifier(&self, kind: InputType, input_id: i64) -> String;
    /// `_emit_store_changed`: tell the program the store changed. The engine holds
    /// [`ControlLayout::writing`](super::ControlLayout::writing) around the call.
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
    /// The rows under a parent before its page rows (Logical Device: the writers after the
    /// first).
    fn rows_before_actions(&mut self, _item: &Item, extra: &[Row]) -> Vec<Row> {
        extra.to_vec()
    }
    /// The rows under a parent after those (the OSC page's feedback rows).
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
    /// Rows a page adds to a parent's `childCount` besides the rows before (the OSC page's
    /// feedback rows).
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
    /// `binding_count`: the parent's bindings in the shown mode (the "No bindings in this mode"
    /// filter, 16 S123).
    fn visible_parent(
        &self,
        filter: &Filter,
        item: &Item,
        extra_count: usize,
        binding_count: usize,
        _mode: &str,
    ) -> bool {
        if filter.ungrouped_only && !item.group_str().is_empty() {
            return false;
        }
        if filter.no_writer && extra_count > 0 {
            return false;
        }
        if filter.no_actions && binding_count > 0 {
            return false;
        }
        self.matches(item, &filter.search, &filter.type_filter)
    }
    fn filtering(&self, filter: &Filter) -> bool {
        default_filtering(filter)
    }
    /// Runs at the start of every rebuild (Device Bindings: the Output choices), with the build's
    /// one set of answers `facts` (`None`: the page asks no facts).
    fn before_rebuild(&mut self, _mode: &str, _facts: Option<&dyn UsageFacts>) {}
    /// Runs after a rebuild's signals (Device Bindings: `filtersChanged`).
    fn after_rebuild(&mut self) {}
    fn sort_system_label(&self) -> String {
        "Sort by System Name".into()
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
    /// Deleting a parent row: the layout part, applied before the step (its memento after is the
    /// page part).
    fn delete_parent_layout(&mut self, item: &Item, _mode: &str) -> Res<()> {
        self.delete(&item.identifier)
    }
    /// Its profile part, inside the same step.
    fn delete_parent_edits(
        &self,
        item: &Item,
        _mode: &str,
        edits: &mut dyn ProfileEdits,
    ) -> Result<(), Refusal> {
        edits.drop_control(&self.device_guid(), item.kind, item.id)
    }
}
