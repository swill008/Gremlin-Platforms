// SPDX-License-Identifier: GPL-3.0-only

//! [`ControlLayout`]'s state, its accessors and the signals it takes from the rest of the program
//! (a mode renamed or deleted, the profile changed, reloaded or edited elsewhere).

use gremlin_core::profile_model::modes::rename_mode_in_copy;
use serde_json::{json, Value};

use super::events::{Event, RowChange, Step};
use super::filter::Filter;
use super::rows::{InputKey, InputScan, Item, Leaf, Row, ROLES, USER_ROLE};
use super::traits::Page;

/// Python's `_pane_*` fields.
#[derive(Debug, Clone, Default)]
pub(super) struct Pane {
    /// A draft is open (`_pane_draft is not None`).
    pub(super) draft: bool,
    /// The shadow input's mode (`_pane_shadow.mode`); `None`: no shadow.
    pub(super) shadow_mode: Option<String>,
    pub(super) real: Option<InputKey>,
    pub(super) seq: i64,
    pub(super) key: String,
    pub(super) base: String,
    pub(super) whole: bool,
    pub(super) new: bool,
    pub(super) model: bool,
}

impl Pane {
    fn empty() -> Self {
        Self {
            seq: -1,
            ..Self::default()
        }
    }
}

/// The rules of a control page's row model.
pub struct ControlLayout<P: Page> {
    pub page: P,
    pub(super) mode: String,
    pub(super) rows: Vec<Row>,
    pub(super) filter: Filter,
    pub(super) selected: Vec<String>,
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    pub(super) just_undid: bool,
    pub(super) writing: bool,
    pub(super) pane: Pane,
    /// How many steps were ever pushed (a push is told from "the same top step" by it).
    pub(super) pushed: u64,
}

pub(super) type Entry = (Item, Vec<Row>, Vec<Row>, Details);

/// One parent row's roles from the profile (`_parent_details`).
#[derive(Debug, Clone)]
pub(super) struct Details {
    pub(super) scan: InputScan,
    pub(super) leaves: Vec<Leaf>,
    pub(super) cant_send: String,
    pub(super) binding_count: i64,
    pub(super) binding_targets: Vec<String>,
    pub(super) action_types: Vec<String>,
    pub(super) output_not_found: bool,
    pub(super) other_modes: Vec<String>,
    pub(super) has_condition: bool,
    pub(super) custom_name: bool,
}

/// The Change Mode actions in a step's kept input follow a renamed mode (04 S44).
fn rename_in_kept_input(side: Option<&mut Value>, old: &str, new: &str) {
    let actions = side
        .and_then(|s| s.get_mut("actions"))
        .and_then(Value::as_array_mut);
    for action in actions.into_iter().flatten() {
        if let Some(text) = action
            .as_str()
            .and_then(|a| rename_mode_in_copy(a, old, new))
        {
            *action = Value::String(text);
        }
    }
}

