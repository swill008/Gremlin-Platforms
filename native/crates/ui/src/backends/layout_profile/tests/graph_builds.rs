// SPDX-License-Identifier: GPL-3.0-only

//! What a rebuild of the rows costs, counted in the profile's graphs: `FlowGraph::of` and
//! `SummaryView::of` walk the whole profile, so a rebuild makes the same few however many rows
//! are bound (ROWS-PERF-2; the 500-binding Device Bindings page spent most of its open in one
//! graph per row).

use std::sync::Arc;

use gremlin_core::flow::build_count;
use serde_json::json;

use super::*;
use crate::backends::device_map_pairing::count_facts::CountingFacts;
use crate::backends::layout_profile::test_world::button_rows_profile;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::qt_base::{EventQueue, MemoryPage};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// The graphs one rebuild of `rows` bound rows makes: `(FlowGraph::of, SummaryView::of)`.
fn graphs_of_a_rebuild(rows: usize) -> (usize, usize) {
    gremlin_actions::registry::install();
    let world = TestWorld::from_xml(&button_rows_profile(STICK, rows));
    world.set_facts(Arc::new(CountingFacts::new()));
    let items: Vec<_> = (1..=rows)
        .map(|n| json!({"kind": "button", "id": n, "system_name": format!("Button {n}")}))
        .collect();
    let page = MemoryPage::new(
        world.profile(STICK),
        EventQueue::new(),
        STICK,
        &[],
        &json!(items),
    );
    let mut m = ControlLayout::new(page);
    m.rebuild();
    build_count::reset();
    m.rebuild();
    build_count::counts()
}

/// Fails on the old code: each row's scan and leaves made their own `FlowGraph::of` and
/// `SummaryView::of`, so the graphs of a rebuild grew with the rows (`details_of`, one lock for
/// the build, makes the same few for 3 rows or 12).
#[test]
fn a_rebuild_makes_the_same_graphs_however_many_rows_are_bound() {
    let few = graphs_of_a_rebuild(3);
    let many = graphs_of_a_rebuild(12);
    assert_eq!(few, many, "graphs per rebuild must not grow with the rows");
    assert!(few.0 >= 1, "the counter sees the graphs ({few:?})");
    assert!(
        few.0 <= 4 && few.1 <= 2,
        "a rebuild is a few graphs, not one per row: {few:?}"
    );
}

/// The graphs `leaves_of` makes for `rows` bound rows (Device Bindings' Output choices):
/// `(FlowGraph::of, SummaryView::of)`.
fn graphs_of_leaves_of(rows: usize) -> (usize, usize) {
    gremlin_actions::registry::install();
    let world = TestWorld::from_xml(&button_rows_profile(STICK, rows));
    world.set_facts(Arc::new(CountingFacts::new()));
    let layout = world.profile(STICK);
    let reals: Vec<Option<InputKey>> = (1..=rows as i64)
        .map(|n| layout.find_input(STICK, InputType::JoystickButton, n, "Default"))
        .collect();
    assert!(
        reals.iter().all(Option::is_some),
        "every row is in the profile"
    );
    build_count::reset();
    let leaves = layout.leaves_of(&reals, None);
    assert!(
        leaves.iter().all(|l| l.len() == 1),
        "each row has its one leaf"
    );
    build_count::counts()
}

/// `leaves_of` makes one `SummaryView` for every row's leaves, not one per row: the same count
/// for 3 rows as for 12 (a guard on the real profile; it fails if `leaves_of` goes back to a
/// view per row, which the pre-ROWS-PERF-2 code, with no `leaves_of`, did through `leaves`).
#[test]
fn leaves_of_makes_the_same_graphs_however_many_rows_are_asked() {
    let few = graphs_of_leaves_of(3);
    let many = graphs_of_leaves_of(12);
    assert_eq!(
        few, many,
        "graphs per leaves_of must not grow with the rows"
    );
    assert_eq!(few.1, 1, "one SummaryView for every row's leaves: {few:?}");
}
