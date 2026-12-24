// SPDX-License-Identifier: GPL-3.0-only

//! "Bindings [n]" on a row and the group heading's counts count bindings, the control's starts in
//! the shown mode, not the old tree's leaf actions (16 S123, S116; the approved picture 01 shows
//! [1] per binding). Fails on the old code: `binding_count` was `leaves.len()`, so a binding
//! whose path holds two actions counted twice.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::testkit::Log;

/// The "edits_and_undo" scenario in the Default mode: Button 1 has two starts holding three
/// leaf actions (Map to vJoy; Map to Keyboard twice), Button 2 has two starts holding three
/// (Map to vJoy and a Condition; Map to vJoy), Axis 1 has one start with one leaf, Button 3,
/// Hat 1 and Axis 2 have none.
fn page() -> ControlLayout<FakePage> {
    let setup = golden().data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(FakePage::new(&setup, log));
    m.rebuild();
    m
}

fn count_of(m: &ControlLayout<FakePage>, key: &str) -> i64 {
    m.rows()
        .iter()
        .find(|r| r.row_kind == "parent" && r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .binding_count
}

#[test]
fn a_row_counts_its_starts_not_the_actions_in_their_paths() {
    let m = page();
    assert_eq!(m.mode(), "Default");
    // Two starts with three leaf actions: two bindings.
    assert_eq!(count_of(&m, "parent:button:1"), 2);
    assert_eq!(count_of(&m, "parent:button:2"), 2);
    assert_eq!(count_of(&m, "parent:axis:1"), 1);
    assert_eq!(count_of(&m, "parent:button:3"), 0);
}

#[test]
fn a_group_heading_sums_the_bindings_per_type() {
    let m = page();
    let left = m
        .rows()
        .iter()
        .find(|r| r.row_kind == "group" && r.group_name == "Left")
        .expect("the Left group");
    let buttons = left
        .group_counts
        .iter()
        .find(|c| c.kind == "button")
        .expect("a buttons count");
    assert_eq!((buttons.controls, buttons.bindings), (2, 4));
    // Axis 2 has none in this mode: "No bindings" counts the controls with no start.
    assert_eq!(left.group_no_bindings, 1);
}
