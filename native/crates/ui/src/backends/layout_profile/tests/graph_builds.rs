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
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::qt_base::{EventQueue, MemoryPage};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// A profile of `rows` button inputs, each with one binding to its own Map to vJoy box.
fn profile_text(rows: usize) -> String {
    let (mut inputs, mut library) = (String::new(), String::new());
    for n in 1..=rows {
        let (a, start, connection) = (uid(n), uid(n + 1000), uid(n + 2000));
        inputs.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
             <mode>Default</mode><input-id>{n}</input-id>\
             <binding id=\"{start}\"><behavior>button</behavior>\
             <connect id=\"{connection}\" to=\"{a}\"/></binding></input>"
        ));
        library.push_str(&format!(
            "<action id=\"{a}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>{n}</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
             </action>"
        ));
    }
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings>\
         <library>{library}</library><modes><mode>Default</mode></modes></profile>"
    )
}

/// The graphs one rebuild of `rows` bound rows makes: `(FlowGraph::of, SummaryView::of)`.
fn graphs_of_a_rebuild(rows: usize) -> (usize, usize) {
    gremlin_actions::registry::install();
    let world = TestWorld::from_xml(&profile_text(rows));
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
    eprintln!("graphs per rebuild: 3 rows {few:?}, 12 rows {many:?}");
    assert_eq!(few, many, "graphs per rebuild must not grow with the rows");
    assert!(few.0 >= 1, "the counter sees the graphs ({few:?})");
    assert!(
        few.0 <= 4 && few.1 <= 2,
        "a rebuild is a few graphs, not one per row: {few:?}"
    );
}
