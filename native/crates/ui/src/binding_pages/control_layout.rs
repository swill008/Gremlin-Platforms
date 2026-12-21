// SPDX-License-Identifier: GPL-3.0-only

//! The shared row model behind the control pages (05 S142 and the page rules): groups, parents
//! (inputs), child rows (actions plus the page's own rows), Find and the filters, page Undo
//! (50 steps), selection, ordering and the action pane's draft. The Qt side is
//! `control_layout_model`; this module has no Qt.
//!
//! A page (Logical Device, Device Bindings, Keyboard, OSC) is a [`Page`]: the layout store, the
//! hooks the pages override, and the profile questions the rows ask ([`ProfileAccess`]). The
//! engine is [`ControlLayout`]; its slots return `Result`: an `Err(PageError)` is where the old
//! Python slot raised (the model logs `ERROR: <slot> raised: <what>: <detail>` and returns the
//! slot's default). Everything the engine tells the outside (the program's signals, row
//! changes, notifications, log lines) goes through [`Page::event`], in the old order, so one
//! stream shows the order of signals and backend calls together.
//!
//! The parts: `rows` (the row vocabulary), `filter`, `events` (events and Undo steps), `traits`
//! (the two page traits), `state` (the engine's state and signals), `undo`, `rows_build`,
//! `edit` (slots), `pane` and `page_error` (the error a slot gives).
//!
//! Behaviours kept from the old Python model on purpose (each is pinned by the golden test):
//! - `_clear_pane` emits `paneModelChanged` even when no pane model was open, so `endPane`
//!   always emits it.
//! - `setFilter` strips the search with Python's `str.strip`; `_matches` lower-cases with
//!   Python's `str.lower`.
//! - `groups` counts every type that is not a button or axis as a hat.
//! - `Undo` steps cap at 50 (the oldest goes first); a new step clears Redo.
//! - A store call that raises inside an edit leaves no step and no rebuild.

mod edit;
mod events;
mod filter;
mod page_error;
mod pane;
mod rows;
mod rows_build;
mod state;
mod traits;
mod undo;

pub use events::{DraftInfo, Event, Link, RowChange, Step};
pub use filter::{default_filtering, default_matches, default_visible_parent, Filter};
pub use page_error::PageError;
pub use rows::{
    action_types, binding_targets, count_text, group_key, input_type_value, invalid_type_log,
    kind_word, parent_cant_text, parent_key, parse_parent, parse_parent_with, py_int, type_of_name,
    GroupCount, InputKey, InputScan, Item, Leaf, Res, Row, ROLES, TYPE_ORDER, USER_ROLE,
};
pub use rows_build::{default_child_rows, item_for, take_own_items};
pub use state::ControlLayout;
pub use traits::{Page, ProfileAccess};

#[cfg(test)]
mod tests;
