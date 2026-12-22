// SPDX-License-Identifier: GPL-3.0-only

//! One build of the rows asks the page for the scans of all its parents in ONE batch (the
//! page asks the program's facts once per question for the whole build), and the next build
//! asks again.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::testkit::Log;

fn page_with_rows() -> ControlLayout<FakePage> {
    let setup = golden()["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    ControlLayout::new(FakePage::new(&setup, log))
}

/// Fails on the old code: `parent_details` called `scan` once per row (`scan_calls` was the
/// number of rows and `scans_calls` was 0), so a page asked the facts once per row. Now one
/// `scans` per build, whatever the row count.
#[test]
fn a_build_asks_for_the_scans_in_one_batch() {
    let mut m = page_with_rows();
    m.rebuild();
    let rows = m.page.ordered().len();
    assert!(rows >= 2, "the scenario has several parents");
    assert_eq!(m.page.scans_calls.get(), 1, "one batch for the build");
    assert_eq!(
        m.page.scan_calls.get(),
        rows,
        "scanned once per parent, inside the batch"
    );
    // The next build asks again (nothing is kept between builds).
    m.rebuild();
    assert_eq!(m.page.scans_calls.get(), 2);
}
