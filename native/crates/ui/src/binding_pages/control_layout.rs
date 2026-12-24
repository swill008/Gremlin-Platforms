// SPDX-License-Identifier: GPL-3.0-only

//! The shared row model behind the control pages (05 S142 and the page rules): groups, parents
//! (inputs) and the page's own rows under them (writers, feedback; never actions, 16 S124), each
//! parent's small paths and hover picture (16 S116-S121), Find and the filters, selection,
//! ordering, and the page's side of the profile's one Undo list (3.5; 16 S88-S91). The Qt side is
//! `control_layout_model`; this module has no Qt.
//!
//! A page (Logical Device, Device Bindings, Keyboard, OSC) is a [`Page`]: the layout store, the
//! hooks the pages override, and the profile questions and edits the rows ask
//! ([`ProfileAccess`], [`ProfileEdits`]). The engine is [`ControlLayout`]; its slots return
//! `Result`: an `Err(PageError)` is where a slot raises (the model logs
//! `ERROR: <slot> raised: <what>: <detail>` and returns the slot's default). Everything the
//! engine tells the outside (the program's signals, row changes, notifications, log lines) goes
//! through [`Page::event`], in order, so one stream shows the order of signals and backend calls
//! together.
//!
//! The parts: `rows` (the row vocabulary), `filter`, `events`, `traits` (the page traits),
//! `state` (the engine's state and signals), `undo` (page steps, profile steps, Undo and Redo),
//! `rows_build`, `hover` (the hover picture's shape), `edit` (slots), `flow_calls` (the row calls
//! of 3.16), `read_calls` (the properties) and `page_error` (the error a slot gives).
//!
//! Behaviours kept from the old model on purpose (each is pinned by the golden test):
//! - `setFilter` strips the search with Python's `str.strip`; `_matches` lower-cases with
//!   Python's `str.lower`.
//! - `groups` counts every type that is not a button or axis as a hat.
//! - A store call that raises inside an edit leaves no step and no rebuild.

mod edit;
mod events;
mod filter;
mod flow_calls;
pub mod hover;
mod page_error;
mod read_calls;
mod rows;
mod rows_build;
mod state;
mod traits;
mod undo;

pub use events::{Event, RowChange};
pub use filter::{default_filtering, default_matches, default_visible_parent, Filter};
pub use page_error::PageError;
pub use rows::{
    action_types, count_text, group_key, input_type_value, invalid_type_log, kind_word, no_hover,
    no_paths, parent_key, parse_parent, parse_parent_with, py_int, type_of_name, GroupCount,
    InputKey, InputScan, Item, Leaf, Res, Row, ROLES, TYPE_ORDER, USER_ROLE,
};
pub use rows_build::item_for;
pub use state::ControlLayout;
pub use traits::{Page, ProfileAccess, ProfileEdits, RowPicture, UndoState};

#[cfg(test)]
mod tests;
