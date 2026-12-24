// SPDX-License-Identifier: GPL-3.0-only

//! The State blocks of the trace list (01 S185 (1)): each block folds and opens on its own.

use std::sync::Arc;

use super::super::*;
use super::Fake;

fn state(detail: &str) -> Line {
    (
        "10:00:00.000".into(),
        "State".into(),
        "EVENT".into(),
        detail.into(),
        false,
    )
}

fn texts(view: &TraceView) -> Vec<String> {
    view.lines().rows.iter().map(|r| r.3.clone()).collect()
}

/// A-TRC-3: two State blocks with one time stamp (two sections changed within one millisecond,
/// or one time on two days) are two blocks, and a click opens or closes the one clicked. Fails
/// on the old code, whose block id was the time alone: a click opened both.
#[test]
fn two_blocks_with_one_stamp_open_one_at_a_time() {
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        st.lines = vec![
            state("State (Program changed)"),
            state("Program: a"),
            state("State (Screen Saver Mode changed)"),
            state("Screen Saver Mode: b"),
        ];
        st.version = 1;
    }
    let mut view = TraceView::new(fake);
    view.refresh();
    assert_eq!(texts(&view), ["State (2 lines) ▸", "State (2 lines) ▸"]);
    view.toggle_fold(1); // the second block only
    assert_eq!(
        texts(&view),
        [
            "State (2 lines) ▸",
            "State (Screen Saver Mode changed) ▾",
            "Screen Saver Mode: b"
        ]
    );
    view.toggle_fold(0); // and the first
    assert_eq!(
        texts(&view),
        [
            "State (Program changed) ▾",
            "Program: a",
            "State (Screen Saver Mode changed) ▾",
            "Screen Saver Mode: b"
        ]
    );
    view.toggle_fold(2); // the second closes, the first stays open
    assert_eq!(
        texts(&view),
        [
            "State (Program changed) ▾",
            "Program: a",
            "State (2 lines) ▸"
        ]
    );
}
