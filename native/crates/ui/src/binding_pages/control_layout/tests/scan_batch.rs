// SPDX-License-Identifier: GPL-3.0-only

//! One build of the rows makes ONE set of the program's answers (an `AskOnce` over the page's
//! `build_facts`) and passes it to `details_of`, which scans every parent over it (the fake's
//! `scan_in`, in the old per-row order); the next build makes a new one.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::backends::device_map_pairing::count_facts::CountingFacts;
use crate::binding_pages::testkit::Log;

fn page_with_rows() -> ControlLayout<FakePage> {
    let setup = golden().data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    ControlLayout::new(FakePage::new(&setup, log))
}

/// Fails on the old code: before to-do 227 `parent_details` called `scan` per row, so every
/// row's scan made its own set of answers (no `build_facts`, no `scan_in`: both counts were 0).
/// Now one `build_facts` per build, and every parent's `scan_in` gets the same answers.
#[test]
fn a_build_passes_one_set_of_answers_to_every_scan() {
    let mut m = page_with_rows();
    m.page.facts = Some(std::sync::Arc::new(CountingFacts::new()));
    m.rebuild();
    let rows = m.page.ordered().len();
    assert!(rows >= 2, "the scenario has several parents");
    assert_eq!(
        m.page.build_facts_calls.get(),
        1,
        "one set of answers for the build"
    );
    let given = m.page.scan_in_facts.borrow().clone();
    assert_eq!(
        given.len(),
        rows,
        "every parent scanned over the build's answers"
    );
    assert!(
        given.iter().all(|at| *at == given[0]),
        "every scan got the same answers: {given:?}"
    );
    // The next build makes a new set (nothing is kept between builds).
    m.rebuild();
    assert_eq!(m.page.build_facts_calls.get(), 2);
    assert_eq!(m.page.scan_in_facts.borrow().len(), 2 * rows);
}

/// Fails on the old code: `parent_details` asked the page for each row's `scan_in` and `leaves`
/// alone, which on the real page is a walk of the whole profile per row (no `details_of`). Now
/// a build asks once for every row's scan and leaves, and the next build asks afresh.
#[test]
fn a_build_asks_every_row_s_scan_and_leaves_in_one_call() {
    let mut m = page_with_rows();
    m.page.facts = Some(std::sync::Arc::new(CountingFacts::new()));
    m.rebuild();
    assert_eq!(m.page.details_of_calls.get(), 1, "one ask for the build");
    m.rebuild();
    assert_eq!(
        m.page.details_of_calls.get(),
        2,
        "the next build asks afresh"
    );
}

/// A page that asks no facts scans as before (no `scan_in`).
#[test]
fn a_page_without_facts_scans_each_row_alone() {
    let mut m = page_with_rows();
    m.rebuild();
    assert_eq!(m.page.build_facts_calls.get(), 1);
    assert!(m.page.scan_in_facts.borrow().is_empty());
}
