// SPDX-License-Identifier: GPL-3.0-only

//! [`ControlLayout`]'s state, its accessors and the signals it takes from the rest of the program
//! (a mode renamed or deleted, the profile changed, reloaded or edited elsewhere). The Undo steps
//! are the open profile's one list (3.5); the engine holds only its page's restore mailbox (D3).

use std::sync::Arc;

use super::events::{Event, RowChange};
use super::filter::Filter;
use super::rows::{InputScan, Item, Leaf, Row, ROLES, USER_ROLE};
use super::traits::Page;
use crate::binding_pages::page_restore::RestoreMailbox;

/// The rules of a control page's row model.
pub struct ControlLayout<P: Page> {
    pub page: P,
    pub(super) mode: String,
    pub(super) rows: Vec<Row>,
    pub(super) filter: Filter,
    pub(super) selected: Vec<String>,
    pub(super) writing: bool,
    /// Where the profile's one Undo list hands this page's layout back (D3).
    pub(super) mailbox: Arc<RestoreMailbox>,
}

/// A shown parent: its item, the page's own rows for it and its details.
pub(super) type Entry = (Item, Vec<Row>, Details);

/// One parent row's roles from the profile (`_parent_details`).
#[derive(Debug, Clone)]
pub(super) struct Details {
    pub(super) scan: InputScan,
    pub(super) leaves: Vec<Leaf>,
    pub(super) binding_count: i64,
    /// The input's bindings in the shown mode (its starts).
    pub(super) starts: usize,
    pub(super) action_types: Vec<String>,
    pub(super) output_not_found: bool,
    pub(super) other_modes: Vec<String>,
    pub(super) has_condition: bool,
    pub(super) custom_name: bool,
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
            writing: false,
            mailbox: RestoreMailbox::new(),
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
    /// `self._selected = []`, no signal.
    pub fn reset_selection(&mut self) {
        self.selected.clear();
    }
    /// The mailbox the profile's one Undo list hands this page's layout back through (D3); the
    /// page model sets its wake on it.
    pub fn mailbox(&self) -> &Arc<RestoreMailbox> {
        &self.mailbox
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

    /// A mode was renamed. The steps follow it in the profile's list (LOAD); the rows read the
    /// new name at the rebuild the rename's own notice brings. The Undo labels may have changed.
    pub fn on_mode_renamed(&mut self, _old: &str, _new: &str) {
        self.emit(Event::RevisionChanged);
    }

    /// A mode was deleted: the profile's list drops its steps (16 S91, LOAD); the Undo state is
    /// read again.
    pub fn on_mode_deleted(&mut self, _name: &str) {
        self.emit(Event::RevisionChanged);
    }

    /// `_on_profile` (profileChanged): another profile is a new list with no steps (05 S37).
    pub fn on_profile(&mut self) {
        self.on_external();
    }

    /// `_on_reloaded`: the page's own file was read again (a Discard, a Restore, an Import), so
    /// its layout steps go from the one list (06 S83; 09 S131); the profile's steps stay.
    pub fn on_reloaded(&mut self) {
        let place = self.page.step_place();
        self.page.forget_page_steps(place);
        self.emit(Event::RevisionChanged);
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