impl<P: Page> ControlLayout<P> {
    /// The base does not rebuild when made: the page connects its signals, then calls
    /// [`Self::rebuild`].
    pub fn new(page: P) -> Self {
        Self {
            page,
            mode: "Default".into(),
            rows: Vec::new(),
            filter: Filter::default(),
            selected: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            just_undid: false,
            writing: false,
            pane: Pane::empty(),
            pushed: 0,
        }
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    /// The page's role names after the base ones, in role-id order.
    pub fn role_names(&self) -> Vec<String> {
        ROLES
            .iter()
            .map(|s| (*s).to_owned())
            .chain(self.page.extra_defaults().into_iter().map(|(n, _)| n))
            .collect()
    }
    /// True while the engine itself changes the store: a "changed elsewhere" notice then
    /// does nothing (`_writing`).
    pub fn writing(&self) -> bool {
        self.writing
    }
    pub fn filter(&self) -> &Filter {
        &self.filter
    }
    pub fn selected(&self) -> &[String] {
        &self.selected
    }
    /// `_pane_key`.
    pub fn pane_key(&self) -> &str {
        &self.pane.key
    }
    /// `_pane_shadow.mode` while a draft is open.
    pub fn pane_shadow_mode(&self) -> Option<&str> {
        self.pane.shadow_mode.as_deref()
    }
    /// `self._selected = []`, no signal.
    pub fn reset_selection(&mut self) {
        self.selected.clear();
    }
    pub fn has_pane_model(&self) -> bool {
        self.pane.model
    }
    pub fn undo_depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
    /// How many steps were ever pushed ("the top step is a new one" is a change of this).
    pub fn pushed(&self) -> u64 {
        self.pushed
    }
    /// The top Undo (or Redo) step's `feedbackOnly` mark.
    pub fn top_feedback_only(&self, redo: bool) -> bool {
        let steps = if redo { &self.redo } else { &self.undo };
        steps.last().is_some_and(|s| s.feedback_only)
    }
    /// Marks the top Undo step `feedbackOnly`.
    pub fn mark_top_feedback_only(&mut self) {
        if let Some(step) = self.undo.last_mut() {
            step.feedback_only = true;
        }
    }
    /// Changes one shown row in place and sends the one-row change (the OSC page's `_on_live`:
    /// `self._rows[index].update(...)` then `dataChanged`).
    pub fn update_row(&mut self, index: usize, roles: &[&str], change: impl FnOnce(&mut Row)) {
        let names = self.role_names();
        let ids: Vec<i32> = roles
            .iter()
            .filter_map(|r| names.iter().position(|n| n == r))
            .map(|i| USER_ROLE + 1 + i as i32)
            .collect();
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        change(row);
        let rows = vec![row.clone()];
        self.page.rows_changed(RowChange::Changed {
            first: index,
            rows,
            roles: ids,
        });
    }
    /// A step the page made outside `apply` (the OSC page's `_on_external`: an edit made in a
    /// window): pushed like `apply`'s, the Redo steps dropped.
    pub fn push_external_step(&mut self, before: Value, after: Value, label: &str) {
        self.undo.push(Step {
            before,
            after,
            links: Vec::new(),
            label: label.to_owned(),
            feedback_only: false,
        });
        self.pushed += 1;
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.just_undid = false;
    }
    /// The Undo and Redo steps as the Python tests read `_undo` and `_redo`:
    /// `{label, links}` (the links' count), oldest first.
    pub fn step_summaries(&self) -> (Vec<Value>, Vec<Value>) {
        let one = |s: &Step| json!({"label": s.label, "links": s.links.len()});
        (
            self.undo.iter().map(one).collect(),
            self.redo.iter().map(one).collect(),
        )
    }
    /// The Undo and Redo steps, oldest first (the test helper reads their labels and links).
    pub fn steps(&self) -> (&[Step], &[Step]) {
        (&self.undo, &self.redo)
    }
    /// `_pane_whole`: the open draft holds the whole input.
    pub fn pane_whole(&self) -> bool {
        self.pane.whole
    }

    pub(super) fn emit(&mut self, event: Event) {
        self.page.event(&event);
    }

    pub(super) fn new_row(&self) -> Row {
        Row::new(&self.page.extra_defaults())
    }

    pub(super) fn guid(&self) -> String {
        self.page.device_guid()
    }

    // --- Signals from the rest of the program.

    /// `_on_mode_renamed`.
    pub fn on_mode_renamed(&mut self, old: &str, new: &str) {
        for step in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            for link in &mut step.links {
                if let Some(key) = link.key.as_mut().filter(|k| k.mode == old) {
                    new.clone_into(&mut key.mode);
                }
                if link.mode.as_deref() == Some(old) {
                    link.mode = Some(new.to_owned());
                }
                for side in [&mut link.before, &mut link.after] {
                    rename_in_kept_input(side.as_mut(), old, new);
                }
            }
        }
        if self.pane.shadow_mode.as_deref() == Some(old) {
            self.pane.shadow_mode = Some(new.to_owned());
        }
    }

    /// `_on_mode_deleted`.
    pub fn on_mode_deleted(&mut self, name: &str) {
        if !self.undo.is_empty() || !self.redo.is_empty() {
            self.undo.clear();
            self.redo.clear();
            self.emit(Event::RevisionChanged);
        }
        if self.pane.shadow_mode.as_deref() == Some(name) {
            self.end_pane();
            self.emit(Event::PaneLost);
            self.emit(Event::Notify(
                "Action Editor Closed".into(),
                format!("The mode {name} was deleted, so its action editor closed."),
            ));
        }
    }

    /// `_on_profile` (profileChanged).
    pub fn on_profile(&mut self) {
        let undo = std::mem::take(&mut self.undo);
        self.undo = self.page.steps_after_profile(undo);
        let redo = std::mem::take(&mut self.redo);
        self.redo = self.page.steps_after_profile(redo);
        self.on_external();
    }

    pub fn drop_steps(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.just_undid = false;
        self.emit(Event::RevisionChanged);
    }

    /// `_on_reloaded`.
    pub fn on_reloaded(&mut self) {
        self.drop_steps();
        self.rebuild();
    }

    /// `_on_external`.
    pub fn on_external(&mut self) {
        if self.writing {
            return;
        }
        self.rebuild();
    }

    /// `_on_cant_send` (cantSendChanged).
    pub fn on_cant_send(&mut self) {
        self.rebuild();
    }

    pub(super) fn changed(&mut self) {
        self.writing = true;
        self.page.emit_store_changed();
        self.writing = false;
        self.rebuild();
    }
}
