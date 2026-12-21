// SPDX-License-Identifier: GPL-3.0-only

//! The shared row model behind the control pages (05 S142 and the page rules; moved from
//! `gremlin/ui/control_layout.py`, `ControlLayoutModel`): groups, parents (inputs), child rows
//! (actions plus the page's own rows), Find and the filters, page Undo (50 steps), selection,
//! ordering and the action pane's draft. Stage H, screen 24, part 2 (rules only: no QML switch).
//!
//! No Qt. A page (Logical Device, Device Bindings, Keyboard, OSC) is a [`Page`]: the layout
//! store (Python's duck-typed store), the hooks the pages override, and the profile questions
//! the rows ask (what Python reads through `shared_state.current_profile`). The engine is
//! [`ControlLayout`]; its slots return `Result`: an `Err(Raise)` is where Python's slot
//! *raises* (RUST-H8-SLOT-RAISE: the model logs `ERROR: <slot> raised: <Kind>: <message>`
//! and returns the slot's default). Everything the engine tells the outside (the program's signals,
//! row changes, notifications, log lines) goes through [`Page::event`], in Python's order, so
//! one stream shows the order of signals and backend calls together.
//!
//! Python facts mirrored on purpose (each is pinned by the golden test):
//! - `_clear_pane` emits `paneModelChanged` even when no pane model was open, so `endPane`
//!   always emits it.
//! - `setFilter` strips the search with Python's `str.strip`; `_matches` lower-cases with
//!   Python's `str.lower`.
//! - `groups` counts every type that is not a button or axis as a hat.
//! - `Undo` steps cap at 50 (the oldest goes first); a new step clears Redo.
//! - A store call that raises inside an edit leaves no step and no rebuild.

use std::collections::BTreeMap;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::modes::rename_mode_in_copy;
use gremlin_core::pytext;
use gremlin_core::search_tags;
use serde_json::{json, Value};

include!("control_layout/rows.rs");

include!("control_layout/filter.rs");

include!("control_layout/traits.rs");

include!("control_layout/state.rs");

include!("control_layout/rows_build.rs");

include!("control_layout/edit.rs");

include!("control_layout/pane.rs");

/// `_item_for`.
pub fn item_for<P: Page + ?Sized>(page: &P, key: &str) -> Option<Item> {
    let (kind, id) = parse_parent_with(key, || page.event(&invalid_type_log()))?;
    let ident = page.identifier(kind, id);
    if !page.exists(&ident) {
        return None;
    }
    page.item(&ident)
}

/// `_child_rows` of the shared base.
pub fn default_child_rows<P: Page + ?Sized>(page: &P, item: &Item, mode: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    if !page.has_profile() {
        return rows;
    }
    let real = page.real_item(item, mode);
    let key = parent_key(item.kind, item.id);
    let group = group_key(item.group.as_deref());
    for (index, label, dest) in page.sequences(real.as_ref()) {
        let mut row = Row::new(&page.extra_defaults());
        row.row_kind = "child".into();
        row.key = format!("child:{}:{}:{}", kind_word(item.kind), item.id, index);
        row.title = if label.is_empty() {
            "Action".into()
        } else {
            label
        };
        row.subtitle = dest;
        row.parent_key = key.clone();
        row.group_key = group.clone();
        row.group_name = item.group_str().to_owned();
        row.system_name = item.system_name.clone();
        row.sequence_index = index as i64;
        rows.push(row);
    }
    rows
}

/// `(buttons, axes, hats)` of some parents (`_counts`).
fn counts(items: &[&Item]) -> (i64, i64, i64) {
    let n = |k: InputType| items.iter().filter(|i| i.kind == k).count() as i64;
    (
        n(InputType::JoystickButton),
        n(InputType::JoystickAxis),
        n(InputType::JoystickHat),
    )
}

/// `_take_own_items`.
pub fn take_own_items<P: Page + ?Sized>(page: &mut P, kind: InputType, id: i64) -> Vec<Link> {
    if !page.has_profile() {
        return Vec::new();
    }
    let mut taken = Vec::new();
    let mut doomed = Vec::new();
    for key in page.device_inputs() {
        if key.kind == kind && key.id == id {
            taken.push(Link::input(key.clone(), page.snapshot(&key), None));
            doomed.push(key);
        }
    }
    if !doomed.is_empty() {
        page.drop_inputs(&doomed);
    }
    taken
}

#[cfg(test)]
mod tests;
