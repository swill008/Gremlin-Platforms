// SPDX-License-Identifier: GPL-3.0-only

//! The pages' row calls (3.16; 16 S134, S135, S147, S149): **Edit in Flow Editor** (what
//! `Main.openBindingFlowEditor` needs), the row menu's **Insert** kinds, and Insert itself (one
//! step "Insert <action>" on the one Undo list), and what the row's control passes for the
//! Action Library row drop (16 S146). ROWS-BRIDGE exposes them as `editInFlow`, `insertKinds`,
//! `insertItem` and `rowInput`; each takes a row index.

use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::profile_model::refusal::PROFILE_RUNNING;
use gremlin_core::profile_model::{normalize_uuid, StepKind};
use serde_json::json;

use super::events::Event;
use super::page_error::PageError;
use super::rows::Item;
use super::state::ControlLayout;
use super::traits::{Page, ProfileEdits};

impl<P: Page> ControlLayout<P> {
    /// The control a row stands for: its parent's item (a writer or feedback row stands for its
    /// parent's control); `None` for a group row or a row that is gone.
    fn row_item(&self, row: usize) -> Option<Item> {
        let row = self.rows.get(row)?;
        if row.parent_key.is_empty() {
            return None;
        }
        self.item_for(&row.parent_key)
    }

    /// `editInFlow(row)`: JSON `{device, control, mode}` for `Main.openBindingFlowEditor` in R5's
    /// form (`device` the normalised guid, `control` "<input type> <profile file id>", the shown
    /// mode); "" for a group row. Read only: it works while the profile is running (16 S147).
    pub fn edit_in_flow(&self, row: usize) -> String {
        let Some(item) = self.row_item(row) else {
            return String::new();
        };
        json!({
            "device": normalize_uuid(&self.guid()),
            "control": self.page.control_text(item.kind, item.id),
            "mode": self.mode,
        })
        .to_string()
    }

    /// `insertKinds(row)`: JSON `OfferedKinds` (`{quick: [{tag, name}], groups: [{title, kinds:
    /// [{tag, name}]}]}`) for what the row's control passes, in the person's order with their
    /// hiding (16 S134, S135); "" for a group row. Read only.
    pub fn insert_kinds(&self, row: usize) -> String {
        let Some(item) = self.row_item(row) else {
            return String::new();
        };
        let offered = self
            .page
            .offered(&self.guid(), item.kind, item.id, &self.mode);
        serde_json::to_string(&offered).unwrap_or_default()
    }

    /// `rowInput(row)`: what the row's control passes in the shown mode, as an Action Library
    /// item's `fits` names it (contract D 3.8): `"button"`, `"axis"` or `"hat"`, its first
    /// binding's Treat as, else the control's own type; a key passes as a button. `""` for a
    /// group row and for a type outside these three, so the row drop's Fits check refuses
    /// (16 S146; `flowEditor.flow.insert` makes the final check). Read only.
    pub fn row_input(&self, row: usize) -> String {
        let Some(item) = self.row_item(row) else {
            return String::new();
        };
        let passed = self
            .page
            .passed_type(&self.guid(), item.kind, item.id, &self.mode);
        fits_word(passed).to_owned()
    }

    /// `insertItem(row, tag)`: a box of kind `tag` added to the control's binding in the shown
    /// mode, connected from its first binding after its other connections, the binding made
    /// when there is none, as one step "Insert <action>" (16 S134). "" when done, else the
    /// refusal sentence ("The profile is running." while it runs, 13 S121).
    pub fn insert_item(&mut self, row: usize, tag: &str) -> String {
        let Some(item) = self.row_item(row) else {
            return String::new();
        };
        if self.page.editing_locked() {
            return PROFILE_RUNNING.to_owned();
        }
        let (guid, mode) = (self.guid(), self.mode.clone());
        // What the new box reads from the program, before the step's lock (R7).
        let env = self.page.new_box_env(&guid, item.kind, item.id, &mode, tag);
        let label = format!("Insert {}", action_registry::shown_name(tag));
        let done = self.apply_profile(
            &label,
            StepKind::Wiring,
            &mut |edits: &mut dyn ProfileEdits| {
                edits
                    .insert_item(&guid, item.kind, item.id, &mode, tag, &env)
                    .map(|_| ())
            },
        );
        match done {
            Ok(true) => String::new(),
            Ok(false) => PROFILE_RUNNING.to_owned(),
            Err(PageError::Refused(sentence)) => sentence,
            Err(e) => {
                self.emit(Event::Log("error", e.slot_line("insertItem")));
                e.detail().to_owned()
            }
        }
    }
}

/// The word an Action Library item's `fits` uses for what a control passes: a key passes as a
/// button; a type outside button, axis and hat has none ("").
pub(super) fn fits_word(passed: InputType) -> &'static str {
    match passed {
        InputType::JoystickButton | InputType::Keyboard => "button",
        InputType::JoystickAxis => "axis",
        InputType::JoystickHat => "hat",
        InputType::Mouse | InputType::VirtualButton | InputType::Invalid => "",
    }
}

#[cfg(test)]
mod tests;
